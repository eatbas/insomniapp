//! The Windows login entry: a per-user `Run` registry value.
//!
//! Every registration, query and removal uses `HKEY_CURRENT_USER` only, also
//! from an elevated process, so the entry is always one the user's own opt-out
//! and the per-user uninstaller can remove. The layout and the command line
//! live in the covered [`super::run_key`]; this file holds only the registry
//! calls, which change the host's login items, so it is excluded from coverage:
//! see the coverage policy in `README.md`.

use windows_registry::{Type, CURRENT_USER};
use windows_result::{Error, WIN32_ERROR};

use super::policy::AUTOSTART_ENTRY_NAME;
use super::registration::LoginEntry;
use super::run_key::{
    run_command, startup_approved_allows, RUN_KEY, STARTUP_APPROVED_ENABLED, STARTUP_APPROVED_KEY,
};

/// `ERROR_FILE_NOT_FOUND`, which the registry returns for an absent key or
/// value.
const ERROR_FILE_NOT_FOUND: WIN32_ERROR = WIN32_ERROR(2);

/// The per-user `Run` value launching the running executable.
pub struct RunKeyEntry {
    /// The quoted command line registered as the value's data.
    command: String,
}

impl RunKeyEntry {
    /// Prepares the entry for the running executable.
    pub fn for_current_exe() -> Result<Self, String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("failed to resolve the executable path: {error}"))?;
        let executable = executable.to_str().ok_or_else(|| {
            format!(
                "executable path is not valid Unicode: {}",
                executable.display()
            )
        })?;

        Ok(Self {
            command: run_command(executable)?,
        })
    }
}

impl LoginEntry for RunKeyEntry {
    fn enable(&self) -> Result<(), String> {
        CURRENT_USER
            .create(RUN_KEY)
            .and_then(|key| key.set_string(AUTOSTART_ENTRY_NAME, &self.command))
            .map_err(describe)?;

        // An explicit opt-in overrides an earlier Task Manager disable. The key
        // exists only once Task Manager has been used, so a missing key needs
        // no approval.
        match CURRENT_USER.options().write().open(STARTUP_APPROVED_KEY) {
            Ok(key) => key
                .set_bytes(AUTOSTART_ENTRY_NAME, Type::Bytes, &STARTUP_APPROVED_ENABLED)
                .map_err(describe),
            Err(error) if is_not_found(&error) => Ok(()),
            Err(error) => Err(describe(error)),
        }
    }

    fn disable(&self) -> Result<(), String> {
        remove_entry_value(RUN_KEY)?;
        remove_entry_value(STARTUP_APPROVED_KEY)
    }

    fn is_enabled(&self) -> Result<bool, String> {
        if read_entry_value(RUN_KEY)?.is_none() {
            return Ok(false);
        }

        let approval = read_entry_value(STARTUP_APPROVED_KEY)?;

        Ok(startup_approved_allows(approval.as_deref()))
    }
}

/// Reads the entry's value under `HKCU\<path>`, or `None` when the key or the
/// value is absent.
fn read_entry_value(path: &str) -> Result<Option<Vec<u8>>, String> {
    match CURRENT_USER
        .open(path)
        .and_then(|key| key.get_value(AUTOSTART_ENTRY_NAME))
    {
        Ok(value) => Ok(Some(value.to_vec())),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(describe(error)),
    }
}

/// Deletes the entry's value under `HKCU\<path>`. An absent key or value is
/// already the desired state.
fn remove_entry_value(path: &str) -> Result<(), String> {
    let removal = CURRENT_USER
        .options()
        .write()
        .open(path)
        .and_then(|key| key.remove_value(AUTOSTART_ENTRY_NAME));

    match removal {
        Ok(()) => Ok(()),
        Err(error) if is_not_found(&error) => Ok(()),
        Err(error) => Err(describe(error)),
    }
}

/// Whether `error` reports an absent key or value.
fn is_not_found(error: &Error) -> bool {
    error.code() == ERROR_FILE_NOT_FOUND.to_hresult()
}

/// Renders a registry error with its code, for the stderr log.
fn describe(error: Error) -> String {
    format!("registry error {}: {}", error.code(), error.message())
}

#[cfg(test)]
mod tests {
    // Only the predicate comes from the parent: the codes below are spelt out
    // independently, so a wrong production constant fails these tests.
    use super::is_not_found;
    use windows_result::{Error, WIN32_ERROR};

    /// `ERROR_FILE_NOT_FOUND`, which the registry returns for an absent key or
    /// value.
    const MISSING_ENTRY: WIN32_ERROR = WIN32_ERROR(2);

    /// `ERROR_ACCESS_DENIED`, which the registry returns when the caller may
    /// not open or change a key.
    const ERROR_ACCESS_DENIED: WIN32_ERROR = WIN32_ERROR(5);

    /// Builds a registry-style error for `code` without touching the registry.
    ///
    /// `Error::from_hresult` carries no diagnostic information, exactly like
    /// the errors `windows-registry` returns, and unlike `Error::new` with a
    /// message it leaves the thread's COM error information untouched.
    fn synthetic_error(code: WIN32_ERROR) -> Error {
        Error::from_hresult(code.to_hresult())
    }

    #[test]
    fn a_missing_key_or_value_is_not_found() {
        assert!(is_not_found(&synthetic_error(MISSING_ENTRY)));
    }

    #[test]
    fn a_denied_access_is_not_mistaken_for_a_missing_entry() {
        assert!(!is_not_found(&synthetic_error(ERROR_ACCESS_DENIED)));
    }
}
