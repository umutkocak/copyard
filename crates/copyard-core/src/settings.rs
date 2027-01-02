//! What the user can change, stored as readable JSON.
//!
//! Every field has a default, unknown fields are ignored and a broken file never stops
//! the app from starting.

mod file;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{GroupId, Millis};

pub use file::{PATIENCE, SettingsFile};

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub general: General,
    pub shortcuts: Shortcuts,
    pub panel: Panel,
    pub appearance: Appearance,
    pub capture: Capture,
    pub history: History,
    pub island: Island,
    pub smart: Smart,
    pub screenshots: Screenshots,
    pub assistants: Assistants,
    pub devices: Devices,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// The language of the interface, such as `tr`. Empty for the one of the system.
    pub language: String,
    pub launch_at_login: bool,
    /// Asks GitHub for a newer release once a day. Off until the user turns it on.
    pub check_for_updates: bool,
    /// Also puts a newer version in place while nobody uses Copyard, where it can do that.
    pub install_updates: bool,
    /// The welcome clips were added once.
    pub welcomed: bool,
    /// The guide was open once, or the user did not want it.
    pub guided: bool,
}

/// Global shortcuts, written like `ctrl+shift+v`. An empty string turns one off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    /// Opens the panel in [`Panel::view`].
    pub open_panel: String,
    /// Opens the panel in the other view, just this once.
    pub open_other: String,
    /// Starts or ends collecting copies into a stack.
    pub toggle_stack: String,
    /// Pastes the newest clip without formatting.
    pub paste_plain: String,
    pub pause_capture: String,
    /// Takes a picture of a part of the screen.
    pub screenshot: String,
    /// Copies the words in a part of the screen.
    pub read_screen: String,
}

/// The two faces of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelView {
    /// Folders, cards and the details of a clip side by side.
    #[default]
    Hybrid,
    /// A menu with one line for every clip.
    Compact,
}

