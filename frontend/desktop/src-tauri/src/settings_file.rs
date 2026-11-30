//! The settings document shared by every persisted app setting.
//!
//! Several independent settings — the keep-awake nudge method and the
//! launch-at-startup preference — live as separate top-level keys of one JSON
//! object. This module owns that document: it parses each key on its own, so a
//! malformed value under one key never hides a valid value under another, and
//! it merges a saved key into the existing object, so saving one setting never
//! drops the others. The file I/O itself is delegated to `crate::persist`.
//!
//! Loading is lenient, so a missing, unreadable or malformed document degrades
//! each setting to its default. Saving is not: a document that exists but
//! cannot be read is never overwritten, because merging into it would discard
//! every other setting it holds.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::persist::{read_existing_state_file, read_state_file, write_state_file};

/// File name, inside the app's local data directory, holding the settings.
///
/// The `keepawake_` prefix predates the other settings sharing this document.
/// It is kept so an existing installation's file is still found after an
/// upgrade.
pub const SETTINGS_FILE: &str = "keepawake_settings.json";

/// Reads `key` from the settings document `content`.
///
/// Malformed JSON, a missing key, and a value of the wrong shape all yield
/// `None`, so a corrupt entry degrades to that setting's default rather than
/// failing startup. Each key is parsed independently of the others.
pub fn parse_setting<T: DeserializeOwned>(content: &str, key: &str) -> Option<T> {
    let document = serde_json::from_str::<Value>(content).ok()?;

    serde_json::from_value(document.get(key)?.clone()).ok()
}

/// Inserts or replaces `key` in the `existing` settings document and renders
/// the result.
///
/// Every other key is preserved. Missing, malformed, or non-object content
/// cannot be merged into, so it is replaced by a fresh object holding only
/// `key`. Serialising a `Value` cannot fail.
pub fn merge_setting(existing: Option<&str>, key: &str, value: Value) -> String {
    let mut document = existing
        .and_then(|content| serde_json::from_str::<Map<String, Value>>(content).ok())
        .unwrap_or_default();

    document.insert(key.to_owned(), value);

    Value::Object(document).to_string()
}

/// Loads `key` from the settings document in `dir`.
pub fn load_setting<T: DeserializeOwned>(dir: &Path, key: &str) -> Option<T> {
    parse_setting(&read_state_file(dir, SETTINGS_FILE)?, key)
}

