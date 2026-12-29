//! EntityLink: the files of a project joined by what they use of each other.
//!
//! Parse records, for every file, each name the file defines and each name it
//! refers to. This step joins the two: file A uses file B when A refers to a
//! name that B defines. Each such pair is one `source-uses` graph relation
//! between the two files' `source-parse` records, carrying how many of B's
//! names A uses, how many times, and a few of the names.
//!
//! Nothing here guesses. A name is joined only when it is unambiguous enough
//! to mean one file: a name the file defines itself is its own, and a name
//! more than one file defines (`new`, `validate`) does not say which file is
//! meant, so it joins none. Joining it to each would be a guess, mostly wrong. A name joins only
//! within its language: a Python `Counter` is not a Rust `Counter`. The result is a
//! function of the names Parse recorded and of nothing else: no model, no
//! clock, no order of arrival.
//!
//! A relation is written when a pair first holds or its numbers change and
//! retired when the pair no longer holds, each at the time of the Step, so the
//! links a project had at an earlier time stay readable at that time. A Step
//! writes a bounded part of the difference; a later Step, or a later job after
//! files changed, continues from what is stored.

use super::inventory::{Admit, Work, WriterFor};
use super::parse::{
    load_states, measure, publish, state_id, Batch, FileState, Status, STATE, SYMBOL,
};
use super::*;
use rrflow_core::{
    RuntimeReferentialAction, RuntimeRelation, RuntimeRelationSchema, RuntimeRetirement,
};
use rrflow_kv::{RuntimeReadBudget, RuntimeVersionedSource};
use std::collections::{BTreeMap, BTreeSet};

/// The relation kind: file A uses names file B defines.
pub(in crate::engine) const USES: &str = "source-uses";
/// A name joins only when this many files of its language define it: one.
/// Measured on this repository with four allowed, one file "used" 41 others.
const MAX_DEFINERS: usize = 1;
/// Names kept on a relation as a sample of what is used.
const SAMPLE_NAMES: usize = 8;
/// Relations written or retired by one Step. The writer is held for the
/// commit: at 2,000 a Step held it up to 15 seconds on a debug build.
const MAX_LINKS_PER_STEP: usize = 500;

/// One name a file defines or refers to, as Parse recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Named {
    path: String,
    /// The grammar the file was parsed with. Names join within one language.
    language: String,
    name: String,
    defines: bool,
    count: u64,
}

/// File `from` uses names file `to` defines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Link {
    from: String,
    to: String,
    /// Distinct names of `to` that `from` refers to.
    names: u64,
    /// Times `from` refers to them in all.
    uses: u64,
    /// The first few of the names, in order.
    sample: String,
}

/// Every link the recorded names support. Pure.
fn links(named: &[Named]) -> BTreeMap<(String, String), Link> {
    // A file has one language, so a reference is looked up under its file's.
    let mut definers: BTreeMap<(&str, &str), BTreeSet<&str>> = BTreeMap::new();
    let mut references: BTreeMap<(&str, &str), BTreeMap<&str, u64>> = BTreeMap::new();
    for entry in named {
        if entry.defines {
            definers
                .entry((entry.language.as_str(), entry.name.as_str()))
                .or_default()
                .insert(entry.path.as_str());
        } else {
            let count = references
                .entry((entry.path.as_str(), entry.language.as_str()))
                .or_default()
                .entry(entry.name.as_str())
                .or_default();
            *count = count.saturating_add(entry.count);
        }
    }
    let mut used: BTreeMap<(&str, &str), (u64, BTreeSet<&str>)> = BTreeMap::new();
    for ((from, language), names) in &references {
        for (name, count) in names {
            let Some(defined_in) = definers.get(&(*language, *name)) else {
                continue;
            };
            if defined_in.contains(from) || defined_in.len() > MAX_DEFINERS {
                continue;
            }
            for to in defined_in {
                let pair = used.entry((from, to)).or_default();
                pair.0 = pair.0.saturating_add(*count);
                pair.1.insert(name);
            }
        }
    }
    used.into_iter()
        .map(|((from, to), (uses, names))| {
            (
                (from.to_owned(), to.to_owned()),
                Link {
                    from: from.to_owned(),
                    to: to.to_owned(),
                    names: names.len() as u64,
                    uses,
                    sample: names
                        .iter()
                        .take(SAMPLE_NAMES)
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", "),
                },
            )
        })
        .collect()
}

