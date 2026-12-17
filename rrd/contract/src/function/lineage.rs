//! The last revision of a function or transaction binding, used or removed.

use super::*;

/// Asks where the next revision of each name begins.
///
/// A name that was removed from the catalogue keeps its history: the engine
/// accepts it again only as the revision after its last one. The catalogue no
/// longer says which that was, so a client reads it here before it writes one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadFunctionLineage {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub functions: BTreeSet<CanonicalId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub transaction_bindings: BTreeSet<CanonicalId>,
}

impl ReadFunctionLineage {
    pub fn validate(&self) -> Result<()> {
        if self.functions.is_empty() && self.transaction_bindings.is_empty() {
            return invalid("a function lineage read names at least one function or binding");
        }
        if self.functions.len() > MAX_FUNCTIONS_PER_CATALOGUE
            || self.transaction_bindings.len() > MAX_TRANSACTION_FUNCTION_BINDINGS_PER_CATALOGUE
        {
            return invalid("a function lineage read names more than one catalogue can hold");
        }
        Ok(())
    }
}

/// The last immutable revision of one name: what its successor follows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FunctionLineageHead {
    pub revision: u64,
    /// The digest a successor carries as its `predecessor_sha256`.
    pub sha256: String,
}

/// The last revision of every name asked for. A name that never was is absent,
/// and begins at revision one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FunctionLineage {
    /// The catalogue revision this was read at. A replacement that names it as
    /// `expected_revision` cannot meet another history.
    pub catalogue_revision: u64,
    pub functions: BTreeMap<CanonicalId, FunctionLineageHead>,
    pub transaction_bindings: BTreeMap<CanonicalId, FunctionLineageHead>,
}

impl FunctionLineage {
    /// Whether this answers `request`: nothing it did not ask for, and every
    /// head one a successor can follow.
    pub fn validate(&self, request: &ReadFunctionLineage) -> Result<()> {
        let asked = self
            .functions
            .keys()
            .all(|id| request.functions.contains(id))
            && self
                .transaction_bindings
                .keys()
                .all(|id| request.transaction_bindings.contains(id));
        if !asked {
            return invalid("a function lineage names what was not asked for");
        }
        for head in self
            .functions
            .values()
            .chain(self.transaction_bindings.values())
        {
            if head.revision == 0 || self.catalogue_revision == 0 {
                return invalid("a function lineage head has a revision that cannot be");
            }
            validate_sha256(&head.sha256, "function lineage head")?;
        }
        Ok(())
    }
}
