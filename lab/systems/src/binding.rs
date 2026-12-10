//! How a system under test is described: its kind, where it runs, its index and
//! search settings, and credentials named only by environment variable, so a
//! binding can be published with its results.
use crate::connector::Connector;
use rrflow_lab_core::{require, Availability, Id, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_LADDER_SETTINGS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SystemKind {
    Rrflow,
    /// Any system, from the `connector` in its definition file.
    Declared,
}

/// A reader must be able to see when a result crossed a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SystemLocation {
    Loopback,
    Lan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "index", rename_all = "snake_case", deny_unknown_fields)]
pub enum IndexSpec {
    Exact,
    Hnsw { m: u32, ef_construction: u32 },
    TurboQuant { bits: String, seed: u64 },
    IvfRq { partitions: u32 },
}

impl IndexSpec {
    /// The lab's name for this index, as a definition file writes it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Hnsw { .. } => "hnsw",
            Self::TurboQuant { .. } => "turbo_quant",
            Self::IvfRq { .. } => "ivf_rq",
        }
    }
}

/// What RRFlow's own graph build takes beyond `m` and `ef_construction`. The pack states
/// them, so a run says how its graph was built and a person can tune them; the adapter
/// holds no value of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RrflowHnswParameters {
    /// The highest layer a point may be placed on.
    pub max_level: u8,
    /// The seed of the layer assignment, so a build can be repeated.
    pub seed: u64,
    /// Where the engine may build the graph. The engine's default is the processor.
    #[serde(default)]
    pub build_policy: rrd_contract::VectorIndexBuildPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchSetting {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ef: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact_rerank: Option<u32>,
    /// How many partitions an IVF index probes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nprobes: Option<u32>,
}

/// Environment variable names only. The values never enter a file.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CredentialReferences {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal_env: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_env: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_env: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SystemBinding {
    pub id: Id,
    pub label: String,
    pub kind: SystemKind,
    pub location: SystemLocation,
    pub endpoint: String,
    /// Pinned image or build identity, compared with what the server reports.
    pub artifact: String,
    /// What backs the data, because memory and durable disk are different claims.
    pub storage_profile: String,
    pub availability: Availability,
    pub index: IndexSpec,
    /// RRFlow's own graph parameters, required when RRFlow builds an HNSW index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rrflow_hnsw: Option<RrflowHnswParameters>,
    pub search_ladder: Vec<SearchSetting>,
    #[serde(default)]
    pub credentials: CredentialReferences,
    /// Commands that print one integer byte count on standard output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_probe: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_probe: Option<Vec<String>>,
    /// RRFlow `[storage]` settings the runner writes before the engine starts, so a run
    /// away from the installed defaults says so in the manifest it is bound to.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub engine_settings: BTreeMap<String, u64>,
    /// The requests the lab sends a declared system, and where each answer is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connector: Option<Connector>,
    /// What a reader must know about this system's results, repeated in the report.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<String>,
}

fn valid_env_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

fn validate_endpoint(binding: &SystemBinding) -> Result<()> {
    let id = binding.id.as_str();
    let Some(address) = binding.endpoint.strip_prefix("http://") else {
        return Err(format!(
            "{id} endpoint must use http:// on a trusted network"
        ));
    };
    require(
        !address.contains('@'),
        &format!("{id} endpoint cannot carry credentials; use environment references"),
    )?;
    let host = address.split([':', '/']).next().unwrap_or_default();
    let loopback = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    match binding.location {
        SystemLocation::Loopback => require(
            loopback,
            &format!("{id} is declared loopback but its endpoint is not"),
        ),
        SystemLocation::Lan => require(
            !loopback,
            &format!("{id} is declared lan but its endpoint is loopback"),
        ),
    }
}

impl SystemBinding {
    /// RRFlow's graph parameters belong to an RRFlow HNSW index and to nothing else, must
    /// be stated when that index runs, and are bounded by the engine's own contract.
    fn validate_native_hnsw(&self) -> Result<()> {
        let id = self.id.as_str();
        let native_index = match (&self.kind, &self.index) {
            (SystemKind::Rrflow, IndexSpec::Hnsw { m, ef_construction }) => {
                Some((*m, *ef_construction))
            }
            _ => None,
        };
        match (native_index, &self.rrflow_hnsw) {
            (None, Some(_)) => Err(format!("{id}: native HNSW parameters require RRFlow HNSW")),
            (Some(_), None) if self.availability == Availability::Available => {
                Err(format!("{id}: native HNSW parameters are required"))
            }
            (Some((m, ef_construction)), Some(native)) => {
                crate::adapters::rrflow::check_hnsw_parameters(m, ef_construction, native).map_err(
                    |error| {
                        format!("{id}: native HNSW parameters are outside engine bounds: {error}")
                    },
                )
            }
            _ => Ok(()),
        }
    }

