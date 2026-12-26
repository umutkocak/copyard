//! Finding the picture file for an icon name, after the icon theme specification.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use super::dirs;

/// Every app may put its icon here, and themes fall back to it.
const COMMON_THEME: &str = "hicolor";
/// Smaller pictures look blurred at the size Copyard wants, so they are the last resort.
const USABLE_SIZE: u32 = 48;

/// The file for `name` that comes closest to `size` pixels, a PNG or an SVG.
pub fn find(name: &str, size: u32) -> Option<PathBuf> {
    let mut bases = vec![dirs::home().join(".icons")];
    bases.extend(dirs::data_dirs().into_iter().map(|dir| dir.join("icons")));
    let themes = themes(&bases, configured_theme());
    find_in(&bases, &themes, name, size).or_else(|| {
        let pixmaps = dirs::data_dirs().into_iter().map(|dir| dir.join("pixmaps"));
        pixmaps.into_iter().find_map(|folder| picture(&folder, without_ending(name)))
    })
}

/// The theme the user chose in GTK or KDE settings. GNOME keeps its choice in a database
/// that cannot be read without its libraries.
fn configured_theme() -> Option<String> {
    let config = dirs::config_home();
    let read = |file: &str, group: &str, key: &str| {
        let content = fs::read_to_string(config.join(file)).ok()?;
        Ini::parse(&content).value(group, key).map(|value| value.trim_matches('"').to_owned())
    };
    read("gtk-4.0/settings.ini", "Settings", "gtk-icon-theme-name")
        .or_else(|| read("gtk-3.0/settings.ini", "Settings", "gtk-icon-theme-name"))
        .or_else(|| read("kdeglobals", "Icons", "Theme"))
}

/// The themes to search: the chosen one with those it builds on, the common one, and then
/// everything installed, because some icon is better than none.
fn themes(bases: &[PathBuf], chosen: Option<String>) -> Vec<Theme> {
    let mut themes = Vec::new();
    if let Some(chosen) = chosen {
        add_with_parents(bases, &chosen, &mut themes);
    }
    add_with_parents(bases, COMMON_THEME, &mut themes);

    let mut installed: Vec<String> = bases
        .iter()
        .filter_map(|base| fs::read_dir(base).ok())
        .flat_map(|entries| entries.flatten())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    installed.sort();
    for name in installed {
        add_with_parents(bases, &name, &mut themes);
    }
    themes
}

fn add_with_parents(bases: &[PathBuf], name: &str, themes: &mut Vec<Theme>) {
    if themes.iter().any(|theme| theme.name == name) {
        return;
    }
    let index = bases.iter().find_map(|base| fs::read_to_string(base.join(name).join("index.theme")).ok());
    let Some(theme) = index.map(|index| Theme::parse(name, &index)) else {
        return;
    };
    let parents = theme.parents.clone();
    themes.push(theme);
    // The common theme comes after everything the chosen theme builds on.
    for parent in parents.iter().filter(|parent| *parent != COMMON_THEME) {
        add_with_parents(bases, parent, themes);
    }
}

fn find_in(bases: &[PathBuf], themes: &[Theme], name: &str, size: u32) -> Option<PathBuf> {
    let name = without_ending(name);
    if name.is_empty() || name.contains('/') {
        return None;
    }
    [USABLE_SIZE, 0].into_iter().find_map(|smallest| {
        themes.iter().find_map(|theme| {
            let folders = theme.folders.iter().filter(|folder| folder.largest >= smallest);
            let mut folders: Vec<_> = folders.map(|folder| (folder.distance(size), folder)).collect();
            folders.sort_by_key(|(distance, _)| *distance);
            folders.into_iter().find_map(|(_, folder)| {
                bases.iter().find_map(|base| picture(&base.join(&theme.name).join(&folder.path), name))
            })
        })
    })
}

