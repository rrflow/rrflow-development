//! Calling a stored function from a query: `fn:name(argument)`.
//!
//! A query calls only a function that returns a value and does nothing else.
//! The call runs in the function's own sandbox under its own limits and
//! writes no receipt: the plan that made the call names the exact definition,
//! and the query's result is bound to that plan.

use super::super::*;
use super::execution::execute_definition;
use rrd_contract::FunctionValueShape;
use rrflow_core::{RuntimeValue, RuntimeValueType};

/// The function catalogue as it stood when the query was admitted.
pub(in crate::engine) struct QueryFunctions {
    catalogue: FunctionCatalogue,
}

impl QueryFunctions {
    pub(in crate::engine) fn new(catalogue: FunctionCatalogue) -> Self {
        Self { catalogue }
    }

    fn definition(&self, function: &str) -> rrflow_ql::Result<&FunctionDefinition> {
        CanonicalId::new(function)
            .ok()
            .and_then(|id| self.catalogue.functions.get(&id))
            .ok_or_else(|| {
                rrflow_ql::Error::Binding(format!(
                    "fn:{function} is not in the function catalogue"
                ))
            })
    }
}

fn failed(function: &str, error: impl std::fmt::Display) -> rrflow_ql::Error {
    rrflow_ql::Error::Execution(format!("fn:{function}: {error}"))
}

/// The value types a declared output shape can hold; none for a shape that
/// holds any value, which is then read as it comes.
fn shape_types(shape: &FunctionValueShape) -> Vec<RuntimeValueType> {
    match shape {
        FunctionValueShape::CanonicalValueV1 => Vec::new(),
        FunctionValueShape::Null => vec![RuntimeValueType::Null],
        FunctionValueShape::Boolean => vec![RuntimeValueType::Bool],
        FunctionValueShape::Integer => vec![RuntimeValueType::Integer],
        FunctionValueShape::Unsigned => vec![RuntimeValueType::Unsigned],
        FunctionValueShape::Decimal => vec![RuntimeValueType::Decimal],
        FunctionValueShape::String { .. } => vec![RuntimeValueType::String],
        FunctionValueShape::Digest => vec![RuntimeValueType::Digest],
        FunctionValueShape::List { .. } => vec![RuntimeValueType::List],
        FunctionValueShape::Object { .. } => vec![RuntimeValueType::Map],
    }
}

impl rrflow_ql::StoredFunctions for QueryFunctions {
    fn signature(&self, function: &str) -> rrflow_ql::Result<rrflow_ql::StoredFunctionSignature> {
        let definition = self.definition(function)?;
        if !definition.capabilities.is_empty() {
            return Err(rrflow_ql::Error::Binding(format!(
                "fn:{function} may do more than return a value ({:?}); a query calls only functions with no capability",
                definition.capabilities
            )));
        }
        Ok(rrflow_ql::StoredFunctionSignature {
            revision: definition.revision,
            definition_sha256: definition.sha256(),
            returns: shape_types(&definition.output_schema.shape),
        })
    }

    fn call(&self, function: &str, input: &RuntimeValue) -> rrflow_ql::Result<RuntimeValue> {
        let definition = self.definition(function)?;
        let artifact = self
            .catalogue
            .artifacts
            .get(definition.runtime.artifact_sha256())
            .ok_or_else(|| failed(function, "its artifact is missing"))?;
        super::runtime_profile::validate_runtime_identity(&definition.runtime)
            .map_err(|error| failed(function, error))?;
        let content = artifact
            .decoded_content()
            .map_err(|error| failed(function, error))?;
        let input = query_value(input).map_err(|error| failed(function, error))?;
        let executed = execute_definition(definition, &content, &input)
            .map_err(|error| failed(function, error))?;
        runtime_value(&executed.output).map_err(|error| failed(function, error))
    }
}
