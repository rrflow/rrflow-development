//! Password verifiers. They are kept in a record of their own, beside the
//! authority and never inside it, so nothing that reads or exports the
//! authority carries one. Both records change in one atomic step.

use super::*;
use rrd_contract::{PasswordAlgorithm, PasswordVerifier, MIN_PASSWORD_ITERATIONS};

pub const PASSWORD_BOOK_FORMAT: u16 = 1;

/// The verifier of every principal that has a password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordBook {
    pub format_version: u16,
    pub verifiers: BTreeMap<CanonicalId, PasswordVerifier>,
}

impl Default for PasswordBook {
    fn default() -> Self {
        Self {
            format_version: PASSWORD_BOOK_FORMAT,
            verifiers: BTreeMap::new(),
        }
    }
}

impl PasswordBook {
    /// Every verifier is well formed and belongs to a principal of `state`.
    pub fn validate(&self, state: &SecurityState) -> Result<()> {
        if self.format_version != PASSWORD_BOOK_FORMAT {
            return Err(Error::Invalid("unsupported password record".into()));
        }
        for (principal_id, verifier) in &self.verifiers {
            verifier
                .validate()
                .map_err(|error| Error::Invalid(error.to_string()))?;
            if !state.principals.contains_key(principal_id) {
                return Err(Error::Invalid(
                    "a password belongs to a principal that does not exist".into(),
                ));
            }
        }
        Ok(())
    }

    pub fn holds(&self, principal_id: &CanonicalId) -> bool {
        self.verifiers.contains_key(principal_id)
    }

    /// Drops the password of every principal `state` no longer holds.
    pub fn retain_known(&mut self, state: &SecurityState) {
        self.verifiers
            .retain(|principal_id, _| state.principals.contains_key(principal_id));
    }

    /// Whether `password` is the principal's. A principal with no password
    /// costs the same derivation as one with a password, so the time taken
    /// does not say which principals have one.
    pub fn verifies(&self, principal_id: &CanonicalId, password: &str) -> bool {
        match self.verifiers.get(principal_id) {
            Some(verifier) => verifier.verifies(password),
            None => {
                let _ = PasswordVerifier {
                    algorithm: PasswordAlgorithm::Pbkdf2HmacSha256,
                    iterations: MIN_PASSWORD_ITERATIONS,
                    salt: "00".repeat(16),
                    hash: "00".repeat(32),
                }
                .verifies(password);
                false
            }
        }
    }
}
