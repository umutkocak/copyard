//! How the panel opens, looks and behaves.

use copyard_core::settings::{Density, OnClick, PanelPosition, PanelView};
use copyard_platform::{paste, window::CAN_HIDE_IN_CAPTURES};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Subscription, Window};

use super::{
    Content, drawings,
    page::{Section, Setting, choose, sections, set},
};
use crate::{
    model::Model,
    theme::ActiveTheme,
    ui::{Button, Segmented, Switch, Tile, tiles},
};

pub struct PanelPage {
    model: Entity<Model>,
    _changes: Subscription,
}

impl Content for PanelPage {
    fn new(model: Entity<Model>, _: &mut Window, cx: &mut Context<Self>) -> PanelPage {
        let changes = cx.observe(&model, |_, _, cx| cx.notify());
        PanelPage { model, _changes: changes }
    }
}

const POSITIONS: [(PanelPosition, &str); 3] = [
    (PanelPosition::Cursor, "At the pointer"),
    (PanelPosition::Center, "In the middle"),
    (PanelPosition::Remembered, "Where I left it"),
];

const DENSITIES: [(Density, &str); 3] =
    [(Density::OneLine, "Lines"), (Density::Standard, "Cards"), (Density::Roomy, "Large cards")];

const CLICKS: [(OnClick, &str); 2] = [(OnClick::Paste, "Pastes it"), (OnClick::Select, "Selects it")];

impl Render for PanelPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let panel = &self.model.read(cx).settings().panel;
        let view = |view: PanelView, name: &'static str, drawing| {
            let on_choose = choose(&self.model, view, |settings, view| settings.panel.view = view);
            Tile::new(name, name, panel.view == view, drawing, on_choose).height(148.)
        };
        sections()
            .child(Section::new("What the shortcut opens").bare().line(tiles([
                view(PanelView::Hybrid, "Hybrid", drawings::hybrid(&theme)),
                view(PanelView::Compact, "Compact", drawings::compact(&theme)),
            ])))
            .child(
                Section::new("")
                    .line(
                        Setting::new("Where it opens").control(
                            Segmented::new(
                                "position",
                                "Where it opens",
                                &POSITIONS,
                                panel.position,
                                set(&self.model, |settings, position| settings.panel.position = position),
                            )
                            .segment(100.),
                        ),
                    )
                    .line(
                        Setting::new("Size of clips in the list").control(
                            Segmented::new(
                                "density",
                                "Size of clips in the list",
                                &DENSITIES,
                                panel.density,
                                set(&self.model, |settings, density| settings.panel.density = density),
                            )
                            .segment(88.),
                        ),
                    )
                    .line(Setting::new("Today, yesterday and the last week in the sidebar").control(
                        Switch::new(
                            "days",
                            "Today, yesterday and the last week in the sidebar",
                            panel.days,
                            set(&self.model, |settings, on| settings.panel.days = on),
                        ),
                    ))
                    .lines(CAN_HIDE_IN_CAPTURES.then(|| {
                        Setting::new("Hide clips in shared screens")
                            .help(
                                "Video calls, recordings and screenshots leave out the panel, the island \
                                 and clips kept on the screen.",
                            )
                            .control(Switch::new(
                                "captures",
                                "Hide clips in shared screens",
                                panel.hidden_in_captures,
                                set(&self.model, |settings, on| settings.panel.hidden_in_captures = on),
                            ))
                    })),
            )
            .child(
                Section::new("Pasting")
                    .line(
                        Setting::new("A click on a clip").control(
                            Segmented::new(
                                "click",
                                "A click on a clip",
                                &CLICKS,
                                panel.on_click,
                                set(&self.model, |settings, click| settings.panel.on_click = click),
                            )
                            .segment(88.),
                        ),
                    )
                    .line(
                        Setting::new("Paste straight into the app I came from")
                            .help("Without this, Copyard only copies the clip and you paste it yourself.")
                            .control(Switch::new(
                                "directly",
                                "Paste straight into the app I came from",
                                panel.paste_directly,
                                set(&self.model, |settings, on| settings.panel.paste_directly = on),
                            )),
                    )
                    .lines((panel.paste_directly && !paste::is_allowed()).then(|| {
                        Setting::new("macOS does not let Copyard paste yet")
                            .help(format!(
                                "System Settings has it under Privacy & Security, {}.",
                                paste::permission_page()
                            ))
                            .control(
                                Button::new("allow", "Allow")
                                    .tab()
                                    .on_click(|_, _, _| paste::request_permission()),
                            )
                    })),
            )
    }
}