/// Writes `key` into the settings document in `dir`, preserving every other
/// key and creating the directory if needed.
///
/// A document that exists but cannot be read is left untouched and reported as
/// an error. Content that is read but malformed is replaced, as in
/// [`merge_setting`]. The merged document replaces the file atomically, so a
/// failed write never leaves a truncated document behind.
///
/// The read-merge-write sequence is not locked: every caller runs on the main
/// thread, either in `.setup` or in a synchronous Tauri command, so saves never
/// interleave.
///
/// `description` names the setting in the error message, as in
/// [`write_state_file`].
pub fn save_setting(dir: &Path, key: &str, value: Value, description: &str) -> Result<(), String> {
    let existing = read_existing_state_file(dir, SETTINGS_FILE, description)?;
    let merged = merge_setting(existing.as_deref(), key, value);

    write_state_file(dir, SETTINGS_FILE, &merged, description)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use tempfile::tempdir;

    const KEY: &str = "exampleKey";
    const OTHER_KEY: &str = "otherKey";
    const DESCRIPTION: &str = "example setting";

    fn read_raw(dir: &Path) -> String {
        fs::read_to_string(dir.join(SETTINGS_FILE)).expect("settings file must exist")
    }

    #[test]
    fn a_present_key_parses() {
        assert_eq!(
            parse_setting::<bool>(r#"{"exampleKey":true}"#, KEY),
            Some(true)
        );
    }

    #[test]
    fn a_missing_key_yields_none() {
        assert_eq!(parse_setting::<bool>(r#"{"otherKey":true}"#, KEY), None);
    }

    #[test]
    fn malformed_json_yields_none() {
        assert_eq!(parse_setting::<bool>("{ not json", KEY), None);
    }

    #[test]
    fn a_value_of_the_wrong_shape_yields_none() {
        assert_eq!(parse_setting::<bool>(r#"{"exampleKey":"yes"}"#, KEY), None);
    }

    #[test]
    fn each_key_parses_independently_of_a_malformed_neighbour() {
        let content = r#"{"exampleKey":true,"otherKey":"not a number"}"#;

        assert_eq!(parse_setting::<bool>(content, KEY), Some(true));
        assert_eq!(parse_setting::<u64>(content, OTHER_KEY), None);
    }

    #[test]
    fn merging_into_nothing_starts_a_fresh_document() {
        assert_eq!(
            merge_setting(None, KEY, json!(true)),
            r#"{"exampleKey":true}"#
        );
    }

    #[test]
    fn merging_into_malformed_content_starts_a_fresh_document() {
        assert_eq!(
            merge_setting(Some("{ not json"), KEY, json!(true)),
            r#"{"exampleKey":true}"#
        );
    }

    #[test]
    fn merging_into_a_non_object_starts_a_fresh_document() {
        assert_eq!(
            merge_setting(Some("[]"), KEY, json!(true)),
            r#"{"exampleKey":true}"#
        );
    }

    #[test]
    fn merging_preserves_other_keys() {
        let merged = merge_setting(Some(r#"{"otherKey":"kept"}"#), KEY, json!(false));

        assert_eq!(
            parse_setting::<String>(&merged, OTHER_KEY),
            Some("kept".to_string())
        );
        assert_eq!(parse_setting::<bool>(&merged, KEY), Some(false));
    }

    #[test]
    fn merging_replaces_an_existing_key() {
        let merged = merge_setting(Some(r#"{"exampleKey":true}"#), KEY, json!(false));

        assert_eq!(merged, r#"{"exampleKey":false}"#);
    }

    #[test]
    fn a_saved_setting_loads_back() {
        let dir = tempdir().expect("temp dir");

        save_setting(dir.path(), KEY, json!(true), DESCRIPTION).expect("save must succeed");

        assert_eq!(load_setting::<bool>(dir.path(), KEY), Some(true));
    }

    #[test]
    fn loading_without_a_settings_file_yields_none() {
        let dir = tempdir().expect("temp dir");

        assert_eq!(load_setting::<bool>(dir.path(), KEY), None);
    }

    #[test]
    fn saving_preserves_a_different_key_already_on_disk() {
        let dir = tempdir().expect("temp dir");
        fs::write(dir.path().join(SETTINGS_FILE), r#"{"otherKey":"kept"}"#)
            .expect("seed settings file");

        save_setting(dir.path(), KEY, json!(true), DESCRIPTION).expect("save must succeed");

        let raw = read_raw(dir.path());
        assert_eq!(
            parse_setting::<String>(&raw, OTHER_KEY),
            Some("kept".to_string())
        );
        assert_eq!(parse_setting::<bool>(&raw, KEY), Some(true));
    }

    #[test]
    fn saving_over_an_unreadable_document_fails_without_writing() {
        let dir = tempdir().expect("temp dir");
        // A directory occupying the settings file's path exists but cannot be
        // read, which stands in for a document the process may not read.
        let path = dir.path().join(SETTINGS_FILE);
        fs::create_dir(&path).expect("create blocking directory");

        let error =
            save_setting(dir.path(), KEY, json!(true), DESCRIPTION).expect_err("save must fail");

        assert!(
            error.contains("failed to read example setting from"),
            "{error}"
        );
        assert!(error.contains(SETTINGS_FILE), "{error}");
        assert!(
            path.is_dir(),
            "the unreadable document must be left in place"
        );
    }

    #[test]
    fn saving_replaces_a_malformed_document_that_was_read() {
        let dir = tempdir().expect("temp dir");
        fs::write(dir.path().join(SETTINGS_FILE), "{ not json").expect("seed settings file");

        save_setting(dir.path(), KEY, json!(false), DESCRIPTION).expect("save must succeed");

        assert_eq!(read_raw(dir.path()), r#"{"exampleKey":false}"#);
    }

    #[test]
    fn saving_reports_the_directory_when_it_cannot_be_created() {
        let dir = tempdir().expect("temp dir");
        let blocking_file = dir.path().join("blocking");
        fs::write(&blocking_file, "not a directory").expect("write blocking file");

        // `create_dir_all` cannot create a directory beneath a regular file.
        let error = save_setting(&blocking_file.join("nested"), KEY, json!(true), DESCRIPTION)
            .expect_err("directory creation must fail");

        assert!(error.contains("failed to create app data directory"));
    }
}
