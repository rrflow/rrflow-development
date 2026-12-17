//! Endpoint descriptors for the function operations; `endpoint_catalogue` sorts the union.

use crate::*;

operations! {
    FunctionCatalogueRead = "function-catalogue-read",
        Post "/v1/functions/catalogue/read",
        SessionBearer,
        false,
        FunctionCatalogueRead,
        ListFunctionCatalogue => FunctionCatalogue,
        Read;
    FunctionCatalogueReplace = "function-catalogue-replace",
        Post "/v1/functions/catalogue/replace",
        SessionBearer,
        true,
        FunctionCatalogueWrite,
        ReplaceFunctionCatalogue => FunctionCatalogue,
        KeyedMutation;
    FunctionLineageRead = "function-lineage-read",
        Post "/v1/functions/lineage/read",
        SessionBearer,
        false,
        FunctionCatalogueRead,
        ReadFunctionLineage => FunctionLineage,
        Read;
    FunctionRuntimeRead = "function-runtime-read",
        Post "/v1/functions/runtimes/read",
        SessionBearer,
        false,
        FunctionCatalogueRead,
        ListFunctionRuntimes => FunctionRuntimeCatalogue,
        Read;
    FunctionExecute = "function-execute",
        Post "/v1/functions/execute",
        SessionBearer,
        true,
        FunctionExecute,
        ExecuteFunction => FunctionExecutionResult,
        KeyedMutation;
}
