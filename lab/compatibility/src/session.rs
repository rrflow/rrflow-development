//! Running a case's steps over the wire and saying what each one observed.

use crate::observation::{ErrorSeen, Observation, ResultSet};
use crate::profile::{Case, Compare, Connect, Step, StepKind};
use crate::target::Target;
use crate::{Error, Result};
use postgres::config::{ChannelBinding, SslMode};
use postgres::fallible_iterator::FallibleIterator;
use postgres::types::ToSql;
use postgres::{Client, Config, NoTls, SimpleQueryMessage};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::time::Duration;

#[cfg(test)]
mod tests;
mod value;

/// The marker an observation carries when a connection failed below SQL:
/// the server sent no SQLSTATE.
pub const CONNECTION_FAILED: &str = "connection";

/// How long a statement runs before a `cancel` step cancels it.
const CANCEL_AFTER: Duration = Duration::from_millis(300);

/// What running one case came to.
#[derive(Debug)]
pub enum CaseRun {
    /// One observation per step.
    Ran(Vec<Observation>),
    /// Nothing at the target's address speaks the protocol.
    NoListener(String),
    /// A setup statement failed, so the steps were not run.
    SetupFailed(String),
}

fn configure(target: &Target, database: &str, how: &Connect) -> Config {
    let mut config = Config::new();
    config
        .host(&target.host)
        .port(target.port)
        .dbname(database)
        .user(how.user.as_deref().unwrap_or(&target.user))
        .connect_timeout(Duration::from_secs(10))
        .ssl_mode(if how.tls {
            SslMode::Require
        } else {
            SslMode::Disable
        })
        .channel_binding(if how.channel_binding {
            ChannelBinding::Require
        } else {
            ChannelBinding::Disable
        });
    // An empty password in a case means: send none.
    match how.password.as_deref() {
        Some("") => {}
        Some(password) => {
            config.password(password);
        }
        None => {
            config.password(&target.password);
        }
    }
    if let Some(name) = &how.application_name {
        config.application_name(name);
    }
    if let Some(options) = &how.options {
        config.options(options);
    }
    config
}

fn open(
    target: &Target,
    database: &str,
    how: &Connect,
) -> std::result::Result<Client, postgres::Error> {
    let config = configure(target, database, how);
    if how.tls {
        // The reference presents a self-signed certificate: the cases prove
        // encryption and channel binding, not a chain of trust.
        let connector = native_tls::TlsConnector::builder()
            .danger_accept_invalid_certs(true)
            .danger_accept_invalid_hostnames(true)
            .build()
            .expect("the platform's TLS library builds a connector");
        config.connect(postgres_native_tls::MakeTlsConnector::new(connector))
    } else {
        config.connect(NoTls)
    }
}

/// A connection to the target's maintenance database.
pub(crate) fn maintenance(target: &Target) -> std::result::Result<Client, postgres::Error> {
    open(target, &target.maintenance_database, &Connect::default())
}

fn seen(error: &postgres::Error) -> ErrorSeen {
    match error.as_db_error() {
        Some(database) => ErrorSeen {
            sqlstate: database.code().code().to_owned(),
            position: match database.position() {
                Some(postgres::error::ErrorPosition::Original(position)) => Some(*position),
                _ => None,
            },
            schema: database.schema().map(str::to_owned),
            table: database.table().map(str::to_owned),
            column: database.column().map(str::to_owned),
            constraint: database.constraint().map(str::to_owned),
            message: database.message().to_owned(),
        },
        None => ErrorSeen {
            sqlstate: CONNECTION_FAILED.to_owned(),
            message: error.to_string(),
            ..ErrorSeen::default()
        },
    }
}

