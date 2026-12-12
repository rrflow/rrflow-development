//! Signing in with a name and a password, and the limit on guessing one.

use super::super::*;

/// Wrong passwords a principal may get in a row before sign-in is held back.
const FREE_ATTEMPTS: u32 = 5;
/// How long sign-in is held back after the sixth wrong password; it doubles
/// with each further one.
const FIRST_HOLD_MS: u64 = 30_000;
/// The longest sign-in is ever held back.
const LONGEST_HOLD_MS: u64 = 15 * 60 * 1_000;

/// Wrong passwords in a row for one principal, in this process, and the
/// request whose password was just proven.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignInAttempts {
    failures: u32,
    held_until_unix_ms: u64,
    /// The request that proved the password and has not opened its session yet.
    proven_request: Option<String>,
}

impl SignInAttempts {
    /// How long sign-in is still held back at `now`, if it is.
    pub(in crate::engine) fn held_for_ms(&self, now: u64) -> Option<u64> {
        (now < self.held_until_unix_ms).then(|| self.held_until_unix_ms - now)
    }

    /// The attempts after one more wrong password at `now`.
    pub(in crate::engine) fn failed(&self, now: u64) -> Self {
        let failures = self.failures.saturating_add(1);
        let over = failures.saturating_sub(FREE_ATTEMPTS);
        let hold = if over == 0 {
            0
        } else {
            FIRST_HOLD_MS
                .saturating_mul(1_u64 << (over - 1).min(16))
                .min(LONGEST_HOLD_MS)
        };
        Self {
            failures,
            held_until_unix_ms: now.saturating_add(hold),
            proven_request: None,
        }
    }
}

impl RrdEngine {
    fn sign_in_attempts(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, BTreeMap<CanonicalId, SignInAttempts>>> {
        self.sign_in_attempts
            .lock()
            .map_err(|_| ServiceError::Runtime("sign-in attempts are unavailable".into()))
    }

    /// Checks the password a person typed, once, when their sign-in request
    /// is admitted. Guessing is limited for each principal: after five wrong
    /// passwords in a row, sign-in is refused without checking for a time
    /// that doubles, and a right password clears the count.
    pub(in crate::engine) fn prove_password(
        &self,
        principal_id: &CanonicalId,
        password: &str,
        request_id: &str,
        now: u64,
    ) -> Result<()> {
        let attempts = self
            .sign_in_attempts()?
            .get(principal_id)
            .cloned()
            .unwrap_or_default();
        if let Some(held) = attempts.held_for_ms(now) {
            return Err(ServiceError::SignInThrottled(format!(
                "too many wrong passwords; try again in {} seconds",
                held.div_ceil(1_000)
            )));
        }
        let proven = rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone())
            .authenticate_password(principal_id, password);
        let mut all = self.sign_in_attempts()?;
        match &proven {
            Ok(()) => {
                all.insert(
                    principal_id.clone(),
                    SignInAttempts {
                        proven_request: Some(request_id.to_owned()),
                        ..SignInAttempts::default()
                    },
                );
            }
            Err(rrflow_security::Error::Unauthenticated) => {
                all.insert(principal_id.clone(), attempts.failed(now));
            }
            Err(_) => {}
        }
        Ok(proven?)
    }

    /// Opens the session of a sign-in whose password this same request has
    /// just proven (`prove_password`, when the request was admitted). The
    /// proof is used once; without it this refuses. A password that is
    /// changed later ends the session.
    pub fn create_password_session(
        &self,
        principal_id: &CanonicalId,
        request: &CreateSession,
        idempotency_key: &CorrelationId,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SessionLease> {
        let proven = self
            .sign_in_attempts()?
            .get_mut(principal_id)
            .and_then(|attempts| attempts.proven_request.take());
        if proven.as_deref() != Some(request_id) {
            return Err(ServiceError::Unauthenticated);
        }
        let authorization =
            rrflow_security::SecurityRepository::new(&self.storage, self.instance.clone())
                .authorize_principal(
                    principal_id,
                    SecurityAction::SessionCreate,
                    &self.instance_resource(),
                    now,
                )?;
        self.create_session_bound(
            request,
            idempotency_key,
            Some(principal_id.clone()),
            Some(authorization.credential_revision),
            now,
            request_id,
            operation_id,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guessing_is_free_five_times_then_held_back_for_a_doubling_time() {
        let mut attempts = SignInAttempts::default();
        for _ in 0..FREE_ATTEMPTS {
            attempts = attempts.failed(1_000);
            assert_eq!(attempts.held_for_ms(1_000), None);
        }
        attempts = attempts.failed(1_000);
        assert_eq!(attempts.held_for_ms(1_000), Some(30_000));
        assert_eq!(attempts.held_for_ms(30_999), Some(1));
        assert_eq!(attempts.held_for_ms(31_000), None);
        attempts = attempts.failed(31_000);
        assert_eq!(attempts.held_for_ms(31_000), Some(60_000));
        for _ in 0..40 {
            attempts = attempts.failed(100_000);
        }
        assert_eq!(attempts.held_for_ms(100_000), Some(LONGEST_HOLD_MS));
    }
}
