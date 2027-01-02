//! The other devices of the user: which there are, and how a new one gets connected.

use std::time::Duration;

use copyard_core::{t, time, tn};
use copyard_sync::{AddError, Adding, Asking, DeviceStatus};
use gpui::{
    AppContext, Context, Div, Entity, Focusable, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, Styled, Subscription, Task, Window, black, canvas, div, fill, point,
    prelude::FluentBuilder, px, size, white,
};
use gpui_base::input::{InputEvent, InputState};
use qrcodegen::{QrCode, QrCodeEcc};

use super::{
    Content,
    page::{Section, Setting, Tone, help, sections, tile},
};
use crate::{
    clip::when,
    model::Model,
    request::Request,
    theme::ActiveTheme,
    ui::{Button, Icon, IconButton, Switch, column, focus_place, row},
};

pub struct DevicesPage {
    model: Entity<Model>,
    is_adding: bool,
    /// A code from another device.
    code: Entity<InputState>,
    /// The name of this one.
    name: Entity<InputState>,
    /// The device whose button was pressed once.
    removing: Option<String>,
    is_leaving: bool,
    /// Runs while the button says that the code was copied.
    copied: Option<Task<()>>,
    _changes: [Subscription; 4],
}

impl Content for DevicesPage {
    fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> DevicesPage {
        let code = cx.new(|cx| InputState::new(window, cx));
        let name = cx.new(|cx| InputState::new(window, cx));
        let own = model.read(cx).device_name();
        name.update(cx, |name, cx| name.set_value(own, window, cx));
        let changes = [
            cx.observe(&model, |page: &mut Self, model, cx| {
                // The new one is in the list below now.
                if page.is_adding && matches!(result(&model, cx), Some(Ok(_))) {
                    page.add(false, cx);
                }
                cx.notify();
            }),
            cx.observe(&code, |_, _, cx| cx.notify()),
            cx.subscribe_in(&name, window, |page, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    page.rename(cx);
                }
            }),
            // Nobody can connect any more once the page is closed.
            cx.on_release(|page, cx| {
                if page.is_adding {
                    page.model.update(cx, |model, cx| model.add_device(false, cx));
                }
            }),
        ];
        DevicesPage {
            model,
            is_adding: false,
            code,
            name,
            removing: None,
            is_leaving: false,
            copied: None,
            _changes: changes,
        }
    }
}

fn result(model: &Entity<Model>, cx: &gpui::App) -> Option<Result<String, AddError>> {
    model.read(cx).devices().status.adding.as_ref().and_then(|adding| adding.result.clone())
}

impl DevicesPage {
    fn add(&mut self, is_adding: bool, cx: &mut Context<Self>) {
        self.is_adding = is_adding;
        self.model.update(cx, |model, cx| model.add_device(is_adding, cx));
        cx.notify();
    }

    #[cfg(feature = "snapshots")]
    pub fn demo_add(&mut self, cx: &mut Context<Self>) {
        self.is_adding = true;
        cx.notify();
    }

    fn rename(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().to_string();
        self.model.update(cx, |model, cx| model.rename_this_device(&name, cx));
    }

