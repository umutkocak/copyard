//! Colours. Every view takes them from here, so light, dark and the accent colours stay
//! in step.

use copyard_core::{
    GroupColor,
    settings::{Accent, Appearance, ThemeMode},
};
use copyard_platform::window::has_liquid_glass;
use gpui::{App, Global, Hsla, WindowAppearance, rgb, rgba};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// How much light is on the edges of the panes, from 0 to 1. See [`crate::ui::pane`].
    pub shine: f32,
    /// Text, strongest first.
    pub ink: Hsla,
    pub ink2: Hsla,
    pub ink3: Hsla,
    /// Background of ordinary windows, and what holds together the lines on it.
    pub window: Hsla,
    pub sheet: Hsla,
    /// The floating panes. See-through when there is glass behind them.
    pub surface: Hsla,
    /// The light edge around a pane.
    pub rim: Hsla,
    /// Menus and tooltips. Always solid enough to read over anything.
    pub popover: Hsla,
    pub card: Hsla,
    pub card_hover: Hsla,
    /// A raised piece on a surface: the chosen pill, a switch knob's track, a key cap.
    pub chip: Hsla,
    pub field: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    /// The accent as text and as a tint on a surface.
    pub accent_ink: Hsla,
    pub accent_wash: Hsla,
    /// Pins, in the amber of the stitches in the logo.
    pub pin: Hsla,
    /// Behind the part of a text that matches the search.
    pub mark: Hsla,
    pub danger: Hsla,
    /// Behind `on_accent`, for the button that removes something.
    pub danger_fill: Hsla,
    pub warning: Hsla,
}

impl Global for Theme {}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

impl Theme {
    /// `glass` says whether something blurred is really behind the panel.
    pub fn new(dark: bool, accent: Accent, glass: bool) -> Theme {
        let theme = if dark { dark_theme(accent) } else { light_theme(accent) };
        if glass { theme } else { theme.solid() }
    }

    /// The same on Liquid Glass: clearer, and with light on the edges instead of a line. The glass of
    /// macOS has light of its own, but our colour lies on top of it and takes some away.
    pub fn liquid(self) -> Theme {
        let native = has_liquid_glass();
        // Text has to stay readable over a white window and over a black one.
        let surface = match (self.dark, native) {
            (true, false) => rgba(0x12151BA8),
            (true, true) => rgba(0x12151B80),
            (false, false) => rgba(0xF5F8FC99),
            (false, true) => rgba(0xF5F8FC73),
        };
        Theme {
            surface: surface.into(),
            rim: gpui::white().opacity(if self.dark { 0.26 } else { 0.6 }),
            shine: if native { 0.5 } else { 1. },
            ..self
        }
    }

    /// The same without glass, for drawings of the panel.
    pub fn solid(self) -> Theme {
        let (surface, rim) = if self.dark { (0x1D2026, 0x343842) } else { (0xF3F6F9, 0xD9DEE4) };
        Theme { surface: rgb(surface).into(), rim: rgb(rim).into(), ..self }
    }

    /// The line around an ordinary window. It is only there to tell it from what is behind it.
    pub fn edge(&self) -> Hsla {
        self.window.blend(self.ink.opacity(if self.dark { 0.055 } else { 0.075 }))
    }

    /// Between the lines of a sheet.
    pub fn hairline(&self) -> Hsla {
        self.line.opacity(0.55)
    }

    /// The colour of a folder.
    pub fn group(&self, color: GroupColor) -> Hsla {
        let (light, dark) = match color {
            GroupColor::Slate => (0x7C868D, 0x9AA5AC),
            GroupColor::Red => (0xE0484D, 0xF0656A),
            GroupColor::Orange => (0xE8762D, 0xF28B47),
            GroupColor::Amber => (0xD39A12, 0xE5B23C),
            GroupColor::Green => (0x2C9E63, 0x46BB80),
            GroupColor::Teal => (0x119AA0, 0x34B8BD),
            GroupColor::Blue => (0x3673F5, 0x5C93FF),
            GroupColor::Violet => (0x8455F0, 0xA17BFA),
            GroupColor::Pink => (0xDB4C94, 0xEF6FAE),
        };
        rgb(if self.dark { dark } else { light }).into()
    }
}