fn invalid() -> ServiceError {
    ServiceError::Storage("invalid source link record".into())
}

fn relation_id(from: &str, to: &str) -> String {
    digest::sha256_hex(format!("{from}\n{to}").as_bytes())[..40].to_owned()
}

fn reference(link: &Link) -> Result<RuntimeRef> {
    RuntimeRef::new(USES, relation_id(&link.from, &link.to)).map_err(contract)
}

fn relation(link: &Link, at: u64) -> Result<RuntimeMutation> {
    let file = |path: &str| RuntimeRef::new(STATE, state_id(path)).map_err(contract);
    Ok(RuntimeMutation::Relation {
        relation: RuntimeRelation {
            reference: reference(link)?,
            from: file(&link.from)?,
            to: file(&link.to)?,
            valid_from: at,
            valid_to: None,
            properties: [
                ("from_path", RuntimeValue::String(link.from.clone())),
                ("to_path", RuntimeValue::String(link.to.clone())),
                ("names", RuntimeValue::Unsigned(link.names)),
                ("uses", RuntimeValue::Unsigned(link.uses)),
                ("sample", RuntimeValue::String(link.sample.clone())),
            ]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
        },
    })
}

fn retirement(link: &Link, at: u64) -> Result<RuntimeMutation> {
    Ok(RuntimeMutation::Retire {
        retirement: RuntimeRetirement {
            model: RuntimeLogicalModel::GraphRelation,
            reference: reference(link)?,
            effective_at: at,
        },
    })
}

/// The mutations that take the stored links to the wanted ones, retirements
/// first, each group in the order of its pair.
fn difference(
    stored: &BTreeMap<(String, String), Link>,
    wanted: &BTreeMap<(String, String), Link>,
    at: u64,
) -> Result<Vec<RuntimeMutation>> {
    let mut mutations = Vec::new();
    for (pair, link) in stored {
        if !wanted.contains_key(pair) {
            mutations.push(retirement(link, at)?);
        }
    }
    for (pair, link) in wanted {
        if stored.get(pair) != Some(link) {
            mutations.push(relation(link, at)?);
        }
    }
    Ok(mutations)
}

fn text(properties: &RuntimeProperties, key: &str) -> Result<String> {
    match properties.get(key) {
        Some(RuntimeValue::String(text)) => Ok(text.clone()),
        _ => Err(invalid()),
    }
}

fn unsigned(properties: &RuntimeProperties, key: &str) -> Result<u64> {
    match properties.get(key) {
        Some(RuntimeValue::Unsigned(number)) => Ok(*number),
        _ => Err(invalid()),
    }
}

/// The current names of every file Parse holds a parsed answer for.
fn load_named(
    engine: &RrdEngine,
    read: &ReadStamp,
    states: &BTreeMap<String, FileState>,
    remaining: &mut u64,
) -> Result<Vec<Named>> {
    let rows = engine.storage.runtime().read_versioned(
        read,
        &[RuntimeVersionedSource::Records {
            kind: Some(RuntimeType::new(SYMBOL).map_err(contract)?),
        }],
        RuntimeReadBudget::new(*remaining)?,
    )?;
    *remaining = remaining
        .checked_sub(rows.evidence.keys_examined)
        .ok_or_else(invalid)?;
    let mut latest = BTreeMap::<RuntimeRef, (u64, Option<RuntimeRecord>)>::new();
    for change in rows.changes {
        let (reference, value) = match change.mutation {
            RuntimeMutation::Record { record } => (record.reference.clone(), Some(record)),
            RuntimeMutation::Retire { retirement } => (retirement.reference, None),
            _ => continue,
        };
        let row = latest.entry(reference).or_insert((0, None));
        if change.cursor >= row.0 {
            *row = (change.cursor, value);
        }
    }
    let mut named = Vec::new();
    for (_, record) in latest.into_values() {
        let Some(record) = record else { continue };
        let path = text(&record.properties, "path")?;
        // A symbol belongs to the content its file's state names; one left
        // from other content is not this file's.
        let current = states.get(&path).is_some_and(|state| {
            state.status == Status::Parsed
                && text(&record.properties, "content_sha256").ok().as_deref()
                    == Some(state.content_sha256.as_str())
        });
        if !current {
            continue;
        }
        named.push(Named {
            path,
            language: text(&record.properties, "language")?,
            name: text(&record.properties, "name")?,
            defines: text(&record.properties, "role")? == "definition",
            count: unsigned(&record.properties, "count")?,
        });
    }
    Ok(named)
}

