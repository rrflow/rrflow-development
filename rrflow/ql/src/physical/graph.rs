//! Native temporal adjacency traversal for rrflowQL graph sources.
//!
//! A bounded traversal reads its start identity, then one breadth-first level
//! at a time the temporal adjacency range of every frontier node and the
//! complete identity history of every relation those ranges name. Temporal
//! state is reduced once per supplied version, not replayed at each depth. Physical
//! work therefore follows the visited neighbourhood and its histories, never
//! the engram's relation or record families. Rows come from one replay over
//! the authenticated subset with the same temporal semantics as a replay of
//! the complete families.

use crate::catalog::version_source_covers;
use crate::execute::{active_graph_values, string, QueryRow};
use crate::{ComparisonOperator, Filter, Source, TraversalDirection, ValueExpr, WalkStart};
use rrflow_core::result_identity::{self, ResultIdentityFamily};
use rrflow_core::{
    RuntimeChange, RuntimeLogicalModel, RuntimeMutation, RuntimeRef, RuntimeRelation, RuntimeType,
    RuntimeValue, ScopeId,
};
use rrflow_kv::{RuntimeAdjacencyDirection, RuntimeVersionedSource};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(crate) mod pattern;
pub(crate) mod state;
use state::GraphState;

#[cfg(test)]
mod tests;

/// One edge-walking step: a relation, a direction and the comparisons each
/// walked edge passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WalkStep {
    pub(crate) relation: RuntimeType,
    pub(crate) direction: TraversalDirection,
    pub(crate) edge_filters: Vec<Filter>,
}

impl WalkStep {
    fn adjacency_directions(&self) -> &'static [RuntimeAdjacencyDirection] {
        match self.direction {
            TraversalDirection::Outgoing => &[RuntimeAdjacencyDirection::Outgoing],
            TraversalDirection::Incoming => &[RuntimeAdjacencyDirection::Incoming],
            TraversalDirection::Both => &[
                RuntimeAdjacencyDirection::Outgoing,
                RuntimeAdjacencyDirection::Incoming,
            ],
        }
    }
}

/// One bounded traversal or pattern source. A traversal repeats its one step
/// to `max_depth` and visits each node once; a pattern takes each of its
/// steps once, in order, and may reach a node again at a later step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TraversalPlan {
    pub(crate) start: WalkStart,
    pub(crate) target: Option<RuntimeRef>,
    pub(crate) steps: Vec<WalkStep>,
    pub(crate) max_depth: u16,
    pub(crate) pattern: bool,
}

impl TraversalPlan {
    pub(crate) fn from_source(source: &Source) -> Option<Self> {
        match source {
            Source::Traversal {
                relation,
                start,
                target,
                direction,
                max_depth,
                edge_filters,
            } => Some(Self {
                start: start.clone(),
                target: target.clone(),
                steps: vec![WalkStep {
                    relation: relation.clone(),
                    direction: *direction,
                    edge_filters: edge_filters.clone(),
                }],
                max_depth: *max_depth,
                pattern: false,
            }),
            Source::Pattern { start, steps } => Some(Self {
                start: start.clone(),
                target: None,
                steps: steps
                    .iter()
                    .map(|step| WalkStep {
                        relation: step.relation.clone(),
                        direction: step.direction,
                        edge_filters: step.edge_filters.clone(),
                    })
                    .collect(),
                max_depth: u16::try_from(steps.len()).unwrap_or(u16::MAX),
                pattern: true,
            }),
            _ => None,
        }
    }

    /// The step taken from the nodes reached at `depth`.
    fn step(&self, depth: u16) -> &WalkStep {
        if self.pattern {
            &self.steps[usize::from(depth)]
        } else {
            &self.steps[0]
        }
    }
}

