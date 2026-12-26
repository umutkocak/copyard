//! Desktop entry files: what an installed app is called, and starting Copyard at login.

/// The parts of a `.desktop` file Copyard needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// A name to look up in the icon themes, or an absolute path.
    pub icon: Option<String>,
    /// The window class of the app's windows, when it differs from the file name.
    pub wm_class: Option<String>,
    /// File name of the program it starts.
    pub program: Option<String>,
    pub is_terminal: bool,
    /// Not listed in menus. Often a second entry of an app that has a listed one.
    pub no_display: bool,
}

/// Reads an entry. `languages` are the user's languages, best first, as [`languages`]
/// gives them. `None` when the file names no app or marks itself as deleted.
pub fn parse(content: &str, languages: &[String]) -> Option<Entry> {
    let mut entry = Entry::default();
    let mut name_rank = usize::MAX;
    for (key, value) in fields(content) {
        match key {
            "Icon" => entry.icon = Some(unescape(value)).filter(|icon| !icon.is_empty()),
            "StartupWMClass" => entry.wm_class = Some(unescape(value)).filter(|class| !class.is_empty()),
            "Exec" => entry.program = program(value),
            "Categories" => entry.is_terminal = value.split(';').any(|name| name == "TerminalEmulator"),
            "NoDisplay" => entry.no_display = value == "true",
            "Hidden" if value == "true" => return None,
            _ => {
                if let Some(rank) = name_key_rank(key, languages).filter(|rank| *rank < name_rank) {
                    name_rank = rank;
                    entry.name = unescape(value);
                }
            }
        }
    }
    (!entry.name.is_empty()).then_some(entry)
}

/// The value of one key, for a check without reading the whole entry.
pub fn field<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    fields(content).find(|(name, _)| *name == key).map(|(_, value)| value)
}

/// Keys and values of the main group. The groups after it describe extra actions.
fn fields(content: &str) -> impl Iterator<Item = (&str, &str)> {
    content
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim_end(), value.trim_start()))
}

/// How well a `Name` key fits: 0 is the user's first language, the plain `Name` comes last.
fn name_key_rank(key: &str, languages: &[String]) -> Option<usize> {
    let rest = key.strip_prefix("Name")?;
    if rest.is_empty() {
        return Some(languages.len());
    }
    let language = rest.strip_prefix('[')?.strip_suffix(']')?;
    languages.iter().position(|wanted| wanted == language)
}

/// The language tags to look for, best first, for a locale such as `tr_TR.UTF-8`.
pub fn languages(locale: &str) -> Vec<String> {
    let (locale, modifier) = locale.split_once('@').unwrap_or((locale, ""));
    let locale = locale.split('.').next().unwrap_or_default();
    let language = locale.split('_').next().unwrap_or_default();
    if matches!(language, "" | "C" | "POSIX") {
        return Vec::new();
    }
    let mut tags = Vec::new();
    for tag in [locale, language] {
        if !modifier.is_empty() {
            tags.push(format!("{tag}@{modifier}"));
        }
        tags.push(tag.to_owned());
    }
    tags.dedup();
    tags
}

fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(char) = chars.next() {
        if char != '\\' {
            text.push(char);
            continue;
        }
        match chars.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some(other) => text.push(other),
            None => text.push('\\'),
        }
    }
    text
}

/// File name of the first word of a command line, without a leading `env` and its variables.
fn program(command: &str) -> Option<String> {
    let command = unescape(command);
    let mut words = command.split_whitespace().map(|word| word.trim_matches('"'));
    let program = words.find(|word| file_name(word) != "env" && !word.contains('='))?;
    Some(file_name(program).to_owned()).filter(|name| !name.is_empty())
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The program an entry starts, as it is written there: a path, or a name the system looks up.
pub fn command(content: &str) -> Option<String> {
    let line = unescape(field(content, "Exec")?);
    let Some(quoted) = line.strip_prefix('"') else {
        return line.split_whitespace().next().map(str::to_owned);
    };
    let mut program = String::new();
    let mut chars = quoted.chars();
    loop {
        match chars.next()? {
            '"' => return Some(program),
            // Both say that the next character means itself.
            '\\' | '%' => program.push(chars.next()?),
            char => program.push(char),
        }
    }
}

/// The entry that starts `program` in the background when the user logs in. `icon` is the name
/// the packages install the icon under.
pub fn autostart(program: &str, icon: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Copyard\n\
         Comment=Clipboard history\n\
         Exec={} --background\n\
         Icon={icon}\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n",
        quote(program)
    )
}