fn picture(folder: &Path, name: &str) -> Option<PathBuf> {
    ["png", "svg"]
        .into_iter()
        .map(|ending| folder.join(format!("{name}.{ending}")))
        .find(|path| path.is_file())
}

/// Old entries name a file instead of an icon.
fn without_ending(name: &str) -> &str {
    [".png", ".svg", ".xpm"].iter().find_map(|ending| name.strip_suffix(ending)).unwrap_or(name)
}

struct Theme {
    name: String,
    parents: Vec<String>,
    folders: Vec<Folder>,
}

/// A folder with icons, and the pixel sizes they are made for.
struct Folder {
    path: String,
    smallest: u32,
    largest: u32,
}

impl Theme {
    fn parse(name: &str, index: &str) -> Theme {
        let index = Ini::parse(index);
        let list = |key: &str| -> Vec<String> {
            let value = index.value("Icon Theme", key).unwrap_or_default();
            value.split(',').map(str::trim).filter(|part| !part.is_empty()).map(str::to_owned).collect()
        };
        let folders = [list("Directories"), list("ScaledDirectories")].concat();
        Theme {
            name: name.to_owned(),
            parents: list("Inherits"),
            folders: folders.into_iter().filter_map(|path| Folder::parse(path, &index)).collect(),
        }
    }
}

impl Folder {
    fn parse(path: String, index: &Ini) -> Option<Folder> {
        let number = |key: &str| index.value(&path, key).and_then(|value| value.parse::<u32>().ok());
        let size = number("Size")?;
        let (smallest, largest) = match index.value(&path, "Type") {
            Some("Fixed") => (size, size),
            Some("Scalable") => (number("MinSize").unwrap_or(size), number("MaxSize").unwrap_or(size)),
            _ => {
                let threshold = number("Threshold").unwrap_or(2);
                (size.saturating_sub(threshold), size.saturating_add(threshold))
            }
        };
        let scale = number("Scale").unwrap_or(1);
        Some(Folder {
            smallest: smallest.saturating_mul(scale),
            largest: largest.saturating_mul(scale),
            path,
        })
    }

    /// How badly the icons fit. Making a picture smaller looks better than the other way.
    fn distance(&self, size: u32) -> u32 {
        if size > self.largest {
            (size - self.largest).saturating_mul(8)
        } else {
            self.smallest.saturating_sub(size)
        }
    }
}

/// The groups of a file with `[groups]` of `key=value` lines. Large themes have a thousand of them.
struct Ini<'a>(HashMap<&'a str, HashMap<&'a str, &'a str>>);

impl<'a> Ini<'a> {
    fn parse(text: &'a str) -> Ini<'a> {
        let mut groups: HashMap<_, HashMap<_, _>> = HashMap::new();
        let mut group = "";
        for line in text.lines().map(str::trim) {
            if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
                group = name;
            } else if let Some((key, value)) = line.split_once('=') {
                groups.entry(group).or_default().entry(key.trim_end()).or_insert(value.trim_start());
            }
        }
        Ini(groups)
    }

    fn value(&self, group: &str, key: &str) -> Option<&'a str> {
        self.0.get(group)?.get(key).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "\
[Icon Theme]
Name=Test
Inherits=parent, hicolor
Directories=16x16/apps,48x48/apps,apps/256,scalable/apps,missing
ScaledDirectories=32x32@2/apps

[16x16/apps]
Size=16
Type=Fixed

[48x48/apps]
Size=48

[32x32@2/apps]
Size=32
Scale=2
Type=Fixed

[apps/256]
Size=256
Type=Fixed

[scalable/apps]
Size=128
MinSize=96
MaxSize=512
Type=Scalable
";

    /// Icon folders on disk, removed again at the end.
    struct Icons(PathBuf);

    impl Icons {
        fn new(test: &str) -> Icons {
            Icons(std::env::temp_dir().join(format!("copyard-icons-{test}-{}", std::process::id())))
        }