/// The node a traversal reaches from `current` across `relation`. A relation
/// whose endpoints are both `current` yields `current`, which is already
/// visited.
pub(crate) fn successor<'a>(
    relation: &'a RuntimeRelation,
    current: &RuntimeRef,
    direction: TraversalDirection,
) -> Option<&'a RuntimeRef> {
    match direction {
        TraversalDirection::Outgoing if relation.from == *current => Some(&relation.to),
        TraversalDirection::Incoming if relation.to == *current => Some(&relation.from),
        TraversalDirection::Both if relation.from == *current => Some(&relation.to),
        TraversalDirection::Both if relation.to == *current => Some(&relation.from),
        _ => None,
    }
}

/// Whether an edge passes every EDGE WHERE comparison. The semantics are
/// WHERE's: a missing or null property is unequal to every value and fails
/// every ordering. Binding admits only a value the property's type can hold;
/// a whole number is compared by its value, whichever of the two
/// whole-number types the query's literal was read as.
pub(crate) fn edge_admitted(relation: &RuntimeRelation, filters: &[Filter]) -> bool {
    filters.iter().all(|filter| {
        let ValueExpr::Literal(expected) = &filter.value else {
            return false;
        };
        let actual = relation
            .properties
            .get(&filter.field)
            .unwrap_or(&RuntimeValue::Null);
        let ordering = match (actual, expected) {
            (RuntimeValue::Integer(a), RuntimeValue::Integer(b)) => Some(a.cmp(b)),
            (RuntimeValue::Unsigned(a), RuntimeValue::Unsigned(b)) => Some(a.cmp(b)),
            (RuntimeValue::Integer(a), RuntimeValue::Unsigned(b)) => {
                Some(i128::from(*a).cmp(&i128::from(*b)))
            }
            (RuntimeValue::Unsigned(a), RuntimeValue::Integer(b)) => {
                Some(i128::from(*a).cmp(&i128::from(*b)))
            }
            (RuntimeValue::String(a), RuntimeValue::String(b)) => Some(a.cmp(b)),
            _ => None,
        };
        // Values that order are equal when they order equal; the rest (a
        // null, a boolean) are equal only when they are the same value.
        let equal = ordering.map_or(actual == expected, |order| order.is_eq());
        match filter.comparison {
            ComparisonOperator::Equal => equal,
            ComparisonOperator::NotEqual => !equal,
            ComparisonOperator::LessThan => ordering.is_some_and(|order| order.is_lt()),
            ComparisonOperator::LessThanOrEqual => ordering.is_some_and(|order| order.is_le()),
            ComparisonOperator::GreaterThan => ordering.is_some_and(|order| order.is_gt()),
            ComparisonOperator::GreaterThanOrEqual => ordering.is_some_and(|order| order.is_ge()),
            ComparisonOperator::Match | ComparisonOperator::MatchAll => false,
        }
    })
}

struct Walk {
    plan: TraversalPlan,
    frontier: Vec<RuntimeRef>,
    visited: BTreeSet<RuntimeRef>,
    depth: u16,
    done: bool,
}

/// What the previous read step loaded.
#[derive(Clone, Copy)]
enum Loaded {
    Start,
    Adjacency,
    Identities,
}

/// Selects each read step's ranges from the authenticated changes of the
/// previous one. Every traversal advances in lockstep: adjacency of the
/// frontier, then identity histories of the relations it names, then the
/// next frontier. A range already read, or covered by a static family range
/// of the same read, is never requested again.
pub(crate) struct AdjacencyExpansion<'a> {
    state: GraphState<'a>,
    static_sources: &'a [RuntimeVersionedSource],
    walks: Vec<Walk>,
    stage: Loaded,
    /// Relation identities named by a loaded version at each endpoint.
    outgoing: BTreeMap<(RuntimeType, RuntimeRef), BTreeSet<RuntimeRef>>,
    incoming: BTreeMap<(RuntimeType, RuntimeRef), BTreeSet<RuntimeRef>>,
    adjacency_read: BTreeSet<(RuntimeType, RuntimeRef, RuntimeAdjacencyDirection)>,
    identities_read: BTreeSet<RuntimeRef>,
    #[cfg(test)]
    reduction_visits: usize,
}

