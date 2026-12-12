//! What one principal may do: its own grants and those of every role it
//! holds, inherited roles included.

use super::*;

impl SecurityState {
    /// Every grant that applies to `principal_id`, its own first, then each
    /// role's in the order the roles are reached, with repeats removed. It
    /// does not say whether the principal can sign in now; `disabled` and the
    /// validity window decide that.
    pub fn effective_grants(&self, principal_id: &CanonicalId) -> Result<Vec<ResourceGrant>> {
        let principal = self
            .principals
            .get(principal_id)
            .ok_or(Error::PrincipalNotFound)?;
        let mut grants = principal.grants.iter().collect::<Vec<_>>();
        let mut visited = BTreeSet::new();
        for role in &principal.role_ids {
            collect_role_grants(self, role, &mut visited, &mut grants)?;
        }
        let mut seen = BTreeSet::new();
        let mut unique = Vec::with_capacity(grants.len());
        for grant in grants {
            let identity = serde_json::to_vec(grant).map_err(json_error)?;
            if seen.insert(identity) {
                unique.push(grant.clone());
            }
        }
        Ok(unique)
    }
}
