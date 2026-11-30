//! Persistence for the keep-awake settings that must survive a restart.
//!
//! Only the nudge method is persisted. The two intervals are conveniences whose
//! defaults are harmless, but the `F15` fallback exists for sessions that
//! discard the pointer nudge, and silently reverting those users to the default
//! on every launch would leave them unprotected with no visible error.
//!
//! The method is the `nudgeMethod` key of the settings document owned by
//! [`crate::settings_file`], which it shares with the launch-at-startup
//! preference. Saving it preserves that other key.

use std::path::Path;

use serde_json::json;

use crate::settings_file::{load_setting, save_setting};
use crate::state::NudgeMethod;

/// Key, inside the shared settings document, holding the nudge method.
const NUDGE_METHOD_KEY: &str = "nudgeMethod";

/// Loads the persisted nudge method from `dir`.
///
/// A missing or malformed document, a missing key, and an unrecognised method
/// all yield `None`, so a corrupt state file degrades to the default nudge
/// rather than failing startup.
pub fn load_nudge_method(dir: &Path) -> Option<NudgeMethod> {
    load_setting(dir, NUDGE_METHOD_KEY)
}

/// Writes the nudge method to `dir`, preserving every other setting and
/// creating the directory if needed.
pub fn save_nudge_method(dir: &Path, method: NudgeMethod) -> Result<(), String> {
    save_setting(dir, NUDGE_METHOD_KEY, json!(method), "keep-awake settings")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_file::SETTINGS_FILE;
    use std::fs;
    use tempfile::tempdir;

    /// Loads the nudge method from a settings document holding `content`.
    fn load_from(content: &str) -> Option<NudgeMethod> {
        let dir = tempdir().expect("temp dir");
        fs::write(dir.path().join(SETTINGS_FILE), content).expect("seed settings file");

        load_nudge_method(dir.path())
    }

    #[test]
    fn a_saved_method_loads_back() {
        let dir = tempdir().expect("temp dir");

        save_nudge_method(dir.path(), NudgeMethod::F15).expect("save must succeed");

        assert_eq!(load_nudge_method(dir.path()), Some(NudgeMethod::F15));
    }

    #[test]
    fn the_default_method_round_trips_too() {
        let dir = tempdir().expect("temp dir");

        save_nudge_method(dir.path(), NudgeMethod::MouseNudge).expect("save must succeed");

        assert_eq!(load_nudge_method(dir.path()), Some(NudgeMethod::MouseNudge));
    }

    #[test]
    fn the_persisted_document_uses_the_camel_case_wire_format() {
        let dir = tempdir().expect("temp dir");

        save_nudge_method(dir.path(), NudgeMethod::F15).expect("save must succeed");

        let raw = fs::read_to_string(dir.path().join(SETTINGS_FILE)).expect("read settings");
        assert_eq!(raw, r#"{"nudgeMethod":"f15"}"#);
    }

    #[test]
    fn saving_the_nudge_method_preserves_launch_at_startup() {
        let dir = tempdir().expect("temp dir");
        fs::write(
            dir.path().join(SETTINGS_FILE),
            r#"{"launchAtStartup":false}"#,
        )
        .expect("seed settings file");

        save_nudge_method(dir.path(), NudgeMethod::F15).expect("save must succeed");

        let raw = fs::read_to_string(dir.path().join(SETTINGS_FILE)).expect("read settings");
        assert!(raw.contains(r#""launchAtStartup":false"#), "{raw}");
        assert_eq!(load_nudge_method(dir.path()), Some(NudgeMethod::F15));
    }

    #[test]
    fn a_valid_nudge_method_loads_beside_a_malformed_launch_at_startup() {
        assert_eq!(
            load_from(r#"{"nudgeMethod":"f15","launchAtStartup":"yes"}"#),
            Some(NudgeMethod::F15)
        );
    }

    #[test]
    fn saving_creates_missing_parent_directories() {
        let dir = tempdir().expect("temp dir");
        let nested = dir.path().join("a").join("b");

        save_nudge_method(&nested, NudgeMethod::F15).expect("save must create the directory");

        assert_eq!(load_nudge_method(&nested), Some(NudgeMethod::F15));
    }

    #[test]
    fn loading_from_a_directory_without_a_settings_file_yields_none() {
        let dir = tempdir().expect("temp dir");

        assert_eq!(load_nudge_method(dir.path()), None);
    }

    #[test]
    fn a_malformed_document_yields_none() {
        assert_eq!(load_from("{ not json"), None);
    }

    #[test]
    fn a_document_without_the_key_yields_none() {
        assert_eq!(load_from(r#"{"other":1}"#), None);
    }

    #[test]
    fn an_unrecognised_method_yields_none() {
        // A settings file written by a future version must not crash this one.
        assert_eq!(load_from(r#"{"nudgeMethod":"f13"}"#), None);
    }

    #[test]
    fn saving_over_an_unreadable_document_reports_the_path() {
        let dir = tempdir().expect("temp dir");
        // A directory occupying the settings file's path exists but cannot be
        // read, so the save must refuse to replace it.
        fs::create_dir(dir.path().join(SETTINGS_FILE)).expect("create blocking directory");

        let error = save_nudge_method(dir.path(), NudgeMethod::F15).expect_err("save must fail");

        assert!(
            error.contains("failed to read keep-awake settings from"),
            "{error}"
        );
        assert!(error.contains(SETTINGS_FILE), "{error}");
    }

    #[test]
    fn saving_reports_the_directory_when_it_cannot_be_created() {
        let dir = tempdir().expect("temp dir");
        let blocking_file = dir.path().join("blocking");
        fs::write(&blocking_file, "not a directory").expect("write blocking file");

        // `create_dir_all` cannot create a directory beneath a regular file.
        let error = save_nudge_method(&blocking_file.join("nested"), NudgeMethod::F15)
            .expect_err("directory creation must fail");

        assert!(error.contains("failed to create app data directory"));
    }
}
