//! The join: which file uses which, from the names each defines and refers to.

use super::config::{MAX_DEFINERS, SAMPLE_NAMES};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One name a file defines or refers to, as Parse recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Named {
    pub(super) path: String,
    /// The grammar the file was parsed with. Names join within one language.
    pub(super) language: String,
    pub(super) name: String,
    pub(super) defines: bool,
    pub(super) count: u64,
}

/// File `from` uses names file `to` defines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Link {
    pub(super) from: String,
    pub(super) to: String,
    /// Distinct names of `to` that `from` refers to.
    pub(super) names: u64,
    /// Times `from` refers to them in all.
    pub(super) uses: u64,
    /// The first few of the names, in order.
    pub(super) sample: String,
}

/// Every link the recorded names support. Pure.
pub(super) fn links(named: &[Named]) -> BTreeMap<(String, String), Link> {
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
