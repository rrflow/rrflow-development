//! Any system through its definition file. This adapter holds no knowledge of a
//! product: every request, and where each reply's answer is, comes from the binding's
//! connector.
use crate::adapter::{
    describe, split_by_size, wait_until, CollectionSpec, ConnectionLimits, Http, PointBatch,
    SearchRequest, SystemAdapter,
};
use crate::binding::{IndexSpec, SystemBinding};
use crate::connector::template::{as_text, basic, fill, fill_text, merge, names, Values};
use crate::connector::{Call, Check, Condition, Connector, ReadyStep, Report};
use rrflow_lab_core::Result;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Instant;

const MAX_ERROR_TEXT: usize = 300;

pub struct DeclaredAdapter {
    http: Http,
    connector: Connector,
    /// Values every request has: the credentials the binding names.
    base: Values,
    /// Those plus the prepared collection's, and the lab's name for its index.
    collection: OnceLock<(Values, String)>,
}

fn lab_name(value: &impl serde::Serialize) -> Result<String> {
    match serde_json::to_value(value).map_err(|error| error.to_string())? {
        Value::String(text) => Ok(text),
        other => Err(format!("{other} is not a name")),
    }
}

fn shown(text: &str) -> String {
    text.chars().take(MAX_ERROR_TEXT).collect()
}

fn passes(reply: &Value, check: &Check) -> bool {
    let found = reply.pointer(&check.pointer);
    match (&check.equals, &check.equals_pointer) {
        (Some(expected), _) => found == Some(expected),
        (None, Some(other)) => found.is_some() && found == reply.pointer(other),
        (None, None) => false,
    }
}

fn point_id(value: &Value, after: Option<&str>) -> Option<u64> {
    match (value, after) {
        (Value::String(text), Some(after)) => text.rsplit(after).next()?.parse().ok(),
        (Value::String(text), None) => text.parse().ok(),
        (other, _) => other.as_u64(),
    }
}

impl DeclaredAdapter {
    pub fn new(binding: &SystemBinding, limits: &ConnectionLimits) -> Result<Self> {
        let id = binding.id.as_str();
        let connector = binding
            .connector
            .clone()
            .ok_or_else(|| format!("{id} is declared and needs a connector"))?;
        connector.validate(id)?;
        let mut base = Values::default();
        let mut read = |name: &str, variable: &Option<String>| -> Result<Option<String>> {
            let Some(variable) = variable else {
                return Ok(None);
            };
            let value = std::env::var(variable)
                .map_err(|_| format!("{id}: environment variable {variable} is not set"))?;
            base.set(name, value.clone());
            Ok(Some(value))
        };
        let principal = read("principal", &binding.credentials.principal_env)?;
        let secret = read("secret", &binding.credentials.secret_env)?;
        read("instance", &binding.credentials.instance_env)?;
        if let (Some(principal), Some(secret)) = (principal, secret) {
            base.set("basic", basic(&principal, &secret));
        }
        let headers = connector
            .headers
            .iter()
            .map(|(name, value)| {
                let filled = fill_text(value, &base)
                    .map_err(|error| format!("{id} header {name}: {error}"))?;
                Ok((name.clone(), filled))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            http: Http::new(&binding.endpoint, limits, headers),
            connector,
            base,
            collection: OnceLock::new(),
        })
    }

