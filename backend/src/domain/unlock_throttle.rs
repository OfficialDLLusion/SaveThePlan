// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Exponential back-off for failed App Password verifications.
//! The first consecutive failures are free; every further failure blocks new verifications for
//! 1 s, 2 s, 4 s and so on, capped at 60 s. A successful verification resets the back-off.
//! Nothing here reads a clock on its own: callers pass the current `Instant` or a clock function,
//! which keeps the back-off rules and the locking around a verification unit testable.

use crate::error::AppError;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

pub const FREE_FAILED_ATTEMPTS: u32 = 3;
pub const MAX_BACKOFF_SECS: u64 = 60;

#[derive(Debug, Clone, Default)]
pub struct UnlockThrottle {
    consecutive_failures: u32,
    blocked_until: Option<Instant>,
}

impl UnlockThrottle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    /* Remaining wait before the next verification may run, or None while attempts are allowed */
    pub fn remaining_wait(&self, now: Instant) -> Option<Duration> {
        self.blocked_until
            .and_then(|until| until.checked_duration_since(now))
            .filter(|wait| !wait.is_zero())
    }

    /* Records a wrong password at `now` and returns the delay this failure started, if any */
    pub fn record_failure(&mut self, now: Instant) -> Option<Duration> {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        let delay = backoff_delay_after_failures(self.consecutive_failures);
        self.blocked_until = delay.and_then(|wait| now.checked_add(wait));
        delay
    }

    pub fn record_success(&mut self) {
        self.consecutive_failures = 0;
        self.blocked_until = None;
    }
}

pub fn backoff_delay_after_failures(consecutive_failures: u32) -> Option<Duration> {
    if consecutive_failures <= FREE_FAILED_ATTEMPTS {
        return None;
    }
    let doublings = consecutive_failures - FREE_FAILED_ATTEMPTS - 1;
    let secs = 1u64
        .checked_shl(doublings)
        .unwrap_or(u64::MAX)
        .min(MAX_BACKOFF_SECS);
    Some(Duration::from_secs(secs))
}

/* User facing refusal while the back-off runs, with the wait rounded up to whole seconds */
pub fn retry_after_message(wait: Duration) -> String {
    let mut secs = wait.as_secs();
    if wait.subsec_nanos() > 0 {
        secs += 1;
    }
    let secs = secs.max(1);
    let unit = if secs == 1 { "second" } else { "seconds" };
    format!("Too many failed attempts. Try again in {secs} {unit}.")
}

