//! Theme, accent colour, glass and animations, and the island at the top of the screen.

use copyard_core::settings::{Accent, IslandMode, ThemeMode};
use copyard_platform::window::{CAN_HAVE_GLASS, accent_color};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window, px};

use super::{
    Content, drawings,
    page::{Section, Setting, choose, sections, set},
};
use crate::{
    model::Model,
    theme::{ActiveTheme, Theme},
    ui::{Swatch, Switch, Tile, row, tiles},
};

pub struct AppearancePage {
    model: Entity<Model>,
    _changes: Subscription,
}

impl Content for AppearancePage {
    fn new(model: Entity<Model>, _: &mut Window, cx: &mut Context<Self>) -> AppearancePage {
        let changes = cx.observe(&model, |_, _, cx| cx.notify());
        AppearancePage { model, _changes: changes }
    }
}

const THEMES: [(ThemeMode, &str, Option<bool>); 3] = [
    (ThemeMode::System, "Like the system", None),
    (ThemeMode::Light, "Light", Some(false)),
    (ThemeMode::Dark, "Dark", Some(true)),
];

const ACCENTS: [(Accent, &str); 7] = [
    (Accent::Denim, "Denim"),
    (Accent::Moss, "Moss"),
    (Accent::Iris, "Iris"),
    (Accent::Berry, "Berry"),
    (Accent::Clay, "Clay"),
    (Accent::Graphite, "Graphite"),
    (Accent::System, "System"),
];

const ISLANDS: [(IslandMode, &str); 4] = [
    (IslandMode::Off, "Never"),
    (IslandMode::Stack, "For a stack"),
    (IslandMode::Helpful, "When it can help"),
    (IslandMode::Always, "After every copy"),
];

impl Render for AppearancePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let settings = self.model.read(cx).settings();
        let (appearance, island) = (&settings.appearance, settings.island.mode);
        let accent = appearance.accent;
        let themes = THEMES.map(|(mode, name, dark)| {
            let on_choose = choose(&self.model, mode, |settings, mode| settings.appearance.theme = mode);
            Tile::new(name, name, appearance.theme == mode, drawings::theme(dark, accent), on_choose)
        });
        // Not every system has a colour of its own.
        let is_there = |other| other != Accent::System || other == accent || accent_color().is_some();
        let swatches = ACCENTS.into_iter().filter(|(other, _)| is_there(*other)).map(|(other, name)| {
            let color = Theme::new(theme.dark, other, false).accent;
            let on_choose =
                choose(&self.model, other, |settings, accent| settings.appearance.accent = accent);
            Swatch::new(name, name, color, accent == other, on_choose)
        });
        let islands = ISLANDS.map(|(mode, name)| {
            let on_choose = choose(&self.model, mode, |settings, mode| settings.island.mode = mode);
            Tile::new(name, name, island == mode, drawings::island(mode, &theme), on_choose).height(84.)
        });
        let glass = CAN_HAVE_GLASS.then(|| {
            Setting::new("Glass").help("The panel lets what is behind it shine through.").control(
                Switch::new(
                    "glass",
                    "Glass",
                    appearance.glass,
                    set(&self.model, |settings, on| settings.appearance.glass = on),
                ),
            )
        });
        sections()
            .child(Section::new("Theme").bare().line(tiles(themes)))
            .child(Section::new("Accent color").bare().line(
                // The first name starts below the title.
                row().mx(px(-10.)).flex_wrap().justify_between().children(swatches),
            ))
            .child(Section::new("").lines(glass).line(Setting::new("Animations").control(Switch::new(
                "animations",
                "Animations",
                appearance.animations,
                set(&self.model, |settings, on| settings.appearance.animations = on),
            ))))
            .child(
                Section::new("Island")
                    .note(
                        "A small sign at the top of the screen. It counts a stack, asks when a copy fits \
                         into a folder, and says when one was not kept.",
                    )
                    .bare()
                    .line(tiles(islands)),
            )
    }
}
