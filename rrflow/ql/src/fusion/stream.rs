//! A table whose rows arrive in pages while a statement is evaluated.

use super::{ProviderEvidence, IDENTITY};
use async_trait::async_trait;
use datafusion::{
    arrow::{array::RecordBatch, compute::SortOptions, datatypes::SchemaRef},
    common::{DataFusionError, Result},
    datasource::TableProvider,
    execution::{
        memory_pool::{MemoryConsumer, MemoryReservation},
        SendableRecordBatchStream, TaskContext,
    },
    logical_expr::{Expr, TableProviderFilterPushDown, TableType},
    physical_expr::{expressions::Column, LexOrdering, PhysicalSortExpr},
    physical_plan::{
        stream::RecordBatchStreamAdapter,
        streaming::{PartitionStream, StreamingTableExec},
        ExecutionPlan,
    },
};
use futures::channel::oneshot;
use std::{
    collections::VecDeque,
    sync::{mpsc, Arc, Mutex, PoisonError},
};

/// Asks the statement's caller for the next page. The answer is `None` after
/// the last one.
pub(super) type PageRequest = oneshot::Sender<Option<Vec<RecordBatch>>>;

/// Current copies read in the order of their identities, a page at a time.
#[derive(Debug)]
pub(super) struct RrflowKvTableProvider {
    pages: Arc<Pages>,
}

#[derive(Debug)]
struct Pages {
    schema: SchemaRef,
    /// Taken by the one scan an evaluation makes.
    ask: Mutex<Option<mpsc::Sender<PageRequest>>>,
    evidence: Arc<ProviderEvidence>,
}

impl RrflowKvTableProvider {
    pub(super) fn new(
        schema: SchemaRef,
        ask: mpsc::Sender<PageRequest>,
        evidence: Arc<ProviderEvidence>,
    ) -> Self {
        Self {
            pages: Arc::new(Pages {
                schema,
                ask: Mutex::new(Some(ask)),
                evidence,
            }),
        }
    }
}

#[async_trait]
impl TableProvider for RrflowKvTableProvider {
    fn schema(&self) -> SchemaRef {
        Arc::clone(&self.pages.schema)
    }

    fn table_type(&self) -> TableType {
        TableType::Base
    }

    async fn scan(
        &self,
        _state: &dyn datafusion_session::Session,
        projection: Option<&Vec<usize>>,
        filters: &[Expr],
        limit: Option<usize>,
    ) -> Result<Arc<dyn ExecutionPlan>> {
        let schema = &self.pages.schema;
        self.pages
            .evidence
            .scanned(schema, projection, filters, limit)?;
        // The order the pages come in, where the identity is still a column.
        let identity = projection.map_or(Some(0), |columns| {
            columns.iter().position(|column| *column == 0)
        });
        let order = identity.and_then(|index| {
            LexOrdering::new([PhysicalSortExpr::new(
                Arc::new(Column::new(IDENTITY, index)),
                SortOptions {
                    descending: false,
                    nulls_first: false,
                },
            )])
        });
        Ok(Arc::new(StreamingTableExec::try_new(
            Arc::clone(schema),
            vec![Arc::clone(&self.pages) as Arc<dyn PartitionStream>],
            projection,
            order,
            false,
            limit,
        )?))
    }

    fn supports_filters_pushdown(
        &self,
        filters: &[&Expr],
    ) -> Result<Vec<TableProviderFilterPushDown>> {
        Ok(vec![
            TableProviderFilterPushDown::Unsupported;
            filters.len()
        ])
    }
}

impl PartitionStream for Pages {
    fn schema(&self) -> &SchemaRef {
        &self.schema
    }

    fn execute(&self, context: Arc<TaskContext>) -> SendableRecordBatchStream {
        let reading = Reading {
            ask: self
                .ask
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
            waiting: VecDeque::new(),
            reservation: MemoryConsumer::new("RrflowKvPages").register(context.memory_pool()),
            evidence: Arc::clone(&self.evidence),
        };
        Box::pin(RecordBatchStreamAdapter::new(
            Arc::clone(&self.schema),
            futures::stream::try_unfold(reading, Reading::next),
        ))
    }
}

/// One pass over the pages. The page being handed out is held in the
/// statement's memory budget.
struct Reading {
    ask: Option<mpsc::Sender<PageRequest>>,
    waiting: VecDeque<RecordBatch>,
    reservation: MemoryReservation,
    evidence: Arc<ProviderEvidence>,
}

impl Reading {
    async fn next(mut self) -> Result<Option<(RecordBatch, Self)>> {
        loop {
            if let Some(batch) = self.waiting.pop_front() {
                return Ok(Some((batch, self)));
            }
            self.reservation.free();
            let (answer, answered) = oneshot::channel();
            self.ask
                .as_ref()
                .and_then(|ask| ask.send(answer).ok())
                .ok_or_else(unread)?;
            let Some(page) = answered.await.map_err(|_| unread())? else {
                return Ok(None);
            };
            let held = page.iter().map(RecordBatch::get_array_memory_size).sum();
            self.reservation.try_grow(held)?;
            self.evidence.received(&page, held);
            self.waiting.extend(page);
        }
    }
}

/// The caller stopped reading. Its own error says why and replaces this one.
fn unread() -> DataFusionError {
    DataFusionError::Execution("the pages of the table were not read to their end".into())
}
