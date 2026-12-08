//! Transaction mutations and their validation.

use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Document, relation, and other data mutations that an adapter submits to the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mutation", rename_all = "snake_case", deny_unknown_fields)]
pub enum TransactionMutation {
    AssertClaim {
        subject: CanonicalId,
        predicate: CanonicalId,
        object: String,
        valid_from: u64,
        tx_time: u64,
        producer: CanonicalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        confidence: Option<f32>,
    },
    PutSchema {
        schema: DataSchema,
    },
    PutRecord {
        reference: DataReference,
        valid_from: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        valid_to: Option<u64>,
        #[serde(default)]
        properties: DataProperties,
    },
    PutRelation {
        reference: DataReference,
        from: DataReference,
        to: DataReference,
        valid_from: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        valid_to: Option<u64>,
        #[serde(default)]
        properties: DataProperties,
    },
    AppendEvent {
        kind: CanonicalId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<DataReference>,
        #[serde(default)]
        properties: DataProperties,
    },
    PutVector {
        reference: DataReference,
        subject: DataReference,
        collection_id: CanonicalId,
        vector_name: CanonicalId,
        field: CanonicalId,
        valid_from: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        valid_to: Option<u64>,
        value: DataVectorValue,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provenance: Option<DataEmbeddingProvenance>,
        #[serde(default)]
        properties: DataProperties,
    },
    AppendSeriesSample {
        reference: DataReference,
        series: DataReference,
        observed_at: u64,
        value: DataSeriesValue,
        #[serde(default)]
        properties: DataProperties,
    },
    PutGeo {
        reference: DataReference,
        subject: DataReference,
        field: CanonicalId,
        valid_from: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        valid_to: Option<u64>,
        value: DataGeoValue,
        #[serde(default)]
        properties: DataProperties,
    },
    PublishObjectReference {
        reference: DataReference,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<DataReference>,
        sha256: String,
        length: u64,
        media_type: String,
        receipt: DataObjectReceipt,
        #[serde(default)]
        properties: DataProperties,
    },
    /// Retire one currently live catalogue identity at modeled valid time.
    /// Event correction is expressed as this mutation plus one replacement
    /// `append_event` in the same transaction.
    RetireData {
        model: DataLogicalModel,
        target: DataTarget,
        effective_at: u64,
    },
}

impl TransactionMutation {
    pub fn validate(&self) -> Result<()> {
        match self {
            Self::AssertClaim {
                object,
                valid_from,
                tx_time,
                confidence,
                ..
            } => {
                if object.is_empty() || object.len() > MAX_MESSAGE_BYTES {
                    return invalid(format!(
                        "claim object length must be in 1..={MAX_MESSAGE_BYTES} bytes"
                    ));
                }
                if *valid_from == 0 || *tx_time == 0 {
                    return invalid("claim timestamps must be greater than zero");
                }
                if confidence
                    .is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
                {
                    return invalid("claim confidence must be finite and in 0..=1");
                }
                Ok(())
            }
            Self::PutSchema { schema } => schema.validate(),
            Self::PutRecord {
                valid_from,
                valid_to,
                properties,
                ..
            }
            | Self::PutRelation {
                valid_from,
                valid_to,
                properties,
                ..
            }
            | Self::PutGeo {
                valid_from,
                valid_to,
                properties,
                ..
            } => {
                validate_data_window(*valid_from, *valid_to)?;
                validate_data_properties(properties)
            }
            Self::AppendEvent { properties, .. } => validate_data_properties(properties),
            Self::PutVector {
                valid_from,
                valid_to,
                value,
                provenance,
                properties,
                ..
            } => {
                validate_data_window(*valid_from, *valid_to)?;
                let dimensions = validate_data_vector(value)?;
                if let Some(provenance) = provenance {
                    validate_sha256(&provenance.source_sha256, "embedding source_sha256")?;
                    validate_sha256(&provenance.model_sha256, "embedding model_sha256")?;
                    if provenance.model.trim().is_empty()
                        || provenance.model.len() > MAX_MESSAGE_BYTES
                        || provenance.dimensions as usize != dimensions
                    {
                        return invalid("embedding provenance is inconsistent with the vector");
                    }
                    validate_data_properties(&provenance.generation_parameters)?;
                }
                validate_data_properties(properties)
            }
            Self::AppendSeriesSample {
                observed_at,
                value,
                properties,
                ..
            } => {
                if *observed_at == 0 {
                    return invalid("series observed_at must be greater than zero");
                }
                if matches!(value, DataSeriesValue::Decimal(value) if value.trim().is_empty()) {
                    return invalid("series decimal must not be empty");
                }
                validate_data_properties(properties)
            }
            Self::PublishObjectReference {
                sha256,
                media_type,
                receipt,
                properties,
                ..
            } => {
                validate_sha256(sha256, "object sha256")?;
                if media_type.trim().is_empty()
                    || receipt.backend.trim().is_empty()
                    || receipt.key.trim().is_empty()
                {
                    return invalid(
                        "object media type, receipt backend, and key must not be empty",
                    );
                }
                validate_data_properties(properties)
            }
            Self::RetireData {
                model,
                target,
                effective_at,
                ..
            } => {
                if *model == DataLogicalModel::ReasoningClaim {
                    return invalid(
                        "reasoning claims retire through their bitemporal claim contract",
                    );
                }
                if *effective_at == 0 {
                    return invalid("data retirement effective_at must be greater than zero");
                }
                match (data_model_is_event(*model), target) {
                    (true, DataTarget::Event { cursor, .. }) if *cursor > 0 => {}
                    (false, DataTarget::Reference { .. }) => {}
                    (true, DataTarget::Event { .. }) => {
                        return invalid("event retirement cursor must be greater than zero");
                    }
                    (true, DataTarget::Reference { .. }) => {
                        return invalid("event models retire by authenticated event cursor");
                    }
                    (false, DataTarget::Event { .. }) => {
                        return invalid("non-event models retire by canonical reference");
                    }
                }
                Ok(())
            }
        }
    }
}

