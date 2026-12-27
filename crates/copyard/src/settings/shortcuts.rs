//! The shortcuts that work everywhere, and the keys of the panel.

use copyard_core::{
    lang::text,
    settings::{PanelView, Shortcuts as Chosen},
    t,
    words::capitalized,
};
use copyard_platform::{
    hotkey::Shortcut,
    recorder::{Modifiers, Press, Recorder},
};
use futures::{StreamExt, channel::mpsc};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeybindingKeystroke,
    ModifiersChangedEvent, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, prelude::FluentBuilder, px, transparent_black,
};

use super::{
    Content,
    page::{Section, Setting, sections},
    recorder::{self, Outcome},
};
use crate::{
    model::Model,
    panel::keys::WORDS,
    request::Purpose,
    theme::ActiveTheme,
    ui::{BACKSPACE, ENTER, Icon, IconButton, column, focus_place, key_cap, key_caps, row},
};

/// A shortcut that works in every app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Global {
    Open,
    OpenOther,
    Screenshot,
    ReadScreen,
    Stack,
    PastePlain,
    Pause,
}

impl Global {
    const ALL: [Global; 7] = [
        Global::Open,
        Global::OpenOther,
        Global::Screenshot,
        Global::ReadScreen,
        Global::Stack,
        Global::PastePlain,
        Global::Pause,
    ];

    /// `usual` is the view that [`Global::Open`] opens.
    fn label(self, usual: PanelView) -> &'static str {
        match self {
            Global::Open => t!("Open Copyard"),
            Global::OpenOther => match usual.other() {
                PanelView::Hybrid => t!("Open the hybrid view"),
                PanelView::Compact => t!("Open the compact view"),
            },
            Global::Screenshot => t!("Take a picture of the screen"),
            Global::ReadScreen => t!("Copy words from the screen"),
            Global::Stack => t!("Collect a stack"),
            Global::PastePlain => t!("Paste the newest clip as plain text"),
            Global::Pause => t!("Pause recording"),
        }
    }

    fn keys(self, chosen: &Chosen) -> &str {
        match self {
            Global::Open => &chosen.open_panel,
            Global::OpenOther => &chosen.open_other,
            Global::Screenshot => &chosen.screenshot,
            Global::ReadScreen => &chosen.read_screen,
            Global::Stack => &chosen.toggle_stack,
            Global::PastePlain => &chosen.paste_plain,
            Global::Pause => &chosen.pause_capture,
        }
    }

    fn set(self, chosen: &mut Chosen, keys: String) {
        let place = match self {
            Global::Open => &mut chosen.open_panel,
            Global::OpenOther => &mut chosen.open_other,
            Global::Screenshot => &mut chosen.screenshot,
            Global::ReadScreen => &mut chosen.read_screen,
            Global::Stack => &mut chosen.toggle_stack,
            Global::PastePlain => &mut chosen.paste_plain,
            Global::Pause => &mut chosen.pause_capture,
        };
        *place = keys;
    }

    fn shortcut(self, chosen: &Chosen) -> Option<Shortcut> {
        self.keys(chosen).parse().ok()
    }

    fn is_available(self) -> bool {
        match self {
            Global::Screenshot => Purpose::Picture.is_available(),
            Global::ReadScreen => Purpose::Words.is_available(),
            _ => true,
        }
    }
}

/// The other global shortcut that already has these keys.
fn used_by(shortcut: Shortcut, except: Global, chosen: &Chosen) -> Option<Global> {
    Global::ALL.into_iter().find(|other| *other != except && other.shortcut(chosen) == Some(shortcut))
}

pub struct Shortcuts {
    model: Entity<Model>,
    /// One for each global shortcut, in the same order.
    fields: Vec<FocusHandle>,
    recording: Option<Recording>,
    _subscriptions: Vec<Subscription>,
}

/// A shortcut on its way in.
struct Recording {
    global: Global,
    held: Modifiers,
    refused: Option<SharedString>,
    _keys: Option<Keys>,
}

/// Where the keys come from. Dropping it ends the recording.
enum Keys {
    /// The system tells which keys are pressed.
    Exact { _recorder: Recorder, _listener: Task<()> },
    /// GPUI tells, on systems where the first way does not exist.
    Interface { _strokes: Subscription },
}

