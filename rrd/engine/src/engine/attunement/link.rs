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

use super::batch::Batch;
use super::inventory::{Admit, Work};
use super::parse::load_states;
use super::*;

mod config;
mod join;
mod records;
mod step;

#[cfg(test)]
mod tests;

/// The relation kind: file A uses names file B defines.
pub(in crate::engine) const USES: &str = "source-uses";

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

    step::prepare(engine, &work, &check, admit, &scope)?;

    let read = engine.storage.runtime().read_stamp(&scope)?;
    let mut remaining = engine.engram_configuration.query.max_storage_keys;
    let states = load_states(engine, &read, &mut remaining)?;
    let named = records::load_named(engine, &read, &states, &mut remaining)?;
    check()?;
    let wanted = join::links(&named);
    let stored = records::load_links(engine, &read, &mut remaining)?;
    let at = elapsed_time(work.now, work.started)?;
    let pending = records::difference(&stored, &wanted, at)?;
    let summary_sha256 = digest::sha256_hex(
        &serde_json::to_vec(&wanted.values().collect::<Vec<_>>()).map_err(contract)?,
    );

    let take = step::admitted(engine, &work, &check, &scope, &pending, &summary_sha256)?;
    step::commit(
        engine,
        &work,
        &check,
        admit,
        &scope,
        step::Derived {
            states: &states,
            stored: &stored,
        },
        Batch {
            phase: AttunementPhase::EntityLink,
            mutations: pending[..take].to_vec(),
            finished: take == pending.len(),
            summary_sha256: &summary_sha256,
        },
    )
}
