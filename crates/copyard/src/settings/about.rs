//! What Copyard is and what it is made of.

use std::sync::Arc;

use copyard_core::{lang::text, mark, t};
use gpui::{
    Context, Entity, FontWeight, IntoElement, ParentElement, Render, RenderImage, Styled, Subscription,
    Window, div, img, prelude::FluentBuilder, px,
};

use super::{
    Content,
    general::shown_path,
    page::{Link, Section, Setting, fact, sections},
    speed, updates,
};
use crate::{
    logging,
    model::{
        Model, pictures,
        updates::{REPOSITORY, THIS},
    },
    shell,
    theme::ActiveTheme,
    ui::{Button, LOGO, column, row},
};

pub struct About {
    model: Entity<Model>,
    icon: Option<Arc<RenderImage>>,
    _changes: Subscription,
}

const ICON: f32 = 72.;

impl Content for About {
    fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> About {
        let side = (ICON * window.scale_factor()).round() as u32;
        let picture = pictures::decode(LOGO, Some(side));
        let changes = cx.observe(&model, |_, _, cx| cx.notify());
        About { model, icon: picture.ready(), _changes: changes }
    }
}

/// Something made by others: its name, its licence and the crates it consists of here.
struct Part {
    /// With a few words about what it is, where people need them.
    name: &'static str,
    license: &'static str,
    #[cfg_attr(not(test), allow(dead_code))]
    crates: &'static [&'static str],
}

const fn part(name: &'static str, license: &'static str, crates: &'static [&'static str]) -> Part {
    Part { name, license, crates }
}

impl Part {
    /// A name that is only one word is the same in every language, also when it is one like `image`.
    fn shown_name(&self) -> &'static str {
        if self.name.contains(' ') { text(self.name) } else { self.name }
    }
}

const EITHER: &str = mark!("MIT or Apache-2.0");

/// What is built in on every system.
const EVERYWHERE: [Part; 22] = [
    part(mark!("GPUI, the interface"), "Apache-2.0", &["gpui", "gpui_platform"]),
    part(mark!("gpui-base, text fields and scroll bars"), "Apache-2.0", &["gpui-base"]),
    part("Fluent UI System Icons", "MIT", &[]),
    part(mark!("Inter, the typeface"), "OFL-1.1", &[]),
    part(mark!("iroh, the connection between devices"), EITHER, &["iroh", "iroh-mdns-address-lookup"]),
    part(mark!("blink-multilingual by Minish, in the list of words"), "MIT", &[]),
    part(mark!("SQLite, the database"), mark!("Public domain"), &[]),
    part("rusqlite", "MIT", &["rusqlite"]),
    part("zip", "MIT", &["zip"]),
    part("image", EITHER, &["image"]),
    part("blake3", mark!("CC0-1.0 or Apache-2.0"), &["blake3"]),
    part(mark!("serde and serde_json"), EITHER, &["serde", "serde_json"]),
    part("futures", EITHER, &["futures", "futures-core"]),
    part("tokio", "MIT", &["tokio"]),
    part("data-encoding", "MIT", &["data-encoding"]),
    part("qrcodegen", "MIT", &["qrcodegen"]),
    part("smallvec", EITHER, &["smallvec"]),
    part("raw-window-handle", mark!("MIT, Apache-2.0 or Zlib"), &["raw-window-handle"]),
    part("anyhow", EITHER, &["anyhow"]),
    part("thiserror", EITHER, &["thiserror"]),
    part("log", EITHER, &["log"]),
    part("unicode-width", EITHER, &["unicode-width"]),
];

/// What is built in only on this system.
const HERE: &[Part] = if cfg!(windows) {
    WINDOWS
} else if cfg!(target_os = "macos") {
    MACOS
} else {
    LINUX
};

const WINDOWS: &[Part] = &[
    part("windows", EITHER, &["windows", "windows-core", "windows-future", "windows-numerics"]),
    part("embed-resource", "MIT", &["embed-resource"]),
];

const MACOS: &[Part] = &[
    part(
        "objc2",
        mark!("MIT, Apache-2.0 or Zlib"),
        &[
            "objc2",
            "objc2-app-kit",
            "objc2-application-services",
            "objc2-core-foundation",
            "objc2-core-graphics",
            "objc2-foundation",
            "objc2-quartz-core",
            "objc2-service-management",
            "objc2-vision",
        ],
    ),
    part("block2", "MIT", &["block2"]),
    part("dispatch2", mark!("MIT, Apache-2.0 or Zlib"), &["dispatch2"]),
    part("libc", EITHER, &["libc"]),
];