impl Content for Shortcuts {
    fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Shortcuts {
        let fields: Vec<_> =
            Global::ALL.iter().map(|_| cx.focus_handle().tab_index(0).tab_stop(true)).collect();
        let mut subscriptions = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe_window_activation(window, |page, window, cx| {
                if !window.is_window_active() {
                    page.stop(cx);
                }
            }),
            cx.on_release(|page, cx| {
                if page.recording.is_some() {
                    page.model.update(cx, |model, cx| model.release_shortcuts(false, cx));
                }
            }),
        ];
        for (global, field) in Global::ALL.into_iter().zip(&fields) {
            subscriptions.push(cx.on_blur(field, window, move |page, _, cx| {
                // The next field may be recording already.
                if page.recording.as_ref().is_some_and(|recording| recording.global == global) {
                    page.stop(cx);
                }
            }));
        }
        Shortcuts { model, fields, recording: None, _subscriptions: subscriptions }
    }
}

impl Shortcuts {
    fn start(&mut self, global: Global, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording.as_ref().is_some_and(|recording| recording.global == global) {
            return;
        }
        // Copyard's own shortcuts would act instead of being recorded.
        self.model.update(cx, |model, cx| model.release_shortcuts(true, cx));
        let keys = Some(listen(window, cx));
        self.recording = Some(Recording { global, held: Modifiers::default(), refused: None, _keys: keys });
        let field = Global::ALL.iter().position(|other| *other == global).unwrap_or_default();
        window.focus(&self.fields[field], cx);
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        if self.recording.take().is_some() {
            self.model.update(cx, |model, cx| model.release_shortcuts(false, cx));
            cx.notify();
        }
    }

    pub fn press(&mut self, press: Press, cx: &mut Context<Self>) {
        let settings = self.model.read(cx).settings();
        let Some(recording) = &mut self.recording else { return };
        let refuse = |why: String| Some(SharedString::from(why));
        match recorder::outcome(press) {
            Outcome::Holding(held) => recording.held = held,
            Outcome::Refused(why) => recording.refused = refuse(why),
            Outcome::Cancelled => return self.stop(cx),
            Outcome::Cleared => {
                let global = recording.global;
                self.save(global, String::new(), cx);
            }
            Outcome::Chosen(shortcut) => {
                let global = recording.global;
                match used_by(shortcut, global, &settings.shortcuts) {
                    Some(other) => {
                        let other = other.label(settings.panel.view);
                        let keys = recorder::label(&shortcut);
                        recording.refused = refuse(t!("{keys} is taken by “{other}”.", keys, other));
                    }
                    None => self.save(global, shortcut.to_string(), cx),
                }
            }
        }
        cx.notify();
    }