    /// The system's own word for one of the lab's. A table that leaves the lab's word
    /// out says the system does not have it.
    fn named(&self, table: &str, name: String) -> Result<String> {
        match self.connector.names.get(table) {
            None => Ok(name),
            Some(names) => names
                .get(&name)
                .cloned()
                .ok_or_else(|| format!("this system has no {table} `{name}`")),
        }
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

    /// `values` with every `{{part.name}}` this call uses worked out for this request.
    fn with_parts(&self, call: &Call, values: &Values, index: &str) -> Result<Values> {
        let mut used = names(&call.path)?
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        if let Some(text) = &call.text {
            used.extend(names(text)?.into_iter().map(str::to_string));
        }
        if let Some(body) = &call.body {
            crate::connector::template::names_in(body, &mut used)?;
        }
        for fragment in &call.merge {
            crate::connector::template::names_in(&fragment.body, &mut used)?;
        }
        let mut values = values.clone();
        for name in used {
            let Some(part) = name.strip_prefix("part.") else {
                continue;
            };
            let choices = self
                .connector
                .parts
                .get(part)
                .ok_or_else(|| format!("the connector has no part `{part}`"))?;
            let text = match choices
                .iter()
                .find(|choice| Self::holds(&choice.when, &values, index))
            {
                Some(choice) => fill_text(&choice.text, &values)?,
                None => String::new(),
            };
            values.set(&name, text);
        }
        Ok(values)
    }

    /// Sends `call` when its conditions hold. `None` means it did not apply, or the
    /// system answered with a status the call accepts as "nothing to answer".
    fn send(&self, call: &Call, values: &Values, index: &str) -> Result<Option<Value>> {
        if !Self::holds(&call.when, values, index) {
            return Ok(None);
        }
        let values = &self.with_parts(call, values, index)?;
        let path = fill_text(&call.path, values)?;
        let label = format!("{} {path}", call.method);
        let payload = match (&call.body, &call.text) {
            (Some(body), _) => {
                let mut body = fill(body, values)?;
                for fragment in &call.merge {
                    if Self::holds(&fragment.when, values, index) {
                        merge(&mut body, fill(&fragment.body, values)?);
                    }
                }
                Some((
                    "application/json",
                    serde_json::to_vec(&body).map_err(|error| error.to_string())?,
                ))
            }
            (None, Some(text)) => Some(("text/plain", fill_text(text, values)?.into_bytes())),
            (None, None) => None,
        };
        let (status, text) = self.http.raw(&call.method, &path, payload)?;
        if call.accept.contains(&status) {
            return Ok(None);
        }
        if !(200..300).contains(&status) {
            return Err(format!("{label}: HTTP {status}: {}", shown(&text)));
        }
        if call.text_reply {
            return Ok(Some(Value::String(text.trim().to_string())));
        }
        let reply: Value = serde_json::from_str(&text)
            .map_err(|error| format!("{label}: invalid JSON ({error}): {}", shown(&text)))?;
        if !call.reply_fields.is_empty() {
            let fields = reply
                .as_object()
                .ok_or_else(|| format!("{label}: reply violates its definition: not an object"))?;
            if let Some(field) = fields
                .keys()
                .find(|field| !call.reply_fields.contains(field))
            {
                return Err(format!(
                    "{label}: reply violates its definition: unexpected field `{field}`"
                ));
            }
        }
        if let Some(success) = &self.connector.success {
            let failed = !success.all.iter().all(|check| passes(&reply, check))
                || (!success.each.is_empty()
                    && !reply.as_array().is_some_and(|items| {
                        items
                            .iter()
                            .all(|item| success.each.iter().all(|check| passes(item, check)))
                    }));
            if failed {
                return Err(format!(
                    "{label}: the system reported failure: {}",
                    describe(&reply)
                ));
            }
        }
        Ok(Some(reply))
    }

    fn required(&self, call: &Call, values: &Values, index: &str) -> Result<Value> {
        self.send(call, values, index)?
            .ok_or_else(|| format!("{} {} did not answer", call.method, call.path))
    }

    /// The first report that applies, in words. `None` when none applies or the
    /// system had nothing to answer.
    fn report(&self, reports: &[&Report], values: &Values, index: &str) -> Result<Option<String>> {
        let Some(report) = reports
            .iter()
            .find(|report| Self::holds(&report.when, values, index))
        else {
            return Ok(None);
        };
        let Some(call) = &report.call else {
            return Ok(Some(report.text.clone()));
        };
        let Some(reply) = self.send(call, values, index)? else {
            return Ok(None);
        };
        if let Some(check) = report.expect.iter().find(|check| !passes(&reply, check)) {
            return Err(format!(
                "{} {}: expected `{}` to be {}, got {}",
                call.method,
                call.path,
                check.pointer,
                check
                    .equals
                    .as_ref()
                    .map_or_else(|| "equal".to_string(), Value::to_string),
                describe(&reply)
            ));
        }
        let mut text = report.text.clone();
        for name in names(&report.text)? {
            let found = match name {
                "reply" => as_text(&reply),
                pointer => reply
                    .pointer(pointer)
                    .map_or_else(|| "unknown".to_string(), as_text),
            };
            text = text.replace(&format!("{{{{{name}}}}}"), &found);
        }
        Ok(Some(text))
    }
}

impl SystemAdapter for DeclaredAdapter {
    fn observed_version(&self) -> Result<String> {
        self.report(&[&self.connector.version], &self.base, "")?
            .ok_or_else(|| "the system did not report a version".to_string())
    }

