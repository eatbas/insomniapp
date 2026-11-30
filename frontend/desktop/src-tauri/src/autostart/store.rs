//! Persistence for the launch-at-startup preference.
//!
//! The preference is the `launchAtStartup` key of the shared settings document
//! owned by [`crate::settings_file`], beside the keep-awake nudge method. Once
//! stored it is authoritative: the adapter reconciles the OS registration to it
//! on every launch.

use std::path::Path;

use serde_json::json;

use crate::settings_file::{load_setting, save_setting};

/// Key, inside the shared settings document, holding the preference.
const LAUNCH_AT_STARTUP_KEY: &str = "launchAtStartup";

/// Loads the stored preference from `dir`.
///
/// A missing file, a missing key, and a non-boolean value all yield `None`,
/// which the policy treats as "never chosen".
pub fn load_launch_at_startup(dir: &Path) -> Option<bool> {
    load_setting(dir, LAUNCH_AT_STARTUP_KEY)
}

/// Stores the preference in `dir`, preserving every other setting and creating
/// the directory if needed.
pub fn save_launch_at_startup(dir: &Path, enabled: bool) -> Result<(), String> {
    save_setting(
        dir,
        LAUNCH_AT_STARTUP_KEY,
        json!(enabled),
        "launch-at-startup setting",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_file::SETTINGS_FILE;
    use std::fs;
    use tempfile::tempdir;

    fn seed(dir: &Path, content: &str) {
        fs::write(dir.join(SETTINGS_FILE), content).expect("seed settings file");
    }

    #[test]
    fn both_preferences_round_trip() {
        for enabled in [true, false] {
            let dir = tempdir().expect("temp dir");

            save_launch_at_startup(dir.path(), enabled).expect("save must succeed");

            assert_eq!(load_launch_at_startup(dir.path()), Some(enabled));
        }
    }

    #[test]
    fn a_missing_file_yields_none() {
        let dir = tempdir().expect("temp dir");

        assert_eq!(load_launch_at_startup(dir.path()), None);
    }

    #[test]
    fn a_non_boolean_value_yields_none() {
        for value in [r#""yes""#, "1", "null"] {
            let dir = tempdir().expect("temp dir");
            seed(dir.path(), &format!(r#"{{"launchAtStartup":{value}}}"#));

            assert_eq!(load_launch_at_startup(dir.path()), None, "value {value}");
        }
    }

    #[test]
    fn saving_preserves_an_existing_nudge_method() {
        let dir = tempdir().expect("temp dir");
        seed(dir.path(), r#"{"nudgeMethod":"f15"}"#);

        save_launch_at_startup(dir.path(), false).expect("save must succeed");

        let raw = fs::read_to_string(dir.path().join(SETTINGS_FILE)).expect("read settings");
        assert!(raw.contains(r#""nudgeMethod":"f15""#), "{raw}");
        assert_eq!(load_launch_at_startup(dir.path()), Some(false));
    }

    #[test]
    fn a_valid_preference_loads_beside_an_unknown_nudge_method() {
        let dir = tempdir().expect("temp dir");
        seed(
            dir.path(),
            r#"{"nudgeMethod":"f13","launchAtStartup":false}"#,
        );

        assert_eq!(load_launch_at_startup(dir.path()), Some(false));
    }

    #[test]
    fn the_persisted_key_uses_the_camel_case_wire_format() {
        let dir = tempdir().expect("temp dir");

        save_launch_at_startup(dir.path(), true).expect("save must succeed");

        let raw = fs::read_to_string(dir.path().join(SETTINGS_FILE)).expect("read settings");
        assert_eq!(raw, r#"{"launchAtStartup":true}"#);
    }
}
