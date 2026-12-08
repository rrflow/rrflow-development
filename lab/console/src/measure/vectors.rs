//! Vectors through the lab's RRFlow adapter, which speaks the public vector operations:
//! create a collection, ingest in commits, then exact nearest-neighbour search.

use super::records::mix;
use super::*;
use crate::error::Error;
use crate::latency::Recorder;
use rrflow_lab_core::{Id, LabMetric};
use rrflow_lab_systems::adapter::{CollectionSpec, PointBatch, SearchRequest, SystemAdapter};
use rrflow_lab_systems::adapters::rrflow::RrflowAdapter;
use rrflow_lab_systems::binding::{IndexSpec, SearchSetting};
use std::time::Instant;

const CATEGORIES: u32 = 8;
const INGEST_BATCH: usize = 100;

fn vector(seed: u64, dimensions: u32) -> Vec<f32> {
    (0..u64::from(dimensions))
        .map(|index| (mix(seed * 7_919 + index) % 20_000) as f32 / 10_000.0 - 1.0)
        .collect()
}

pub(super) fn measure(
    target: &Target<'_>,
    table: &str,
    workload: &Workload,
    timeout: Duration,
    progress: &dyn Fn(&str),
) -> Result<(Vec<Measurement>, String)> {
    let adapter = RrflowAdapter::connect_to(
        target.endpoint,
        &target.access.instance,
        &target.access.principal,
        target.access.secret.clone(),
        timeout,
    )
    .map_err(Error::Engine)?;
    let name = format!("{table}_v");
    let index = IndexSpec::Exact;
    adapter
        .prepare(&CollectionSpec {
            name: &name,
            dimensions: workload.vector_dimensions,
            metric: LabMetric::Cosine,
            categories: CATEGORIES,
            index: &index,
        })
        .map_err(Error::Engine)?;

    let dimensions = workload.vector_dimensions as usize;
    let mut ingest = Recorder::default();
    let total = u64::from(workload.vectors);
    let mut start = 0u64;
    while start < total {
        let end = (start + INGEST_BATCH as u64).min(total);
        let ids: Vec<u64> = (start..end).collect();
        let vectors: Vec<f32> = ids
            .iter()
            .flat_map(|id| vector(*id, workload.vector_dimensions))
            .collect();
        let categories: Vec<u32> = ids
            .iter()
            .map(|id| (*id % u64::from(CATEGORIES)) as u32)
            .collect();
        let batch = PointBatch {
            ids: &ids,
            vectors: &vectors,
            categories: &categories,
            dimensions,
        };
        ingest
            .time(ids.len() as u64, || adapter.ingest(&batch))
            .map_err(Error::Engine)?;
        start = end;
    }
    adapter
        .finish_ingest(Instant::now() + timeout)
        .map_err(Error::Engine)?;
    let mut measurements = vec![ingest.finish("vector.write")];
    progress("  vector ingest done");

    let setting = SearchSetting {
        id: Id::try_from("exact".to_string()).map_err(Error::Usage)?,
        ef: None,
        exact_rerank: None,
        nprobes: None,
    };
    for (name, filtered) in [("vector.search", false), ("vector.search_filtered", true)] {
        let mut search = Recorder::default();
        for query in 0..u64::from(workload.vector_searches) {
            let probe = vector(1_000_000 + query, workload.vector_dimensions);
            let request = SearchRequest {
                vector: &probe,
                k: workload.top_k,
                category: filtered.then_some((query % u64::from(CATEGORIES)) as u32),
                setting: &setting,
            };
            search
                .time(1, || adapter.search(&request))
                .map_err(Error::Engine)?;
        }
        measurements.push(search.finish(name));
    }
    progress("  vector search done");
    let evidence = adapter
        .index_evidence()
        .map_err(Error::Engine)?
        .unwrap_or_default();
    Ok((measurements, evidence))
}
