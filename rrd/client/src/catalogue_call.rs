//! Generated carriage metadata with explicitly admitted semantic validators.
//!
//! Metadata alone does not make an operation callable. Each callable operation
//! supplies contract-owned input/output validation; it grants no engine authority.

use crate::error::{contract, decode};
use crate::operation::outcome;
use crate::{RequestOptions, Result, RrdClient, Session};
use hyper::StatusCode;
use serde::{de::DeserializeOwned, Serialize};

pub(crate) mod sealed {
    pub trait Sealed {}
}

/// Replaceable catalogue projection for a fixed-path authenticated POST.
pub trait OperationMetadata: sealed::Sealed {
    type Request: Serialize;
    type Response: DeserializeOwned;
    const OPERATION: &'static str;
    const PATH: &'static str;
    const MUTATION: bool;
}

/// A semantic validator must exist before generated metadata can be invoked.
///
/// Metadata for other operations is not callable through this API yet:
/// ```compile_fail
/// use rrd_client::{operations::TaskOpen, RequestOptions, RrdClient, Session};
/// async fn unavailable(client: &RrdClient, session: &Session,
///     request: rrd_contract::OpenTask, options: RequestOptions) {
///     client.call_operation::<TaskOpen>(session, request, options).await.unwrap();
/// }
/// ```
pub trait ValidatedOperation: OperationMetadata {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()>;
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()>;
}

impl ValidatedOperation for crate::operations::TaskEndpointPropose {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate_request_identity(request)
    }
}

impl ValidatedOperation for crate::operations::ColdHistoryRead {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate_request_identity(request)
    }
}

impl ValidatedOperation for crate::operations::TaskWorkerExecute {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate_request_identity(request)
    }
}

impl ValidatedOperation for crate::operations::TaskAssessmentExecute {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        if response.contract_version != rrd_contract::TASK_ASSESSMENT_VERSION
            || response.scope != request.scope
            || response.task_id != request.task_id
            || response.attempt_id != request.attempt_id
            || response.task_sha256 != request.expected_task_sha256
            || response.configuration_sha256 != request.expected_configuration_sha256
            || response.descriptor != request.descriptor
            || response.practice_identity != request.practice_identity
            || response.practice_sha256 != request.practice_sha256()?
            || response.source.entry_identity != request.source.entry_identity
            || response.source.content_sha256 != request.source.expected_content_sha256
        {
            return Err(rrd_contract::ContractError(
                "task assessment response identity differs from request".into(),
            ));
        }
        response.validate()
    }
}

impl ValidatedOperation for crate::operations::TaskAssessmentRead {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate()?;
        if response.assessment.as_ref().is_some_and(|assessment| {
            assessment.scope != request.scope
                || assessment.task_id != request.task_id
                || assessment.attempt_id != request.attempt_id
        }) {
            return Err(rrd_contract::ContractError(
                "task assessment read identity differs from request".into(),
            ));
        }
        Ok(())
    }
}
impl ValidatedOperation for crate::operations::ObservationPrepare {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate_prepare_identity(request)
    }
}
impl ValidatedOperation for crate::operations::ObservationDeliver {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate_delivery_identity(request)
    }
}
impl ValidatedOperation for crate::operations::ObservationRead {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate_request_identity(request)
    }
}

impl ValidatedOperation for crate::operations::TaskBudgetResume {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        request.validate_response(response)
    }
}

impl ValidatedOperation for crate::operations::FunctionCatalogueRead {
    fn validate_request(_: &Self::Request) -> rrd_contract::Result<()> {
        Ok(())
    }

    fn validate_response(_: &Self::Request, response: &Self::Response) -> rrd_contract::Result<()> {
        response.validate()
    }
}

impl ValidatedOperation for crate::operations::AccessApply {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    /// The stored access is the next revision.
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate()?;
        if !response.applied || response.access.revision != request.expected_revision + 1 {
            return Err(rrd_contract::ContractError(
                "the answer is not the next revision of the access that was asked about".into(),
            ));
        }
        Ok(())
    }
}

impl ValidatedOperation for crate::operations::AccessPreview {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    /// A preview is the next revision, not stored.
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate()?;
        if response.applied || response.access.revision != request.expected_revision + 1 {
            return Err(rrd_contract::ContractError(
                "the answer is not the next revision of the access that was asked about".into(),
            ));
        }
        Ok(())
    }
}

impl ValidatedOperation for crate::operations::SessionPermissionsRead {
    fn validate_request(_: &Self::Request) -> rrd_contract::Result<()> {
        Ok(())
    }

    fn validate_response(_: &Self::Request, response: &Self::Response) -> rrd_contract::Result<()> {
        response.validate()
    }
}

impl ValidatedOperation for crate::operations::AccessRead {
    fn validate_request(_: &Self::Request) -> rrd_contract::Result<()> {
        Ok(())
    }

    fn validate_response(_: &Self::Request, response: &Self::Response) -> rrd_contract::Result<()> {
        response.validate()
    }
}

impl ValidatedOperation for crate::operations::FunctionLineageRead {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate(request)
    }
}

impl ValidatedOperation for crate::operations::FunctionRuntimeRead {
    fn validate_request(_: &Self::Request) -> rrd_contract::Result<()> {
        Ok(())
    }

    fn validate_response(_: &Self::Request, response: &Self::Response) -> rrd_contract::Result<()> {
        response.validate()
    }
}

impl ValidatedOperation for crate::operations::FunctionCatalogueReplace {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    /// The engine answers with the catalogue it stored, which is the one sent.
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate()?;
        if response != &request.catalogue {
            return Err(rrd_contract::ContractError(
                "the stored function catalogue differs from the one sent".into(),
            ));
        }
        Ok(())
    }
}

impl ValidatedOperation for crate::operations::FunctionExecute {
    fn validate_request(request: &Self::Request) -> rrd_contract::Result<()> {
        request.validate()
    }

    /// The receipt must be sealed and be for the function that was asked.
    fn validate_response(
        request: &Self::Request,
        response: &Self::Response,
    ) -> rrd_contract::Result<()> {
        response.validate()?;
        if response.receipt.function_id != request.function_id {
            return Err(rrd_contract::ContractError(
                "the receipt is for another function".into(),
            ));
        }
        Ok(())
    }
}

impl RrdClient {
    /// Carry one validated operation through the current native session.
    ///
    /// Never retries after timeout or lost ACK. Read the engine-owned attempt
    /// before deciding any further effect; a proposal is not worker permission.
    pub async fn call_operation<O: ValidatedOperation>(
        &self,
        session: &Session,
        request: O::Request,
        options: RequestOptions,
    ) -> Result<O::Response> {
        O::validate_request(&request).map_err(contract)?;
        let expected = options.context();
        let envelope = self.envelope(&request, &options, O::MUTATION)?;
        let body = serde_json::to_vec(&envelope).map_err(decode)?;
        let authorization = format!("Bearer {}", session.token().as_str());
        let headers = [
            ("X-RRD-Session", session.session_id().as_str()),
            ("Authorization", authorization.as_str()),
        ];
        let response = self
            .send_operation(O::PATH, body, &headers, &expected)
            .await?;
        let response = outcome(StatusCode::OK, response, Some(&expected))?;
        O::validate_response(&request, &response).map_err(contract)?;
        Ok(response)
    }
}
