//! The languages the user reads.

/// From the settings of the system, the favourite first: `tr-TR`, `en-US`. Empty when the system does
/// not say.
#[cfg(windows)]
pub fn preferred() -> Vec<String> {
    use windows::{
        Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME},
        core::PWSTR,
    };

    let (mut count, mut length) = (0, 0);
    // SAFETY: without a buffer, Windows only says how long it has to be. The second call gets one of
    // that length.
    let names = unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length).is_err() {
            return Vec::new();
        }
        let mut names = vec![0u16; length as usize];
        let buffer = Some(PWSTR(names.as_mut_ptr()));
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buffer, &mut length).is_err() {
            return Vec::new();
        }
        names
    };
    names.split(|unit| *unit == 0).filter(|name| !name.is_empty()).map(String::from_utf16_lossy).collect()
}

#[cfg(target_os = "macos")]
pub fn preferred() -> Vec<String> {
    objc2::rc::autoreleasepool(|_| {
        objc2_foundation::NSLocale::preferredLanguages().iter().map(|name| name.to_string()).collect()
    })
}

#[cfg(target_os = "linux")]
pub fn preferred() -> Vec<String> {
    from_environment(|name| std::env::var(name).ok())
}

/// `LANGUAGE` is a list, as in `tr:en`. It counts only where the system speaks something at all.
#[cfg(any(target_os = "linux", test))]
fn from_environment(read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let read = |name| read(name).filter(|value| !value.is_empty());
    let Some(locale) = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(read) else {
        return Vec::new();
    };
    if matches!(locale.split('.').next(), Some("C" | "POSIX")) {
        return Vec::new();
    }
    let list = read("LANGUAGE").unwrap_or_default();
    list.split(':').filter(|name| !name.is_empty()).chain([locale.as_str()]).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_answers_in_tags() {
        for name in preferred() {
            assert!(name.starts_with(|c: char| c.is_ascii_alphabetic()), "{name}");
        }
    }

    #[test]
    fn linux_has_a_list_and_a_locale() {
        let found = |values: &[(&str, &str)]| {
            from_environment(|name| {
                values.iter().find(|(other, _)| *other == name).map(|(_, value)| (*value).to_owned())
            })
        };
        assert_eq!(found(&[("LANG", "tr_TR.UTF-8")]), ["tr_TR.UTF-8"]);
        assert_eq!(found(&[("LANG", "de_DE.UTF-8"), ("LANGUAGE", "tr:en")]), ["tr", "en", "de_DE.UTF-8"]);
        assert_eq!(found(&[("LC_ALL", ""), ("LC_MESSAGES", "tr_TR"), ("LANG", "en_US")]), ["tr_TR"]);
        assert_eq!(found(&[("LC_ALL", "C.UTF-8"), ("LANGUAGE", "tr")]), [""; 0]);
        assert_eq!(found(&[]), [""; 0]);
    }
}
