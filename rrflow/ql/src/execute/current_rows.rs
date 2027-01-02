//! Evaluating a statement over the current copies of a table, read in pages
//! while it is evaluated, and proving each row it returns.

use super::config::{FIRST_PAGE_COPIES, LARGEST_PAGE_COPIES, PAGE_MEMORY_SHARE};
use super::*;
use crate::fusion::{execute_pages, FusionExecution};
use crate::QueryFieldTypes;
use rrflow_arrow::{declared_row_schema, rows_to_declared_batch};
use rrflow_core::{ReadStamp, RuntimeId, RuntimeLogicalModel, RuntimeValueType};
use rrflow_kv::{CurrentRows, CurrentScan, Repositories};
use std::collections::BTreeSet;
use std::ops::Bound;
use std::sync::Arc;

/// The identities of one table a plan reads from their current copies.
pub(super) struct CurrentSource {
    model: RuntimeLogicalModel,
    table: CurrentTable,
    lower: Bound<RuntimeId>,
    upper: Bound<RuntimeId>,
}

impl CurrentSource {
    /// The table `sources` name, or a range of its identities, when it is the
    /// one the statement reads.
    pub(super) fn of(
        model: RuntimeLogicalModel,
        source: &Source,
        sources: &[RuntimeVersionedSource],
    ) -> Option<Self> {
        let table = table_of(source)?;
        if CurrentTable::of(model, table.kind().clone()).as_ref() != Some(&table) {
            return None;
        }
        let (lower, upper) = match sources {
            [RuntimeVersionedSource::IdentityRange {
                model: ranged,
                kind,
                lower,
                upper,
            }] if *ranged == model && kind == table.kind() => (lower.clone(), upper.clone()),
            whole if whole == version_sources_for_sources(std::slice::from_ref(source)) => {
                (Bound::Unbounded, Bound::Unbounded)
            }
            _ => return None,
        };
        Some(Self {
            model,
            table,
            lower,
            upper,
        })
    }

    fn whole_table(&self) -> bool {
        matches!(
            (&self.lower, &self.upper),
            (Bound::Unbounded, Bound::Unbounded)
        )
    }

    fn family(&self) -> ResultIdentityFamily {
        match self.table {
            CurrentTable::Records(_) => ResultIdentityFamily::Record,
            CurrentTable::Relations(_) => ResultIdentityFamily::Relation,
        }
    }
}

/// One statement over the newest state of one table.
pub(super) struct CurrentEvaluation<'a, E: StorageEngine> {
    pub(super) engine: &'a E,
    pub(super) plan: &'a PhysicalPlan,
    pub(super) shape: &'a PlanShape,
    pub(super) source: &'a CurrentSource,
    pub(super) budget: &'a ExecutionBudget,
    pub(super) evaluator: &'a Evaluator<'a>,
}

/// The columns an evaluation reads from each row; the others are read again
/// for the rows that are returned.
struct Evaluated {
    fields: QueryFieldTypes,
    /// The computed columns among them, and the ones those are made from.
    computed: Vec<BoundComputed>,
    /// The order that is not already the order of the copies.
    order: Vec<OrderKey>,
    /// Why every row must be held before the first one can be evaluated.
    gathered: Option<String>,
}

/// What an evaluation leaves for the rows it returns.
struct Selected {
    fusion: FusionExecution,
    scores: BTreeMap<String, Bm25Evidence>,
    /// Computed values by identity, kept when a stored function made them.
    known: BTreeMap<String, BTreeMap<String, RuntimeValue>>,
}

/// Rows read again with their proofs, and what reading them took.
struct Proven {
    rows: Vec<QueryRow>,
    versions: usize,
    evidence: RuntimeReadEvidence,
}

