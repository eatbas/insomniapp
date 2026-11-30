//! Decisions behind the launch-at-startup setting, free of any OS or Tauri
//! call so every branch is covered on every host.
//!
//! [`plan_startup`] turns the stored preference into what the app should
//! register at launch, and [`reported_state`] turns the outcome of the OS calls
//! into the state the settings checkbox shows.

/// Whether the app launches at sign-in when the user has never chosen.
pub const DEFAULT_LAUNCH_AT_STARTUP: bool = true;

/// Name the app registers its login entry under.
///
/// Set explicitly rather than taken from the product name, so the Windows `Run`
/// value name and the macOS Launch Agent label are deterministic and
/// independent of disguise mode. `windows/hooks.nsh` deletes this exact value
/// name on uninstall, and a test in `run_key.rs` keeps the two in step.
///
/// Compiled only where a login entry uses it, and for tests, so targets
/// without launch at startup carry no unused constant.
#[cfg(any(test, target_os = "windows", target_os = "macos"))]
pub const AUTOSTART_ENTRY_NAME: &str = "insomniAPP";

/// What the app should do about launch at startup when it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartupPlan {
    /// The registration the OS should end up with.
    pub desired: bool,
    /// Whether `desired` is a default that must be persisted, because no
    /// preference was stored.
    pub persist_default: bool,
}

/// Plans the launch-time reconciliation from the `stored` preference.
///
/// A stored preference is authoritative and is applied as-is. With none — a
/// first launch, or a missing or unreadable value — the default applies and is
/// persisted, so later launches treat it as the user's choice.
pub fn plan_startup(stored: Option<bool>) -> StartupPlan {
    match stored {
        Some(desired) => StartupPlan {
            desired,
            persist_default: false,
        },
        None => StartupPlan {
            desired: DEFAULT_LAUNCH_AT_STARTUP,
            persist_default: true,
        },
    }
}

/// The result of trying to bring the OS registration in line with a desired
/// state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationOutcome {
    /// No OS call was made, as in debug builds.
    Skipped,
    /// The OS reported the registration state after the change attempt.
    Queried(bool),
    /// Querying the OS failed; `change_succeeded` records whether the preceding
    /// enable or disable call reported success.
    QueryFailed { change_succeeded: bool },
}

/// Classifies the OS calls made to apply a registration change.
///
/// `change_succeeded` is whether the enable or disable call reported success,
/// and `queried` is the state the follow-up query reported, or `None` if the
/// query failed.
pub fn registration_outcome(change_succeeded: bool, queried: Option<bool>) -> RegistrationOutcome {
    match queried {
        Some(actual) => RegistrationOutcome::Queried(actual),
        None => RegistrationOutcome::QueryFailed { change_succeeded },
    }
}

/// The registration state to show the user after trying to apply `desired`.
///
/// A queried state is the truth. Without one, a successful change is assumed to
/// have taken effect and a failed change is assumed to have left the opposite
/// state in place, so the checkbox never claims a registration that failed.
pub fn reported_state(desired: bool, outcome: RegistrationOutcome) -> bool {
    match outcome {
        RegistrationOutcome::Skipped => desired,
        RegistrationOutcome::Queried(actual) => actual,
        RegistrationOutcome::QueryFailed { change_succeeded } => {
            if change_succeeded {
                desired
            } else {
                !desired
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_at_startup_is_on_by_default() {
        // Checked at compile time: the brief makes "on" the product default.
        const { assert!(DEFAULT_LAUNCH_AT_STARTUP) };
    }

    #[test]
    fn a_stored_preference_is_applied_without_persisting() {
        for stored in [true, false] {
            assert_eq!(
                plan_startup(Some(stored)),
                StartupPlan {
                    desired: stored,
                    persist_default: false,
                }
            );
        }
    }

    #[test]
    fn no_stored_preference_applies_and_persists_the_default() {
        assert_eq!(
            plan_startup(None),
            StartupPlan {
                desired: DEFAULT_LAUNCH_AT_STARTUP,
                persist_default: true,
            }
        );
    }

    #[test]
    fn a_successful_query_is_classified_as_queried() {
        for change_succeeded in [true, false] {
            assert_eq!(
                registration_outcome(change_succeeded, Some(true)),
                RegistrationOutcome::Queried(true)
            );
            assert_eq!(
                registration_outcome(change_succeeded, Some(false)),
                RegistrationOutcome::Queried(false)
            );
        }
    }

    #[test]
    fn a_failed_query_keeps_whether_the_change_succeeded() {
        for change_succeeded in [true, false] {
            assert_eq!(
                registration_outcome(change_succeeded, None),
                RegistrationOutcome::QueryFailed { change_succeeded }
            );
        }
    }

    #[test]
    fn a_skipped_registration_reports_the_desired_state() {
        assert!(reported_state(true, RegistrationOutcome::Skipped));
        assert!(!reported_state(false, RegistrationOutcome::Skipped));
    }

    #[test]
    fn a_queried_registration_reports_the_actual_state() {
        for desired in [true, false] {
            assert!(reported_state(desired, RegistrationOutcome::Queried(true)));
            assert!(!reported_state(
                desired,
                RegistrationOutcome::Queried(false)
            ));
        }
    }

    #[test]
    fn a_failed_query_after_a_successful_change_reports_the_desired_state() {
        let outcome = RegistrationOutcome::QueryFailed {
            change_succeeded: true,
        };

        assert!(reported_state(true, outcome));
        assert!(!reported_state(false, outcome));
    }

    #[test]
    fn a_failed_query_after_a_failed_change_reports_the_opposite_state() {
        let outcome = RegistrationOutcome::QueryFailed {
            change_succeeded: false,
        };

        assert!(!reported_state(true, outcome));
        assert!(reported_state(false, outcome));
    }

    #[test]
    fn plans_and_outcomes_are_debug_for_diagnostics() {
        assert!(format!("{:?}", plan_startup(None)).contains("persist_default"));
        assert!(format!("{:?}", RegistrationOutcome::Skipped).contains("Skipped"));
    }
}