pub(crate) fn validate_data_window(valid_from: u64, valid_to: Option<u64>) -> Result<()> {
    if valid_from == 0 || valid_to.is_some_and(|end| end <= valid_from) {
        return invalid("data validity window must start above zero and end after its start");
    }
    Ok(())
}

pub(crate) fn validate_data_properties(properties: &DataProperties) -> Result<()> {
    if properties
        .keys()
        .any(|name| name.is_empty() || name.len() > MAX_ID_BYTES || name.as_bytes().contains(&0))
    {
        return invalid("data property names must be bounded, non-empty, and contain no NUL");
    }
    let bytes = serde_json::to_vec(properties).map_err(|error| ContractError(error.to_string()))?;
    if bytes.len() > MAX_QUERY_PARAMETER_BYTES {
        return invalid(format!(
            "data properties may encode at most {MAX_QUERY_PARAMETER_BYTES} bytes per object"
        ));
    }
    Ok(())
}

pub(crate) fn data_model_is_event(model: DataLogicalModel) -> bool {
    matches!(
        model,
        DataLogicalModel::Event
            | DataLogicalModel::ReasoningEvent
            | DataLogicalModel::LifecycleEvent
    )
}

pub(crate) fn validate_data_vector(value: &DataVectorValue) -> Result<usize> {
    let finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
    let dimensions = match value {
        DataVectorValue::Dense { values } => {
            if !finite(values) {
                return invalid("dense vector values must be finite");
            }
            values.len()
        }
        DataVectorValue::Sparse {
            dimensions,
            indices,
            values,
        } => {
            if indices.is_empty()
                || indices.len() != values.len()
                || indices.iter().any(|index| index >= dimensions)
                || indices.windows(2).any(|pair| pair[0] >= pair[1])
                || !finite(values)
            {
                return invalid("sparse vector indices and values are invalid");
            }
            *dimensions as usize
        }
        DataVectorValue::MultiDense {
            dimensions,
            vectors,
        } => {
            if vectors.is_empty()
                || vectors
                    .iter()
                    .any(|vector| vector.len() != *dimensions as usize || !finite(vector))
            {
                return invalid("multi-dense vector rows are invalid");
            }
            *dimensions as usize
        }
    };
    if dimensions == 0 || dimensions > MAX_VECTOR_DIMENSIONS {
        return invalid(format!(
            "vector dimensions must be in 1..={MAX_VECTOR_DIMENSIONS}"
        ));
    }
    Ok(dimensions)
}
