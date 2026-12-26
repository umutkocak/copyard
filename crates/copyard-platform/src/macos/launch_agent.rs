//! The file that makes macOS start a program at login.

use std::fmt::Write;

/// The content of a launch agent that runs `program` with `arguments` at login.
pub fn plist(label: &str, program: &str, arguments: &[&str]) -> String {
    let mut command = String::new();
    for word in [&[program], arguments].concat() {
        let _ = writeln!(command, "\t\t<string>{}</string>", escape(word));
    }
    let label = escape(label);
    // `Interactive`, because macOS slows other agents down. The associated bundle gives the
    // entry in the System Settings the name of the app.
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{label}</string>
	<key>AssociatedBundleIdentifiers</key>
	<string>{label}</string>
	<key>ProgramArguments</key>
	<array>
{command}	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#
    )
}

/// The program that an agent written by [`plist`] runs.
pub fn program(plist: &str) -> Option<String> {
    let (_, arguments) = plist.split_once("<key>ProgramArguments</key>")?;
    let (_, program) = arguments.split_once("<string>")?;
    let (program, _) = program.split_once("</string>")?;
    // `&amp;` comes last, because what it leaves may look like one of the others.
    let program = program.replace("&lt;", "<").replace("&gt;", ">");
    Some(program.replace("&amp;", "&"))
}

/// Whether the program is in a place that macOS makes for one start only. It runs a downloaded app from
/// there until the user has moved it, so an agent for that place would start nothing.
pub fn is_passing(program: &str) -> bool {
    program.contains("/AppTranslocation/")
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for char in text.chars() {
        match char {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            _ => escaped.push(char),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_the_program_with_its_arguments() {
        let plist = plist("a.b", "/Applications/Copyard.app/Contents/MacOS/copyard", &["--background"]);
        let arguments = "<array>\n\t\t<string>/Applications/Copyard.app/Contents/MacOS/copyard</string>\n\t\t<string>--background</string>\n\t</array>";
        assert!(plist.contains(arguments), "{plist}");
        assert!(plist.contains("<key>Label</key>\n\t<string>a.b</string>"));
        assert!(plist.starts_with("<?xml") && plist.ends_with("</plist>\n"));
    }

    #[test]
    fn paths_with_signs_that_mean_something_in_xml() {
        let plist = plist("a", "/Users/ada/Masaüstü/A & <B>/copyard", &[]);
        assert!(plist.contains("<string>/Users/ada/Masaüstü/A &amp; &lt;B&gt;/copyard</string>"));
    }

    #[test]
    fn reads_the_program_back() {
        for path in ["/Applications/Copyard.app/x", "/ü/A & <B> &lt; &amp;lt;/x"] {
            let plist = plist("a.b", path, &["--background"]);
            assert_eq!(program(&plist).as_deref(), Some(path));
        }
        for other in ["", "<plist/>", "<key>ProgramArguments</key><array><string>x"] {
            assert_eq!(program(other), None, "{other}");
        }
    }

    #[test]
    fn a_place_for_one_start_only() {
        let passing = "/private/var/folders/x/T/AppTranslocation/0A-1B/d/Copyard.app/Contents/MacOS/copyard";
        assert!(is_passing(passing));
        assert!(!is_passing("/Applications/Copyard.app/Contents/MacOS/copyard"));
    }
}
