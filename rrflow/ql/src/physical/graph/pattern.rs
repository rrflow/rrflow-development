//! Rows of a graph pattern: every path from the start that takes each step's
//! edge in order, never the same edge twice.
//!
//! Paths are found depth first. At each node a step's edges are taken in
//! relation-reference order, so the rows are in a deterministic order and the
//! same on every engine. The walk fails as soon as it finds more paths than
//! the input-row budget allows, rather than returning a partial set.

use super::{edge_admitted, successor};
use crate::execute::{active_graph_values, string, QueryRow};
use crate::{Error, PatternStep, Result, TraversalDirection, WalkStart};
use rrflow_core::result_identity::{self, ResultIdentityFamily};
use rrflow_core::{RuntimeChange, RuntimeRef, RuntimeRelation, RuntimeValue, ScopeId};
use std::collections::BTreeMap;

/// A path being extended: the nodes it has reached and the edges it took.
struct Partial<'a> {
    nodes: Vec<&'a RuntimeRef>,
    edges: Vec<&'a RuntimeRelation>,
}

pub(crate) fn pattern_rows(
    changes: &[RuntimeChange],
    scope: &ScopeId,
    start: &WalkStart,
    steps: &[PatternStep],
    valid_at: u64,
    known_at_cursor: u64,
    max_input_rows: usize,
) -> Result<Vec<QueryRow>> {
    let (records, relations) = active_graph_values(changes, scope, valid_at, known_at_cursor);
    let each = matches!(start, WalkStart::Each { .. });
    let starts = match start {
        WalkStart::One(start) => records
            .get_key_value(start)
            .map(|(start, _)| start)
            .into_iter()
            .collect::<Vec<_>>(),
        WalkStart::Each { each } => records
            .keys()
            .filter(|reference| &reference.kind == each)
            .collect(),
    };
    // For each step, the admitted edges at each node it can leave from.
    let incident = steps
        .iter()
        .map(|step| {
            let mut at = BTreeMap::<&RuntimeRef, Vec<&RuntimeRelation>>::new();
            for relation in relations
                .values()
                .filter(|relation| relation.reference.kind == step.relation)
                .filter(|relation| edge_admitted(relation, &step.edge_filters))
            {
                let mut endpoints = match step.direction {
                    TraversalDirection::Outgoing => vec![&relation.from],
                    TraversalDirection::Incoming => vec![&relation.to],
                    TraversalDirection::Both => vec![&relation.from, &relation.to],
                };
                endpoints.dedup();
                for endpoint in endpoints {
                    at.entry(endpoint).or_default().push(relation);
                }
            }
            at
        })
        .collect::<Vec<_>>();
    let mut rows = Vec::new();
    for start in starts {
        let mut stack = vec![Partial {
            nodes: vec![start],
            edges: Vec::new(),
        }];
        while let Some(partial) = stack.pop() {
            let depth = partial.edges.len();
            let current = partial.nodes[depth];
            if depth == steps.len() {
                if rows.len() == max_input_rows {
                    return Err(Error::Budget(format!(
                        "pattern matches more than the {max_input_rows}-row input budget"
                    )));
                }
                rows.push(row(start, &partial, depth, each));
                continue;
            }
            let edges = incident[depth].get(current).map_or(&[][..], Vec::as_slice);
            // Pushed in reverse so the first edge in reference order is walked first.
            for relation in edges.iter().rev() {
                if partial
                    .edges
                    .iter()
                    .any(|taken| taken.reference == relation.reference)
                {
                    continue;
                }
                let Some(next) = successor(relation, current, steps[depth].direction) else {
                    continue;
                };
                let mut nodes = partial.nodes.clone();
                nodes.push(next);
                let mut taken = partial.edges.clone();
                taken.push(relation);
                stack.push(Partial {
                    nodes,
                    edges: taken,
                });
            }
        }
    }
    Ok(rows)
}

/// One matched path's row; a pattern from each record also names its start.
fn row(start: &RuntimeRef, path: &Partial<'_>, depth: usize, each: bool) -> QueryRow {
    let end = path.nodes[depth];
    let depth_text = depth.to_string();
    let mut components = vec![
        "pattern",
        depth_text.as_str(),
        start.kind.as_str(),
        start.id.as_str(),
    ];
    for edge in &path.edges {
        components.push(edge.reference.kind.as_str());
        components.push(edge.reference.id.as_str());
    }
    let mut values = BTreeMap::from([
        ("depth".to_owned(), RuntimeValue::Unsigned(depth as u64)),
        ("node_kind".to_owned(), string(end.kind.to_string())),
        ("node_id".to_owned(), string(end.id.to_string())),
        (
            "path".to_owned(),
            RuntimeValue::List(
                path.nodes
                    .iter()
                    .map(|node| string(result_identity::reference(node)))
                    .collect(),
            ),
        ),
        (
            "relations".to_owned(),
            RuntimeValue::List(
                path.edges
                    .iter()
                    .map(|edge| string(result_identity::reference(&edge.reference)))
                    .collect(),
            ),
        ),
    ]);
    if each {
        values.insert("start_kind".to_owned(), string(start.kind.to_string()));
        values.insert("start_id".to_owned(), string(start.id.to_string()));
    }
    QueryRow {
        // A traversal's identity has seven components; a pattern's has an
        // even number, so the two never collide.
        identity: result_identity::encode(ResultIdentityFamily::Traversal, &components),
        values,
    }
}
