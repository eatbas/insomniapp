//! Reading and writing the small state files kept in the app's local data
//! directory, and the macOS Launch Agent written through the same path.
//!
//! This module owns only the file I/O and its error text. Each persisting
//! module — the disguise name, the shared settings document, and the
//! launch-at-startup entry — keeps its own document handling in its covered
//! store, and the directory itself comes from `crate::paths`, which this module
//! does not depend on.
//!
//! Every write replaces the destination atomically: the complete contents are
//! written and flushed to a temporary file in the same directory, which is then
//! renamed over the destination. A failed or interrupted write therefore leaves
//! the previous file intact instead of a truncated document.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use tempfile::NamedTempFile;

/// Reads `file_name` from `dir`.
///
/// A missing or unreadable file yields `None`, so callers fall back to their
/// defaults instead of failing startup. Callers that are about to overwrite the
/// file use [`read_existing_state_file`] instead, so an unreadable file is
/// never mistaken for a missing one.
pub fn read_state_file(dir: &Path, file_name: &str) -> Option<String> {
    fs::read_to_string(dir.join(file_name)).ok()
}

/// Reads `file_name` from `dir`, distinguishing a missing file from one that
/// exists but cannot be read.
///
/// Returns `Ok(None)` when the file does not exist, including when a component
/// of `dir` is a regular file (Windows reports that as not found, Unix as "not
/// a directory"), and its contents when it can be read; bytes that are not
/// valid UTF-8 are replaced, so they reach the caller as malformed content
/// rather than as a read failure. Any other I/O error is returned, naming
/// `description` and the path as in [`write_state_file`].
pub fn read_existing_state_file(
    dir: &Path,
    file_name: &str,
    description: &str,
) -> Result<Option<String>, String> {
    let path = dir.join(file_name);

    match fs::read(&path) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(None)
        }
        Err(error) => Err(format!(
            "failed to read {description} from {}: {error}",
            path.display()
        )),
    }
}

/// Atomically replaces `file_name` in `dir` with `contents`, creating `dir`
/// first.
///
/// `description` names the document in the error message, for example
/// `"disguise state"` gives `failed to write disguise state to <path>: <error>`.
pub fn write_state_file(
    dir: &Path,
    file_name: &str,
    contents: impl AsRef<[u8]>,
    description: &str,
) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("failed to create app data directory {}: {e}", dir.display()))?;

    let path = dir.join(file_name);

    replace_file(dir, &path, |file| file.write_all(contents.as_ref()))
        .map_err(|e| format!("failed to write {description} to {}: {e}", path.display()))
}

