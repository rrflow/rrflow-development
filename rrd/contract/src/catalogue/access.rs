//! Endpoint descriptors for the access operations; `endpoint_catalogue` sorts the union.

use crate::*;

operations! {
    AccessRead = "access-read",
        Post "/v1/access/read",
        SessionBearer,
        false,
        SecurityRead,
        ReadAccess => AccessSnapshot,
        Read;
}
