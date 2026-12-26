//! The folders of the XDG base directory specification.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// Where Copyard keeps its clips and settings.
pub fn data() -> PathBuf {
    data_home().join("copyard")
}

pub fn config_home() -> PathBuf {
    from_env("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}

/// The folders with files that installed programs share, the user's own first.
pub fn data_dirs() -> Vec<PathBuf> {
    let listed = env::var_os("XDG_DATA_DIRS").unwrap_or_default();
    let mut dirs = vec![data_home()];
    dirs.extend(env::split_paths(&listed).filter(|dir| dir.is_absolute()));
    // Always there, because some sessions start Copyard before they set the variable.
    dirs.extend([
        data_home().join("flatpak/exports/share"),
        PathBuf::from("/var/lib/flatpak/exports/share"),
        PathBuf::from("/usr/local/share"),
        PathBuf::from("/usr/share"),
        PathBuf::from("/var/lib/snapd/desktop"),
    ]);
    let mut seen = Vec::new();
    dirs.retain(|dir| {
        let is_new = !seen.contains(dir);
        if is_new {
            seen.push(dir.clone());
        }
        is_new
    });
    dirs
}

/// The folder for sockets, which belongs to the user alone and ends with the session.
pub fn runtime() -> Option<PathBuf> {
    from_env("XDG_RUNTIME_DIR").filter(|dir| dir.is_dir())
}

/// The user's pictures. The folder has a name in the user's language.
pub fn pictures() -> PathBuf {
    let listed = fs::read_to_string(config_home().join("user-dirs.dirs")).unwrap_or_default();
    user_dir(&listed, "XDG_PICTURES_DIR", &home()).unwrap_or_else(|| home().join("Pictures"))
}

/// Reads a line such as `XDG_PICTURES_DIR="$HOME/Bilder"`. The home folder itself stands for a
/// folder that the user does not have.
fn user_dir(listed: &str, name: &str, home: &Path) -> Option<PathBuf> {
    let value = listed.lines().find_map(|line| {
        let value = line.trim().strip_prefix(name)?.trim_start().strip_prefix('=')?;
        value.trim().strip_prefix('"')?.strip_suffix('"')
    })?;
    // The file is written for a shell, where a backslash keeps the next letter as it is.
    let mut letters = value.chars();
    let mut path = String::new();
    while let Some(letter) = letters.next() {
        path.extend(if letter == '\\' { letters.next() } else { Some(letter) });
    }
    let path = match path.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(path),
    };
    (path.has_root() && path != home).then_some(path)
}

pub fn home() -> PathBuf {
    env::home_dir().filter(|home| home.is_absolute()).unwrap_or_else(|| PathBuf::from("/"))
}

fn data_home() -> PathBuf {
    from_env("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
}

/// Relative paths are invalid here and have to be ignored.
fn from_env(name: &str) -> Option<PathBuf> {
    env::var_os(name).map(PathBuf::from).filter(|path| Path::is_absolute(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_can_have_a_name_in_any_language() {
        let listed = "# made by xdg-user-dirs-update\n\
            XDG_DESKTOP_DIR=\"$HOME/Masaüstü\"\n\
            XDG_PICTURES_DIR=\"$HOME/Resimler\"\n\
            XDG_MUSIC_DIR=\"/data/a \\\"loud\\\" one\"\n\
            XDG_VIDEOS_DIR=\"$HOME/\"\n\
            XDG_DOCUMENTS_DIR=\"papers\"\n";
        let find = |name| user_dir(listed, name, Path::new("/home/ada"));
        assert_eq!(find("XDG_PICTURES_DIR"), Some("/home/ada/Resimler".into()));
        assert_eq!(find("XDG_MUSIC_DIR"), Some("/data/a \"loud\" one".into()));
        // Neither of these is a folder to put something into.
        assert_eq!(find("XDG_VIDEOS_DIR"), None);
        assert_eq!(find("XDG_DOCUMENTS_DIR"), None);
        assert_eq!(find("XDG_TEMPLATES_DIR"), None);
    }
}
