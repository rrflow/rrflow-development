//! Durable, resumable Parse. Each Step will parse a bounded batch of the
//! Inventory files that have no facts for their current content and commit those
//! facts with the job transition, so a restart resumes where the last commit left
//! off and an edit re-parses only the edited file.

use super::*;

mod publish;
mod records;
mod step;
mod worker;

pub(super) use publish::{measure, publish, Batch};
pub(super) use records::facts::{load_states, state_id, FileState, Status, STATE, SYMBOL};
pub(super) use step::execute;