const LINUX: &[Part] = &[
    part("ashpd", "MIT", &["ashpd"]),
    part("ksni", "Unlicense", &["ksni"]),
    part("resvg", EITHER, &["resvg"]),
    part("wl-clipboard-rs", EITHER, &["wl-clipboard-rs"]),
    part("x11rb", EITHER, &["x11rb"]),
    part("xkeysym", mark!("MIT, Apache-2.0 or Zlib"), &["xkeysym"]),
    part("zbus", "MIT", &["zbus"]),
];

const AUTHOR: &str = "Umut Koçak";

/// The page of Copyard as a person would write it.
fn repository() -> Link {
    Link::new(REPOSITORY.trim_start_matches("https://"), REPOSITORY)
}

impl Render for About {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let logs = copyard_platform::dirs::data();
        let head = row()
            .gap(px(18.))
            .pb(px(4.))
            .when_some(self.icon.clone(), |head, icon| {
                // The picture has some empty space around it.
                head.child(img(icon).flex_none().size(px(ICON)).ml(px(-6.)))
            })
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Copyard"),
                            )
                            .child(
                                div()
                                    // On the line the name stands on.
                                    .pt(px(4.))
                                    .text_size(px(12.5))
                                    .text_color(theme.ink3)
                                    .child(t!("Version {version}", version = THIS)),
                            ),
                    )
                    .child(
                        div()
                            .line_height(px(19.))
                            .text_color(theme.ink2)
                            .child(t!("Keeps everything you copy, so you can find it and paste it again.")),
                    )
                    .child(
                        row()
                            .gap(px(4.))
                            .text_color(theme.ink3)
                            .child(t!("Made by {author}.", author = AUTHOR))
                            .child(Link::new(t!("See it on GitHub"), REPOSITORY)),
                    ),
            );
        let parts = EVERYWHERE.iter().chain(HERE).map(|part| {
            row()
                .justify_between()
                .gap(px(16.))
                .h(px(26.))
                .child(div().min_w_0().truncate().child(part.shown_name()))
                .child(div().flex_none().text_color(theme.ink3).child(text(part.license)))
        });
        sections()
            .child(head)
            .child(updates::section(&self.model, &theme, cx))
            .child(
                Section::new(t!("Good to know"))
                    .line(
                        Setting::new(t!("Copyard has no account and sends your clips nowhere"))
                            .help(t!("They are in {folder}", folder = shown_path(&shell::clips_dir()))),
                    )
                    .line(Setting::new(t!("License")).control(fact("Apache-2.0", &theme)))
                    .line(
                        Setting::new(t!("Log file"))
                            .help(t!("Errors and warnings, never what you copied."))
                            .control(Button::new("logs", t!("Show folder")).tab().on_click(move |_, _, cx| {
                                let file = logging::file(&logs);
                                if file.exists() {
                                    cx.reveal_path(&file);
                                } else {
                                    cx.open_with_system(&logs);
                                }
                            })),
                    ),
            )
            .child(speed::section(self.model.read(cx).openings(), &theme))
            .child(
                Section::new(t!("Made with"))
                    .note(t!("Copyard is free and open. So is what it is made with. Thank you to everyone who shares it."))
                    .line(
                        Setting::new(t!("Copyard, by {author}", author = AUTHOR))
                            .help(t!("The code, the plans, and a place for what is missing or broken."))
                            .control(repository()),
                    )
                    .line(column().px(px(14.)).py(px(8.)).text_size(px(12.5)).children(parts)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names below `[…dependencies]` in a manifest.
    fn dependencies(manifest: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut inside = false;
        for line in manifest.lines() {
            if let Some(section) = line.strip_prefix('[') {
                inside = section.trim_end_matches(']').ends_with("dependencies");
            } else if inside && line.starts_with(|first: char| first.is_ascii_alphabetic()) {
                names.extend(line.split(['=', '.', ' ']).next().map(str::to_owned));
            }
        }
        names
    }

    #[test]
    fn every_dependency_is_named_with_its_licence() {
        let manifests = [
            include_str!("../../Cargo.toml"),
            include_str!("../../../copyard-core/Cargo.toml"),
            include_str!("../../../copyard-platform/Cargo.toml"),
            include_str!("../../../copyard-sync/Cargo.toml"),
        ];
        let parts: Vec<&str> = [&EVERYWHERE[..], WINDOWS, MACOS, LINUX]
            .into_iter()
            .flatten()
            .flat_map(|part| part.crates)
            .copied()
            .collect();
        let used: Vec<String> = manifests.into_iter().flat_map(dependencies).collect();
        assert!(used.len() > 15, "{used:?}");
        for name in &used {
            assert!(
                name.starts_with("copyard") || parts.contains(&name.as_str()),
                "{name} is not on the page"
            );
        }
        for name in parts {
            assert!(used.iter().any(|other| other == name), "{name} is not used any more");
        }
    }
}