    /// Ends the recording with a result. The shell takes all shortcuts again after that.
    fn save(&mut self, global: Global, keys: String, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            model.update_settings(|settings| global.set(&mut settings.shortcuts, keys), cx);
        });
        self.stop(cx);
    }

    fn render_global(&self, index: usize, global: Global, cx: &mut Context<Self>) -> Setting {
        let model = self.model.read(cx);
        let label = global.label(model.settings().panel.view);
        let keys = global.keys(&model.settings().shortcuts).to_owned();
        let problem = model.shortcut_problem(&keys).filter(|_| !keys.is_empty());
        let recording = self.recording.as_ref().filter(|recording| recording.global == global);
        let message = match (recording, problem) {
            (Some(recording), _) => Some(match &recording.refused {
                Some(why) => Message::Refused(why.clone()),
                None => Message::Hint,
            }),
            (None, Some(problem)) => Some(Message::Taken(sentence(&problem))),
            _ => None,
        };
        let line = Setting::new(label)
            .control(self.render_field(index, global, label, &keys, cx))
            .below(message.map(|message| message.render(cx)));
        match global {
            Global::Stack => line.help(t!("Copy several things, then paste them one after the other.")),
            _ => line,
        }
    }

    fn render_field(
        &self,
        index: usize,
        global: Global,
        label: &'static str,
        keys: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.theme();
        let recording = self.recording.as_ref().filter(|recording| recording.global == global);
        let caps = |names: Vec<String>| {
            row().gap(px(3.)).children(names.into_iter().map(|name| {
                key_cap(name.into(), cx)
                    .h(px(20.))
                    .min_w(px(20.))
                    .px(px(6.))
                    .text_size(px(11.5))
                    .line_height(px(20.))
            }))
        };
        let shortcut = keys.parse::<Shortcut>().ok();
        let content: AnyElement = match (recording, &shortcut) {
            (Some(recording), _) => {
                let held = recorder::held_caps(recording.held);
                let waiting = if held.is_empty() { t!("Press the keys") } else { t!("and a key") };
                row()
                    .gap(px(7.))
                    .when(!held.is_empty(), |content| content.child(caps(held)))
                    .child(div().text_color(theme.accent_ink).child(waiting))
                    .into_any_element()
            }
            (None, Some(shortcut)) => caps(shortcut.caps()).into_any_element(),
            (None, None) => div()
                .text_color(theme.ink3)
                .group_hover("shortcut", |style| style.text_color(theme.ink2))
                .child(t!("Not set"))
                .into_any_element(),
        };
        let spoken = shortcut.as_ref().map_or_else(|| t!("not set").to_owned(), recorder::label);
        // The keys are at the right, and a box only appears for the pointer.
        let field = row()
            .w(px(204.))
            .h(px(30.))
            .pl(px(2.))
            .pr(px(8.))
            .rounded(px(8.))
            .when(recording.is_some(), |field| field.bg(theme.popover))
            .when(recording.is_none(), |field| field.group_hover("shortcut", |style| style.bg(theme.field)))
            .when(recording.is_none() && shortcut.is_some(), |field| {
                field.child(
                    div().invisible().group_hover("shortcut", |style| style.visible()).child(
                        IconButton::new(("remove", index), Icon::DismissSmall, t!("Remove"))
                            .size(26.)
                            .on_click(
                                cx.listener(move |page, _, _, cx| page.save(global, String::new(), cx)),
                            ),
                    ),
                )
            })
            .child(row().flex_1().min_w_0().justify_end().child(content));
        div()
            .id(("shortcut", index))
            .track_focus(&self.fields[index])
            .role(Role::Button)
            .aria_label(format!("{label}, {spoken}"))
            .group("shortcut")
            .relative()
            .flex_none()
            .m(px(-2.))
            .rounded(px(10.))
            .border_2()
            .border_color(if recording.is_some() { theme.accent_ink } else { transparent_black() })
            .focus_visible(move |style| style.border_color(theme.accent_ink))
            .cursor_pointer()
            .on_click(cx.listener(move |page, _, window, cx| page.start(global, window, cx)))
            .on_modifiers_changed(cx.listener(|page, event: &ModifiersChangedEvent, _, cx| {
                if matches!(&page.recording, Some(Recording { _keys: Some(Keys::Interface { .. }), .. })) {
                    page.press(Press::Held(recorder::held(event.modifiers)), cx);
                }
            }))
            .child(focus_place(&self.fields[index]))
            .child(field)
    }
}

/// What stands below a shortcut.
enum Message {
    /// How to get out of recording.
    Hint,
    Refused(SharedString),
    Taken(SharedString),
}

impl Message {
    fn render(self, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let line =
            row().justify_end().gap(px(6.)).pt(px(5.)).pb(px(2.)).text_size(px(12.)).line_height(px(16.));
        match self {
            Message::Hint => {
                line.text_color(theme.ink3).child(t!("Esc cancels, {key} removes", key = text(BACKSPACE)))
            }
            Message::Refused(why) => line.text_color(theme.danger).child(why),
            Message::Taken(why) => line
                .text_color(theme.ink2)
                .child(Icon::Warning.size(px(15.)).text_color(theme.warning))
                .child(div().min_w_0().child(why)),
        }
        .into_any_element()
    }
}

/// With a capital at the start and a full stop at the end.
fn sentence(text: &str) -> SharedString {
    let stop = if text.ends_with('.') { "" } else { "." };
    format!("{}{stop}", capitalized(text)).into()
}

/// Sends every key to the page until the result is dropped.
fn listen(window: &mut Window, cx: &mut Context<Shortcuts>) -> Keys {
    let (sender, mut receiver) = mpsc::unbounded();
    let recorder = Recorder::start(move |press| {
        let _ = sender.unbounded_send(press);
    });
    match recorder {
        Ok(recorder) => Keys::Exact {
            _recorder: recorder,
            _listener: cx.spawn_in(window, async move |page, cx| {
                while let Some(press) = receiver.next().await {
                    if page.update(cx, |page, cx| page.press(press, cx)).is_err() {
                        break;
                    }
                }
            }),
        },
        Err(error) => {
            log::info!("{error}");
            let page = cx.weak_entity();
            Keys::Interface {
                _strokes: cx.intercept_keystrokes(move |event, _, cx| {
                    cx.stop_propagation();
                    let press = recorder::press(&event.keystroke);
                    let page = page.clone();
                    cx.defer(move |cx| {
                        let _ = page.update(cx, |page, cx| page.press(press, cx));
                    });
                }),
            }
        }
    }
}

