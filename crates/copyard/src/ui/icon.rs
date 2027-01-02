//! The icons, embedded in the program. They come from Microsoft's Fluent UI System Icons
//! (MIT, see `assets/icons/LICENSE`).

use std::borrow::Cow;

use gpui::{
    App, AssetSource, IntoElement, Pixels, RenderOnce, Result, SharedString, StyleRefinement, Styled, Svg,
    Transformation, Window, svg,
};

macro_rules! icons {
    ($($name:ident = $file:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($name,)*
        }

        impl Icon {
            const ALL: &'static [Icon] = &[$(Icon::$name,)*];

            pub(super) fn path(self) -> &'static str {
                match self {
                    $(Icon::$name => concat!("icons/", $file, ".svg"),)*
                }
            }

            fn bytes(self) -> &'static [u8] {
                match self {
                    $(Icon::$name => include_bytes!(concat!("../../assets/icons/", $file, ".svg")),)*
                }
            }
        }
    };
}

icons! {
    Add = "add",
    AddSmall = "add-small",
    Airplane = "airplane",
    Apps = "apps",
    Archive = "archive",
    ArrowLeft = "arrow-left",
    ArrowRight = "arrow-right",
    ArrowSwap = "arrow-swap",
    ArrowUpRight = "arrow-up-right",
    Bank = "bank",
    Book = "book",
    Bot = "bot",
    Blur = "blur",
    Briefcase = "briefcase",
    Bug = "bug",
    Calendar = "calendar",
    Cart = "cart",
    Chat = "chat",
    Check = "check",
    ChevronDown = "chevron-down",
    ChevronLeft = "chevron-left",
    ChevronRight = "chevron-right",
    CircleHalf = "circle-half",
    Clipboard = "clipboard",
    Clock = "clock",
    Code = "code",
    Color = "color",
    Console = "console",
    ContactCard = "contact-card",
    Copy = "copy",
    Cursor = "cursor",
    Database = "database",
    Delete = "delete",
    Desktop = "desktop",
    Devices = "devices",
    Dismiss = "dismiss",
    DismissSmall = "dismiss-small",
    Document = "document",
    Download = "download",
    Drag = "drag",
    Edit = "edit",
    Ellipse = "ellipse",
    Eye = "eye",
    EyeOff = "eye-off",
    Files = "files",
    Filter = "filter",
    Folder = "folder",
    FolderAdd = "folder-add",
    FolderBack = "folder-back",
    FolderFront = "folder-front",
    FolderSmall = "folder-small",
    Food = "food",
    Form = "form",
    Games = "games",
    Globe = "globe",
    Grid = "grid",
    Heart = "heart",
    HeartPulse = "heart-pulse",
    Highlight = "highlight",
    History = "history",
    Image = "image",
    Info = "info",
    Keyboard = "keyboard",
    Library = "library",
    Lightbulb = "lightbulb",
    Line = "line",
    Link = "link",
    List = "list",
    Lock = "lock",
    Mail = "mail",
    Merge = "merge",
    Money = "money",
    Moon = "moon",
    More = "more",
    Movies = "movies",
    Note = "note",
    Number = "number",
    NumberCircle = "number-circle",
    OnScreen = "on-screen",
    Open = "open",
    Oval = "oval",
    PaintBrush = "paint-brush",
    Palette = "palette",
    PanelRight = "panel-right",
    Password = "password",
    Paste = "paste",
    Pause = "pause",
    Pen = "pen",
    Phone = "phone",
    Pin = "pin",
    PinFilled = "pin-filled",
    PinSmall = "pin-small",
    Plain = "plain",
    Play = "play",
    Power = "power",
    Rectangle = "rectangle",
    Redo = "redo",
    Rename = "rename",
    Save = "save",
    ScanText = "scan-text",
    Screenshot = "screenshot",
    Search = "search",
    Select = "select",
    Settings = "settings",
    Shield = "shield",
    Sidebar = "sidebar",
    Smartphone = "smartphone",
    Sound = "sound",
    Sparkle = "sparkle",
    SparkleSmall = "sparkle-small",
    Stack = "stack",
    Tag = "tag",
    Text = "text",
    TextMore = "text-more",
    TextT = "text-t",
    Undo = "undo",
    Video = "video",
    Wallet = "wallet",
    Wand = "wand",
    Warning = "warning",
    WindowMaximize = "window-maximize",
    WindowMinimize = "window-minimize",
    WindowRestore = "window-restore",
}

impl Icon {
    /// The icon in this size, square.
    pub fn size(self, size: impl Into<Pixels>) -> Glyph {
        Glyph(svg().path(self.path()).size(size.into()).flex_none())
    }
}

/// An icon on its way to the screen. It has the colour of the text around it, unless it is
/// given another one.
#[derive(IntoElement)]
pub struct Glyph(Svg);

impl Glyph {
    /// Draws it larger, turned or somewhere else. The place it takes up stays the same.
    pub fn transformed(self, transformation: Transformation) -> Self {
        Glyph(self.0.with_transformation(transformation))
    }
}

impl Styled for Glyph {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl RenderOnce for Glyph {
    fn render(mut self, window: &mut Window, _: &mut App) -> impl IntoElement {
        // GPUI draws nothing for an SVG without a colour of its own.
        if self.0.style().text.color.is_none() {
            self.0 = self.0.text_color(window.text_style().color);
        }
        self.0
    }
}

/// Hands the embedded files to GPUI.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon = Icon::ALL.iter().find(|icon| icon.path() == path);
        Ok(icon.map(|icon| Cow::Borrowed(icon.bytes())))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let paths = Icon::ALL.iter().map(|icon| icon.path());
        Ok(paths.filter(|icon| icon.starts_with(path)).map(SharedString::from).collect())
    }
}
