//! The installed apps, found through their desktop entries.

use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

use super::{
    desktop_entry::{self, Entry},
    dirs,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// The name of the desktop entry file without its ending.
    pub id: String,
    pub entry: Entry,
}

/// The app with this desktop entry.
pub fn by_id(id: &str) -> Option<App> {
    with_installed(|apps| apps.iter().find(|app| app.id == id).cloned())
}

/// The app a window belongs to, by the two names in its `WM_CLASS`.
pub fn by_window_class(instance: &str, class: &str) -> Option<App> {
    with_installed(|apps| best_match(apps, instance, class).cloned())
}

/// Whether a window with these two names pastes with Shift+Insert, because Ctrl+V belongs to
/// the program inside a terminal, scrolls in Emacs and selects in Vim. Known names help with
/// terminals that are not installed the usual way.
pub fn pastes_with_insert(instance: &str, class: &str) -> bool {
    by_window_class(instance, class).is_some_and(|app| app.entry.is_terminal) || is_known(class)
}

fn is_known(class: &str) -> bool {
    const NAMES: [&str; 13] = [
        "alacritty",
        "com.mitchellh.ghostty",
        "emacs",
        "guake",
        "gvim",
        "kitty",
        "konsole",
        "st-256color",
        "terminator",
        "terminology",
        "tilix",
        "urxvt",
        "yakuake",
    ];
    let class = class.to_ascii_lowercase();
    class.contains("terminal") || class.ends_with("term") || NAMES.contains(&class.as_str())
}

/// Everything read so far, and when the folders it came from last changed.
struct Installed {
    folders: Vec<(PathBuf, Option<SystemTime>)>,
    apps: Vec<App>,
}

fn with_installed<T>(find: impl FnOnce(&[App]) -> T) -> T {
    static INSTALLED: Mutex<Option<Installed>> = Mutex::new(None);

    let folders: Vec<_> = dirs::data_dirs()
        .into_iter()
        .map(|dir| dir.join("applications"))
        .map(|dir| {
            let changed = fs::metadata(&dir).and_then(|data| data.modified()).ok();
            (dir, changed)
        })
        .collect();
    let mut installed = INSTALLED.lock().unwrap_or_else(PoisonError::into_inner);
    let current = match installed.take().filter(|known| known.folders == folders) {
        Some(known) => known,
        None => {
            let apps = read_all(folders.iter().map(|(dir, _)| dir.as_path()), &user_languages());
            Installed { folders, apps }
        }
    };
    find(&installed.insert(current).apps)
}

fn user_languages() -> Vec<String> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| env::var(name).ok())
        .find(|value| !value.is_empty());
    desktop_entry::languages(&locale.unwrap_or_default())
}

/// Reads the entries of all folders. The first folder with an id wins.
fn read_all<'a>(folders: impl Iterator<Item = &'a Path>, languages: &[String]) -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    for folder in folders {
        let mut files = Vec::new();
        list_entries(folder, "", &mut files);
        for (id, path) in files {
            if apps.iter().any(|app| app.id == id) {
                continue;
            }
            // Names in old encodings are rare and not worth losing the entry for.
            let Ok(content) = fs::read(&path) else {
                continue;
            };
            if let Some(entry) = desktop_entry::parse(&String::from_utf8_lossy(&content), languages) {
                apps.push(App { id, entry });
            }
        }
    }
    apps
}

/// Folders inside `applications` become part of the id: `kde/okular.desktop` is `kde-okular`.
fn list_entries(folder: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some(name) = name.strip_suffix(".desktop") {
            files.push((format!("{prefix}{name}"), path));
        } else if prefix.is_empty() && path.is_dir() {
            list_entries(&path, &format!("{name}-"), files);
        }
    }
}

/// Finds the entry for a window class. Entries can name the class; most apps rely on the
/// name of the file or of the program instead.
fn best_match<'a>(apps: &'a [App], instance: &str, class: &str) -> Option<&'a App> {
    type Name = fn(&App) -> Option<&str>;
    let names: [Name; 4] = [
        |app| app.entry.wm_class.as_deref(),
        |app| Some(&app.id),
        |app| app.id.rsplit('.').next(),
        |app| app.entry.program.as_deref(),
    ];
    for name in names {
        for wanted in [class, instance] {
            let same = |app: &&App| {
                !wanted.is_empty() && name(app).is_some_and(|name| name.eq_ignore_ascii_case(wanted))
            };
            let listed = apps.iter().filter(|app| !app.entry.no_display).find(same);
            if let Some(app) = listed.or_else(|| apps.iter().find(same)) {
                return Some(app);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, wm_class: Option<&str>, program: &str) -> App {
        App {
            id: id.to_owned(),
            entry: Entry {
                name: id.to_uppercase(),
                wm_class: wm_class.map(str::to_owned),
                program: Some(program.to_owned()),
                ..Entry::default()
            },
        }
    }

    #[test]
    fn matches_a_window_to_its_app() {
        let hidden = |mut app: App| {
            app.entry.no_display = true;
            app
        };
        let apps = [
            hidden(app("google-chrome-extra", Some("Google-chrome"), "google-chrome")),
            app("google-chrome", Some("Google-chrome"), "google-chrome-stable"),
            app("org.gnome.Nautilus", None, "nautilus"),
            app("jetbrains-idea", Some("jetbrains-idea-ce"), "idea"),
            app("xfce4-terminal", None, "xfce4-terminal"),
            hidden(app("org.gnome.Evince-previewer", None, "evince-previewer")),
        ];
        let find =
            |instance: &str, class: &str| best_match(&apps, instance, class).map(|app| app.id.as_str());
        assert_eq!(find("google-chrome", "Google-chrome"), Some("google-chrome"));
        assert_eq!(find("org.gnome.Nautilus", "org.gnome.Nautilus"), Some("org.gnome.Nautilus"));
        assert_eq!(find("nautilus", "Nautilus"), Some("org.gnome.Nautilus"));
        assert_eq!(find("idea", "Something"), Some("jetbrains-idea"));
        assert_eq!(find("xfce4-terminal", "Xfce4-terminal"), Some("xfce4-terminal"));
        assert_eq!(find("evince-previewer", ""), Some("org.gnome.Evince-previewer"));
        assert_eq!(find("", ""), None);
        assert_eq!(find("unknown", "Unknown"), None);
    }

    #[test]
    fn knows_terminals_by_name() {
        for class in ["XTerm", "Gnome-terminal", "org.wezfurlong.wezterm", "kitty", "Alacritty", "Emacs"] {
            assert!(is_known(class), "{class}");
        }
        for class in ["firefox", "Code", "determinator", ""] {
            assert!(!is_known(class), "{class}");
        }
    }

    #[test]
    fn the_first_folder_wins_and_subfolders_become_a_prefix() {
        let root = env::temp_dir().join(format!("copyard-apps-{}", std::process::id()));
        let write = |path: &str, name: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("[Desktop Entry]\nName={name}\n")).unwrap();
        };
        write("user/a.desktop", "mine");
        write("system/a.desktop", "theirs");
        write("system/kde/b.desktop", "nested");
        write("system/readme.txt", "no entry");
        write("system/broken.desktop", "");

        let folders = [root.join("user"), root.join("missing"), root.join("system")];
        let mut found: Vec<_> = read_all(folders.iter().map(PathBuf::as_path), &[])
            .into_iter()
            .map(|app| (app.id, app.entry.name))
            .collect();
        found.sort();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [("a".to_owned(), "mine".to_owned()), ("kde-b".to_owned(), "nested".to_owned())]);
    }
}