/// Replaces `path` with a file produced by `write`, which receives a fresh
/// temporary file in `dir`.
///
/// The temporary file is flushed to disk before it is renamed over `path`, so
/// the destination is only ever the previous file or the complete new one. If
/// any step fails the temporary file is deleted when it is dropped and `path`
/// is left untouched. `dir` must be the directory holding `path`, because a
/// rename cannot cross file systems.
fn replace_file(
    dir: &Path,
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let mut temporary = NamedTempFile::new_in(dir)?;

    write(temporary.as_file_mut())?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const FILE_NAME: &str = "example_state.json";
    const DESCRIPTION: &str = "example state";

    /// The names of every entry in `dir`, sorted, so a leaked temporary file
    /// shows up in an assertion.
    fn entries(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("read dir")
            .map(|entry| {
                entry
                    .expect("dir entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_written_file_reads_back() {
        let dir = tempdir().expect("temp dir");

        write_state_file(dir.path(), FILE_NAME, r#"{"key":1}"#, DESCRIPTION)
            .expect("write must succeed");

        assert_eq!(
            read_state_file(dir.path(), FILE_NAME),
            Some(r#"{"key":1}"#.to_string())
        );
    }

    #[test]
    fn writing_bytes_replaces_an_existing_file_and_leaves_no_temporary_file() {
        let dir = tempdir().expect("temp dir");
        fs::write(dir.path().join(FILE_NAME), "old contents").expect("seed file");

        write_state_file(dir.path(), FILE_NAME, b"new", DESCRIPTION).expect("write must succeed");

        assert_eq!(
            read_state_file(dir.path(), FILE_NAME),
            Some("new".to_string())
        );
        assert_eq!(entries(dir.path()), vec![FILE_NAME.to_string()]);
    }

    #[test]
    fn reading_a_missing_file_yields_none() {
        let dir = tempdir().expect("temp dir");

        assert_eq!(read_state_file(dir.path(), FILE_NAME), None);
    }

    #[test]
    fn reading_an_existing_file_strictly_yields_its_contents() {
        let dir = tempdir().expect("temp dir");
        fs::write(dir.path().join(FILE_NAME), "contents").expect("seed file");

        assert_eq!(
            read_existing_state_file(dir.path(), FILE_NAME, DESCRIPTION),
            Ok(Some("contents".to_string()))
        );
    }

    #[test]
    fn reading_a_missing_file_strictly_yields_none() {
        let dir = tempdir().expect("temp dir");

        assert_eq!(
            read_existing_state_file(dir.path(), FILE_NAME, DESCRIPTION),
            Ok(None)
        );
    }

    #[test]
    fn reading_beneath_a_regular_file_strictly_yields_none() {
        let dir = tempdir().expect("temp dir");
        let blocking_file = dir.path().join("blocking");
        fs::write(&blocking_file, "not a directory").expect("write blocking file");

        assert_eq!(
            read_existing_state_file(&blocking_file.join("nested"), FILE_NAME, DESCRIPTION),
            Ok(None)
        );
    }

    #[test]
    fn reading_invalid_utf8_strictly_yields_malformed_content() {
        let dir = tempdir().expect("temp dir");
        fs::write(dir.path().join(FILE_NAME), [0xff, b'{']).expect("seed file");

        assert_eq!(
            read_existing_state_file(dir.path(), FILE_NAME, DESCRIPTION),
            Ok(Some("\u{fffd}{".to_string()))
        );
    }

    #[test]
    fn reading_strictly_reports_a_file_that_exists_but_cannot_be_read() {
        let dir = tempdir().expect("temp dir");
        // A directory occupying the file's path exists but cannot be read as a
        // file, on every platform and for every user, including root.
        fs::create_dir(dir.path().join(FILE_NAME)).expect("create blocking directory");

        let error = read_existing_state_file(dir.path(), FILE_NAME, DESCRIPTION)
            .expect_err("read must fail");

        assert!(
            error.contains("failed to read example state from"),
            "{error}"
        );
        assert!(error.contains(FILE_NAME), "{error}");
    }

    #[test]
    fn writing_creates_missing_parent_directories() {
        let dir = tempdir().expect("temp dir");
        let nested = dir.path().join("a").join("b");

        write_state_file(&nested, FILE_NAME, "{}", DESCRIPTION)
            .expect("write must create the directory");

        assert_eq!(read_state_file(&nested, FILE_NAME), Some("{}".to_string()));
    }

    #[test]
    fn writing_reports_the_description_and_path_when_the_target_is_not_writable() {
        let dir = tempdir().expect("temp dir");
        // A directory occupying the file's path makes the final rename fail.
        fs::create_dir(dir.path().join(FILE_NAME)).expect("create blocking directory");

        let error = write_state_file(dir.path(), FILE_NAME, "{}", DESCRIPTION)
            .expect_err("write must fail");

        assert!(error.contains("failed to write example state to"));
        assert!(error.contains(FILE_NAME));
        // The temporary file is cleaned up, leaving only the blocking directory.
        assert_eq!(entries(dir.path()), vec![FILE_NAME.to_string()]);
    }

    #[test]
    fn writing_reports_the_directory_when_it_cannot_be_created() {
        let dir = tempdir().expect("temp dir");
        let blocking_file = dir.path().join("blocking");
        fs::write(&blocking_file, "not a directory").expect("write blocking file");

        // `create_dir_all` cannot create a directory beneath a regular file.
        let error = write_state_file(&blocking_file.join("nested"), FILE_NAME, "{}", DESCRIPTION)
            .expect_err("directory creation must fail");

        assert!(error.contains("failed to create app data directory"));
    }

    #[test]
    fn an_interrupted_write_leaves_the_existing_file_intact() {
        let dir = tempdir().expect("temp dir");
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, r#"{"launchAtStartup":false}"#).expect("seed file");

        // Simulates running out of space or hitting a file-size limit part of
        // the way through the new document.
        let error = replace_file(dir.path(), &path, |file| {
            file.write_all(b"{\"nudgeMethod\":")?;
            Err(io::Error::other("disk full"))
        })
        .expect_err("the write must fail");

        assert_eq!(error.to_string(), "disk full");
        assert_eq!(
            fs::read_to_string(&path).expect("read file"),
            r#"{"launchAtStartup":false}"#
        );
        assert_eq!(entries(dir.path()), vec![FILE_NAME.to_string()]);
    }
}
