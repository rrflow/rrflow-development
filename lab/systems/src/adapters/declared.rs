//! Any system through its definition file. This adapter holds no knowledge of a
//! product: every request, and where each reply's answer is, comes from the binding's
//! connector.
use crate::adapter::{
    describe, wait_until, CollectionSpec, ConnectionLimits, Http, PointBatch, SearchRequest,
    SystemAdapter,
};
use crate::binding::{IndexSpec, SystemBinding};
use crate::connector::template::{fill, fill_text, merge, names, Values};
use crate::connector::{Call, Condition, Connector};
use rrflow_lab_core::Result;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Instant;

pub struct DeclaredAdapter {
    http: Http,
    connector: Connector,
    /// Values every request has: the credentials the binding names.
    base: Values,
    /// Those plus the prepared collection's.
    collection: OnceLock<(Values, String)>,
}

fn index_name(index: &IndexSpec) -> Result<String> {
    serde_json::to_value(index)
        .ok()
        .and_then(|value| value["index"].as_str().map(str::to_string))
        .ok_or_else(|| "the index has no name".to_string())
}

fn lab_name(value: &impl serde::Serialize) -> Result<String> {
    match serde_json::to_value(value).map_err(|error| error.to_string())? {
        Value::String(text) => Ok(text),
        other => Err(format!("{other} is not a name")),
    }
}

impl DeclaredAdapter {
    pub fn new(binding: &SystemBinding, limits: &ConnectionLimits) -> Result<Self> {
        let id = binding.id.as_str();
        let connector = binding
            .connector
            .clone()
            .ok_or_else(|| format!("{id} is declared but its definition has no connector"))?;
        connector.validate(id)?;
        let mut base = Values::default();
        for (name, variable) in [
            ("principal", &binding.credentials.principal_env),
            ("secret", &binding.credentials.secret_env),
            ("instance", &binding.credentials.instance_env),
        ] {
            if let Some(variable) = variable {
                let value = std::env::var(variable)
                    .map_err(|_| format!("{id}: environment variable {variable} is not set"))?;
                base.set(name, value);
            }
        }
        let headers = connector
            .headers
            .iter()
            .map(|(name, value)| Ok((name.clone(), fill_text(value, &base)?)))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            http: Http::new(&binding.endpoint, limits, headers),
            connector,
            base,
            collection: OnceLock::new(),
        })
    }

    /// The system's own word for one of the lab's, when the connector gives one.
    fn named(&self, table: &str, name: String) -> String {
        self.connector
            .names
            .get(table)
            .and_then(|names| names.get(&name))
            .cloned()
            .unwrap_or(name)
    }

    fn prepared(&self) -> Result<&(Values, String)> {
        self.collection
            .get()
            .ok_or_else(|| "collection is not prepared".to_string())
    }

    fn holds(conditions: &[Condition], values: &Values, index: &str) -> bool {
        conditions.iter().all(|condition| match condition {
            Condition::Index(name) => name == index,
            Condition::IndexNot(name) => name != index,
            Condition::Present(name) => values.has(name),
            Condition::Absent(name) => !values.has(name),
        })
    }

    /// Sends `call` when its conditions hold. `None` means it did not apply.
    fn send(&self, call: &Call, values: &Values, index: &str) -> Result<Option<Value>> {
        if !Self::holds(&call.when, values, index) {
            return Ok(None);
        }
        let path = fill_text(&call.path, values)?;
        let mut body = call
            .body
            .as_ref()
            .map(|body| fill(body, values))
            .transpose()?;
        if let Some(body) = body.as_mut() {
            for fragment in &call.merge {
                if Self::holds(&fragment.when, values, index) {
                    merge(body, fill(&fragment.body, values)?);
                }
            }
        }
        if call.accept.is_empty() {
            return self.http.json(&call.method, &path, body.as_ref()).map(Some);
        }
        let payload = match &body {
            Some(value) => Some((
                "application/json",
                serde_json::to_vec(value).map_err(|error| error.to_string())?,
            )),
            None => None,
        };
        let (status, text) = self.http.raw(&call.method, &path, payload)?;
        if call.accept.contains(&status) {
            return Ok(Some(Value::Null));
        }
        if !(200..300).contains(&status) {
            let shown: String = text.chars().take(300).collect();
            return Err(format!("{} {path}: HTTP {status}: {shown}", call.method));
        }
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| format!("{} {path}: invalid JSON ({error})", call.method))
    }

    fn required(&self, call: &Call, values: &Values, index: &str) -> Result<Value> {
        self.send(call, values, index)?
            .ok_or_else(|| format!("{} {} did not apply to this run", call.method, call.path))
    }
}