impl<'a> AdjacencyExpansion<'a> {
    pub(crate) fn new(
        scope: &'a ScopeId,
        valid_at: u64,
        known_at_cursor: u64,
        static_sources: &'a [RuntimeVersionedSource],
        traversals: &[TraversalPlan],
    ) -> Self {
        Self {
            state: GraphState::new(scope, valid_at, known_at_cursor),
            static_sources,
            walks: traversals
                .iter()
                .map(|plan| Walk {
                    plan: plan.clone(),
                    frontier: Vec::new(),
                    visited: BTreeSet::new(),
                    depth: 0,
                    done: false,
                })
                .collect(),
            stage: Loaded::Start,
            outgoing: BTreeMap::new(),
            incoming: BTreeMap::new(),
            adjacency_read: BTreeSet::new(),
            identities_read: BTreeSet::new(),
            #[cfg(test)]
            reduction_visits: 0,
        }
    }

    /// Accepts one authenticated step and returns the next step's ranges; an
    /// empty selection ends the read.
    pub(crate) fn next(&mut self, step: &[RuntimeChange]) -> Vec<RuntimeVersionedSource> {
        for change in step {
            if let RuntimeMutation::Relation { relation } = &change.mutation {
                for (index, endpoint) in [
                    (&mut self.outgoing, &relation.from),
                    (&mut self.incoming, &relation.to),
                ] {
                    index
                        .entry((relation.reference.kind.clone(), endpoint.clone()))
                        .or_default()
                        .insert(relation.reference.clone());
                }
            }
            self.state.apply(change);
            #[cfg(test)]
            {
                self.reduction_visits += 1;
            }
        }
        loop {
            let requests = match self.stage {
                Loaded::Start => {
                    self.begin();
                    self.stage = Loaded::Adjacency;
                    self.adjacency_requests()
                }
                Loaded::Adjacency => {
                    self.stage = Loaded::Identities;
                    self.identity_requests()
                }
                Loaded::Identities => {
                    self.advance();
                    self.stage = Loaded::Adjacency;
                    self.adjacency_requests()
                }
            };
            if !requests.is_empty() || self.walks.iter().all(|walk| walk.done) {
                return requests;
            }
        }
    }

    /// Opens one walk per start: the named record, or each current record of
    /// the type. A walk from a missing record, or of depth zero, is done.
    fn begin(&mut self) {
        let planned = std::mem::take(&mut self.walks);
        for walk in planned {
            let starts = match &walk.plan.start {
                WalkStart::One(start) => vec![start.clone()],
                WalkStart::Each { each } => self.state.records_of(each),
            };
            for start in starts {
                let live = self.state.has_record(&start) && walk.plan.max_depth > 0;
                self.walks.push(Walk {
                    plan: TraversalPlan {
                        start: WalkStart::One(start.clone()),
                        ..walk.plan.clone()
                    },
                    frontier: if live {
                        vec![start.clone()]
                    } else {
                        Vec::new()
                    },
                    visited: if live {
                        BTreeSet::from([start])
                    } else {
                        BTreeSet::new()
                    },
                    depth: 0,
                    done: !live,
                });
            }
        }
    }

    fn adjacency_requests(&mut self) -> Vec<RuntimeVersionedSource> {
        let mut requests = Vec::new();
        for walk in self.walks.iter().filter(|walk| !walk.done) {
            let step = walk.plan.step(walk.depth);
            for node in &walk.frontier {
                for direction in step.adjacency_directions() {
                    let key = (step.relation.clone(), node.clone(), *direction);
                    if self.adjacency_read.insert(key) {
                        requests.push(RuntimeVersionedSource::Adjacency {
                            relation: step.relation.clone(),
                            node: node.clone(),
                            direction: *direction,
                        });
                    }
                }
            }
        }
        requests
    }

