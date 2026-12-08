//! A connection to a running RRD through the public typed client, the path any application
//! takes. It never opens storage, so what it times is what a caller gets.

use crate::error::{Error, Result};
use rrd_client::{ClientConfig, RequestOptions, RrdClient, Session};
use rrd_contract::{
    transaction_operation_sha256, BeginTransaction, CanonicalId, CommitTransaction, CreateSession,
    ExecuteQuery, ExecuteQueryTransaction, QueryResult, QueryTransactionResult, SessionLimits,
    TransactionMutation,
};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::runtime::Runtime;

/// What a project's installation gives a local operator to reach its RRD.
#[derive(Debug, Clone)]
pub struct ProjectAccess {
    pub project: PathBuf,
    pub instance: String,
    pub principal: String,
    pub secret: String,
}

impl ProjectAccess {
    /// Reads `.rrflow/config.toml` for the instance and the local operator credential that
    /// `rrflow install apply` wrote. The secret stays in memory and is never saved in a run.
    pub fn read(project: &Path) -> Result<Self> {
        let config = project.join(".rrflow/config.toml");
        let text =
            std::fs::read_to_string(&config).map_err(|error| Error::io(config.display(), error))?;
        let instance = text
            .lines()
            .find_map(|line| {
                let value = line
                    .trim()
                    .strip_prefix("instance_id")?
                    .trim()
                    .strip_prefix('=')?;
                Some(value.trim().trim_matches('"').to_string())
            })
            .ok_or_else(|| Error::Usage(format!("{}: no instance_id", config.display())))?;
        let credential = project.join(".rrflow/credentials/local-operator.json");
        let bytes =
            std::fs::read(&credential).map_err(|error| Error::io(credential.display(), error))?;
        let value: Value = serde_json::from_slice(&bytes)?;
        let field = |name: &str| {
            value[name]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| Error::Usage(format!("{}: no {name}", credential.display())))
        };
        Ok(Self {
            project: project.to_path_buf(),
            instance,
            principal: field("principal_id")?,
            secret: field("credential")?,
        })
    }
}

pub struct Engine {
    pub runtime: Runtime,
    pub client: RrdClient,
    pub session: Session,
    pub scope: String,
    pub endpoint: String,
    run: String,
    counter: Cell<u64>,
}

pub fn decode<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|error| Error::Usage(format!("request shape: {error}")))
}

fn id(text: &str) -> Result<CanonicalId> {
    CanonicalId::new(text).map_err(Error::engine)
}

impl Engine {
    pub fn connect(endpoint: &str, access: &ProjectAccess, timeout: Duration) -> Result<Self> {
        let address = endpoint
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .parse()
            .map_err(|error| Error::Usage(format!("--endpoint must be ADDRESS:PORT: {error}")))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|error| Error::io("tokio runtime", error))?;
        let config = ClientConfig {
            request_timeout: timeout,
            // A timed call is never retried: a retry would hide the latency it measures.
            max_attempts: 1,
            ..ClientConfig::default()
        };
        let instance = id(&access.instance)?;
        let client = runtime
            .block_on(async { RrdClient::connect_local(address, instance, config) })
            .map_err(Error::engine)?;
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let run = format!("console-{}-{started}", std::process::id());
        let options = RequestOptions::mutation(
            &format!("{run}-session-request"),
            &format!("{run}-session-operation"),
            &format!("{run}-session"),
        )
        .map_err(Error::engine)?;
        let session = runtime
            .block_on(client.create_session(
                id(&access.principal)?,
                &access.secret,
                CreateSession {
                    limits: SessionLimits {
                        idle_timeout_ms: 3_600_000,
                        absolute_timeout_ms: 3_600_000,
                        max_open_transactions: 8,
                    },
                },
                options,
            ))
            .map_err(Error::engine)?;
        Ok(Self {
            scope: format!("instance:{}", access.instance),
            endpoint: endpoint.to_string(),
            runtime,
            client,
            session,
            run,
            counter: Cell::new(0),
        })
    }

    fn key(&self, label: &str) -> String {
        let serial = self.counter.get();
        self.counter.set(serial + 1);
        format!("{}-{label}-{serial}", self.run)
    }

    pub fn read_options(&self, label: &str) -> Result<RequestOptions> {
        let key = self.key(label);
        RequestOptions::read(&format!("{key}-r"), &format!("{key}-o")).map_err(Error::engine)
    }

    pub fn mutation_options(&self, label: &str) -> Result<RequestOptions> {
        let key = self.key(label);
        RequestOptions::mutation(&format!("{key}-r"), &format!("{key}-o"), &key)
            .map_err(Error::engine)
    }

    /// What the server says it is: its implementation and version.
    pub fn implementation(&self) -> Result<String> {
        let capabilities = self
            .runtime
            .block_on(self.client.capabilities())
            .map_err(Error::engine)?;
        Ok(format!(
            "{} {}",
            capabilities.implementation.as_str(),
            capabilities.implementation_version
        ))
    }

    /// One rrflowQL read.
    pub fn query(&self, text: &str) -> Result<QueryResult> {
        let request = ExecuteQuery {
            scope: self.scope.clone(),
            query: text.to_string(),
            parameters: BTreeMap::new(),
            budget: Default::default(),
        };
        let options = self.read_options("query")?;
        self.runtime
            .block_on(self.client.execute_query(&self.session, request, options))
            .map_err(|error| Error::Engine(format!("{text}: {error}")))
    }

    /// One rrflowQL transaction program with its typed mutation bindings.
    pub fn transact(&self, program: &str, bindings: Value) -> Result<QueryTransactionResult> {
        let request = ExecuteQueryTransaction {
            scope: self.scope.clone(),
            program: program.to_string(),
            mutation_bindings: decode(bindings)?,
            timeout_ms: 60_000,
        };
        let options = self.mutation_options("program")?;
        self.runtime
            .block_on(
                self.client
                    .execute_query_transaction(&self.session, request, options),
            )
            .map_err(|error| Error::Engine(format!("{program}: {error}")))
    }

    /// One native begin and commit carrying a batch of mutations.
    pub fn commit(&self, mutations: Vec<TransactionMutation>) -> Result<()> {
        let begin = self.mutation_options("begin")?;
        let transaction = self
            .runtime
            .block_on(self.client.begin_transaction(
                &self.session,
                BeginTransaction {
                    scope: id("data")?,
                    timeout_ms: 120_000,
                },
                begin,
            ))
            .map_err(Error::engine)?;
        let mut options = self.mutation_options("commit")?;
        options.deadline_unix_ms = Some(transaction.expires_at_unix_ms);
        self.runtime
            .block_on(self.client.commit_transaction(
                &self.session,
                &transaction.transaction_id,
                CommitTransaction {
                    operation_sha256: transaction_operation_sha256(&mutations),
                    mutations,
                },
                options,
            ))
            .map_err(Error::engine)?;
        Ok(())
    }
}