        fn add(&self, path: &str, content: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        fn find(&self, chosen: Option<&str>, name: &str) -> Option<String> {
            let bases = [self.0.clone()];
            let themes = themes(&bases, chosen.map(str::to_owned));
            let found = find_in(&bases, &themes, name, 64)?;
            Some(found.strip_prefix(&self.0).unwrap().to_str().unwrap().replace('\\', "/"))
        }
    }

    impl Drop for Icons {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_sizes() {
        let theme = Theme::parse("test", INDEX);
        assert_eq!(theme.parents, ["parent", "hicolor"]);
        let sizes: Vec<_> = theme
            .folders
            .iter()
            .map(|folder| (folder.path.as_str(), folder.smallest, folder.largest))
            .collect();
        assert_eq!(
            sizes,
            [
                ("16x16/apps", 16, 16),
                ("48x48/apps", 46, 50),
                ("apps/256", 256, 256),
                ("scalable/apps", 96, 512),
                ("32x32@2/apps", 64, 64),
            ]
        );
    }

    #[test]
    fn prefers_the_nearest_size_and_larger_over_smaller() {
        let icons = Icons::new("size");
        icons.add("hicolor/index.theme", INDEX);
        icons.add("hicolor/16x16/apps/a.png", "");
        assert_eq!(icons.find(None, "a").unwrap(), "hicolor/16x16/apps/a.png");
        icons.add("hicolor/48x48/apps/a.png", "");
        assert_eq!(icons.find(None, "a").unwrap(), "hicolor/48x48/apps/a.png");
        icons.add("hicolor/scalable/apps/a.svg", "");
        assert_eq!(icons.find(None, "a").unwrap(), "hicolor/scalable/apps/a.svg");
        icons.add("hicolor/32x32@2/apps/a.png", "");
        assert_eq!(icons.find(None, "a.png").unwrap(), "hicolor/32x32@2/apps/a.png");
    }

    #[test]
    fn searches_the_chosen_theme_then_its_parents_then_the_rest() {
        let icons = Icons::new("order");
        for theme in ["chosen", "hicolor", "parent", "a-other"] {
            icons.add(&format!("{theme}/index.theme"), INDEX);
        }
        icons.add("a-other/48x48/apps/a.png", "");
        assert_eq!(icons.find(Some("chosen"), "a").unwrap(), "a-other/48x48/apps/a.png");
        icons.add("hicolor/48x48/apps/a.png", "");
        assert_eq!(icons.find(Some("chosen"), "a").unwrap(), "hicolor/48x48/apps/a.png");
        icons.add("parent/48x48/apps/a.png", "");
        assert_eq!(icons.find(Some("chosen"), "a").unwrap(), "parent/48x48/apps/a.png");
        icons.add("chosen/16x16/apps/a.png", "");
        assert_eq!(icons.find(Some("chosen"), "a").unwrap(), "parent/48x48/apps/a.png");
        icons.add("chosen/48x48/apps/a.png", "");
        assert_eq!(icons.find(Some("chosen"), "a").unwrap(), "chosen/48x48/apps/a.png");
    }

    #[test]
    fn strange_names_find_nothing() {
        let icons = Icons::new("names");
        icons.add("hicolor/index.theme", INDEX);
        icons.add("secret.png", "");
        for name in ["", ".png", "../../../secret", "missing"] {
            assert_eq!(icons.find(Some("not-installed"), name), None, "{name}");
        }
    }

    #[test]
    fn reads_keys_of_the_right_group() {
        let ini = Ini::parse("a=0\n[One]\na=1\n[Two]\na = 2 \nb");
        assert_eq!(ini.value("One", "a"), Some("1"));
        assert_eq!(ini.value("Two", "a"), Some("2"));
        assert_eq!(ini.value("Two", "b"), None);
        assert_eq!(ini.value("Three", "a"), None);
    }
}
