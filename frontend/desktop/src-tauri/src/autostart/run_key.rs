//! The Windows login entry's registry layout and command line, free of any
//! registry call so they are covered on every host.
//!
//! The entry is the string value [`AUTOSTART_ENTRY_NAME`] under
//! `HKCU\`[`RUN_KEY`]. It is always per-user: it is never written to `HKLM`,
//! even from an elevated process, so an ordinary opt-out and the per-user
//! uninstaller can always remove it. Task Manager records an entry the user
//! disabled under `HKCU\`[`STARTUP_APPROVED_KEY`], beside it.

#[cfg(test)]
use super::policy::AUTOSTART_ENTRY_NAME;

/// Per-user key, under `HKEY_CURRENT_USER`, whose values Windows runs at
/// sign-in.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Per-user key, under `HKEY_CURRENT_USER`, where Task Manager records whether
/// each `Run` value is enabled.
pub const STARTUP_APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// The `StartupApproved` value Task Manager writes for an enabled entry: an
/// even flag and a zero "disabled at" timestamp.
pub const STARTUP_APPROVED_ENABLED: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// The `Run` command line that launches `executable` with no arguments.
///
/// The path is quoted, so an installation directory containing spaces, such as
/// `C:\Program Files`, cannot be split into a different program and arguments
/// at sign-in. Windows file names cannot contain `"`, so a path that does is
/// rejected rather than quoted ambiguously.
pub fn run_command(executable: &str) -> Result<String, String> {
    if executable.contains('"') {
        return Err(format!(
            "executable path contains a quotation mark: {executable}"
        ));
    }

    Ok(format!("\"{executable}\""))
}

/// Whether Task Manager allows the entry, given its `StartupApproved` value.
///
/// A missing or empty value means Task Manager has never been used on the
/// entry, which leaves it enabled. Otherwise the low bit of the first byte is
/// the switch: Task Manager writes `02` or `06` for enabled and `03` or `07`
/// for disabled.
pub fn startup_approved_allows(value: Option<&[u8]>) -> bool {
    value
        .and_then(|bytes| bytes.first())
        .is_none_or(|flag| flag & 1 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The program a `Run` command line names, split the way Windows splits
    /// the program name: up to the closing quote when it starts with one, or
    /// up to the first space otherwise.
    fn program_of(command: &str) -> &str {
        match command.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or(rest),
            None => command.split(' ').next().unwrap_or(command),
        }
    }

    #[test]
    fn the_command_quotes_an_installation_path_containing_spaces() {
        let executable = r"C:\Users\Jo Smith\AppData\Local\insomniAPP\insomniAPP.exe";

        let command = run_command(executable).expect("a valid path must be accepted");

        assert_eq!(
            command,
            r#""C:\Users\Jo Smith\AppData\Local\insomniAPP\insomniAPP.exe""#
        );
        assert_eq!(program_of(&command), executable);
        // An unquoted path would name a different program at sign-in.
        assert_eq!(program_of(executable), r"C:\Users\Jo");
    }

    #[test]
    fn the_command_quotes_a_path_without_spaces_too() {
        assert_eq!(
            run_command(r"C:\insomniAPP\insomniAPP.exe"),
            Ok(r#""C:\insomniAPP\insomniAPP.exe""#.to_string())
        );
    }

    #[test]
    fn a_path_containing_a_quotation_mark_is_rejected() {
        let error = run_command(r#"C:\odd"name\insomniAPP.exe"#).expect_err("must be rejected");

        assert!(error.contains("quotation mark"), "{error}");
    }

    #[test]
    fn a_missing_or_empty_approval_allows_the_entry() {
        assert!(startup_approved_allows(None));
        assert!(startup_approved_allows(Some(&[])));
    }

    #[test]
    fn task_manager_enabled_flags_allow_the_entry() {
        assert!(startup_approved_allows(Some(&STARTUP_APPROVED_ENABLED)));
        assert!(startup_approved_allows(Some(&[0x06, 0, 0, 0])));
    }

    #[test]
    fn task_manager_disabled_flags_block_the_entry() {
        let disabled_with_timestamp = [
            0x03, 0, 0, 0, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x01,
        ];

        assert!(!startup_approved_allows(Some(&disabled_with_timestamp)));
        assert!(!startup_approved_allows(Some(&[0x07, 0, 0, 0])));
    }

    #[test]
    fn the_nsis_uninstall_hook_deletes_the_registered_entry_on_genuine_uninstall_only() {
        // The installer cannot call into Rust, so the hook repeats the keys and
        // the value name as literals. It must delete exactly the two values the
        // app writes, and only outside an update: the updater runs the old
        // uninstaller with `/UPDATE`, and deleting the entry then would leave an
        // opted-in installation unregistered until the new binary next starts.
        let hook = include_str!("../../windows/hooks.nsh");
        let lines: Vec<&str> = hook
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with(';'))
            .collect();

        let expected = [
            format!(r#"DeleteRegValue HKCU "{RUN_KEY}" "{AUTOSTART_ENTRY_NAME}""#),
            format!(r#"DeleteRegValue HKCU "{STARTUP_APPROVED_KEY}" "{AUTOSTART_ENTRY_NAME}""#),
        ];
        assert_eq!(
            lines,
            vec![
                "!macro NSIS_HOOK_POSTUNINSTALL",
                "${If} $UpdateMode <> 1",
                expected[0].as_str(),
                expected[1].as_str(),
                "${EndIf}",
                "!macroend",
            ],
            "{hook}"
        );
    }
}
