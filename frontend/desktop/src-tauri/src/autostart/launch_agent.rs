//! The macOS login entry's property list, free of any file I/O so it is
//! covered on every host.
//!
//! The entry is a per-user Launch Agent, `~/Library/LaunchAgents/<label>.plist`,
//! that launchd loads at the next sign-in. The document is produced by a plist
//! serialiser rather than by string formatting, so a path containing an XML
//! special character, such as a directory named `R&D`, is encoded correctly.

use serde::{Deserialize, Serialize};

/// The Launch Agent keys this app writes and reads back.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LaunchAgent {
    /// The launchd job label.
    label: String,
    /// Lets System Settings attribute the agent to the app's bundle. Optional
    /// when reading, as launchd does not require it.
    #[serde(default)]
    associated_bundle_identifiers: Vec<String>,
    /// The executable, followed by its arguments.
    program_arguments: Vec<String>,
    /// Starts the job as soon as launchd loads it, which is at sign-in.
    run_at_load: bool,
}

/// The Launch Agent's file name for `label`.
pub fn launch_agent_file_name(label: &str) -> String {
    format!("{label}.plist")
}

/// Renders the Launch Agent that launches `executable` with no arguments at
/// sign-in, as an XML property list.
pub fn render_launch_agent(
    label: &str,
    executable: &str,
    bundle_identifier: &str,
) -> Result<Vec<u8>, plist::Error> {
    let agent = LaunchAgent {
        label: label.to_owned(),
        associated_bundle_identifiers: vec![bundle_identifier.to_owned()],
        program_arguments: vec![executable.to_owned()],
        run_at_load: true,
    };

    let mut contents = Vec::new();
    plist::to_writer_xml(&mut contents, &agent)?;

    Ok(contents)
}

/// Whether the Launch Agent `contents` launch exactly `executable` at sign-in.
///
/// A document launchd could not parse, or one that runs another program or
/// does not run at load, would not start this app, so it counts as not
/// registered.
pub fn launches(contents: &[u8], executable: &str) -> bool {
    plist::from_bytes::<LaunchAgent>(contents).is_ok_and(|agent| {
        agent.run_at_load
            && agent
                .program_arguments
                .first()
                .is_some_and(|program| program == executable)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: &str = "insomniAPP";
    const BUNDLE_IDENTIFIER: &str = "com.insomniapp.app";
    const EXECUTABLE: &str = "/Users/jo/R&D <tools>/insomniAPP.app/Contents/MacOS/insomniAPP";

    fn render(executable: &str) -> Vec<u8> {
        render_launch_agent(LABEL, executable, BUNDLE_IDENTIFIER).expect("rendering must succeed")
    }

    #[test]
    fn the_file_name_is_the_label_with_a_plist_extension() {
        assert_eq!(launch_agent_file_name(LABEL), "insomniAPP.plist");
    }

    #[test]
    fn a_path_with_xml_special_characters_round_trips_exactly() {
        let contents = render(EXECUTABLE);

        let text = String::from_utf8(contents.clone()).expect("the plist is UTF-8 XML");
        assert!(text.contains("R&amp;D &lt;tools&gt;"), "{text}");

        let agent: LaunchAgent = plist::from_bytes(&contents).expect("the plist must parse");
        assert_eq!(
            agent,
            LaunchAgent {
                label: LABEL.to_string(),
                associated_bundle_identifiers: vec![BUNDLE_IDENTIFIER.to_string()],
                program_arguments: vec![EXECUTABLE.to_string()],
                run_at_load: true,
            }
        );
    }

    #[test]
    fn a_rendered_agent_launches_its_executable_only() {
        let contents = render(EXECUTABLE);

        assert!(launches(&contents, EXECUTABLE));
        assert!(!launches(
            &contents,
            "/Applications/insomniAPP.app/Contents/MacOS/insomniAPP"
        ));
    }

    #[test]
    fn an_unescaped_path_written_by_string_formatting_is_not_registered() {
        // What interpolating the raw path into XML produces: launchd rejects
        // it, so the app must not report it as registered.
        let unescaped = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
             <key>Label</key><string>{LABEL}</string>\
             <key>ProgramArguments</key><array><string>{EXECUTABLE}</string></array>\
             <key>RunAtLoad</key><true/></dict></plist>"
        );

        assert!(!launches(unescaped.as_bytes(), EXECUTABLE));
    }

    #[test]
    fn an_agent_without_bundle_identifiers_or_run_at_load_is_read_accordingly() {
        let program = "/Applications/insomniAPP.app/Contents/MacOS/insomniAPP";
        let agent = |run_at_load: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
                 <key>Label</key><string>{LABEL}</string>\
                 <key>ProgramArguments</key><array><string>{program}</string></array>\
                 <key>RunAtLoad</key>{run_at_load}</dict></plist>"
            )
        };

        assert!(launches(agent("<true/>").as_bytes(), program));
        assert!(!launches(agent("<false/>").as_bytes(), program));
    }

    #[test]
    fn an_agent_with_no_program_is_not_registered() {
        let empty_program = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
             <key>Label</key><string>{LABEL}</string>\
             <key>ProgramArguments</key><array/>\
             <key>RunAtLoad</key><true/></dict></plist>"
        );

        assert!(!launches(empty_program.as_bytes(), EXECUTABLE));
    }
}
