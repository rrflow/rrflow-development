//! Developer features and what they gate.

use super::*;
use rrd_contract::{
    DeveloperFeaturePage, DeveloperFeatureResult, ListDeveloperFeatures, ProjectBranches,
    ReadProjectBranches, SetDeveloperFeature,
};

impl RrdClient {
    pub async fn list_developer_features(
        &self,
        session: &Session,
        request: ListDeveloperFeatures,
        options: RequestOptions,
    ) -> Result<DeveloperFeaturePage> {
        self.session_call(
            Method::POST,
            "/v1/developer/features/list",
            session,
            request,
            options,
            false,
        )
        .await
    }

    pub async fn set_developer_feature(
        &self,
        session: &Session,
        request: SetDeveloperFeature,
        options: RequestOptions,
    ) -> Result<DeveloperFeatureResult> {
        self.session_call(
            Method::POST,
            "/v1/developer/features/set",
            session,
            request,
            options,
            true,
        )
        .await
    }

    pub async fn read_project_branches(
        &self,
        session: &Session,
        request: ReadProjectBranches,
        options: RequestOptions,
    ) -> Result<ProjectBranches> {
        self.session_call(
            Method::POST,
            "/v1/developer/project/branches/read",
            session,
            request,
            options,
            false,
        )
        .await
    }
}
