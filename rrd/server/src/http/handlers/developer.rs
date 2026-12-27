//! Developer features and what they gate.

use super::super::*;
use rrd_contract::{ListDeveloperFeatures, ReadProjectBranches, SetDeveloperFeature};

impl AppState {
    pub(in crate::http) fn list_developer_features(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ListDeveloperFeatures, _, _>(
            headers,
            body,
            now,
            RrdOperation::DeveloperFeatureUse,
            None,
            |envelope, session, token| {
                self.service
                    .list_developer_features(
                        session,
                        token,
                        &envelope.payload,
                        &envelope.context,
                        now,
                    )
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn set_developer_feature(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<SetDeveloperFeature, _, _>(
            headers,
            body,
            now,
            RrdOperation::DeveloperFeatureAdmin,
            None,
            |envelope, session, token| {
                self.service
                    .set_developer_feature(
                        session,
                        token,
                        &envelope.payload,
                        &envelope.context,
                        now,
                    )
                    .map_err(api_error)
            },
        )
    }

    pub(in crate::http) fn read_project_branches(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> HttpResponse {
        self.with_authenticated_envelope::<ReadProjectBranches, _, _>(
            headers,
            body,
            now,
            RrdOperation::DeveloperFeatureUse,
            None,
            |envelope, session, token| {
                self.service
                    .read_project_branches(
                        session,
                        token,
                        &envelope.payload,
                        &envelope.context,
                        now,
                    )
                    .map_err(api_error)
            },
        )
    }
}