fn at<'a>(value: &'a Value, pointer: &str) -> Result<&'a Value> {
    value
        .pointer(pointer)
        .ok_or_else(|| format!("nothing at `{pointer}` in {}", describe(value)))
}

fn point_id(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

impl SystemAdapter for DeclaredAdapter {
    fn observed_version(&self) -> Result<String> {
        let read = &self.connector.version;
        let value = self.required(&read.call, &self.base, "")?;
        match at(&value, &read.pointer)? {
            Value::String(text) => Ok(text.clone()),
            Value::Number(number) => Ok(number.to_string()),
            other => Err(format!("no version in {}", describe(other))),
        }
    }

    fn prepare(&self, spec: &CollectionSpec<'_>) -> Result<()> {
        let index = index_name(spec.index)?;
        let mut values = self
            .base
            .clone()
            .with("collection", spec.name)
            .with("dimensions", spec.dimensions)
            .with("metric", self.named("metric", lab_name(&spec.metric)?))
            .with("categories", spec.categories)
            .with("index", self.named("index", index.clone()));
        match spec.index {
            IndexSpec::Hnsw { m, ef_construction } => {
                values.set("m", *m);
                values.set("ef_construction", *ef_construction);
            }
            IndexSpec::IvfRq { partitions } => values.set("partitions", *partitions),
            IndexSpec::Exact | IndexSpec::TurboQuant { .. } => {}
        }
        let _ = self.collection.set((values, index));
        let (values, index) = self.prepared()?;
        for call in &self.connector.prepare {
            self.send(call, values, index)?;
        }
        Ok(())
    }

    fn ingest(&self, batch: &PointBatch<'_>) -> Result<()> {
        let (values, index) = self.prepared()?;
        let points = (0..batch.ids.len())
            .map(|position| {
                let point = values
                    .clone()
                    .with("id", batch.ids[position])
                    .with("vector", json!(batch.vector(position)))
                    .with("category", batch.categories[position]);
                fill(&self.connector.ingest.point, &point)
            })
            .collect::<Result<Vec<Value>>>()?;
        let values = values.clone().with("points", Value::Array(points));
        self.required(&self.connector.ingest.call, &values, index)?;
        Ok(())
    }

    fn finish_ingest(&self, deadline: Instant) -> Result<()> {
        let Some(ready) = &self.connector.ready else {
            return Ok(());
        };
        let (values, index) = self.prepared()?;
        let mut quiet = 0;
        wait_until(deadline, "indexing", || {
            let reply = self.required(&ready.call, values, index)?;
            let settled = ready
                .all
                .iter()
                .all(|check| reply.pointer(&check.pointer) == Some(&check.equals));
            quiet = if settled { quiet + 1 } else { 0 };
            Ok(quiet >= ready.quiet_observations)
        })
    }

    fn search(&self, request: &SearchRequest<'_>) -> Result<Vec<u64>> {
        let (values, index) = self.prepared()?;
        let mut values = values
            .clone()
            .with("k", request.k)
            .with("vector", json!(request.vector));
        if let Some(category) = request.category {
            values.set("category", category);
        }
        if let Some(ef) = request.setting.ef {
            values.set("ef", ef);
        }
        if let Some(rerank) = request.setting.exact_rerank {
            values.set("exact_rerank", rerank);
        }
        if let Some(nprobes) = request.setting.nprobes {
            values.set("nprobes", nprobes);
        }
        let search = &self.connector.search;
        let reply = self.required(&search.call, &values, index)?;
        let items = at(&reply, &search.items)?
            .as_array()
            .ok_or_else(|| format!("no list at `{}` in {}", search.items, describe(&reply)))?;
        items
            .iter()
            .map(|item| {
                item.pointer(&search.id)
                    .and_then(point_id)
                    .ok_or_else(|| format!("invalid point id in {}", describe(item)))
            })
            .collect()
    }

    fn index_evidence(&self) -> Result<Option<String>> {
        let Some(evidence) = &self.connector.evidence else {
            return Ok(None);
        };
        let (values, index) = self.prepared()?;
        let reply = self.required(&evidence.call, values, index)?;
        let mut text = evidence.text.clone();
        for pointer in names(&evidence.text)? {
            let found = match reply.pointer(pointer) {
                Some(Value::String(found)) => found.clone(),
                Some(found) => found.to_string(),
                None => "null".to_string(),
            };
            text = text.replace(&format!("{{{{{pointer}}}}}"), &found);
        }
        Ok(Some(text))
    }

    fn teardown(&self) -> Result<()> {
        let (values, index) = self.prepared()?;
        for call in &self.connector.teardown {
            self.send(call, values, index)?;
        }
        Ok(())
    }
}