impl Evaluated {
    fn of(plan: &PhysicalPlan, shape: &PlanShape) -> Self {
        let mut read = BTreeSet::new();
        let filters = shape.filters.iter();
        read.extend(
            filters
                .filter(|filter| !filter.comparison.is_match())
                .map(|filter| filter.field.clone()),
        );
        for condition in &shape.conditions {
            condition.fields(&mut |field| {
                read.insert(field.to_owned());
            });
        }
        let mut order = Vec::new();
        match &shape.projection {
            Projection::Aggregate(aggregation) => {
                read.extend(aggregation.reads().map(str::to_owned));
                order.clone_from(&shape.order);
            }
            // Copies come in the order of their ids, and no two rows of a
            // table share one.
            _ if shape
                .order
                .first()
                .is_some_and(|key| key.field == "id" && !key.descending) => {}
            _ => {
                read.extend(shape.order.iter().map(|key| key.field.clone()));
                order.clone_from(&shape.order);
            }
        }
        let computed = made_from(&shape.computed, &read);
        let fields = read
            .into_iter()
            .map(|field| {
                let types = plan.logical.field_types.get(&field).cloned();
                (field, types.unwrap_or_default())
            })
            .collect::<QueryFieldTypes>();
        let undeclared = fields.iter().find(|(_, types)| {
            types
                .iter()
                .all(|value_type| *value_type == RuntimeValueType::Null)
        });
        let gathered = if matched(shape) {
            Some("MATCH without a text index that answers at this valid time".to_owned())
        } else if let Some((field, _)) = undeclared {
            Some(if field.starts_with(HIDDEN_PREFIX) {
                "a computed value with no declared type".to_owned()
            } else {
                format!("reading {field}, which has no declared type,")
            })
        } else if computed
            .iter()
            .any(|column| column.expression.calls_stored())
        {
            Some("a stored function that decides which rows are returned".to_owned())
        } else {
            None
        };
        Self {
            fields,
            computed,
            order,
            gathered,
        }
    }

    /// What makes the statement read every row before it has an answer.
    fn needs_all(&self, shape: &PlanShape) -> Option<String> {
        self.gathered.clone().or_else(|| {
            if shape.projection.is_aggregate() {
                return Some("a total".to_owned());
            }
            self.order
                .first()
                .map(|key| format!("ORDER BY {}", key.field))
        })
    }
}

/// The columns of `computed` that `wanted` names, and the ones those read.
/// A computed column reads only the ones before it.
fn made_from(computed: &[BoundComputed], wanted: &BTreeSet<String>) -> Vec<BoundComputed> {
    let mut wanted = wanted.clone();
    let mut needed = computed
        .iter()
        .rev()
        .filter(|column| {
            let needed = wanted.contains(&column.name);
            if needed {
                column.expression.fields(&mut |field| {
                    wanted.insert(field.to_owned());
                });
            }
            needed
        })
        .cloned()
        .collect::<Vec<_>>();
    needed.reverse();
    needed
}

fn matched(shape: &PlanShape) -> bool {
    shape
        .filters
        .iter()
        .any(|filter| filter.comparison.is_match())
}

/// One pass over a table's current copies within the statement's limits.
struct Pass<'a> {
    current: CurrentRows<'a>,
    /// Copies the next page reads.
    copies: usize,
    largest: usize,
    rows: usize,
    max_rows: usize,
}

impl Pass<'_> {
    fn page(&mut self) -> Result<Option<Vec<QueryRow>>> {
        let page = self.current.page(self.copies)?;
        if page.is_empty() {
            return Ok(None);
        }
        self.copies = self
            .copies
            .saturating_mul(2)
            .max(FIRST_PAGE_COPIES)
            .min(self.largest);
        self.rows = self.rows.saturating_add(page.len());
        if self.rows > self.max_rows {
            return Err(Error::Budget(format!(
                "query selected more input rows than the {} its budget allows",
                self.max_rows
            )));
        }
        Ok(Some(page.into_iter().map(current_row).collect()))
    }
}

impl<'a, E: StorageEngine> CurrentEvaluation<'a, E> {
    pub(super) fn run(&self) -> Result<QueryExecution> {
        let evaluated = Evaluated::of(self.plan, self.shape);
        let mut pass = self.open(&evaluated)?;
        let selected = if evaluated.gathered.is_some() {
            self.gathered(&evaluated, &mut pass)?
        } else {
            self.streamed(&evaluated, &mut pass)?
        };
        let evidence = pass.current.finish()?;
        let mut rows = selected.fusion.rows;
        if matched(self.shape) {
            rows = rank_text(rows, &selected.scores, self.shape);
        }
        let mut answer = Answer::new(self.plan, &self.shape.projection, self.budget);
        let analysis = Some(selected.fusion.analysis);
        if self.shape.projection.is_aggregate() {
            answer.take(keep_groups(rows, self.shape, self.evaluator)?)?;
            return Ok(answer.finish(0, evidence, analysis));
        }
        let cut = rows.len() > self.budget.max_rows;
        rows.truncate(self.budget.max_rows);
        let identities = rows.into_iter().map(|row| row.identity).collect::<Vec<_>>();
        let proven = self.prove(&identities, &selected.known, &selected.scores, evidence)?;
        answer.take(proven.rows)?;
        if cut {
            answer.cut();
        }
        Ok(answer.finish(proven.versions, proven.evidence, analysis))
    }

