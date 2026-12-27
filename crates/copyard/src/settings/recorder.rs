//! Turns pressed keys into a shortcut, or into the reason why they cannot be one.

use copyard_core::{lang::text, mark, t};
use copyard_platform::{
    hotkey::{Key, Shortcut},
    recorder::{self, Modifiers, Press},
};
use gpui::Keystroke;

/// What a press means while a shortcut is recorded.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Not a complete shortcut yet.
    Holding(Modifiers),
    Cancelled,
    Cleared,
    Chosen(Shortcut),
    Refused(String),
}

const SHIFT_IS_NOT_ENOUGH: &str = if cfg!(target_os = "macos") {
    mark!("Hold ⌃, ⌥ or ⌘ with it")
} else if cfg!(windows) {
    mark!("Hold Ctrl, Alt or Win with it")
} else {
    mark!("Hold Ctrl, Alt or Super with it")
};

/// Shortcuts every app knows, and what they do there.
const TAKEN: [(&str, &str); 5] = if cfg!(target_os = "macos") {
    [("cmd+c", "copies"), ("cmd+v", "pastes"), ("cmd+x", "cuts"), ("cmd+z", "undoes"), ("cmd+q", "quits")]
} else {
    [
        ("ctrl+c", "copies"),
        ("ctrl+v", "pastes"),
        ("ctrl+x", "cuts"),
        ("ctrl+z", "undoes"),
        ("alt+f4", "closes windows"),
    ]
};

pub fn outcome(press: Press) -> Outcome {
    let shortcut = match press {
        Press::Held(held) => return Outcome::Holding(held),
        Press::Other => return Outcome::Refused(t!("This key cannot be part of a shortcut.").into()),
        Press::Key(shortcut) => shortcut,
    };
    let alone = !(shortcut.ctrl || shortcut.alt || shortcut.shift || shortcut.meta);
    match shortcut.key {
        Key::Escape if alone => Outcome::Cancelled,
        Key::Backspace | Key::Delete if alone => Outcome::Cleared,
        _ => refusal(&shortcut).map_or(Outcome::Chosen(shortcut), Outcome::Refused),
    }
}

/// Why this shortcut would take something away from the user.
fn refusal(shortcut: &Shortcut) -> Option<String> {
    let name = || label(shortcut);
    let may_stand_alone = matches!(shortcut.key, Key::Function(_) | Key::PrintScreen);
    if !(may_stand_alone || shortcut.ctrl || shortcut.alt || shortcut.meta) {
        let typing = t!("You need {keys} for typing.", keys = name());
        return Some(format!("{}. {typing}", text(SHIFT_IS_NOT_ENOUGH)));
    }
    if let Some((_, deed)) = TAKEN.iter().find(|(keys, _)| keys.parse() == Ok(*shortcut)) {
        return Some(taken(name(), deed));
    }
    let character = recorder::typed_by(shortcut)?;
    Some(t!("{keys} types {character} on your keyboard.", keys = name(), character))
}

/// What the keys do in every app, for a deed from [`TAKEN`].
fn taken(keys: String, deed: &str) -> String {
    match deed {
        "copies" => t!("{keys} copies in every app.", keys),
        "pastes" => t!("{keys} pastes in every app.", keys),
        "cuts" => t!("{keys} cuts in every app.", keys),
        "undoes" => t!("{keys} undoes in every app.", keys),
        "quits" => t!("{keys} quits in every app.", keys),
        _ => t!("{keys} closes windows in every app.", keys),
    }
}

/// The keys of a shortcut as one text: `Ctrl+Shift+V`.
pub fn label(shortcut: &Shortcut) -> String {
    shortcut.caps().join(if cfg!(target_os = "macos") { "" } else { "+" })
}

/// The names of held modifiers, in the order of [`Shortcut::caps`].
pub fn held_caps(held: Modifiers) -> Vec<String> {
    let Modifiers { ctrl, alt, shift, meta } = held;
    let mut caps = Shortcut { ctrl, alt, shift, meta, key: Key::Space }.caps();
    caps.pop();
    caps
}

/// The same from what GPUI reports, for systems without a [`recorder::Recorder`].
pub fn press(keystroke: &Keystroke) -> Press {
    let Modifiers { ctrl, alt, shift, meta } = held(keystroke.modifiers);
    let (key, unshifted) = plain_key(&keystroke.key);
    let Some(key) = key else { return Press::Other };
    // A key that arrives as "&" instead of "7" was pressed with Shift, which is not reported
    // any more then.
    Press::Key(Shortcut { ctrl, alt, shift: shift || unshifted, meta, key })
}

