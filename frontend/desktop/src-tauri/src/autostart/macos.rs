//! The macOS login entry: a per-user Launch Agent property list.
//!
//! The document is rendered and recognised by the covered
//! [`super::launch_agent`]; this file holds only the file calls, which change
//! the host's login items, so it is excluded from coverage: see the coverage
//! policy in `README.md`.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::launch_agent::{launch_agent_file_name, launches, render_launch_agent};
use super::policy::AUTOSTART_ENTRY_NAME;
use super::registration::LoginEntry;
use crate::persist::write_state_file;

/// The per-user Launch Agent launching the running executable.
pub struct LaunchAgentEntry {
    /// `~/Library/LaunchAgents`.
    directory: PathBuf,
    /// The canonical path of the running executable.
    executable: String,
    /// The rendered property list.
    contents: Vec<u8>,
}

impl LaunchAgentEntry {
    /// Prepares the entry for the running executable, in the Launch Agents
    /// directory under `home`, attributed to `bundle_identifier`.
    pub fn for_current_exe(home: &Path, bundle_identifier: &str) -> Result<Self, String> {
        let executable = std::env::current_exe()
            .and_then(|path| path.canonicalize())
            .map_err(|error| format!("failed to resolve the executable path: {error}"))?
            .into_os_string()
            .into_string()
            .map_err(|path| format!("executable path is not valid Unicode: {path:?}"))?;
        let contents = render_launch_agent(AUTOSTART_ENTRY_NAME, &executable, bundle_identifier)
            .map_err(|error| format!("failed to render the Launch Agent: {error}"))?;

        Ok(Self {
            directory: home.join("Library").join("LaunchAgents"),
            executable,
            contents,
        })
    }

    fn path(&self) -> PathBuf {
        self.directory
            .join(launch_agent_file_name(AUTOSTART_ENTRY_NAME))
    }
}

impl LoginEntry for LaunchAgentEntry {
    fn enable(&self) -> Result<(), String> {
        fs::create_dir_all(&self.directory)
            .map_err(|error| format!("failed to create {}: {error}", self.directory.display()))?;

        write_state_file(
            &self.directory,
            &launch_agent_file_name(AUTOSTART_ENTRY_NAME),
            &self.contents,
            "Launch Agent",
        )
    }

    fn disable(&self) -> Result<(), String> {
        let path = self.path();

        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("failed to remove {}: {error}", path.display())),
        }
    }

    fn is_enabled(&self) -> Result<bool, String> {
        let path = self.path();

        match fs::read(&path) {
            Ok(contents) => Ok(launches(&contents, &self.executable)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(format!("failed to read {}: {error}", path.display())),
        }
    }
}