/// The links stored now, by their pair of paths.
fn load_links(
    engine: &RrdEngine,
    read: &ReadStamp,
    remaining: &mut u64,
) -> Result<BTreeMap<(String, String), Link>> {
    let rows = engine.storage.runtime().read_versioned(
        read,
        &[RuntimeVersionedSource::Relations {
            kind: Some(RuntimeType::new(USES).map_err(contract)?),
        }],
        RuntimeReadBudget::new(*remaining)?,
    )?;
    *remaining = remaining
        .checked_sub(rows.evidence.keys_examined)
        .ok_or_else(invalid)?;
    let mut latest = BTreeMap::<RuntimeRef, (u64, Option<RuntimeRelation>)>::new();
    for change in rows.changes {
        let (reference, value) = match change.mutation {
            RuntimeMutation::Relation { relation } => (relation.reference.clone(), Some(relation)),
            RuntimeMutation::Retire { retirement } => (retirement.reference, None),
            _ => continue,
        };
        let row = latest.entry(reference).or_insert((0, None));
        if change.cursor >= row.0 {
            *row = (change.cursor, value);
        }
    }
    let mut links = BTreeMap::new();
    for (_, relation) in latest.into_values() {
        let Some(relation) = relation else { continue };
        let link = Link {
            from: text(&relation.properties, "from_path")?,
            to: text(&relation.properties, "to_path")?,
            names: unsigned(&relation.properties, "names")?,
            uses: unsigned(&relation.properties, "uses")?,
            sample: text(&relation.properties, "sample")?,
        };
        links.insert((link.from.clone(), link.to.clone()), link);
    }
    Ok(links)
}

/// The relation table registered in the instance's schema, when it is not
/// there yet. An edge goes with either of its files: retiring a file's state
/// retires its links in the same commit.
fn schema_mutation(
    engine: &RrdEngine,
    scope: &ScopeId,
    read: &ReadStamp,
) -> Result<Option<RuntimeMutation>> {
    let Some(current) = engine.storage.runtime().schema(scope)? else {
        return Err(contract("EntityLink needs the parsed-source tables"));
    };
    if Some(current.revision) != read.schema_revision {
        return Err(ServiceError::StorageConflict(
            "EntityLink schema changed".into(),
        ));
    }
    let file = RuntimeType::new(STATE).map_err(contract)?;
    let property = |kind| RuntimePropertySchema::required(kind);
    let mut registry = current.clone();
    let changed = registry
        .define_relation_table(
            RuntimeType::new(USES).map_err(contract)?,
            RuntimeRelationSchema {
                from: BTreeSet::from([file.clone()]),
                to: BTreeSet::from([file]),
                properties: [
                    ("from_path", RuntimeValueType::String),
                    ("to_path", RuntimeValueType::String),
                    ("names", RuntimeValueType::Unsigned),
                    ("uses", RuntimeValueType::Unsigned),
                    ("sample", RuntimeValueType::String),
                ]
                .into_iter()
                .map(|(name, kind)| (name.to_owned(), property(kind)))
                .collect(),
                allow_additional_properties: false,
                unique_pair: true,
                max_outgoing: None,
                max_incoming: None,
                on_delete_from: Some(RuntimeReferentialAction::Cascade),
                on_delete_to: Some(RuntimeReferentialAction::Cascade),
            },
        )
        .map_err(contract)?;
    if !changed {
        return Ok(None);
    }
    registry.revision = current.revision.checked_add(1).ok_or_else(invalid)?;
    registry.migration = "source link table".into();
    Ok(Some(RuntimeMutation::Schema { registry }))
}