pub fn held(modifiers: gpui::Modifiers) -> Modifiers {
    let gpui::Modifiers { control, alt, shift, platform, .. } = modifiers;
    Modifiers { ctrl: control, alt, shift, meta: platform }
}

/// The key behind a name of GPUI, and whether the name only exists with Shift.
fn plain_key(name: &str) -> (Option<Key>, bool) {
    // The characters above the digits and signs of an American keyboard.
    const SHIFTED: &str = "!1@2#3$4%5^6&7*8(9)0_-+=<,>.?/:;~`";
    let mut characters = name.chars();
    if let (Some(character), None) = (characters.next(), characters.next())
        && let Some(position) = SHIFTED.chars().step_by(2).position(|shifted| shifted == character)
    {
        let plain = SHIFTED.chars().nth(position * 2 + 1).map(String::from).unwrap_or_default();
        return (key_named(&plain), true);
    }
    (key_named(name), false)
}

fn key_named(name: &str) -> Option<Key> {
    // Every name but these is one that shortcuts know as well.
    let name = match name {
        "print" | "printscreen" => "printscreen",
        "return" => "enter",
        name => name,
    };
    name.parse::<Shortcut>().ok().map(|shortcut| shortcut.key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(keys: &str) -> Shortcut {
        keys.parse().unwrap()
    }

    fn judged(keys: &str) -> Outcome {
        outcome(Press::Key(shortcut(keys)))
    }

    #[test]
    fn a_complete_combination_is_chosen() {
        for keys in ["ctrl+shift+v", "win+alt+c", "alt+space", "f9", "shift+f9", "printscreen", "ctrl+ş"] {
            assert_eq!(judged(keys), Outcome::Chosen(shortcut(keys)), "{keys}");
        }
    }

    #[test]
    fn typing_keys_need_a_modifier() {
        for keys in
            ["v", "7", "ı", "comma", "shift+a", "shift+7", "space", "enter", "tab", "up", "shift+backspace"]
        {
            let Outcome::Refused(why) = judged(keys) else { panic!("{keys} was not refused") };
            assert!(why.starts_with(SHIFT_IS_NOT_ENOUGH), "{why}");
        }
    }

    #[test]
    fn what_every_app_knows_stays_free() {
        for (keys, deed) in TAKEN {
            let Outcome::Refused(why) = judged(keys) else { panic!("{keys} was not refused") };
            assert!(why.contains(deed), "{why}");
            assert!(matches!(judged(&format!("{keys}+shift")), Outcome::Chosen(_)), "{keys}");
        }
    }

    #[test]
    fn escape_cancels_and_backspace_clears() {
        assert_eq!(judged("escape"), Outcome::Cancelled);
        assert_eq!(judged("backspace"), Outcome::Cleared);
        assert_eq!(judged("delete"), Outcome::Cleared);
        assert_eq!(judged("ctrl+backspace"), Outcome::Chosen(shortcut("ctrl+backspace")));
    }

    #[test]
    fn held_modifiers_have_caps() {
        let held = Modifiers { ctrl: true, shift: true, ..Modifiers::default() };
        assert_eq!(outcome(Press::Held(held)), Outcome::Holding(held));
        assert_eq!(held_caps(held).len(), 2);
        assert!(held_caps(Modifiers::default()).is_empty());
    }

    #[test]
    fn keys_from_gpui_get_their_own_names() {
        let pressed = |keys: &'static str| press(&Keystroke::parse(keys).unwrap());
        assert_eq!(pressed("ctrl-shift-v"), Press::Key(shortcut("ctrl+shift+v")));
        assert_eq!(pressed("ctrl-&"), Press::Key(shortcut("ctrl+shift+7")));
        assert_eq!(pressed("alt-pageup"), Press::Key(shortcut("alt+pageup")));
        assert_eq!(pressed("ctrl-ş"), Press::Key(shortcut("ctrl+ş")));
        assert_eq!(pressed("f12"), Press::Key(shortcut("f12")));
        assert_eq!(pressed("ctrl-?"), Press::Key(shortcut("ctrl+shift+slash")));
        assert_eq!(pressed("ctrl-§"), Press::Other);
    }
}
