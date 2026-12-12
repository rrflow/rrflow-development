//! Endpoint descriptors for the access operations; `endpoint_catalogue` sorts the union.

use crate::*;

operations! {
    AccessApply = "access-apply",
        Post "/v1/access/apply",
        SessionBearer,
        true,
        SecurityAdmin,
        ChangeAccess => AccessChangeResult,
        KeyedMutation;
    AccessPreview = "access-preview",
        Post "/v1/access/preview",
        SessionBearer,
        false,
        SecurityAdmin,
        ChangeAccess => AccessChangeResult,
        Read;
    AccessRead = "access-read",
        Post "/v1/access/read",
        SessionBearer,
        false,
        SecurityRead,
        ReadAccess => AccessSnapshot,
        Read;
    SessionPermissionsRead = "session-permissions-read",
        Post "/v1/session/permissions/read",
        SessionBearer,
        false,
        SessionCreate,
        ReadSessionPermissions => SessionPermissions,
        Read;
}
