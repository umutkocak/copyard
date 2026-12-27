//! How the panel opens, looks and behaves.

use copyard_core::{
    lang::text,
    mark,
    settings::{Density, OnClick, PanelPosition, PanelView},
    t,
};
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
    (PanelPosition::Cursor, mark!("At the pointer")),
    (PanelPosition::Center, mark!("In the middle")),
    (PanelPosition::Remembered, mark!("Where I left it")),
];

const DENSITIES: [(Density, &str); 3] = [
    (Density::OneLine, mark!("Lines")),
    (Density::Standard, mark!("Cards")),
    (Density::Roomy, mark!("Large cards")),
];

const CLICKS: [(OnClick, &str); 2] =
    [(OnClick::Paste, mark!("Pastes it")), (OnClick::Select, mark!("Selects it"))];

impl Render for PanelPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let panel = &self.model.read(cx).settings().panel;
        let view = |view: PanelView, name: &'static str, drawing| {
            let on_choose = choose(&self.model, view, |settings, view| settings.panel.view = view);
            Tile::new(name, text(name), panel.view == view, drawing, on_choose).height(148.)
        };
        sections()
            .child(Section::new(t!("What the shortcut opens")).bare().line(tiles([
                view(PanelView::Hybrid, mark!("Hybrid"), drawings::hybrid(&theme)),
                view(PanelView::Compact, mark!("Compact"), drawings::compact(&theme)),
            ])))
            .child(
                Section::new("")
                    .line(
                        Setting::new(t!("Where it opens")).control(
                            Segmented::new(
                                "position",
                                t!("Where it opens"),
                                &POSITIONS.map(|(position, name)| (position, text(name))),
                                panel.position,
                                set(&self.model, |settings, position| settings.panel.position = position),
                            )
                            .segment(100.),
                        ),
                    )
                    .line(
                        Setting::new(t!("Size of clips in the list")).control(
                            Segmented::new(
                                "density",
                                t!("Size of clips in the list"),
                                &DENSITIES.map(|(density, name)| (density, text(name))),
                                panel.density,
                                set(&self.model, |settings, density| settings.panel.density = density),
                            )
                            .segment(88.),
                        ),
                    )
                    .line(Setting::new(t!("Today, yesterday and the last week in the sidebar")).control(
                        Switch::new(
                            "days",
                            t!("Today, yesterday and the last week in the sidebar"),
                            panel.days,
                            set(&self.model, |settings, on| settings.panel.days = on),
                        ),
                    ))
                    .lines(CAN_HIDE_IN_CAPTURES.then(|| {
                        Setting::new(t!("Hide clips in shared screens"))
                            .help(t!(
                                "Video calls, recordings and screenshots leave out the panel, the island \
                                 and clips kept on the screen."
                            ))
                            .control(Switch::new(
                                "captures",
                                t!("Hide clips in shared screens"),
                                panel.hidden_in_captures,
                                set(&self.model, |settings, on| settings.panel.hidden_in_captures = on),
                            ))
                    })),
            )
            .child(
                Section::new(t!("Pasting"))
                    .line(
                        Setting::new(t!("A click on a clip")).control(
                            Segmented::new(
                                "click",
                                t!("A click on a clip"),
                                &CLICKS.map(|(click, name)| (click, text(name))),
                                panel.on_click,
                                set(&self.model, |settings, click| settings.panel.on_click = click),
                            )
                            .segment(88.),
                        ),
                    )
                    .line(
                        Setting::new(t!("Paste straight into the app I came from"))
                            .help(t!("Without this, Copyard only copies the clip and you paste it yourself."))
                            .control(Switch::new(
                                "directly",
                                t!("Paste straight into the app I came from"),
                                panel.paste_directly,
                                set(&self.model, |settings, on| settings.panel.paste_directly = on),
                            )),
                    )
                    .lines((panel.paste_directly && !paste::is_allowed()).then(|| {
                        Setting::new(t!("macOS does not let Copyard paste yet"))
                            .help(t!(
                                "System Settings has it under Privacy & Security, {page}.",
                                page = paste::permission_page()
                            ))
                            .control(
                                Button::new("allow", t!("Allow"))
                                    .tab()
                                    .on_click(|_, _, _| paste::request_permission()),
                            )
                    })),
            )
    }
}