/// One argument of an `Exec` line. It is read twice, as a string and as a command line, so
/// a backslash that protects a character needs one itself.
fn quote(argument: &str) -> String {
    let mut quoted = String::from("\"");
    for char in argument.chars() {
        match char {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(char);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            '\n' => quoted.push_str("\\n"),
            _ => quoted.push(char),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX: &str = "\
# made by the distribution
[Desktop Entry]
Version=1.0
Name=Firefox
Name[de]=Feuerfuchs
Name[tr]=Ateş Tilkisi
Name[tr_TR]=Firefox Web Tarayıcısı
Exec=env MOZ_X=1 /usr/lib/firefox/firefox %u
Icon=firefox
StartupWMClass = firefox
Categories=Network;WebBrowser;
Actions=new-window;

[Desktop Action new-window]
Name=New Window
Exec=other
Icon=other
";

    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn reads_the_main_group_only() {
        let entry = parse(FIREFOX, &[]).unwrap();
        assert_eq!(
            entry,
            Entry {
                name: "Firefox".to_owned(),
                icon: Some("firefox".to_owned()),
                wm_class: Some("firefox".to_owned()),
                program: Some("firefox".to_owned()),
                is_terminal: false,
                no_display: false,
            }
        );
    }

    #[test]
    fn picks_the_best_language() {
        let name = |languages: &[&str]| parse(FIREFOX, &tags(languages)).unwrap().name;
        assert_eq!(name(&["tr_TR", "tr"]), "Firefox Web Tarayıcısı");
        assert_eq!(name(&["tr_CY", "tr"]), "Ateş Tilkisi");
        assert_eq!(name(&["fr"]), "Firefox");
    }

    #[test]
    fn deleted_and_broken_entries_are_none() {
        for content in [
            "",
            "Name=x",
            "[Desktop Entry]\n",
            "[Desktop Entry]\nName=",
            "[Desktop Entry]\nName=x\nHidden=true",
            "[Other]\nName=x",
            "[Desktop Entry\nName",
        ] {
            assert_eq!(parse(content, &[]), None, "{content}");
        }
    }

    #[test]
    fn knows_terminals_and_hidden_entries() {
        let entry =
            parse("[Desktop Entry]\nName=T\nCategories=System;TerminalEmulator;\nNoDisplay=true", &[])
                .unwrap();
        assert!(entry.is_terminal && entry.no_display);
    }

    #[test]
    fn unescapes_values() {
        let entry = parse(
            r"[Desktop Entry]
Name=a\sb\tc\\d\",
            &[],
        )
        .unwrap();
        assert_eq!(entry.name, "a b\tc\\d\\");
    }

    #[test]
    fn finds_the_program() {
        let run = |command: &str| program(command);
        assert_eq!(run("/usr/bin/code --new"), Some("code".to_owned()));
        assert_eq!(run("\"/opt/My-App/run\" %F"), Some("run".to_owned()));
        assert_eq!(run("env A=1 B=2 gimp"), Some("gimp".to_owned()));
        assert_eq!(run(""), None);
        assert_eq!(run("env"), None);
    }

    #[test]
    fn splits_locales() {
        assert_eq!(languages("tr_TR.UTF-8"), ["tr_TR", "tr"]);
        assert_eq!(languages("sr_RS.UTF-8@latin"), ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]);
        assert_eq!(languages("de"), ["de"]);
        for none in ["", "C", "C.UTF-8", "POSIX"] {
            assert_eq!(languages(none), [""; 0], "{none}");
        }
    }

    #[test]
    fn autostart_quotes_the_program() {
        let exec = |program: &str| field(&autostart(program, ""), "Exec").map(str::to_owned).unwrap();
        assert_eq!(exec("/usr/bin/copyard"), r#""/usr/bin/copyard" --background"#);
        assert_eq!(exec("/home/ada/Masaüstü/a b"), r#""/home/ada/Masaüstü/a b" --background"#);
        assert_eq!(exec(r#"/a"b`c$d\e%f"#), r#""/a\\"b\\`c\\$d\\\\e%%f" --background"#);
    }

    #[test]
    fn reads_the_program_back() {
        for program in [
            "/usr/bin/copyard",
            "/home/ada/Masaüstü/Copyard 1.2 (yeni).AppImage",
            r#"/a"b`c$d\e%f%%g\\h"#,
            "/a\nb",
        ] {
            let entry = autostart(program, "");
            assert_eq!(command(&entry).as_deref(), Some(program), "{entry}");
        }
        let command = |exec: &str| command(&format!("[Desktop Entry]\nExec={exec}"));
        assert_eq!(command("copyard --background").as_deref(), Some("copyard"));
        assert_eq!(command(""), None);
        assert_eq!(command("\"/no/end"), None);
    }

    #[test]
    fn autostart_is_a_valid_entry() {
        let entry = parse(&autostart("/opt/copyard/copyard", "a.b.copyard"), &[]).unwrap();
        assert_eq!(entry.name, "Copyard");
        assert_eq!(entry.icon.as_deref(), Some("a.b.copyard"));
        assert_eq!(entry.program.as_deref(), Some("copyard"));
    }
}