/// One EntityLink Step. The writer is held to see that the relation table
/// exists and to commit; the names are read and joined with no writer held.
pub(super) fn execute<'e>(
    engine: &'e RrdEngine,
    work: Work<'_>,
    admit: Admit<'_, 'e>,
) -> Result<AttunementControlResult> {
    let holder = worker(work.session)?;
    let invocation = engine.invocation_admission(
        work.context.request_id.as_str(),
        work.context.operation_id.as_str(),
    )?;
    let check = || {
        if let Some(invocation) = &invocation {
            invocation.check()?;
        }
        let at = elapsed_time(work.now, work.started)?;
        check_deadline(work.context, at)?;
        require_worker(&work.before, &holder, work.lease_generation, at)
    };
    check()?;
    work.plan
        .phases
        .get(work.before.checkpoints.len())
        .filter(|step| step.phase == AttunementPhase::EntityLink)
        .ok_or_else(|| contract("selected phase is not EntityLink"))?;
    let scope = ScopeId::new(format!("instance:{}", engine.instance)).map_err(contract)?;

    let preparing = admit(WriterFor::LinkPrepare)?;
    check()?;
    let before_schema = engine.storage.runtime().read_stamp(&scope)?;
    if let Some(schema) = schema_mutation(engine, &scope, &before_schema)? {
        engine.storage.runtime().commit(&RuntimeCommit {
            scope: scope.clone(),
            at: elapsed_time(work.now, work.started)?,
            actor: format!("session:{}", work.session.as_str()),
            expected_cursor: before_schema.commit_cursor,
            mutations: vec![schema],
        })?;
    }
    drop(preparing);

    let keys = || engine.engram_configuration.query.max_storage_keys;
    let read = engine.storage.runtime().read_stamp(&scope)?;
    let mut remaining = keys();
    let states = load_states(engine, &read, &mut remaining)?;
    let named = load_named(engine, &read, &states, &mut remaining)?;
    check()?;
    let wanted = links(&named);
    let stored = load_links(engine, &read, &mut remaining)?;
    let at = elapsed_time(work.now, work.started)?;
    let pending = difference(&stored, &wanted, at)?;
    let summary_sha256 = digest::sha256_hex(
        &serde_json::to_vec(&wanted.values().collect::<Vec<_>>()).map_err(contract)?,
    );

    // Publish the longest prefix the store admits in one commit.
    let budget = engine
        .engram_configuration
        .storage
        .transaction_admission_bytes;
    let mut take = pending.len().min(MAX_LINKS_PER_STEP);
    // Nothing to write is still a Step: it records that the links are current.
    while take > 0 {
        let batch = &pending[..take];
        let encoded = serde_json::to_vec(batch).map_err(contract)?.len() as u64;
        let measured = measure(
            engine,
            &work,
            &check,
            &scope,
            Batch {
                phase: AttunementPhase::EntityLink,
                mutations: batch.to_vec(),
                finished: take == pending.len(),
                summary_sha256: &summary_sha256,
            },
        )?;
        if measured <= rrflow_kv::PHYSICAL_BATCH_PAYLOAD_BYTES && encoded <= budget {
            break;
        }
        if take == 1 {
            return Err(ServiceError::StorageAdmission(
                "one source link exceeds the store's commit bounds".into(),
            ));
        }
        take /= 2;
    }
    let finished = take == pending.len();
    let mutations = pending[..take].to_vec();

    // Under the writer, what was read with no writer held is checked again:
    // the request was not answered meanwhile, the job is the one loaded, and
    // the files' states and the stored links are as they were read.
    let mut permit = admit(WriterFor::LinkCommit)?;
    check()?;
    if let Some(replay) = engine.attunement_replay(
        &work.receipt_key,
        &work.principal,
        &work.operation_sha256,
        &work.plan,
        &work.before.id,
    )? {
        return Ok(replay);
    }
    if engine.load_attunement(&work.before.id)?.0 != work.before_bytes {
        return Err(ServiceError::StorageConflict(
            "attunement job revision changed".into(),
        ));
    }
    let current = engine.storage.runtime().read_stamp(&scope)?;
    let mut recheck = keys();
    if load_states(engine, &current, &mut recheck)? != states
        || load_links(engine, &current, &mut recheck)? != stored
    {
        return Err(ServiceError::StorageConflict(
            "parsed source or its links changed while links were derived".into(),
        ));
    }
    permit.charge(&mutations, budget)?;
    publish(
        engine,
        &work,
        &check,
        &scope,
        Batch {
            phase: AttunementPhase::EntityLink,
            mutations,
            finished,
            summary_sha256: &summary_sha256,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(path: &str, name: &str, defines: bool, count: u64) -> Named {
        Named {
            path: path.into(),
            // The fixture's language is its file's extension.
            language: path.rsplit('.').next().unwrap().into(),
            name: name.into(),
            defines,
            count,
        }
    }

    fn pair(from: &str, to: &str) -> (String, String) {
        (from.into(), to.into())
    }

    #[test]
    fn a_file_uses_the_file_that_defines_a_name_it_refers_to() {
        let joined = links(&[
            named("a.rs", "save", false, 3),
            named("a.rs", "close", false, 1),
            named("b.rs", "save", true, 1),
            named("b.rs", "close", true, 1),
            named("c.rs", "save", false, 2),
        ]);
        assert_eq!(joined.len(), 2);
        let a = &joined[&pair("a.rs", "b.rs")];
        assert_eq!((a.names, a.uses, a.sample.as_str()), (2, 4, "close, save"));
        let c = &joined[&pair("c.rs", "b.rs")];
        assert_eq!((c.names, c.uses), (1, 2));
    }

    #[test]
    fn a_name_the_file_defines_itself_and_a_name_two_files_define_join_nothing() {
        let mut twice = vec![
            named("a.rs", "validate", false, 9),
            named("b.rs", "validate", true, 1),
            named("c.rs", "validate", true, 1),
        ];
        assert!(links(&twice).is_empty(), "which of the two is not known");
        twice.pop();
        assert_eq!(links(&twice).len(), 1, "one definer is the file meant");

        let own = links(&[
            named("a.rs", "helper", true, 1),
            named("a.rs", "helper", false, 5),
            named("b.rs", "helper", true, 1),
        ]);
        assert!(own.is_empty(), "the file's own helper is the one it means");
        assert!(links(&[named("a.rs", "nowhere", false, 1)]).is_empty());
    }

    #[test]
    fn a_name_joins_only_within_its_language() {
        let joined = links(&[
            named("tally.py", "Counter", false, 2),
            named("gate.rs", "Counter", true, 1),
            named("count.py", "Counter", true, 1),
        ]);
        assert_eq!(
            joined.keys().cloned().collect::<Vec<_>>(),
            [pair("tally.py", "count.py")],
            "a Python reference is not joined to a Rust definition of the same name"
        );
    }

    #[test]
    fn the_same_names_give_the_same_links_in_any_order() {
        let mut names = vec![
            named("a.rs", "one", false, 1),
            named("b.rs", "one", true, 1),
            named("b.rs", "two", false, 2),
            named("c.rs", "two", true, 1),
        ];
        let forward = links(&names);
        names.reverse();
        assert_eq!(links(&names), forward);
        assert_eq!(
            forward.keys().cloned().collect::<Vec<_>>(),
            [pair("a.rs", "b.rs"), pair("b.rs", "c.rs")]
        );
    }

    #[test]
    fn a_sample_keeps_the_first_few_names_and_the_count_keeps_them_all() {
        let mut names = vec![];
        for index in 0..12 {
            names.push(named("a.rs", &format!("name{index:02}"), false, 1));
            names.push(named("b.rs", &format!("name{index:02}"), true, 1));
        }
        let link = &links(&names)[&pair("a.rs", "b.rs")];
        assert_eq!(link.names, 12);
        assert_eq!(link.sample.split(", ").count(), SAMPLE_NAMES);
        assert!(link.sample.starts_with("name00, name01"));
    }

    #[test]
    fn only_what_differs_is_written_and_what_no_longer_holds_is_retired() {
        let before = links(&[
            named("a.rs", "one", false, 1),
            named("b.rs", "one", true, 1),
            named("a.rs", "two", false, 1),
            named("c.rs", "two", true, 1),
        ]);
        assert_eq!(difference(&before, &before, 7).unwrap(), vec![]);
        // a.rs stops using c.rs and uses b.rs more.
        let after = links(&[
            named("a.rs", "one", false, 4),
            named("b.rs", "one", true, 1),
            named("c.rs", "two", true, 1),
        ]);
        let changes = difference(&before, &after, 9).unwrap();
        assert_eq!(changes.len(), 2);
        assert!(matches!(
            &changes[0],
            RuntimeMutation::Retire { retirement }
                if retirement.effective_at == 9
                    && retirement.model == RuntimeLogicalModel::GraphRelation
        ));
        let RuntimeMutation::Relation { relation } = &changes[1] else {
            panic!("the changed link is written");
        };
        assert_eq!(relation.valid_from, 9);
        assert_eq!(relation.from.kind.as_str(), STATE);
        assert_eq!(unsigned(&relation.properties, "uses").unwrap(), 4);
        assert_eq!(text(&relation.properties, "to_path").unwrap(), "b.rs");
        // A pair has one identity whatever its numbers are.
        assert_eq!(
            relation.reference,
            reference(&before[&pair("a.rs", "b.rs")]).unwrap()
        );
    }
}