/// Runs one password verification under the back-off and records its outcome.
/// While a back-off runs, `verify` is not called at all, so no Argon2 work happens.
/// The throttle mutex stays locked across check, verification, and record: concurrent attempts
/// are serialized and each one sees the back-off started by the attempt before it.
/// Lock order: the throttle mutex is a leaf lock. `verify` must not acquire any other lock, so
/// callers read the stored password hash (under the session mutex) before calling this.
/// A verification error, such as a malformed stored hash, is passed on and not counted.
pub fn verify_with_backoff<C, F>(
    throttle: &Mutex<UnlockThrottle>,
    now: C,
    verify: F,
) -> Result<bool, AppError>
where
    C: Fn() -> Instant,
    F: FnOnce() -> Result<bool, AppError>,
{
    let mut guard = throttle.lock();
    if let Some(wait) = guard.remaining_wait(now()) {
        return Err(AppError::Security(retry_after_message(wait)));
    }
    let matches = verify()?;
    if matches {
        guard.record_success();
    } else {
        guard.record_failure(now());
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Barrier;
    use std::thread;

    #[test]
    fn first_three_failures_start_no_delay() {
        let start = Instant::now();
        let mut throttle = UnlockThrottle::new();
        for _ in 0..FREE_FAILED_ATTEMPTS {
            assert_eq!(throttle.record_failure(start), None);
            assert_eq!(throttle.remaining_wait(start), None);
        }
        assert_eq!(throttle.consecutive_failures(), 3);
    }

    #[test]
    fn delays_double_from_one_second_and_cap_at_sixty_seconds() {
        let start = Instant::now();
        let mut throttle = UnlockThrottle::new();
        let observed: Vec<Option<u64>> = (0..12)
            .map(|_| throttle.record_failure(start).map(|wait| wait.as_secs()))
            .collect();
        assert_eq!(
            observed,
            vec![
                None,
                None,
                None,
                Some(1),
                Some(2),
                Some(4),
                Some(8),
                Some(16),
                Some(32),
                Some(60),
                Some(60),
                Some(60),
            ]
        );
        assert_eq!(
            backoff_delay_after_failures(70),
            Some(Duration::from_secs(60))
        );
        assert_eq!(
            backoff_delay_after_failures(u32::MAX),
            Some(Duration::from_secs(60))
        );
    }

    #[test]
    fn blocks_verifications_until_the_delay_has_passed() {
        let start = Instant::now();
        let mut throttle = UnlockThrottle::new();
        for _ in 0..4 {
            throttle.record_failure(start);
        }
        assert_eq!(throttle.remaining_wait(start), Some(Duration::from_secs(1)));
        assert_eq!(
            throttle.remaining_wait(start + Duration::from_millis(400)),
            Some(Duration::from_millis(600))
        );
        assert_eq!(
            throttle.remaining_wait(start + Duration::from_secs(1)),
            None
        );
        assert_eq!(
            throttle.remaining_wait(start + Duration::from_secs(9)),
            None
        );

        /* The next failure blocks from its own point in time */
        let later = start + Duration::from_secs(9);
        assert_eq!(throttle.record_failure(later), Some(Duration::from_secs(2)));
        assert_eq!(
            throttle.remaining_wait(later + Duration::from_secs(1)),
            Some(Duration::from_secs(1))
        );
        assert_eq!(
            throttle.remaining_wait(later + Duration::from_secs(2)),
            None
        );
    }

    #[test]
    fn success_resets_failures_and_running_delay() {
        let start = Instant::now();
        let mut throttle = UnlockThrottle::new();
        for _ in 0..6 {
            throttle.record_failure(start);
        }
        assert!(throttle.remaining_wait(start).is_some());

        throttle.record_success();
        assert_eq!(throttle.consecutive_failures(), 0);
        assert_eq!(throttle.remaining_wait(start), None);

        for _ in 0..FREE_FAILED_ATTEMPTS {
            assert_eq!(throttle.record_failure(start), None);
        }
        assert_eq!(throttle.record_failure(start), Some(Duration::from_secs(1)));
    }

    #[test]
    fn retry_message_rounds_up_to_whole_seconds() {
        assert_eq!(
            retry_after_message(Duration::from_millis(1)),
            "Too many failed attempts. Try again in 1 second."
        );
        assert_eq!(
            retry_after_message(Duration::from_millis(1500)),
            "Too many failed attempts. Try again in 2 seconds."
        );
        assert_eq!(
            retry_after_message(Duration::from_secs(60)),
            "Too many failed attempts. Try again in 60 seconds."
        );
    }

    fn security_text(result: Result<bool, AppError>) -> String {
        match result {
            Err(AppError::Security(text)) => text,
            other => panic!("expected a security refusal, got {other:?}"),
        }
    }

    #[test]
    fn blocked_attempts_never_run_the_verification() {
        let start = Instant::now();
        let clock = Cell::new(start);
        let throttle = Mutex::new(UnlockThrottle::new());
        let runs = Cell::new(0u32);
        let wrong = || {
            runs.set(runs.get() + 1);
            Ok(false)
        };

        for _ in 0..=FREE_FAILED_ATTEMPTS {
            assert!(!verify_with_backoff(&throttle, || clock.get(), wrong).unwrap());
        }
        assert_eq!(runs.get(), 4);

        /* Even the right password is refused unverified while the back-off runs */
        let right_runs = Cell::new(0u32);
        let right = || {
            right_runs.set(right_runs.get() + 1);
            Ok(true)
        };
        assert_eq!(
            security_text(verify_with_backoff(&throttle, || clock.get(), right)),
            "Too many failed attempts. Try again in 1 second."
        );
        clock.set(start + Duration::from_millis(250));
        assert_eq!(
            security_text(verify_with_backoff(&throttle, || clock.get(), wrong)),
            "Too many failed attempts. Try again in 1 second."
        );
        assert_eq!(runs.get(), 4);
        assert_eq!(right_runs.get(), 0);

        /* Refused attempts do not extend the back-off; the next wrong one doubles it */
        clock.set(start + Duration::from_secs(1));
        assert!(!verify_with_backoff(&throttle, || clock.get(), wrong).unwrap());
        assert_eq!(runs.get(), 5);
        assert_eq!(
            security_text(verify_with_backoff(&throttle, || clock.get(), right)),
            "Too many failed attempts. Try again in 2 seconds."
        );

        /* Once the wait is over the right password works and resets the back-off */
        clock.set(start + Duration::from_secs(3));
        assert!(verify_with_backoff(&throttle, || clock.get(), right).unwrap());
        assert_eq!(right_runs.get(), 1);
        assert_eq!(throttle.lock().consecutive_failures(), 0);
        for _ in 0..FREE_FAILED_ATTEMPTS {
            assert!(!verify_with_backoff(&throttle, || clock.get(), wrong).unwrap());
        }
        assert!(throttle.lock().remaining_wait(clock.get()).is_none());
    }

    #[test]
    fn verification_errors_pass_through_without_counting() {
        let start = Instant::now();
        let throttle = Mutex::new(UnlockThrottle::new());
        for _ in 0..10 {
            let outcome = verify_with_backoff(
                &throttle,
                || start,
                || {
                    Err(AppError::Security(
                        "Stored password digest is malformed".to_string(),
                    ))
                },
            );
            assert_eq!(
                security_text(outcome),
                "Stored password digest is malformed"
            );
        }
        assert_eq!(throttle.lock().consecutive_failures(), 0);
        assert!(throttle.lock().remaining_wait(start).is_none());
    }

    #[test]
    fn concurrent_wrong_attempts_are_serialized_and_cannot_skip_the_back_off() {
        const ATTEMPTS: usize = 16;
        let frozen = Instant::now();
        let throttle = Mutex::new(UnlockThrottle::new());
        let barrier = Barrier::new(ATTEMPTS);
        let verifications = AtomicUsize::new(0);
        let in_flight = AtomicUsize::new(0);
        let max_in_flight = AtomicUsize::new(0);
        let refused = AtomicUsize::new(0);

        thread::scope(|scope| {
            for _ in 0..ATTEMPTS {
                scope.spawn(|| {
                    barrier.wait();
                    let outcome = verify_with_backoff(
                        &throttle,
                        || frozen,
                        || {
                            let running = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                            max_in_flight.fetch_max(running, Ordering::SeqCst);
                            verifications.fetch_add(1, Ordering::SeqCst);
                            /* Stands in for the Argon2 work and widens the race window */
                            thread::sleep(Duration::from_millis(20));
                            in_flight.fetch_sub(1, Ordering::SeqCst);
                            Ok(false)
                        },
                    );
                    match outcome {
                        Ok(false) => {}
                        Err(AppError::Security(text)) => {
                            assert!(text.starts_with("Too many failed attempts."));
                            refused.fetch_add(1, Ordering::SeqCst);
                        }
                        other => panic!("unexpected outcome {other:?}"),
                    }
                });
            }
        });

        /* The clock never moves: only the free attempts and the one starting the back-off run */
        /* They run one at a time, and every later attempt is refused without verification */
        let allowed = FREE_FAILED_ATTEMPTS as usize + 1;
        assert_eq!(verifications.load(Ordering::SeqCst), allowed);
        assert_eq!(max_in_flight.load(Ordering::SeqCst), 1);
        assert_eq!(refused.load(Ordering::SeqCst), ATTEMPTS - allowed);
        assert_eq!(
            throttle.lock().consecutive_failures(),
            FREE_FAILED_ATTEMPTS + 1
        );
    }

    #[test]
    fn app_state_keeps_one_back_off_for_every_password_check() {
        let sandbox = std::env::temp_dir().join(format!(
            "stp_unlock_backoff_{}",
            uuid::Uuid::new_v4().simple()
        ));
        let state =
            crate::state::AppState::initialize_with_config_dir(sandbox.join("AppConfig"), false)
                .unwrap();

        /* Unlock, change, and remove all verify through this one AppState back-off */
        for _ in 0..=FREE_FAILED_ATTEMPTS {
            assert!(!state.verify_password_with_backoff(|| Ok(false)).unwrap());
        }
        let verified = Cell::new(false);
        let refusal = state
            .verify_password_with_backoff(|| {
                verified.set(true);
                Ok(true)
            })
            .unwrap_err();
        assert!(!verified.get());
        assert!(matches!(refusal, AppError::Security(_)));
        assert_eq!(
            refusal.to_string(),
            "Window security error: Too many failed attempts. Try again in 1 second."
        );
        assert_eq!(
            state.0.unlock_throttle.lock().consecutive_failures(),
            FREE_FAILED_ATTEMPTS + 1
        );

        drop(state);
        let _ = std::fs::remove_dir_all(&sandbox);
    }
}
