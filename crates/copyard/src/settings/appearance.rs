//! Theme, accent colour, glass and animations, and the island at the top of the screen.

use copyard_core::{
    lang::text,
    mark,
    settings::{Accent, IslandLook, IslandMode, ThemeMode},
    t,
};
use copyard_platform::window::{CAN_HAVE_GLASS, accent_color};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window, px};

use super::{
    Content, drawings,
    page::{Section, Setting, choose, sections, set, sheet},
};
use crate::{
    model::Model,
    theme::{ActiveTheme, Theme},
    ui::{Segmented, Swatch, Switch, Tile, row, tiles},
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
    (ThemeMode::System, mark!("Like the system"), None),
    (ThemeMode::Light, mark!("Light"), Some(false)),
    (ThemeMode::Dark, mark!("Dark"), Some(true)),
];

const ACCENTS: [(Accent, &str); 7] = [
    (Accent::Denim, mark!("Denim")),
    (Accent::Moss, mark!("Moss")),
    (Accent::Iris, mark!("Iris")),
    (Accent::Berry, mark!("Berry")),
    (Accent::Clay, mark!("Clay")),
    (Accent::Graphite, mark!("Graphite")),
    (Accent::System, mark!("System")),
];

const ISLANDS: [(IslandMode, &str); 4] = [
    (IslandMode::Off, mark!("Never")),
    (IslandMode::Stack, mark!("For a stack")),
    (IslandMode::Helpful, mark!("When it can help")),
    (IslandMode::Always, mark!("After every copy")),
];

const LOOKS: [(IslandLook, &str); 2] =
    [(IslandLook::Notch, mark!("Notch")), (IslandLook::Floating, mark!("Floating"))];

impl Render for AppearancePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let settings = self.model.read(cx).settings();
        let (appearance, island) = (&settings.appearance, &settings.island);
        let accent = appearance.accent;
        let themes = THEMES.map(|(mode, name, dark)| {
            let on_choose = choose(&self.model, mode, |settings, mode| settings.appearance.theme = mode);
            Tile::new(name, text(name), appearance.theme == mode, drawings::theme(dark, accent), on_choose)
        });
        // Not every system has a colour of its own.
        let is_there = |other| other != Accent::System || other == accent || accent_color().is_some();
        let swatches = ACCENTS.into_iter().filter(|(other, _)| is_there(*other)).map(|(other, name)| {
            let color = Theme::new(theme.dark, other, false).accent;
            let on_choose =
                choose(&self.model, other, |settings, accent| settings.appearance.accent = accent);
            Swatch::new(name, text(name), color, accent == other, on_choose)
        });
        let islands = ISLANDS.map(|(mode, name)| {
            let on_choose = choose(&self.model, mode, |settings, mode| settings.island.mode = mode);
            let drawing = drawings::island(mode, island.look, &theme);
            Tile::new(name, text(name), island.mode == mode, drawing, on_choose).height(84.)
        });
        let look = Setting::new(t!("Shape")).control(Segmented::new(
            "look",
            t!("Shape"),
            &LOOKS.map(|(look, name)| (look, text(name))),
            island.look,
            set(&self.model, |settings, look| settings.island.look = look),
        ));
        // Whoever chooses the other shape there would wait for it in vain.
        let look = match cfg!(target_os = "macos") {
            true => look.help(t!("Around the camera of a MacBook it is always the notch.")),
            false => look,
        };
        let glass = CAN_HAVE_GLASS.then(|| {
            Setting::new(t!("Glass")).help(t!("The panel lets what is behind it shine through.")).control(
                Switch::new(
                    "glass",
                    t!("Glass"),
                    appearance.glass,
                    set(&self.model, |settings, on| settings.appearance.glass = on),
                ),
            )
        });
        let liquid = CAN_HAVE_GLASS.then(|| {
            Setting::new(t!("Liquid Glass")).help(t!("Clearer glass, with light on its edges.")).control(
                Switch::new(
                    "liquid",
                    t!("Liquid Glass"),
                    appearance.liquid && appearance.glass,
                    set(&self.model, |settings, on| settings.appearance.liquid = on),
                )
                .disabled(!appearance.glass),
            )
        });
        sections()
            .child(Section::new(t!("Theme")).bare().line(tiles(themes)))
            .child(Section::new(t!("Accent color")).bare().line(
                // The first name starts below the title.
                row().mx(px(-10.)).flex_wrap().justify_between().children(swatches),
            ))
            .child(Section::new("").lines(glass).lines(liquid).line(Setting::new(t!("Animations")).control(
                Switch::new(
                    "animations",
                    t!("Animations"),
                    appearance.animations,
                    set(&self.model, |settings, on| settings.appearance.animations = on),
                ),
            )))
            .child(
                Section::new(t!("Island"))
                    .note(t!(
                        "A small sign at the top of the screen. It counts a stack, asks when a copy fits \
                         into a folder, and says when one was not kept."
                    ))
                    .bare()
                    .line(tiles(islands))
                    .line(sheet(&theme).child(look)),
            )
    }
}