    fn incident<'w>(
        &'w self,
        walk: &'w Walk,
        node: &'w RuntimeRef,
    ) -> impl Iterator<Item = &'w RuntimeRef> + 'w {
        let step = walk.plan.step(walk.depth);
        let key = (step.relation.clone(), node.clone());
        step.adjacency_directions()
            .iter()
            .filter_map(move |direction| match direction {
                RuntimeAdjacencyDirection::Outgoing => self.outgoing.get(&key),
                RuntimeAdjacencyDirection::Incoming => self.incoming.get(&key),
            })
            .flatten()
    }

    fn identity_requests(&mut self) -> Vec<RuntimeVersionedSource> {
        let mut named = BTreeSet::new();
        for walk in self.walks.iter().filter(|walk| !walk.done) {
            for node in &walk.frontier {
                named.extend(self.incident(walk, node).cloned());
            }
        }
        let mut requests = Vec::new();
        for reference in named {
            let source = RuntimeVersionedSource::Identity {
                model: RuntimeLogicalModel::GraphRelation,
                reference: reference.clone(),
            };
            let covered = self
                .static_sources
                .iter()
                .any(|available| version_source_covers(available, &source));
            if !covered && self.identities_read.insert(reference) {
                requests.push(source);
            }
        }
        requests
    }

    /// Every relation named at the frontier now has its complete history
    /// loaded, so its state at the valid time decides the next frontier.
    fn advance(&mut self) {
        let mut walks = std::mem::take(&mut self.walks);
        for walk in walks.iter_mut().filter(|walk| !walk.done) {
            let mut next = Vec::new();
            let mut reached = BTreeSet::new();
            let step = walk.plan.step(walk.depth);
            for node in &walk.frontier {
                for reference in self.incident(walk, node) {
                    let Some(relation) = self.state.relation(reference) else {
                        continue;
                    };
                    if !edge_admitted(relation, &step.edge_filters) {
                        continue;
                    }
                    if let Some(successor) = successor(relation, node, step.direction) {
                        // A pattern may reach a node again at a later step,
                        // so only a traversal skips visited nodes.
                        let unvisited = walk.plan.pattern || !walk.visited.contains(successor);
                        if unvisited && reached.insert(successor.clone()) {
                            next.push(successor.clone());
                        }
                    }
                }
            }
            let found = walk
                .plan
                .target
                .as_ref()
                .is_some_and(|target| reached.contains(target));
            walk.visited.extend(reached);
            walk.depth += 1;
            if found || walk.depth >= walk.plan.max_depth || next.is_empty() {
                walk.done = true;
                walk.frontier.clear();
            } else {
                walk.frontier = next;
            }
        }
        self.walks = walks;
    }
}

/// Breadth-first rows over the authenticated changes. Each node's incident
/// relations are visited in relation-reference order, so the result equals a
/// scan of every relation of the type in that order. With a target, only the
/// row that first reaches it is returned, or none within the depth.
#[allow(clippy::too_many_arguments)]
pub(crate) fn traversal_rows(
    changes: &[RuntimeChange],
    scope: &ScopeId,
    relation_kind: &RuntimeType,
    start: &WalkStart,
    target: Option<&RuntimeRef>,
    edge_filters: &[Filter],
    direction: TraversalDirection,
    max_depth: u16,
    valid_at: u64,
    known_at_cursor: u64,
    max_rows: usize,
) -> crate::Result<Vec<QueryRow>> {
    let (records, relations) = active_graph_values(changes, scope, valid_at, known_at_cursor);
    let starts = match start {
        WalkStart::One(start) => records
            .contains_key(start)
            .then(|| start.clone())
            .into_iter()
            .collect::<Vec<_>>(),
        WalkStart::Each { each } => records
            .keys()
            .filter(|reference| &reference.kind == each)
            .cloned()
            .collect(),
    };
    let mut incident = BTreeMap::<RuntimeRef, Vec<&RuntimeRelation>>::new();
    for relation in relations
        .values()
        .filter(|relation| &relation.reference.kind == relation_kind)
        .filter(|relation| edge_admitted(relation, edge_filters))
    {
        let mut endpoints = match direction {
            TraversalDirection::Outgoing => vec![&relation.from],
            TraversalDirection::Incoming => vec![&relation.to],
            TraversalDirection::Both => vec![&relation.from, &relation.to],
        };
        endpoints.dedup();
        for endpoint in endpoints {
            incident.entry(endpoint.clone()).or_default().push(relation);
        }
    }
    let walker = Walker {
        incident: &incident,
        relation_kind,
        target,
        direction,
        max_depth,
        each: matches!(start, WalkStart::Each { .. }),
    };
    let mut rows = Vec::new();
    for start in &starts {
        walker.rows_from(start, &mut rows);
        if rows.len() > max_rows {
            return Err(crate::Error::Budget(format!(
                "traversal produces more than the {max_rows}-row input budget"
            )));
        }
    }
    Ok(rows)
}

