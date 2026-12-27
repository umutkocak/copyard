use copyard_core::{mark, t};
use gpui::{
    Action, App, Div, IntoElement, KeyBinding, KeyBindingContextPredicate, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, px,
};

use super::row;
use crate::theme::ActiveTheme;

/// Binds keys to an action. `secondary` stands for Ctrl, or Cmd on a Mac. A mistake in the
/// keys or the context is one in our code, so it stops the app right at its start.
pub fn key(keys: &str, action: impl Action, context: &str, cx: &App) -> KeyBinding {
    let context = KeyBindingContextPredicate::parse(context).expect("the context of a key binding is wrong");
    KeyBinding::load(keys, Box::new(action), Some(context.into()), false, None, cx)
        .expect("the keys of a key binding are wrong")
}

/// A Mac has other names for its keys, and it shows them as signs.
const MAC: bool = cfg!(target_os = "macos");

/// The key that pastes, for sentences. What is printed on it differs.
pub const ENTER: &str = if MAC { mark!("Return") } else { mark!("Enter") };
/// The key that deletes to the left, for sentences.
pub const BACKSPACE: &str = if MAC { mark!("Delete") } else { mark!("Backspace") };

/// The names to print on key caps, for a GPUI key binding such as `ctrl-shift-v` and for a
/// global shortcut such as `ctrl+shift+v`.
pub fn key_caps(binding: &str) -> Vec<SharedString> {
    caps(binding, MAC)
}

/// The same as one text, for tooltips: `Ctrl+Shift+V`, or `⇧⌘V` on a Mac.
pub fn shortcut_label(binding: &str) -> SharedString {
    key_caps(binding).join(if MAC { "" } else { "+" }).into()
}

fn caps(binding: &str, mac: bool) -> Vec<SharedString> {
    // The order every menu of a Mac has, whatever the binding says.
    const ORDER: [&str; 4] = ["⌃", "⌥", "⇧", "⌘"];
    let keys = binding.split(['-', '+']);
    let mut caps: Vec<SharedString> = keys
        .map(|key| match mac_sign(key) {
            Some(sign) if mac => sign.into(),
            _ => cap(key),
        })
        .collect();
    if mac {
        caps.sort_by_key(|cap| ORDER.iter().position(|sign| cap == sign).unwrap_or(ORDER.len()));
    }
    caps
}

/// What a Mac shows for a key. Esc and Space are not here: these words are on its keyboard.
fn mac_sign(key: &str) -> Option<&'static str> {
    Some(match key {
        "secondary" | "cmd" => "⌘",
        "ctrl" => "⌃",
        "shift" => "⇧",
        "alt" => "⌥",
        "enter" => "↩",
        "tab" => "⇥",
        "backspace" => "⌫",
        "delete" => "⌦",
        "home" => "↖",
        "end" => "↘",
        "pageup" => "⇞",
        "pagedown" => "⇟",
        _ => return None,
    })
}

fn cap(key: &str) -> SharedString {
    let name = match key {
        "secondary" | "ctrl" => t!("Ctrl"),
        "cmd" => "⌘",
        "enter" => "↵",
        "escape" => t!("Esc"),
        "shift" => t!("Shift"),
        "alt" => t!("Alt"),
        "tab" => t!("Tab"),
        "space" => t!("Space", in "a key"),
        "backspace" => t!("Backspace"),
        "insert" => t!("Insert", in "a key"),
        "delete" => t!("Del"),
        "home" => t!("Home", in "a key"),
        "end" => t!("End", in "a key"),
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        "comma" => ",",
        "pageup" => t!("PgUp"),
        "pagedown" => t!("PgDn"),
        "printscreen" => t!("PrtSc"),
        other => {
            let mut letters = other.chars();
            let first = letters.next().map(|letter| letter.to_ascii_uppercase());
            return first.into_iter().chain(letters).collect::<String>().into();
        }
    };
    name.into()
}

/// Key caps followed by what they do: `[↵] Paste`.
#[derive(IntoElement)]
pub struct KeyHint {
    keys: Vec<SharedString>,
    label: SharedString,
}

impl KeyHint {
    pub fn new(binding: &str, label: impl Into<SharedString>) -> KeyHint {
        KeyHint { keys: key_caps(binding), label: label.into() }
    }
}

impl RenderOnce for KeyHint {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        row()
            .gap(px(5.))
            .child(row().gap(px(2.)).children(self.keys.into_iter().map(|key| key_cap(key, cx))))
            .child(self.label)
    }
}

/// One key as it looks on a keyboard.
pub fn key_cap(name: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    row()
        .justify_center()
        .h(px(17.))
        .min_w(px(17.))
        .px(px(4.5))
        .rounded(px(4.5))
        .bg(theme.field)
        .text_size(px(10.5))
        .line_height(px(17.))
        .text_color(theme.ink2)
        .child(div().child(name))
}

#[cfg(test)]
mod tests {
    use super::caps;

    #[test]
    fn caps_say_what_is_on_the_keyboard() {
        assert_eq!(caps("secondary-shift-enter", false), ["Ctrl", "Shift", "↵"]);
        assert_eq!(caps("ctrl+shift+v", false), ["Ctrl", "Shift", "V"]);
        assert_eq!(caps("delete", false), ["Del"]);
        assert_eq!(caps("secondary-,", false), ["Ctrl", ","]);
    }

    #[test]
    fn caps_look_like_in_the_menus_of_a_mac() {
        assert_eq!(caps("secondary-shift-enter", true), ["⇧", "⌘", "↩"]);
        assert_eq!(caps("cmd+shift+v", true), ["⇧", "⌘", "V"]);
        assert_eq!(caps("ctrl-alt-cmd-shift-f2", true), ["⌃", "⌥", "⇧", "⌘", "F2"]);
        assert_eq!(caps("secondary-backspace", true), ["⌘", "⌫"]);
        assert_eq!(caps("delete", true), ["⌦"]);
        assert_eq!(caps("escape", true), ["Esc"]);
    }
}