fn simple(client: &mut Client, sql: &str) -> std::result::Result<Vec<ResultSet>, postgres::Error> {
    let mut results = Vec::new();
    let mut open: Option<ResultSet> = None;
    for message in client.simple_query(sql)? {
        match message {
            SimpleQueryMessage::RowDescription(columns) => {
                open = Some(ResultSet {
                    columns: columns
                        .iter()
                        .map(|column| column.name().to_owned())
                        .collect(),
                    ..ResultSet::default()
                });
            }
            SimpleQueryMessage::Row(row) => {
                let set = open.get_or_insert_with(|| ResultSet {
                    columns: row
                        .columns()
                        .iter()
                        .map(|column| column.name().to_owned())
                        .collect(),
                    ..ResultSet::default()
                });
                set.rows.push(
                    (0..row.len())
                        .map(|index| row.get(index).map(str::to_owned))
                        .collect(),
                );
            }
            SimpleQueryMessage::CommandComplete(affected) => {
                let mut set = open.take().unwrap_or_default();
                set.affected = Some(affected);
                results.push(set);
            }
            _ => {}
        }
    }
    Ok(results)
}

fn binary_rows(
    rows: &[postgres::Row],
    set: &mut ResultSet,
) -> std::result::Result<(), postgres::Error> {
    for row in rows {
        let mut values = Vec::with_capacity(row.len());
        for index in 0..row.len() {
            values.push(
                row.try_get::<_, value::Raw>(index)?
                    .0
                    .map(|bytes| value::hex(&bytes)),
            );
        }
        set.rows.push(values);
    }
    Ok(())
}

fn described(statement: &postgres::Statement) -> ResultSet {
    ResultSet {
        columns: statement
            .columns()
            .iter()
            .map(|column| column.name().to_owned())
            .collect(),
        types: statement
            .columns()
            .iter()
            .map(|column| column.type_().name().to_owned())
            .collect(),
        ..ResultSet::default()
    }
}

fn extended(
    client: &mut Client,
    step: &Step,
) -> Result<std::result::Result<Vec<ResultSet>, postgres::Error>> {
    let types = step
        .params
        .iter()
        .map(|parameter| value::type_named(&parameter.type_name))
        .collect::<Result<Vec<_>>>()?;
    let bound = step
        .params
        .iter()
        .map(value::encode)
        .collect::<Result<Vec<_>>>()?;
    let run = |client: &mut Client| -> std::result::Result<Vec<ResultSet>, postgres::Error> {
        if step.kind == StepKind::Portal {
            let max_rows = step.max_rows.unwrap_or(1);
            let mut transaction = client.transaction()?;
            let statement = transaction.prepare_typed(&step.sql, &types)?;
            let mut set = described(&statement);
            let parameters: Vec<&(dyn ToSql + Sync)> = bound
                .iter()
                .map(|value| value as &(dyn ToSql + Sync))
                .collect();
            let portal = transaction.bind(&statement, &parameters)?;
            loop {
                let rows = transaction.query_portal(&portal, max_rows)?;
                set.fetches.push(rows.len());
                binary_rows(&rows, &mut set)?;
                if rows.len() < max_rows as usize {
                    break;
                }
            }
            transaction.commit()?;
            return Ok(vec![set]);
        }
        let statement = client.prepare_typed(&step.sql, &types)?;
        let mut set = described(&statement);
        let mut rows =
            client.query_raw(&statement, bound.iter().map(|value| value as &dyn ToSql))?;
        let mut fetched = Vec::new();
        while let Some(row) = rows.next()? {
            fetched.push(row);
        }
        set.affected = rows.rows_affected();
        binary_rows(&fetched, &mut set)?;
        Ok(vec![set])
    };
    Ok(run(client))
}

fn copy_in(
    client: &mut Client,
    step: &Step,
) -> std::result::Result<Vec<ResultSet>, postgres::Error> {
    let mut writer = client.copy_in(step.sql.as_str())?;
    // A write the server refuses surfaces when the copy is finished.
    let _ = writer.write_all(step.data.as_deref().unwrap_or_default().as_bytes());
    let affected = writer.finish()?;
    Ok(vec![ResultSet {
        affected: Some(affected),
        ..ResultSet::default()
    }])
}

fn copy_out(
    client: &mut Client,
    step: &Step,
) -> std::result::Result<Vec<ResultSet>, postgres::Error> {
    let mut reader = client.copy_out(step.sql.as_str())?;
    let mut text = String::new();
    // A failure while reading is reported by the next statement on this session.
    let _ = reader.read_to_string(&mut text);
    drop(reader);
    Ok(vec![ResultSet {
        copied_out: Some(text),
        ..ResultSet::default()
    }])
}