    fn use_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let code = self.code.read(cx).value().to_string();
        if code.trim().is_empty() {
            return;
        }
        self.model.read(cx).with_devices(|devices| devices.use_ticket(code));
        self.code.update(cx, |code, cx| code.set_value("", window, cx));
        cx.notify();
    }

    fn copy(&mut self, ticket: String, cx: &mut Context<Self>) {
        // The shell marks it as Copyard's own, so it does not come back as a new clip.
        self.model.update(cx, |_, cx| cx.emit(Request::CopyText(ticket.into())));
        self.copied = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(Duration::from_millis(1600)).await;
            let _ = page.update(cx, |page, cx| {
                page.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn render_devices(&self, window: &mut Window, cx: &mut Context<Self>) -> Section {
        let theme = *cx.theme();
        let model = self.model.read(cx);
        let devices = model.devices().status.devices.clone();
        let lines: Vec<_> = devices.iter().map(|device| self.render_device(device, cx)).collect();
        let add = Button::new("add", t!("Connect a device"))
            .icon(Icon::Add)
            .primary()
            .tab()
            .on_click(cx.listener(|page, _, _, cx| page.add(true, cx)));
        let this = Setting::new(t!("This device"))
            .help(t!("The name the others show."))
            .lead(tile(Tone::Normal, &theme).child(Icon::Desktop.size(px(17.))))
            .control(self.field(&self.name, 190., window, cx));
        Section::new("").when(!self.is_adding, |section| {
            section.line(
                Setting::new(t!("Copy on one device, paste on the other"))
                    .help(t!("Your clips are the same on all devices you connect. They go from one to the other directly and encrypted, without an account."))
                    .control(add),
            )
        })
        .line(this)
        .lines(lines)
    }

    fn render_device(&self, device: &DeviceStatus, cx: &mut Context<Self>) -> Setting {
        let theme = *cx.theme();
        let state = match (device.is_connected, device.coming, device.seen_at) {
            (true, 0, _) => t!("Connected").into(),
            (true, coming, _) => {
                tn!(coming as u32, "{number} clip is on its way", "{number} clips are on their way")
            }
            // A phone does not stay connected, to save its battery. That is no fault.
            (false, _, Some(seen)) if matches!(&*device.system, "android" | "ios") => {
                let when = when::ago(seen, time::now());
                t!("Connects when Copyard is open on the phone. Last connected {when}", when = when)
            }
            (false, _, Some(seen)) => t!("Last connected {when}", when = when::ago(seen, time::now())),
            (false, _, None) => t!("Not connected yet").into(),
        };
        let tone = if device.is_connected { Tone::Done } else { Tone::Normal };
        let key = device.key.clone();
        let control = if self.removing.as_ref() == Some(&key) {
            let remove = key.clone();
            row()
                .gap(px(8.))
                .child(Button::new("keep", t!("Cancel")).tab().on_click(cx.listener(|page, _, _, cx| {
                    page.removing = None;
                    cx.notify();
                })))
                .child(Button::new("remove", t!("Remove")).danger().tab().on_click(cx.listener(
                    move |page, _, _, cx| {
                        page.removing = None;
                        let remove = remove.clone();
                        page.model.read(cx).with_devices(|devices| devices.remove(remove));
                        cx.notify();
                    },
                )))
        } else {
            let label = t!("Remove {device}", device = device.name);
            row().child(
                IconButton::new(gpui::SharedString::from(key.clone()), Icon::Dismiss, label)
                    .size(28.)
                    .quiet()
                    .tab()
                    .on_click(cx.listener(move |page, _, _, cx| {
                        page.removing = Some(key.clone());
                        cx.notify();
                    })),
            )
        };
        let help = if self.removing.as_ref() == Some(&device.key) {
            t!("It keeps the clips it has, and gets no new ones.").to_string()
        } else {
            state
        };
        Setting::new(device.name.clone())
            .help(help)
            .lead(tile(tone, &theme).child(system_icon(&device.system).size(px(17.))))
            .control(control)
    }

    /// The code for the other device at the left, and what to do with it at the right.
    fn render_adding(&self, window: &mut Window, cx: &mut Context<Self>) -> Section {
        let theme = *cx.theme();
        let status = &self.model.read(cx).devices().status;
        let problem = status.problem.clone();
        let adding = status.adding.clone().unwrap_or_default();
        let close = Button::new("close", t!("Done"))
            .tab()
            .on_click(cx.listener(|page, _, _, cx| page.add(false, cx)));
        let section = Section::new("");
        if let Some(asking) = &adding.asking {
            return section.line(self.render_question(asking, cx));
        }
        if let Some(problem) = problem {
            return section.line(
                Setting::new(t!("Devices cannot be reached at the moment"))
                    .help(problem)
                    .lead(tile(Tone::Problem, &theme).child(Icon::Warning.size(px(17.))))
                    .control(close),
            );
        }
        let ticket = adding.ticket.clone();
        let copied = self.copied.is_some();
        let copy = Button::new("copy", if copied { t!("Copied") } else { t!("Copy the code") })
            .icon(if copied { Icon::Check } else { Icon::Copy })
            .tab()
            .disabled(ticket.is_empty())
            .on_click(cx.listener(move |page, _, _, cx| page.copy(ticket.clone(), cx)));
        let step = |title: gpui::SharedString, text: gpui::SharedString| {
            column()
                .gap(px(2.))
                .child(div().font_weight(FontWeight::MEDIUM).text_color(theme.ink).child(title))
                .child(help(text, &theme))
        };
        let steps = column()
            .flex_1()
            .min_w_0()
            .gap(px(14.))
            .child(step(
                t!("A phone").into(),
                t!("Open Copyard there, choose “Connect a device” and point the camera at this picture.")
                    .into(),
            ))
            .child(
                step(
                    t!("A computer").into(),
                    t!("Open this page there as well. In the same network the two find each other below.")
                        .into(),
                )
                .child(row().pt(px(8.)).gap(px(8.)).child(copy).child(close)),
            )
            // Nobody gets through to a program Windows was told to shut off.
            .children(cfg!(windows).then(|| {
                help(
                    t!("If Windows asks whether Copyard may use the network, allow it. Otherwise other devices cannot reach this one."),
                    &theme,
                )
            }));
        let first =
            row().p(px(16.)).gap(px(20.)).items_start().child(render_code(&adding.ticket)).child(steps);
        section
            .line(first)
            .lines(self.render_nearby(&adding, cx))
            .line(self.render_field(&adding, window, cx))
    }

    fn render_nearby(&self, adding: &Adding, cx: &mut Context<Self>) -> Vec<Setting> {
        let theme = *cx.theme();
        let nearby = adding.nearby.iter().map(|device| {
            let key = device.key.clone();
            Setting::new(device.name.clone())
                .help(t!("In the same network"))
                .lead(tile(Tone::News, &theme).child(system_icon(&device.system).size(px(17.))))
                .control(
                    Button::new(gpui::SharedString::from(key.clone()), t!("Connect"))
                        .primary()
                        .tab()
                        .on_click(cx.listener(move |page, _, _, cx| {
                            let key = key.clone();
                            page.model.read(cx).with_devices(|devices| devices.pick(key));
                        })),
                )
        });
        nearby.collect()
    }

    /// For a code that was sent from a device in another network.
    fn render_field(&self, adding: &Adding, window: &mut Window, cx: &mut Context<Self>) -> Setting {
        let theme = *cx.theme();
        let failed = adding.result.as_ref().and_then(|result| result.as_ref().err()).map(|error| match error {
            AddError::NoTicket => t!("That is not a code of Copyard."),
            AddError::Unreachable => {
                t!("The other device does not answer. Both have to be on, and in the same network unless “Everywhere” is on.")
            }
            AddError::Refused => t!("The other device did not agree. Its code changes each time the page is opened."),
        });
        let text =
            failed.unwrap_or_else(|| t!("Copied on the other device and sent here, for example by mail."));
        let empty = self.code.read(cx).value().trim().is_empty();
        Setting::new(t!("I have a code"))
            .help(text)
            .when(failed.is_some(), |line| {
                line.lead(tile(Tone::Problem, &theme).child(Icon::Warning.size(px(17.))))
            })
            .control(
                row().gap(px(8.)).child(self.field(&self.code, 170., window, cx)).child(
                    Button::new("use", t!("Connect"))
                        .disabled(empty)
                        .tab()
                        .on_click(cx.listener(|page, _, window, cx| page.use_code(window, cx))),
                ),
            )
    }

    fn render_question(&self, asking: &Asking, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let (first, last) = asking.code.split_at(asking.code.len() / 2);
        let answer = |page: &DevicesPage, is_same: bool, cx: &mut Context<DevicesPage>| {
            page.model.read(cx).with_devices(|devices| devices.confirm(is_same));
        };
        column()
            .items_center()
            .p(px(24.))
            .gap(px(6.))
            .child(tile(Tone::News, &theme).child(system_icon(&asking.system).size(px(17.))))
            .child(
                div()
                    .pt(px(6.))
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.ink)
                    .child(t!("Connect with {device}?", device = asking.name)),
            )
            .child(
                div()
                    .py(px(8.))
                    .text_size(px(38.))
                    .line_height(px(46.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.ink)
                    .child(format!("{first} {last}")),
            )
            .child(help(
                match asking.is_confirmed {
                    true => t!("Now press “It is the same” on the other device too."),
                    false => t!("Does the other device show the same number?"),
                },
                &theme,
            ))
            .child(
                row()
                    .pt(px(12.))
                    .gap(px(8.))
                    .child(
                        Button::new("no", t!("Cancel"))
                            .tab()
                            .on_click(cx.listener(move |page, _, _, cx| answer(page, false, cx))),
                    )
                    .child(
                        Button::new("yes", t!("It is the same"))
                            .primary()
                            .tab()
                            .disabled(asking.is_confirmed)
                            .on_click(cx.listener(move |page, _, _, cx| answer(page, true, cx))),
                    ),
            )
    }

    fn render_options(&self, cx: &mut Context<Self>) -> Section {
        let model = self.model.read(cx);
        let (is_on, anywhere) = (model.settings().devices.on, model.settings().devices.anywhere);
        let model = self.model.clone();
        let section = Section::new(t!("Connection")).line(
            Setting::new(t!("Everywhere"))
                .help(t!("Also when the devices are not in the same network. Servers of the iroh project help them find each other, and never see a clip. All devices need this."))
                .control(Switch::new("anywhere", t!("Connect everywhere"), anywhere, move |on, _, cx| {
                    model.update(cx, |model, cx| model.set_anywhere(on, cx));
                })),
        );
        if !is_on {
            return section;
        }
        let leave = if self.is_leaving {
            row()
                .gap(px(8.))
                .child(Button::new("stay", t!("Cancel")).tab().on_click(cx.listener(|page, _, _, cx| {
                    page.is_leaving = false;
                    cx.notify();
                })))
                .child(Button::new("leave", t!("Disconnect")).danger().tab().on_click(cx.listener(
                    |page, _, _, cx| {
                        page.is_leaving = false;
                        page.model.update(cx, |model, cx| model.leave_devices(cx));
                    },
                )))
        } else {
            row().child(Button::new("ask", t!("Disconnect")).tab().on_click(cx.listener(|page, _, _, cx| {
                page.is_leaving = true;
                cx.notify();
            })))
        };
        section.line(
            Setting::new(t!("Disconnect this device"))
                .help(t!("All clips stay, here and on the others."))
                .control(leave),
        )
    }

    fn field(
        &self,
        text: &Entity<InputState>,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = *cx.theme();
        let focus = text.focus_handle(cx);
        let is_code = text == &self.code;
        row()
            .relative()
            .h(px(30.))
            .w(px(width))
            .px(px(10.))
            .rounded(px(8.))
            .bg(theme.window)
            .border_1()
            .border_color(if focus.is_focused(window) { theme.accent_ink } else { theme.line_strong })
            .text_color(theme.ink)
            .on_key_down(cx.listener(move |page, event: &KeyDownEvent, window, cx| {
                if is_code && event.keystroke.key == "enter" {
                    page.use_code(window, cx);
                }
            }))
            .child(div().flex_1().min_w_0().child(gpui_base::Input::new(text)))
            .child(focus_place(&focus))
    }
}

impl Render for DevicesPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let was_removed = self.model.read(cx).devices().was_removed;
        let removed = was_removed.then(|| {
            Section::new("").line(
                Setting::new(t!("This device was disconnected"))
                    .help(t!("Another device took it away. Your clips are still here."))
                    .lead(tile(Tone::Problem, &theme).child(Icon::Info.size(px(17.)))),
            )
        });
        let adding = self.is_adding.then(|| self.render_adding(window, cx));
        sections()
            .children(removed)
            .children(adding)
            .child(self.render_devices(window, cx))
            .child(self.render_options(cx))
            .child(help(
                t!("Passwords, keys and copied files stay on the device they were copied on. What you delete is deleted everywhere."),
                &theme,
            ))
    }
}