    fn prepare(&self, spec: &CollectionSpec<'_>) -> Result<()> {
        let index = serde_json::to_value(spec.index).map_err(|error| error.to_string())?;
        let index_name = spec.index.name().to_string();
        if !self.connector.indexes.contains(&index_name) {
            return Err(format!("this system does not build a {index_name} index"));
        }
        let mut name = spec.name.to_string();
        for (from, to) in &self.connector.collection_replace {
            name = name.replace(from, to);
        }
        let mut values = self
            .base
            .clone()
            .with("collection", name)
            .with("dimensions", spec.dimensions)
            .with("metric", self.named("metric", lab_name(&spec.metric)?)?)
            .with("categories", spec.categories)
            .with("index", self.named("index", index_name.clone())?)
            .with("index_spec", index);
        match spec.index {
            IndexSpec::Hnsw { m, ef_construction } => {
                values.set("m", *m);
                values.set("ef_construction", *ef_construction);
            }
            IndexSpec::IvfRq { partitions } => values.set("partitions", *partitions),
            IndexSpec::Exact | IndexSpec::TurboQuant { .. } => {}
        }
        let _ = self.collection.set((values, index_name));
        let (values, index) = self.prepared()?;
        for call in &self.connector.prepare {
            self.send(call, values, index)?;
        }
        Ok(())
    }

    fn ingest(&self, batch: &PointBatch<'_>) -> Result<()> {
        let (values, index) = self.prepared()?;
        let ingest = &self.connector.ingest;
        let points = match &ingest.point {
            None => Vec::new(),
            Some(template) => (0..batch.ids.len())
                .map(|position| {
                    let point = values
                        .clone()
                        .with("id", batch.ids[position])
                        .with("vector", json!(batch.vector(position)))
                        .with("category", batch.categories[position]);
                    fill(template, &point)
                })
                .collect::<Result<Vec<Value>>>()?,
        };
        let groups = match ingest.max_points_bytes {
            Some(limit) if !points.is_empty() => split_by_size(
                points.iter().map(|point| as_text(point).len() + 1),
                usize::try_from(limit).unwrap_or(usize::MAX),
                usize::MAX,
            ),
            _ => std::iter::once(0..batch.ids.len()).collect(),
        };
        for group in groups {
            let mut values = values
                .clone()
                .with("ids", json!(batch.ids[group.clone()]))
                .with(
                    "vectors",
                    Value::Array(
                        group
                            .clone()
                            .map(|position| json!(batch.vector(position)))
                            .collect(),
                    ),
                )
                .with("point_categories", json!(batch.categories[group.clone()]));
            if !points.is_empty() {
                let chosen = &points[group];
                values.set(
                    "points",
                    match &ingest.join {
                        Some(join) => {
                            Value::String(chosen.iter().map(as_text).collect::<Vec<_>>().join(join))
                        }
                        None => Value::Array(chosen.to_vec()),
                    },
                );
            }
            self.required(&ingest.call, &values, index)?;
        }
        Ok(())
    }

    fn finish_ingest(&self, deadline: Instant) -> Result<()> {
        let (values, index) = self.prepared()?;
        for step in &self.connector.ready {
            match step {
                ReadyStep::Call(call) => {
                    self.send(call, values, index)?;
                }
                ReadyStep::Wait(wait) => {
                    if !Self::holds(&wait.call.when, values, index) {
                        continue;
                    }
                    let mut quiet = 0;
                    wait_until(deadline, "indexing", || {
                        let reply = self.required(&wait.call, values, index)?;
                        if !wait.fail.is_empty()
                            && wait.fail.iter().all(|check| passes(&reply, check))
                        {
                            return Err(format!(
                                "the system reported failure: {}",
                                describe(&reply)
                            ));
                        }
                        let settled = wait.all.iter().all(|check| passes(&reply, check));
                        quiet = if settled { quiet + 1 } else { 0 };
                        Ok(quiet >= wait.quiet_observations)
                    })?;
                }
            }
        }
        Ok(())
    }

    fn search(&self, request: &SearchRequest<'_>) -> Result<Vec<u64>> {
        let (values, index) = self.prepared()?;
        let mut values = values
            .clone()
            .with("k", request.k)
            .with("vector", json!(request.vector))
            .with(
                "setting",
                serde_json::to_value(request.setting).map_err(|error| error.to_string())?,
            );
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
        let items = reply
            .pointer(&search.items)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("no list at `{}` in {}", search.items, describe(&reply)))?;
        items
            .iter()
            .map(|item| {
                item.pointer(&search.id)
                    .and_then(|id| point_id(id, search.id_after.as_deref()))
                    .ok_or_else(|| format!("invalid point id in {}", describe(item)))
            })
            .collect()
    }

    fn index_evidence(&self) -> Result<Option<String>> {
        let (values, index) = self.prepared()?;
        let reports: Vec<&Report> = self.connector.evidence.iter().collect();
        self.report(&reports, values, index)
    }

    fn teardown(&self) -> Result<()> {
        let (values, index) = self.prepared()?;
        for call in &self.connector.teardown {
            self.send(call, values, index)?;
        }
        Ok(())
    }
}