fn cancelled(
    client: &mut Client,
    step: &Step,
) -> std::result::Result<Vec<ResultSet>, postgres::Error> {
    let token = client.cancel_token();
    let canceller = std::thread::spawn(move || {
        std::thread::sleep(CANCEL_AFTER);
        let _ = token.cancel_query(NoTls);
    });
    let result = simple(client, &step.sql);
    let _ = canceller.join();
    result
}

fn observe(
    result: std::result::Result<Vec<ResultSet>, postgres::Error>,
    compare: Compare,
) -> Observation {
    let observation = match result {
        Ok(results) => Observation {
            results,
            error: None,
        },
        Err(error) => Observation::failed(seen(&error)),
    };
    match compare {
        Compare::Exact => observation,
        Compare::Multiset => observation.as_multiset(),
        Compare::Shape => observation.shape(),
    }
}

/// The name of the database a case runs in.
pub fn database_name(case: &Case) -> String {
    format!("c_{}", case.id.to_lowercase().replace('-', "_"))
}

/// Runs one case in a database of its own and drops that database afterwards.
pub fn run_case(target: &Target, case: &Case) -> Result<CaseRun> {
    let mut admin = match maintenance(target) {
        Ok(client) => client,
        Err(error) if error.as_db_error().is_none() => {
            return Ok(CaseRun::NoListener(error.to_string()))
        }
        Err(error) => {
            return Err(Error::Harness(format!(
                "the maintenance connection was refused: {error}"
            )))
        }
    };
    let database = database_name(case);
    let provision = |admin: &mut Client, sql: String| {
        admin
            .batch_execute(&sql)
            .map_err(|error| Error::Harness(format!("{sql}: {error}")))
    };
    provision(
        &mut admin,
        format!("DROP DATABASE IF EXISTS {database} WITH (FORCE)"),
    )?;
    provision(&mut admin, format!("CREATE DATABASE {database}"))?;
    let outcome = run_steps(target, case, &database);
    provision(
        &mut admin,
        format!("DROP DATABASE IF EXISTS {database} WITH (FORCE)"),
    )?;
    outcome
}

fn run_steps(target: &Target, case: &Case, database: &str) -> Result<CaseRun> {
    let mut sessions: BTreeMap<String, Client> = BTreeMap::new();
    let harness = |error: postgres::Error| Error::Harness(format!("case {}: {error}", case.id));
    if !case.setup.is_empty() {
        let mut client = open(target, database, &Connect::default()).map_err(harness)?;
        for statement in &case.setup {
            if let Err(error) = client.batch_execute(statement) {
                return Ok(CaseRun::SetupFailed(format!("{statement}: {error}")));
            }
        }
        sessions.insert("a".to_owned(), client);
    }
    let mut observations = Vec::with_capacity(case.steps.len());
    for step in &case.steps {
        if step.kind == StepKind::Connect {
            let how = step.connect.clone().unwrap_or_default();
            sessions.remove(&step.session);
            let result = open(target, database, &how).map(|client| {
                sessions.insert(step.session.clone(), client);
                vec![ResultSet {
                    rows: vec![vec![Some("connected".to_owned())]],
                    ..ResultSet::default()
                }]
            });
            observations.push(observe(result, step.compare));
            continue;
        }
        if !sessions.contains_key(&step.session) {
            let client = open(target, database, &Connect::default()).map_err(harness)?;
            sessions.insert(step.session.clone(), client);
        }
        let client = sessions
            .get_mut(&step.session)
            .expect("the session was just opened");
        let result = match step.kind {
            StepKind::Simple => simple(client, &step.sql),
            StepKind::Extended | StepKind::Portal => extended(client, step)?,
            StepKind::CopyIn => copy_in(client, step),
            StepKind::CopyOut => copy_out(client, step),
            StepKind::Cancel => cancelled(client, step),
            StepKind::Connect => unreachable!("handled above"),
        };
        observations.push(observe(result, step.compare));
    }
    Ok(CaseRun::Ran(observations))
}