impl PanelView {
    pub fn other(self) -> PanelView {
        match self {
            PanelView::Hybrid => PanelView::Compact,
            PanelView::Compact => PanelView::Hybrid,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelPosition {
    #[default]
    Cursor,
    Center,
    Remembered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    OneLine,
    #[default]
    Standard,
    Roomy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnClick {
    /// One click pastes.
    #[default]
    Paste,
    /// One click selects, a double click pastes.
    Select,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub view: PanelView,
    pub position: PanelPosition,
    pub density: Density,
    pub on_click: OnClick,
    /// Paste into the app in front. Off means the clip is only copied.
    pub paste_directly: bool,
    /// Width of the list and height of the hybrid view, in logical pixels.
    pub width: f32,
    pub height: f32,
    /// The details of the chosen clip are open next to the list.
    pub details: bool,
    /// Today, yesterday and the last week are listed below the whole history.
    pub days: bool,
    /// The groups that make themselves are listed below their title.
    pub topics: bool,
    /// Shared screens, recordings and screenshots leave out the windows that show clips.
    pub hidden_in_captures: bool,
    /// Folders whose inner folders are hidden.
    pub folded: Vec<GroupId>,
    /// Last place of the panel, for [`PanelPosition::Remembered`].
    pub place: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    /// The blue of the pocket in the logo.
    #[default]
    Denim,
    Moss,
    Iris,
    Berry,
    Clay,
    Graphite,
    /// The accent colour of the operating system.
    System,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: ThemeMode,
    pub accent: Accent,
    /// Blurred glass behind the panel. Off means solid surfaces.
    pub glass: bool,
    /// Clearer glass with light on its edges. macOS brings its own since version 26.
    pub liquid: bool,
    pub animations: bool,
}

/// What gets recorded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Capture {
    pub paused: bool,
    pub text: bool,
    /// Keep HTML and RTF next to plain text.
    pub formatting: bool,
    pub images: bool,
    /// Read the words in pictures, so search finds them.
    pub image_text: bool,
    pub files: bool,
    /// Keep the address of the page something was copied from.
    pub pages: bool,
    /// Bytes. Larger text is skipped.
    pub max_text: u64,
    /// Bytes of the PNG. Larger images are skipped.
    pub max_image: u64,
    /// Skip what password managers mark as private.
    pub respect_private: bool,
    /// Skip text that looks like a password or key instead of only hiding it in lists.
    pub skip_secrets: bool,
    /// [`crate::SourceApp::key`] of apps that are never recorded.
    pub ignored_apps: Vec<String>,
}

/// How much is kept. Zero means no limit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub max_clips: u32,
    pub max_days: u32,
    pub max_bytes: u64,
    /// How long a password or key stays after it was last used, in minutes. Nothing goes away by
    /// itself that the user did not ask for, so this is off until someone turns it on.
    pub max_secret_minutes: u32,
    pub clear_on_quit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IslandMode {
    Off,
    /// Only while a stack is being collected or pasted.
    Stack,
    /// Also when there is something to say about a copy: a folder that fits, or that it was
    /// not kept.
    #[default]
    Helpful,
    /// Also confirms every copy for a moment.
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IslandLook {
    /// Black and one with the edge of the screen, like the notch of a MacBook.
    #[default]
    Notch,
    /// A pill a little below the edge. A screen with a real notch never shows it.
    Floating,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Island {
    pub mode: IslandMode,
    pub look: IslandLook,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Smart {
    /// Suggest a group for new clips.
    pub suggest: bool,
    /// Put a clip into a group without asking when the suggestion is certain.
    pub file_automatically: bool,
    /// Use the downloaded language model for suggestions.
    pub use_model: bool,
    /// Sort clips by what they are about, without folders. See [`crate::topics`].
    pub topics: bool,
}

/// Pictures of the screen.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Screenshots {
    /// Where the pictures are saved. `None` means the folder for screenshots among the
    /// user's pictures.
    pub folder: Option<PathBuf>,
    /// Whether every picture also becomes a file, not only those saved on purpose.
    pub save: bool,
}

/// What AI assistants may do through `copyard mcp`. Passwords, keys and clips from
/// [`Capture::ignored_apps`] stay out of their sight whatever is chosen here.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Assistants {
    /// Off until the user turns it on.
    pub allowed: bool,
    /// Assistants only see these folders and the ones inside them. `None` means everything.
    pub folders: Option<Vec<GroupId>>,
    /// They may also add clips.
    pub can_save: bool,
}

/// Whether the clips are the same on all devices of the user.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Devices {
    /// On from the moment the first one is connected.
    pub on: bool,
    /// How the other devices call this one. Empty for the name the computer has.
    pub name: String,
    /// The devices also find each other when they are not in the same network. Servers on the
    /// internet help with that; they see no clips.
    pub anywhere: bool,
    /// The address of a server of one's own for that, instead of the ones of the iroh project.
    pub relay: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
        Shortcuts {
            open_panel: format!("{modifier}+shift+v"),
            open_other: String::new(),
            toggle_stack: String::new(),
            paste_plain: String::new(),
            pause_capture: String::new(),
            screenshot: if cfg!(target_os = "macos") { "cmd+shift+2" } else { "ctrl+printscreen" }.to_owned(),
            read_screen: String::new(),
        }
    }
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            view: PanelView::default(),
            position: PanelPosition::default(),
            density: Density::default(),
            on_click: OnClick::default(),
            paste_directly: true,
            width: 444.0,
            height: 592.0,
            details: true,
            days: true,
            topics: true,
            hidden_in_captures: false,
            folded: Vec::new(),
            place: None,
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            theme: ThemeMode::System,
            accent: Accent::Denim,
            glass: true,
            liquid: cfg!(target_os = "macos"),
            animations: true,
        }
    }
}

impl Default for Capture {
    fn default() -> Self {
        Capture {
            paused: false,
            text: true,
            formatting: true,
            images: true,
            image_text: true,
            files: true,
            pages: true,
            max_text: 4 << 20,
            max_image: 32 << 20,
            respect_private: true,
            skip_secrets: false,
            ignored_apps: Vec::new(),
        }
    }
}

impl Default for History {
    fn default() -> Self {
        History {
            max_clips: 5_000,
            max_days: 0,
            max_bytes: 2 << 30,
            max_secret_minutes: 0,
            clear_on_quit: false,
        }
    }
}

impl History {
    /// When a password or key is erased that was last used at `used_at`. `None` means that
    /// it stays as long as everything else.
    pub fn secret_due(&self, used_at: Millis) -> Option<Millis> {
        let minutes = Millis::from(self.max_secret_minutes);
        (minutes > 0).then(|| used_at + minutes * 60_000)
    }
}

impl Default for Smart {
    fn default() -> Self {
        Smart { suggest: true, file_automatically: false, use_model: false, topics: true }
    }
}
