//! The exact text that connects an assistant to Copyard.

use std::path::PathBuf;

use serde_json::Value;

use crate::t;

/// Assistants Copyard knows how to connect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    ClaudeDesktop,
    ClaudeCode,
    Codex,
    Cursor,
}

impl Client {
    pub const ALL: [Client; 4] = [Client::ClaudeDesktop, Client::ClaudeCode, Client::Codex, Client::Cursor];

    pub fn name(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "Claude Desktop",
            Client::ClaudeCode => "Claude Code",
            Client::Codex => "Codex",
            Client::Cursor => "Cursor",
        }
    }

    /// The word for it on the command line.
    pub fn word(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => "claude-desktop",
            Client::ClaudeCode => "claude-code",
            Client::Codex => "codex",
            Client::Cursor => "cursor",
        }
    }

    /// Where the text of [`Client::configuration`] belongs.
    pub fn place(self) -> &'static str {
        match self {
            Client::ClaudeDesktop => {
                t!("Add this to claude_desktop_config.json (Settings, Developer, Edit config).")
            }
            Client::ClaudeCode => t!("Run this in a terminal."),
            Client::Codex => t!("Add this to config.toml in the folder .codex of your home folder."),
            Client::Cursor => t!("Add this to mcp.json in the folder .cursor of your home folder."),
        }
    }

    pub fn configuration(self, program: &Program) -> String {
        match self {
            Client::ClaudeDesktop | Client::Cursor => program.json(),
            Client::ClaudeCode => program.command(),
            Client::Codex => program.toml(),
        }
    }
}

/// The variable that moves Copyard's files to another folder.
const DATA: &str = "COPYARD_DATA_DIR";

/// The Copyard an assistant has to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    /// The folder with the clips, when it is not the usual one. An assistant would not
    /// know about it.
    pub data: Option<PathBuf>,
}

impl Program {
    fn path(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }

    fn data(&self) -> Option<String> {
        self.data.as_ref().map(|data| data.to_string_lossy().into_owned())
    }

    fn json(&self) -> String {
        let env =
            self.data().map(|data| format!(",\n      \"env\": {{ \"{DATA}\": {} }}", Value::from(data)));
        // Written by hand, because the order of the names is for people.
        format!(
            r#"{{
  "mcpServers": {{
    "copyard": {{
      "command": {},
      "args": ["mcp"]{}
    }}
  }}
}}"#,
            Value::from(self.path()),
            env.unwrap_or_default()
        )
    }

    fn command(&self) -> String {
        let data = self.data().map(|data| format!("--env {} ", quoted(&format!("{DATA}={data}"))));
        format!(
            "claude mcp add {}--scope user copyard -- {} mcp",
            data.unwrap_or_default(),
            quoted(&self.path())
        )
    }

    fn toml(&self) -> String {
        let data = self.data().map(|data| format!("\nenv = {{ {DATA} = {} }}", toml_text(&data)));
        format!(
            "[mcp_servers.copyard]\ncommand = {}\nargs = [\"mcp\"]{}",
            toml_text(&self.path()),
            data.unwrap_or_default()
        )
    }
}

/// A word for the shell people use on this system.
fn quoted(word: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "/\\:._-=".contains(c);
    if cfg!(windows) {
        if word.chars().all(is_plain) { word.to_owned() } else { format!("\"{word}\"") }
    } else if word.chars().all(|c| is_plain(c) && c != '\\') {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// Between single quotes nothing has a special meaning, so paths stay readable.
fn toml_text(text: &str) -> String {
    if text.contains(|c: char| c == '\'' || c.is_control()) {
        Value::from(text).to_string()
    } else {
        format!("'{text}'")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn program(path: &str, data: Option<&str>) -> Program {
        Program { path: path.into(), data: data.map(Into::into) }
    }

    #[test]
    fn json_keeps_every_backslash() {
        let program = program(r"C:\Program Files\Copyard\copyard.exe", None);
        let text = Client::ClaudeDesktop.configuration(&program);
        assert!(text.contains(r#""command": "C:\\Program Files\\Copyard\\copyard.exe","#), "{text}");
        let server = |text: &str| {
            let json: Value = serde_json::from_str(text).unwrap();
            json["mcpServers"]["copyard"].clone()
        };
        assert_eq!(server(&text), json!({ "command": program.path(), "args": ["mcp"] }));
        let moved = Program { data: Some("D:\\my clips".into()), ..program.clone() };
        assert_eq!(server(&Client::Cursor.configuration(&moved))["env"], json!({ DATA: "D:\\my clips" }));
        assert_eq!(text, Client::Cursor.configuration(&program));
    }

    #[test]
    fn toml_takes_paths_as_they_are() {
        let text = Client::Codex.configuration(&program(r"C:\Apps\copyard.exe", None));
        assert_eq!(text, "[mcp_servers.copyard]\ncommand = 'C:\\Apps\\copyard.exe'\nargs = [\"mcp\"]");
        let text = Client::Codex.configuration(&program("/home/o'neil/copyard", Some("/tmp/my clips")));
        assert!(text.contains("command = \"/home/o'neil/copyard\""), "{text}");
        assert!(text.ends_with("env = { COPYARD_DATA_DIR = '/tmp/my clips' }"), "{text}");
    }

    #[cfg(windows)]
    #[test]
    fn the_command_is_quoted_when_needed() {
        let command = |path, data| Client::ClaudeCode.configuration(&program(path, data));
        assert_eq!(
            command(r"C:\Apps\copyard.exe", None),
            r"claude mcp add --scope user copyard -- C:\Apps\copyard.exe mcp"
        );
        assert_eq!(
            command(r"C:\Çalışma\copyard.exe", Some(r"D:\my clips")),
            "claude mcp add --env \"COPYARD_DATA_DIR=D:\\my clips\" --scope user copyard -- \"C:\\Çalışma\\copyard.exe\" mcp"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_command_is_quoted_when_needed() {
        let command = |path| Client::ClaudeCode.configuration(&program(path, None));
        assert_eq!(
            command("/usr/bin/copyard"),
            "claude mcp add --scope user copyard -- /usr/bin/copyard mcp"
        );
        assert_eq!(
            command("/opt/it's here/copyard"),
            r"claude mcp add --scope user copyard -- '/opt/it'\''s here/copyard' mcp"
        );
    }
}