/// Whether the interface should be dark, given what the system uses.
pub fn is_dark(mode: ThemeMode, system: WindowAppearance) -> bool {
    match mode {
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
        ThemeMode::System => {
            matches!(system, WindowAppearance::Dark | WindowAppearance::VibrantDark)
        }
    }
}

/// Makes `appearance` the active theme of the whole app.
pub fn apply(appearance: &Appearance, system: WindowAppearance, glass: bool, cx: &mut App) {
    let theme = Theme::new(is_dark(appearance.theme, system), appearance.accent, glass);
    let theme = if glass && appearance.liquid { theme.liquid() } else { theme };
    if cx.try_global::<Theme>() == Some(&theme) {
        return;
    }
    style_base_controls(&theme, cx);
    cx.set_global(theme);
    cx.refresh_windows();
}

/// Passes our colours on to the text fields and scroll bars that come from `gpui-base`.
fn style_base_controls(theme: &Theme, cx: &mut App) {
    use gpui_base::{ScrollbarMode, ScrollbarStyles, ScrollbarTheme, ThemeAppearance};
    let base = gpui_base::Theme::global_mut(cx);
    base.appearance = if theme.dark { ThemeAppearance::Dark } else { ThemeAppearance::Light };
    let colors = &mut base.tokens.colors;
    colors.foreground = theme.ink;
    colors.muted_foreground = theme.ink3;
    colors.primary = theme.accent_ink;
    colors.ring = theme.accent_ink;
    let thumb = theme.ink3.opacity(0.45);
    let active = theme.ink3.opacity(0.8);
    base.scrollbar = ScrollbarTheme::new().with_mode(ScrollbarMode::Scrolling).with_styles(
        ScrollbarStyles::default()
            .thumb(|style| style.bg(thumb).width(gpui::px(4.)).inset(gpui::px(3.)).radius(gpui::px(2.)))
            .thumb_hover(|style| {
                style.bg(active).width(gpui::px(6.)).inset(gpui::px(3.)).radius(gpui::px(3.))
            })
            .thumb_active(|style| {
                style.bg(active).width(gpui::px(6.)).inset(gpui::px(3.)).radius(gpui::px(3.))
            }),
    );
}

fn light_theme(accent: Accent) -> Theme {
    let accent = AccentTones::of(accent, false);
    Theme {
        dark: false,
        shine: 0.,
        ink: rgb(0x15191B).into(),
        ink2: rgba(0x15191BC4).into(),
        ink3: rgba(0x15191B9E).into(),
        window: rgb(0xF4F6F9).into(),
        sheet: rgb(0xFFFFFF).into(),
        surface: rgba(0xF3F6F9BD).into(),
        rim: rgba(0xFFFFFF9E).into(),
        popover: rgb(0xFDFEFF).into(),
        card: rgba(0xFFFFFF9E).into(),
        card_hover: rgba(0xFFFFFFE6).into(),
        chip: rgb(0xFFFFFF).into(),
        field: rgba(0x15191B10).into(),
        line: rgba(0x15191B15).into(),
        line_strong: rgba(0x15191B2E).into(),
        accent: accent.fill,
        on_accent: rgb(0xFFFFFF).into(),
        accent_ink: accent.ink,
        accent_wash: accent.fill.opacity(0.13),
        pin: rgb(0xE8930C).into(),
        mark: rgba(0xFFC23B8C).into(),
        danger: rgb(0xC9343A).into(),
        danger_fill: rgb(0xC9343A).into(),
        warning: rgb(0xA86400).into(),
    }
}

fn dark_theme(accent: Accent) -> Theme {
    let accent = AccentTones::of(accent, true);
    Theme {
        dark: true,
        shine: 0.,
        ink: rgb(0xF1F4F6).into(),
        ink2: rgba(0xF1F4F6C4).into(),
        ink3: rgba(0xF1F4F699).into(),
        window: rgb(0x181B20).into(),
        sheet: rgba(0xFFFFFF0B).into(),
        surface: rgba(0x171A20BD).into(),
        rim: rgba(0xFFFFFF1C).into(),
        popover: rgb(0x272B32).into(),
        card: rgba(0xFFFFFF11).into(),
        card_hover: rgba(0xFFFFFF1E).into(),
        chip: rgba(0xFFFFFF26).into(),
        field: rgba(0xFFFFFF16).into(),
        line: rgba(0xFFFFFF17).into(),
        line_strong: rgba(0xFFFFFF33).into(),
        accent: accent.fill,
        on_accent: rgb(0xFFFFFF).into(),
        accent_ink: accent.ink,
        accent_wash: accent.ink.opacity(0.18),
        pin: rgb(0xFFC04D).into(),
        mark: rgba(0xFFC23B59).into(),
        danger: rgb(0xFF7B80).into(),
        danger_fill: rgb(0xC93A41).into(),
        warning: rgb(0xF0B14A).into(),
    }
}