    fn stamp(&self) -> &'a ReadStamp {
        &self.plan.logical.read
    }

    /// Opens the pass, or refuses a statement that could only end at a limit.
    fn open(&self, evaluated: &Evaluated) -> Result<Pass<'a>> {
        let current = self.engine.runtime().read_current(
            self.stamp(),
            CurrentScan {
                table: self.source.table.clone(),
                lower: self.source.lower.clone(),
                upper: self.source.upper.clone(),
                valid_at: self.shape.valid_at,
            },
            RuntimeReadBudget::new(self.budget.max_storage_keys)?,
        )?;
        let kept = *current.kept();
        let needs_all = evaluated.needs_all(self.shape);
        if let Some(cause) = needs_all.as_ref().filter(|_| self.source.whole_table()) {
            // Each copy once, and two keys for each row read again.
            let returned = if self.shape.projection.is_aggregate() {
                0
            } else {
                let limit = self.shape.limit.unwrap_or(usize::MAX);
                kept.copies.min(count(limit.min(self.budget.max_rows)))
            };
            let keys = kept.copies.saturating_add(returned.saturating_mul(2));
            let lacking = if keys > self.budget.max_storage_keys {
                Some("storage keys")
            } else if evaluated.gathered.is_some()
                && kept.bytes > count(self.budget.max_memory_bytes)
            {
                Some("memory")
            } else {
                None
            };
            if let Some(lacking) = lacking {
                return Err(Error::Budget(format!(
                    "{cause} needs every current row of {}, and that takes more {lacking} than this statement may use; a filter an index answers, a range of ids or a larger budget avoids it",
                    self.source.table.kind()
                )));
            }
        }
        let average = (kept.bytes / kept.copies.max(1)).max(1);
        let largest = count(self.budget.max_memory_bytes / PAGE_MEMORY_SHARE) / average;
        let largest = usize::try_from(largest)
            .unwrap_or(usize::MAX)
            .clamp(1, LARGEST_PAGE_COPIES);
        let first = if needs_all.is_some() {
            largest
        } else if self.shape.filters.is_empty() && self.shape.conditions.is_empty() {
            self.shape.offset.unwrap_or(0).saturating_add(self.wanted())
        } else {
            FIRST_PAGE_COPIES
        };
        Ok(Pass {
            current,
            copies: first.clamp(1, largest),
            largest,
            rows: 0,
            max_rows: self.budget.max_input_rows,
        })
    }

    /// The rows to return, and one more that says whether there are others.
    fn wanted(&self) -> usize {
        let most = self.budget.max_rows.saturating_add(1);
        self.shape.limit.unwrap_or(usize::MAX).min(most)
    }

    /// Evaluates each page as it is read. An evaluation that has its rows
    /// ends the pass.
    fn streamed(&self, evaluated: &Evaluated, pass: &mut Pass<'_>) -> Result<Selected> {
        let schema = declared_row_schema(&evaluated.fields)?;
        let mut pages = || {
            let Some(mut rows) = pass.page()? else {
                return Ok(None);
            };
            self.evaluator.materialize(&mut rows, &evaluated.computed)?;
            rows.chunks(self.budget.max_batch_rows)
                .map(|rows| Ok(rows_to_declared_batch(rows, &schema)?))
                .collect::<Result<Vec<_>>>()
                .map(Some)
        };
        let fusion = self.evaluate(evaluated, |evaluation| {
            execute_pages(
                Arc::clone(&schema),
                &mut pages,
                evaluation,
                &self.budget.into(),
            )
        })?;
        Ok(Selected {
            fusion,
            scores: BTreeMap::new(),
            known: BTreeMap::new(),
        })
    }

    /// Holds every row before the first is evaluated.
    fn gathered(&self, evaluated: &Evaluated, pass: &mut Pass<'_>) -> Result<Selected> {
        let mut rows = Vec::new();
        while let Some(page) = pass.page()? {
            rows.extend(page);
        }
        self.evaluator.materialize(&mut rows, &evaluated.computed)?;
        let scores = bm25_scores(&rows, self.shape, text_ranking(self.shape)?, None)?;
        let mut known = BTreeMap::new();
        if evaluated
            .computed
            .iter()
            .any(|column| column.expression.calls_stored())
        {
            for row in &rows {
                let values = evaluated.computed.iter().filter_map(|column| {
                    Some((column.name.clone(), row.values.get(&column.name)?.clone()))
                });
                known.insert(row.identity.clone(), values.collect());
            }
        }
        for row in &mut rows {
            row.values
                .retain(|field, _| evaluated.fields.contains_key(field));
        }
        let snapshot = rows_to_arrow_snapshot(
            &rows,
            &evaluated.fields,
            arrow_stamp(self.plan, self.shape),
            self.budget.max_batch_rows,
        )?;
        drop(rows);
        let fusion = self.evaluate(evaluated, |evaluation| {
            execute_snapshot(snapshot, evaluation, &self.budget.into())
        })?;
        Ok(Selected {
            fusion,
            scores,
            known,
        })
    }

    /// Asks for the groups of a grouped statement, and for the identities of
    /// any other.
    fn evaluate(
        &self,
        evaluated: &Evaluated,
        execute: impl FnOnce(&Evaluation<'_>) -> Result<FusionExecution>,
    ) -> Result<FusionExecution> {
        let identities = Projection::Fields(Vec::new());
        let grouped = self.shape.projection.is_aggregate();
        // HAVING removes groups before OFFSET and LIMIT count them.
        let counted = self.shape.having.is_none();
        execute(&Evaluation {
            filters: &self.shape.filters,
            conditions: &self.shape.conditions,
            projection: if grouped {
                &self.shape.projection
            } else {
                &identities
            },
            order: &evaluated.order,
            limit: if grouped {
                self.shape.limit.filter(|_| counted)
            } else {
                Some(self.wanted())
            },
            offset: self.shape.offset.filter(|_| counted),
            ranked: matched(self.shape),
        })
    }

    /// Reads each returned identity again as its visible version with its
    /// proof, and makes the row the statement asked for from that.
    fn prove(
        &self,
        identities: &[String],
        known: &BTreeMap<String, BTreeMap<String, RuntimeValue>>,
        scores: &BTreeMap<String, Bm25Evidence>,
        mut evidence: RuntimeReadEvidence,
    ) -> Result<Proven> {
        let computed = match &self.shape.projection {
            Projection::Fields(fields) => {
                made_from(&self.shape.computed, &fields.iter().cloned().collect())
            }
            _ => {
                let shown = self.shape.computed.iter().map(|column| &column.name);
                let shown = shown.filter(|name| !name.starts_with(HIDDEN_PREFIX));
                made_from(&self.shape.computed, &shown.cloned().collect())
            }
        };
        let limit = self.budget.max_storage_keys;
        let mut rows = Vec::with_capacity(identities.len());
        let mut versions = 0;
        let mut bytes = 0usize;
        for page in identities.chunks(self.budget.max_batch_rows) {
            let (mut page, read, read_versions) =
                self.visible(page, evidence::remaining(limit, evidence.keys_examined)?)?;
            evidence = evidence::combine(evidence, read, limit)?;
            versions += read_versions;
            for column in &computed {
                let one = std::slice::from_ref(column);
                for row in &mut page {
                    let value = known
                        .get(&row.identity)
                        .and_then(|values| values.get(&column.name));
                    match value {
                        Some(value) => {
                            row.values.insert(column.name.clone(), value.clone());
                        }
                        None => self.evaluator.materialize(std::slice::from_mut(row), one)?,
                    }
                }
            }
            for mut row in page {
                if let Some(evidence) = scores.get(&row.identity) {
                    annotate_text(&mut row, evidence);
                }
                apply_projection(&mut row, &self.shape.projection);
                bytes = bytes.saturating_add(serde_json::to_vec(&row)?.len());
                rows.push(row);
            }
            // The answer ends at its byte limit within these rows.
            if bytes > self.budget.max_output_bytes {
                break;
            }
        }
        self.complete(&mut rows);
        Ok(Proven {
            rows,
            versions,
            evidence,
        })
    }

    /// The rows of these identities in their order, with what reading them
    /// took and how many versions it was.
    fn visible(
        &self,
        identities: &[String],
        keys: u64,
    ) -> Result<(Vec<QueryRow>, RuntimeReadEvidence, usize)> {
        let stamp = self.stamp();
        let missing = |identity: &String| {
            Error::Integrity(format!(
                "the current copy of {identity} has no version that shows the same row"
            ))
        };
        let sources = identities
            .iter()
            .map(|identity| {
                let reference = result_identity::parse_typed(self.source.family(), identity)
                    .ok_or_else(|| missing(identity))?;
                Ok(RuntimeVersionedSource::Current {
                    model: self.source.model,
                    reference,
                    valid_at: self.shape.valid_at,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        if sources.is_empty() {
            return Err(Error::Integrity("no identity was given to prove".into()));
        }
        let read =
            self.engine
                .runtime()
                .read_versioned(stamp, &sources, RuntimeReadBudget::new(keys)?)?;
        let mut rows = rows_for_source(
            &read.changes,
            &stamp.scope,
            &self.shape.source,
            self.shape.valid_at,
            self.shape.known_at_cursor,
            identities.len(),
        )?
        .into_iter()
        .map(|row| (row.identity.clone(), row))
        .collect::<BTreeMap<_, _>>();
        let rows = identities
            .iter()
            .map(|identity| rows.remove(identity).ok_or_else(|| missing(identity)))
            .collect::<Result<Vec<_>>>()?;
        Ok((rows, read.evidence, read.changes.len()))
    }

    /// Gives every returned row the same columns, null where it has no value:
    /// the ones the statement names, or the declared ones and any other that
    /// one of the rows has.
    fn complete(&self, rows: &mut [QueryRow]) {
        let columns = match &self.shape.projection {
            Projection::Fields(fields) => fields.iter().cloned().collect::<BTreeSet<_>>(),
            _ => {
                let declared = self.plan.logical.field_types.keys();
                let found = rows.iter().flat_map(|row| row.values.keys());
                declared.chain(found).cloned().collect()
            }
        };
        for row in rows {
            for column in &columns {
                if !row.values.contains_key(column) {
                    row.values.insert(column.clone(), RuntimeValue::Null);
                }
            }
        }
    }
}

fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

/// Answers a count of the whole table from the number of rows commits keep.
pub(super) fn count_table<E: StorageEngine>(
    engine: &E,
    plan: &PhysicalPlan,
    shape: &PlanShape,
    table: &CurrentTable,
    budget: &ExecutionBudget,
) -> Result<QueryExecution> {
    let aggregation = match &shape.projection {
        Projection::Aggregate(aggregation)
            if counts_rows(&shape.projection)
                && shape.filters.is_empty()
                && shape.conditions.is_empty()
                && shape.computed.is_empty()
                && shape.having.is_none()
                && shape.nearest.is_none() =>
        {
            aggregation
        }
        _ => {
            return Err(Error::Integrity(
                "the kept number of rows of a table answers only a count of all of them".into(),
            ))
        }
    };
    let (read, kept) = engine.runtime().read_versioned_with_table(
        &plan.logical.read,
        &[RuntimeVersionedSource::Schema],
        table,
        RuntimeReadBudget::new(budget.max_storage_keys)?,
    )?;
    let kept = kept.ok_or_else(moved_on)?;
    if shape.valid_at < kept.exact_from() {
        return Err(Error::Integrity(format!(
            "the kept number of rows of {} does not decide the valid time of the plan that chose it",
            table.kind()
        )));
    }
    let rows = usize::try_from(kept.rows)
        .map_err(|_| Error::Integrity("a table's number of rows exceeds usize".into()))?;
    let mut answer = Answer::new(plan, &shape.projection, budget);
    answer.take([crate::fusion::ranked_count_row(aggregation, rows)])?;
    Ok(answer.finish(0, read.evidence, None))
}