/// One traversal's edges and bounds, walked from one start at a time.
struct Walker<'a> {
    incident: &'a BTreeMap<RuntimeRef, Vec<&'a RuntimeRelation>>,
    relation_kind: &'a RuntimeType,
    target: Option<&'a RuntimeRef>,
    direction: TraversalDirection,
    max_depth: u16,
    /// A walk from each record also names its start on every row.
    each: bool,
}

impl Walker<'_> {
    /// Breadth-first rows of one walk from `start`, appended to `rows`.
    fn rows_from(&self, start: &RuntimeRef, rows: &mut Vec<QueryRow>) {
        let Self {
            incident,
            relation_kind,
            target,
            direction,
            max_depth,
            each,
        } = *self;
        let mut visited = BTreeSet::from([start.clone()]);
        let mut queue = VecDeque::from([(start.clone(), 0_u16, vec![start.clone()])]);
        while let Some((current, depth, path)) = queue.pop_front() {
            if depth >= max_depth {
                continue;
            }
            for relation in incident.get(&current).into_iter().flatten() {
                let Some(next) = successor(relation, &current, direction) else {
                    continue;
                };
                if !visited.insert(next.clone()) {
                    continue;
                }
                let next_depth = depth + 1;
                // A shortest-path search yields only the row that reaches its
                // target; breadth-first order makes it a fewest-hops path.
                let reached_target = target == Some(next);
                if target.is_some() && !reached_target {
                    queue.push_back((next.clone(), next_depth, {
                        let mut next_path = path.clone();
                        next_path.push(next.clone());
                        next_path
                    }));
                    continue;
                }
                let mut next_path = path.clone();
                next_path.push(next.clone());
                let mut values = BTreeMap::new();
                values.insert(
                    "depth".into(),
                    RuntimeValue::Unsigned(u64::from(next_depth)),
                );
                values.insert("node_kind".into(), string(next.kind.to_string()));
                values.insert("node_id".into(), string(next.id.to_string()));
                values.insert(
                    "relation_kind".into(),
                    string(relation.reference.kind.to_string()),
                );
                values.insert(
                    "relation_id".into(),
                    string(relation.reference.id.to_string()),
                );
                values.insert("from_kind".into(), string(relation.from.kind.to_string()));
                values.insert("from_id".into(), string(relation.from.id.to_string()));
                values.insert("to_kind".into(), string(relation.to.kind.to_string()));
                values.insert("to_id".into(), string(relation.to.id.to_string()));
                if each {
                    values.insert("start_kind".into(), string(start.kind.to_string()));
                    values.insert("start_id".into(), string(start.id.to_string()));
                }
                values.insert(
                    "path".into(),
                    RuntimeValue::List(
                        next_path
                            .iter()
                            .map(|node| string(result_identity::reference(node)))
                            .collect(),
                    ),
                );
                rows.push(QueryRow {
                    identity: result_identity::encode(
                        ResultIdentityFamily::Traversal,
                        &[
                            relation_kind.as_str(),
                            start.kind.as_str(),
                            start.id.as_str(),
                            &next_depth.to_string(),
                            relation.reference.id.as_str(),
                            next.kind.as_str(),
                            next.id.as_str(),
                        ],
                    ),
                    values,
                });
                if reached_target {
                    return;
                }
                queue.push_back((next.clone(), next_depth, next_path));
            }
        }
    }
}