    /// Checks the binding for a test that asks for the top `k` results.
    pub fn validate(&self, k: u32) -> Result<()> {
        require(
            self.engine_settings.is_empty() || self.kind == SystemKind::Rrflow,
            &format!(
                "{} declares engine settings, which only RRFlow takes",
                self.id.as_str()
            ),
        )?;
        require(
            self.engine_settings.keys().all(|name| {
                !name.is_empty()
                    && name.bytes().all(|byte| {
                        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
                    })
            }),
            &format!("{} has an invalid engine setting name", self.id.as_str()),
        )?;
        let id = self.id.as_str();
        require(
            !self.label.trim().is_empty() && self.label.len() <= 128,
            &format!("{id} label is invalid"),
        )?;
        require(
            !self.storage_profile.trim().is_empty() && !self.artifact.trim().is_empty(),
            &format!("{id} must declare its artifact and storage profile"),
        )?;
        validate_endpoint(self)?;
        match (&self.kind, &self.connector) {
            (SystemKind::Declared, Some(connector)) => connector.validate(id)?,
            (SystemKind::Declared, None) => {
                return Err(format!("{id} is declared and needs a connector"));
            }
            (_, Some(_)) => {
                return Err(format!(
                    "{id} has a connector, which only a declared system takes"
                ));
            }
            (_, None) => {}
        }
        self.validate_native_hnsw()?;
        for name in [
            &self.credentials.principal_env,
            &self.credentials.secret_env,
            &self.credentials.instance_env,
        ]
        .into_iter()
        .flatten()
        {
            require(
                valid_env_name(name),
                &format!("{id} credential reference must be an environment variable name"),
            )?;
        }
        if let Availability::Unavailable { reason }
        | Availability::Unimplemented { reason }
        | Availability::NotApplicable { reason } = &self.availability
        {
            return require(
                !reason.trim().is_empty(),
                &format!("{id} must say why it does not run"),
            );
        }
        require(
            !self.search_ladder.is_empty() && self.search_ladder.len() <= MAX_LADDER_SETTINGS,
            &format!("{id} search ladder size is outside bounds"),
        )?;
        let mut settings = BTreeSet::new();
        for setting in &self.search_ladder {
            require(
                settings.insert(&setting.id),
                &format!("{id} repeats a search setting"),
            )?;
            if let Some(ef) = setting.ef {
                require(
                    ef >= k,
                    &format!("{id} ef must be at least k, or some systems reject it"),
                )?;
            }
            if let Some(rerank) = setting.exact_rerank {
                require(
                    rerank >= k && setting.ef.is_none_or(|ef| rerank <= ef),
                    &format!("{id} rerank must be at least k and at most ef"),
                )?;
            }
            if matches!(
                self.index,
                IndexSpec::Hnsw { .. } | IndexSpec::TurboQuant { .. }
            ) {
                require(
                    setting.ef.is_some(),
                    &format!("{id} approximate search needs ef"),
                )?;
            }
            if let IndexSpec::IvfRq { partitions } = self.index {
                require(
                    setting
                        .nprobes
                        .is_some_and(|nprobes| (1..=partitions).contains(&nprobes)),
                    &format!("{id} IVF search needs nprobes within its partitions"),
                )?;
            }
        }
        if let IndexSpec::IvfRq { partitions } = self.index {
            require(
                partitions > 0,
                &format!("{id} IVF index needs at least one partition"),
            )?;
        }
        // What a declared system can build is in its definition, not in this crate.
        let index = self.index.name();
        match &self.connector {
            Some(connector) => require(
                connector.indexes.iter().any(|built| built == index),
                &format!("{id}: its connector does not build a {index} index"),
            ),
            None => require(
                !matches!(self.index, IndexSpec::IvfRq { .. }),
                &format!("{id}: RRFlow has no IVF index"),
            ),
        }
    }
}
