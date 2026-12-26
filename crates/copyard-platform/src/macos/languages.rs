//! Which languages to look for in a picture.

/// The supported languages the user reads, in the user's order, and then English, which is
/// in most screenshots. `preferred` comes from the system: `tr-TR`, `en-TR`, `zh-Hans-CN`.
pub fn choose(preferred: &[String], supported: &[String]) -> Vec<String> {
    let mut chosen: Vec<String> = Vec::new();
    for wanted in preferred.iter().map(String::as_str).chain(["en-US"]) {
        if let Some(language) = best_match(wanted, supported)
            && !chosen.contains(language)
        {
            chosen.push(language.clone());
        }
    }
    chosen
}

/// The same language, if possible from the same region and in the same script.
fn best_match<'a>(wanted: &str, supported: &'a [String]) -> Option<&'a String> {
    let same_parts = |language: &str| {
        wanted
            .split('-')
            .zip(language.split('-'))
            .take_while(|(one, other)| one.eq_ignore_ascii_case(other))
            .count()
    };
    // Of equally good ones the first counts, which `max_by_key` alone would not do.
    supported
        .iter()
        .rev()
        .max_by_key(|language| same_parts(language))
        .filter(|language| same_parts(language) > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUPPORTED: [&str; 7] = ["en-US", "fr-FR", "pt-BR", "zh-Hans", "zh-Hant", "tr-TR", "ar-SA"];

    fn chosen(preferred: &[&str]) -> Vec<String> {
        let owned = |list: &[&str]| -> Vec<String> { list.iter().map(ToString::to_string).collect() };
        choose(&owned(preferred), &owned(&SUPPORTED))
    }

    #[test]
    fn the_languages_of_the_user_and_english() {
        assert_eq!(chosen(&["tr-TR"]), ["tr-TR", "en-US"]);
        assert_eq!(chosen(&["en-TR", "tr-TR"]), ["en-US", "tr-TR"]);
        assert_eq!(chosen(&["fr-CA", "pt-PT"]), ["fr-FR", "pt-BR", "en-US"]);
        assert_eq!(chosen(&[]), ["en-US"]);
    }

    #[test]
    fn the_script_counts() {
        assert_eq!(chosen(&["zh-Hant-TW"]), ["zh-Hant", "en-US"]);
        assert_eq!(chosen(&["zh-Hans-CN", "zh"]), ["zh-Hans", "en-US"]);
    }

    #[test]
    fn languages_nobody_can_read_are_left_out() {
        assert_eq!(chosen(&["xx-XX", ""]), ["en-US"]);
        assert_eq!(choose(&["tr-TR".to_owned()], &[]), [""; 0]);
    }
}