/// The keys of the panel with what they do, from the bindings that are really there.
fn panel_keys(cx: &App) -> Vec<(Vec<SharedString>, &'static str)> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let keys_of = |action: &str| {
        let binding = keymap.bindings().find(|binding| binding.action().name() == action)?;
        let mut caps = key_caps(&written(binding.keystrokes().first()?));
        // There is room for the word, and the sign is hard to read at this size.
        let sign = key_caps("enter");
        caps.iter_mut().filter(|cap| sign.contains(cap)).for_each(|cap| *cap = text(ENTER).into());
        if action.ends_with("PasteNumber") {
            // One binding for each digit.
            caps.pop();
            caps.push(t!("1 to 9").into());
        }
        Some(caps)
    };
    WORDS.iter().filter_map(|(action, words)| Some((keys_of(action)?, text(words)))).collect()
}

/// A key press the way [`key_caps`] reads it.
fn written(keystroke: &KeybindingKeystroke) -> String {
    let held = keystroke.modifiers();
    let names = [
        (held.control, "ctrl"),
        (held.alt, "alt"),
        (held.platform, "cmd"),
        (held.shift, "shift"),
        (true, keystroke.key()),
    ];
    let names: Vec<&str> = names.into_iter().filter(|(held, _)| *held).map(|(_, name)| name).collect();
    names.join("-")
}

impl Render for Shortcuts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let globals: Vec<_> = Global::ALL
            .into_iter()
            .enumerate()
            .filter(|(_, global)| global.is_available())
            .map(|(index, global)| self.render_global(index, global, cx))
            .collect();
        let keys = panel_keys(cx);
        let half = keys.len().div_ceil(2);
        let list = |keys: &[(Vec<SharedString>, &'static str)]| {
            column().flex_1().min_w_0().children(keys.iter().map(|(caps, words)| {
                row()
                    .h(px(27.))
                    .gap(px(10.))
                    .child(div().flex_1().min_w_0().truncate().text_color(theme.ink2).child(*words))
                    .child(
                        row()
                            .flex_none()
                            .gap(px(2.))
                            .children(caps.iter().map(|cap| key_cap(cap.clone(), cx))),
                    )
            }))
        };
        sections().child(Section::new(t!("In every app")).lines(globals)).child(
            Section::new(t!("In the panel")).line(
                row()
                    .items_start()
                    .gap(px(34.))
                    .px(px(14.))
                    .py(px(8.))
                    .text_size(px(12.5))
                    .child(list(&keys[..half]))
                    .child(list(&keys[half..])),
            ),
        )
    }
}

#[cfg(feature = "snapshots")]
impl Shortcuts {
    /// Shows the recorder without listening to the keyboard.
    pub fn demo_record(&mut self, global: Global, presses: &[Press], cx: &mut Context<Self>) {
        let held = Modifiers::default();
        self.recording = Some(Recording { global, held, refused: None, _keys: None });
        presses.iter().for_each(|press| self.press(*press, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_belongs_to_one_thing() {
        let mut chosen = Chosen::default();
        let open = Global::Open.shortcut(&chosen).unwrap();
        assert_eq!(used_by(open, Global::Open, &chosen), None);
        assert_eq!(used_by(open, Global::Pause, &chosen), Some(Global::Open));
        Global::Pause.set(&mut chosen, "win+alt+p".into());
        assert_eq!(used_by("alt+win+p".parse().unwrap(), Global::Stack, &chosen), Some(Global::Pause));
    }

    #[test]
    fn every_shortcut_has_its_own_place() {
        let mut chosen = Chosen::default();
        for (number, global) in Global::ALL.into_iter().enumerate() {
            global.set(&mut chosen, format!("ctrl+f{}", number + 1));
        }
        for (number, global) in Global::ALL.into_iter().enumerate() {
            assert_eq!(global.keys(&chosen), format!("ctrl+f{}", number + 1));
        }
    }

    #[test]
    fn a_problem_becomes_a_sentence() {
        assert_eq!(sentence("another app has it"), "Another app has it.");
        assert_eq!(sentence("Until then, X."), "Until then, X.");
    }
}