pub fn system_icon(system: &str) -> Icon {
    match system {
        "android" | "ios" => Icon::Smartphone,
        _ => Icon::Desktop,
    }
}

/// Side of the picture with the code, and the white around it that cameras need.
const CODE: f32 = 196.;
const QUIET: f32 = 12.;

/// Black on white in every theme, because not every camera reads it the other way round.
fn render_code(ticket: &str) -> Div {
    let code = QrCode::encode_text(ticket, QrCodeEcc::Low).ok().filter(|_| !ticket.is_empty());
    let frame = div().flex_none().size(px(CODE)).p(px(QUIET)).rounded(px(12.)).bg(white());
    frame.children(code.map(|code| {
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let count = code.size();
                // Whole pixels, so that no light comes through between two squares.
                let scale = window.scale_factor();
                let side = (f32::from(bounds.size.width) * scale / count as f32).floor() / scale;
                let edge = (f32::from(bounds.size.width) - side * count as f32) / 2.;
                let start = bounds.origin + point(px(edge), px(edge));
                for y in 0..count {
                    let mut x = 0;
                    while x < count {
                        let length = (x..count).take_while(|x| code.get_module(*x, y)).count() as i32;
                        if length > 0 {
                            let place = start + point(px(x as f32 * side), px(y as f32 * side));
                            let size = size(px(length as f32 * side), px(side));
                            window.paint_quad(fill(gpui::Bounds::new(place, size), black()));
                        }
                        x += length.max(1);
                    }
                }
            },
        )
        .size_full()
    }))
}