/// White text on `fill`, and `ink` on a surface, both keep a contrast of at least 4.5.
struct AccentTones {
    fill: Hsla,
    ink: Hsla,
}

impl AccentTones {
    fn of(accent: Accent, dark: bool) -> AccentTones {
        let (light_fill, dark_fill, dark_ink) = match accent {
            Accent::Denim => (0x2B5FD4, 0x2F66DE, 0x82B0FF),
            Accent::Moss => (0x0F7B5C, 0x12805F, 0x55CFA7),
            Accent::Iris => (0x5A4ED4, 0x6458DD, 0xAAA1FF),
            Accent::Berry => (0xB53066, 0xBB386D, 0xFF93BC),
            Accent::Clay => (0xAE4C1C, 0xB24F1F, 0xFFA377),
            Accent::Graphite => (0x3B4348, 0x566067, 0xC3CCD1),
            Accent::System => return AccentTones::of_system(dark),
        };
        if dark {
            AccentTones { fill: rgb(dark_fill).into(), ink: rgb(dark_ink).into() }
        } else {
            AccentTones { fill: rgb(light_fill).into(), ink: rgb(light_fill).into() }
        }
    }

    fn of_system(dark: bool) -> AccentTones {
        let Some([r, g, b]) = copyard_platform::window::accent_color() else {
            return AccentTones::of(Accent::Denim, dark);
        };
        let base: Hsla = rgb(u32::from_be_bytes([0, r, g, b])).into();
        let fill = with_contrast(base, rgb(0xFFFFFF).into(), -0.01);
        let ink = if dark { with_contrast(base, rgb(0x181B20).into(), 0.01) } else { fill };
        AccentTones { fill, ink }
    }
}

/// Changes the lightness of `color` in steps until text of it on `other`, or the other way
/// round, is easy to read.
fn with_contrast(mut color: Hsla, other: Hsla, step: f32) -> Hsla {
    while contrast(color, other) < 4.5 && (0.02..0.98).contains(&color.l) {
        color.l += step;
    }
    color
}

pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn luminance(color: Hsla) -> f32 {
    let color = color.to_rgb();
    let linear = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCENTS: [Accent; 6] =
        [Accent::Denim, Accent::Moss, Accent::Iris, Accent::Berry, Accent::Clay, Accent::Graphite];

    #[test]
    fn liquid_glass_is_readable_over_anything() {
        for (dark, worst) in [(true, 0xFFFFFF), (false, 0x000000)] {
            let theme = Theme::new(dark, Accent::Denim, true).liquid();
            let behind: Hsla = rgb(worst).into();
            // What is behind a pane is blurred, so it is never as bright or dark as this for long.
            let ground = behind.blend(theme.surface);
            assert!(contrast(theme.ink, ground) >= 4.5, "dark {dark}: {}", contrast(theme.ink, ground));
        }
    }

    #[test]
    fn text_is_readable_in_every_theme() {
        for dark in [false, true] {
            for accent in ACCENTS {
                let theme = Theme::new(dark, accent, false);
                assert!(contrast(theme.on_accent, theme.accent) >= 4.5, "{accent:?} fill, dark {dark}");
                assert!(contrast(theme.accent_ink, theme.window) >= 4.5, "{accent:?} ink, dark {dark}");
                for (name, ink) in [("ink2", theme.ink2), ("ink3", theme.ink3)] {
                    let seen = theme.surface.blend(ink);
                    assert!(contrast(seen, theme.surface) >= 4.5, "{name}, dark {dark}");
                }
                assert!(contrast(theme.danger, theme.window) >= 4.5, "danger, dark {dark}");
                assert!(contrast(theme.on_accent, theme.danger_fill) >= 4.5, "danger fill, dark {dark}");
            }
        }
    }
}
