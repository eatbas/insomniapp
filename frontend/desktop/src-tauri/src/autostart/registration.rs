//! Driving a login entry through a registration change, independent of the OS.
//!
//! [`LoginEntry`] is the per-user login entry each supported OS offers: the
//! `Run` registry value on Windows and the Launch Agent on macOS. [`register`]
//! applies a desired state to one and queries the result. It receives the entry
//! as a `Result`, so failing to prepare it — for example, failing to resolve the
//! executable path — is logged and reported like any other failed registration
//! instead of stopping the app. Tests drive it with fakes, so every branch is
//! covered on every host.

/// A per-user entry that makes the OS launch the app at sign-in.
pub trait LoginEntry {
    /// Creates or rewrites the entry so it launches this executable.
    fn enable(&self) -> Result<(), String>;

    /// Removes the entry. Removing an entry that does not exist succeeds.
    fn disable(&self) -> Result<(), String>;

    /// Whether the entry exists, launches this app, and is not blocked by the
    /// OS's own startup controls where those can be read.
    fn is_enabled(&self) -> Result<bool, String>;
}

/// Enables or disables `entry` to match `desired`, then queries the OS for the
/// result.
///
/// Returns whether the change succeeded and the queried state, or `None` when
/// the query failed. An entry that could not be prepared makes no OS call and
/// reports a failed change with no queried state. Every failure is logged.
pub fn register<E: LoginEntry>(entry: Result<E, String>, desired: bool) -> (bool, Option<bool>) {
    let entry = match entry {
        Ok(entry) => entry,
        Err(error) => {
            eprintln!("insomniAPP: failed to prepare launch at startup: {error}");
            return (false, None);
        }
    };

    let (change, action) = if desired {
        (entry.enable(), "enable")
    } else {
        (entry.disable(), "disable")
    };
    let change_succeeded = match change {
        Ok(()) => true,
        Err(error) => {
            eprintln!("insomniAPP: failed to {action} launch at startup: {error}");
            false
        }
    };

    let queried = entry
        .is_enabled()
        .inspect_err(|error| eprintln!("insomniAPP: failed to query launch at startup: {error}"))
        .ok();

    (change_succeeded, queried)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::autostart::policy::{registration_outcome, reported_state};
    use std::cell::RefCell;

    /// A login entry with scripted results that records the calls made to it.
    struct FakeEntry {
        change: Result<(), String>,
        query: Result<bool, String>,
        calls: RefCell<Vec<&'static str>>,
    }

    impl FakeEntry {
        fn new(change: Result<(), String>, query: Result<bool, String>) -> Self {
            Self {
                change,
                query,
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl LoginEntry for &FakeEntry {
        fn enable(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("enable");
            self.change.clone()
        }

        fn disable(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("disable");
            self.change.clone()
        }

        fn is_enabled(&self) -> Result<bool, String> {
            self.calls.borrow_mut().push("is_enabled");
            self.query.clone()
        }
    }

    #[test]
    fn enabling_changes_then_queries_the_entry() {
        let entry = FakeEntry::new(Ok(()), Ok(true));

        assert_eq!(register(Ok(&entry), true), (true, Some(true)));
        assert_eq!(*entry.calls.borrow(), vec!["enable", "is_enabled"]);
    }

    #[test]
    fn disabling_changes_then_queries_the_entry() {
        let entry = FakeEntry::new(Ok(()), Ok(false));

        assert_eq!(register(Ok(&entry), false), (true, Some(false)));
        assert_eq!(*entry.calls.borrow(), vec!["disable", "is_enabled"]);
    }

    #[test]
    fn a_failed_change_is_reported_and_the_entry_is_still_queried() {
        for desired in [true, false] {
            let entry = FakeEntry::new(Err("access denied".to_string()), Ok(!desired));

            assert_eq!(register(Ok(&entry), desired), (false, Some(!desired)));
            assert_eq!(entry.calls.borrow().len(), 2);
        }
    }

    #[test]
    fn a_failed_query_yields_no_queried_state() {
        let entry = FakeEntry::new(Ok(()), Err("key unreadable".to_string()));

        assert_eq!(register(Ok(&entry), true), (true, None));
    }

    #[test]
    fn an_entry_that_could_not_be_prepared_is_reported_without_an_os_call() {
        let unprepared: Result<&FakeEntry, String> =
            Err("failed to resolve the executable path".to_string());

        let (change_succeeded, queried) = register(unprepared, true);

        assert_eq!((change_succeeded, queried), (false, None));
        // The app keeps running and the checkbox shows the registration as
        // off, rather than claiming one that was never attempted.
        assert!(!reported_state(
            true,
            registration_outcome(change_succeeded, queried)
        ));
    }
}
