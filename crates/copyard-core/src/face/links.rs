//! What a link leads to, as far as its address says.

use serde::Serialize;

use super::{Link, host_of};

/// Sites whose links are known well enough to say more than their address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Code,
    Video,
    Music,
    Map,
    Meeting,
    Chat,
    Document,
    Design,
    Questions,
    Encyclopedia,
    Post,
    Shop,
}

/// Names longer than this are cut.
const TITLE: usize = 90;

pub fn read(link: &str) -> Link {
    let host = host_of(link);
    let rest = link.split_once("://").map_or(link, |(_, rest)| rest);
    let path = rest.split_once('/').map_or("", |(_, path)| path);
    let (path, query) = match path.split_once(['?', '#']) {
        Some((path, query)) => (path, query),
        None => (path, ""),
    };
    let parts: Vec<String> = path.split('/').filter(|part| !part.is_empty()).map(decoded).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let value = |name: &str| {
        let pairs = query.split(['&', '#']).filter_map(|pair| pair.split_once('='));
        pairs.into_iter().find(|(key, _)| *key == name).map(|(_, value)| decoded(value))
    };
    known(&host, &parts, &value).unwrap_or_else(|| other(&host, &parts)).on(host)
}

/// A link before its host is added.
struct Found {
    service: Option<Service>,
    context: Option<String>,
    title: String,
    badge: Option<String>,
}

impl Found {
    fn new(service: Service, title: impl Into<String>) -> Found {
        Found { service: Some(service), context: None, title: title.into(), badge: None }
    }

    fn context(mut self, context: impl Into<String>) -> Found {
        self.context = Some(context.into());
        self
    }

    fn badge(mut self, badge: impl Into<String>) -> Found {
        self.badge = Some(badge.into());
        self
    }

    fn on(self, host: String) -> Link {
        let title = if self.title.trim().is_empty() { host.clone() } else { self.title };
        Link {
            service: self.service,
            context: self.context,
            title: title.chars().take(TITLE).collect(),
            badge: self.badge,
            host,
        }
    }
}

fn known(host: &str, parts: &[&str], value: &dyn Fn(&str) -> Option<String>) -> Option<Found> {
    let ends = |site: &str| host == site || host.ends_with(&format!(".{site}"));
    let first = parts.first().copied().unwrap_or_default();
    let found = match host {
        "github.com" | "gitlab.com" | "codeberg.org" | "bitbucket.org" => return repository(parts),
        "youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be" => {
            let found = Found::new(
                if host.starts_with("music") { Service::Music } else { Service::Video },
                match first {
                    "watch" | "shorts" | "live" | "" => "YouTube",
                    "playlist" => "YouTube",
                    name if name.starts_with('@') => name,
                    _ => "YouTube",
                },
            );
            match value("t").or_else(|| value("start")).and_then(|time| moment(&time)) {
                Some(moment) => found.badge(moment),
                None => found,
            }
        }
        "vimeo.com" => Found::new(Service::Video, "Vimeo"),
        "open.spotify.com" => {
            let place = if first.starts_with("intl-") { 1 } else { 0 };
            let what = parts.get(place).copied().unwrap_or_default();
            let found = Found::new(Service::Music, "Spotify");
            if what.is_empty() { found } else { found.badge(capitalized(what)) }
        }
        "music.apple.com" => {
            let name = parts.get(2).map(|name| spaced(name)).unwrap_or_default();
            Found::new(Service::Music, if name.is_empty() { "Apple Music".into() } else { name })
        }
        "stackoverflow.com" | "superuser.com" | "serverfault.com" | "askubuntu.com" => {
            let title = parts.get(2).filter(|_| first == "questions").map(|title| spaced(title));
            Found::new(Service::Questions, title.unwrap_or_else(|| host.to_owned()))
        }
        "x.com" | "twitter.com" | "bsky.app" | "threads.net" | "instagram.com" => {
            let who = if first == "profile" { parts.get(1).copied().unwrap_or_default() } else { first };
            let found = Found::new(Service::Post, if who.is_empty() { host.into() } else { at(who) });
            if parts.len() > 2 { found.badge("Post") } else { found }
        }
        "reddit.com" | "old.reddit.com" => {
            let sub = parts.get(1).filter(|_| first == "r").map(|sub| format!("r/{sub}"));
            let title = parts.get(4).map(|title| spaced(title));
            match (sub, title) {
                (Some(sub), Some(title)) => Found::new(Service::Post, title).context(sub),
                (Some(sub), None) => Found::new(Service::Post, sub),
                _ => return None,
            }
        }
        "figma.com" => Found::new(Service::Design, parts.get(2).map(|name| spaced(name)).unwrap_or_default()),
        "docs.google.com" => Found::new(
            Service::Document,
            match first {
                "spreadsheets" => "Google Sheets",
                "presentation" => "Google Slides",
                "forms" => "Google Forms",
                _ => "Google Docs",
            },
        ),
        "drive.google.com" => Found::new(Service::Document, "Google Drive"),
        "maps.app.goo.gl" | "maps.apple.com" => {
            Found::new(Service::Map, value("q").or_else(|| value("address")).unwrap_or_default())
        }
        "meet.google.com" => Found::new(Service::Meeting, "Google Meet").badge(first),
        "teams.microsoft.com" | "teams.live.com" => Found::new(Service::Meeting, "Microsoft Teams"),
        "wa.me" | "chat.whatsapp.com" => Found::new(Service::Chat, "WhatsApp"),
        "t.me" => Found::new(Service::Chat, if first.is_empty() { "Telegram".into() } else { at(first) }),
        "discord.gg" | "discord.com" => Found::new(Service::Chat, "Discord"),
        _ if host.starts_with("google.") && first == "maps" => {
            let place = parts.iter().position(|part| *part == "place").and_then(|at| parts.get(at + 1));
            Found::new(
                Service::Map,
                place.map(|place| place.replace('+', " ")).unwrap_or("Google Maps".into()),
            )
        }
        _ if ends("wikipedia.org") && first == "wiki" => {
            Found::new(Service::Encyclopedia, parts.get(1).copied().unwrap_or_default().replace('_', " "))
        }
        _ if ends("zoom.us") => {
            let found = Found::new(Service::Meeting, "Zoom");
            match parts.get(1).filter(|_| first == "j") {
                Some(number) => found.badge(*number),
                None => found,
            }
        }
        _ if ends("slack.com") => {
            Found::new(Service::Chat, host.strip_suffix(".slack.com").unwrap_or("Slack")).context("Slack")
        }
        _ if ends("notion.so") || ends("notion.site") => {
            let name = parts.last().and_then(|name| name.rsplit_once('-')).map(|(name, _)| spaced(name));
            Found::new(Service::Document, name.unwrap_or_else(|| "Notion".into()))
        }
        _ if host.starts_with("amazon.") && parts.contains(&"dp") => {
            let name = parts.first().filter(|name| **name != "dp").map(|name| spaced(name));
            Found::new(Service::Shop, name.unwrap_or_else(|| "Amazon".into()))
        }
        _ => return None,
    };
    Some(found)
}

/// A repository, and what in it.
fn repository(parts: &[&str]) -> Option<Found> {
    let [owner, name, rest @ ..] = parts else {
        return parts.first().map(|owner| Found::new(Service::Code, *owner));
    };
    // GitLab puts a dash before everything that is not the repository itself.
    let rest = rest.strip_prefix(&["-"]).unwrap_or(rest);
    let found = Found::new(Service::Code, *name).context(*owner);
    Some(match rest {
        ["pull" | "pulls" | "pull-requests" | "merge_requests", number, ..] => {
            found.badge(format!("PR #{number}"))
        }
        ["issues", number, ..] if number.parse::<u32>().is_ok() => found.badge(format!("Issue #{number}")),
        ["discussions", number, ..] => found.badge(format!("Discussion #{number}")),
        ["commit", hash, ..] => found.badge(hash.chars().take(7).collect::<String>()),
        ["releases", "tag", tag, ..] => found.badge(*tag),
        ["blob", _, path @ ..] if !path.is_empty() => found.badge(path[path.len() - 1]),
        _ => found,
    })
}

/// The last part of an address is most often its name.
fn other(host: &str, parts: &[&str]) -> Found {
    let is_name = |part: &&&str| {
        part.chars().filter(|c| c.is_alphabetic()).count() >= 3
            && part.chars().filter(char::is_ascii_digit).count() * 2 < part.chars().count()
    };
    let title = parts.iter().rev().find(is_name).map(|part| {
        let part =
            part.rsplit_once('.').filter(|(_, ending)| ending.len() <= 5).map_or(*part, |(name, _)| name);
        spaced(part)
    });
    Found { service: None, context: None, title: title.unwrap_or_else(|| host.to_owned()), badge: None }
}

/// `the-first-day` as it would be written in a sentence.
fn spaced(name: &str) -> String {
    let words: Vec<&str> = name.split(['-', '_', '+', ' ']).filter(|word| !word.is_empty()).collect();
    capitalized(&words.join(" "))
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn at(name: &str) -> String {
    format!("@{}", name.trim_start_matches('@'))
}

/// `1m30s` and `90` as `1:30`.
fn moment(time: &str) -> Option<String> {
    let mut seconds = 0u32;
    let mut number = 0u32;
    for c in time.chars() {
        let unit = match c {
            '0'..='9' => {
                number = number.checked_mul(10)?.checked_add(c.to_digit(10)?)?;
                continue;
            }
            'h' => 3600,
            'm' => 60,
            's' => 1,
            _ => return None,
        };
        seconds = seconds.checked_add(number.checked_mul(unit)?)?;
        number = 0;
    }
    seconds = seconds.checked_add(number)?;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    match seconds {
        0 => None,
        _ if hours > 0 => Some(format!("{hours}:{minutes:02}:{:02}", seconds % 60)),
        _ => Some(format!("{minutes}:{:02}", seconds % 60)),
    }
}

/// Takes the percent signs out of a part of an address.
fn decoded(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut whole = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| bytes.get(at + 1..at + 3)).flatten();
        let code = code.and_then(|code| u8::from_str_radix(std::str::from_utf8(code).ok()?, 16).ok());
        whole.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&whole).chars().filter(|c| !c.is_control()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Context, title and badge in one line.
    fn told(link: &str) -> String {
        let link = read(link);
        let parts = [link.context, Some(link.title), link.badge];
        parts.into_iter().flatten().collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn repositories() {
        for (link, expected) in [
            ("https://github.com/umutkocak/copyard", "umutkocak | copyard"),
            ("https://github.com/umutkocak/copyard/pull/42/files", "umutkocak | copyard | PR #42"),
            ("https://github.com/rust-lang/rust/issues/7#issuecomment-1", "rust-lang | rust | Issue #7"),
            ("https://github.com/a/b/commit/0123456789abcdef", "a | b | 0123456"),
            ("https://github.com/a/b/blob/main/src/lib.rs?plain=1", "a | b | lib.rs"),
            ("https://gitlab.com/a/b/-/merge_requests/3", "a | b | PR #3"),
            ("https://github.com/umutkocak", "umutkocak"),
            ("https://github.com", "github.com"),
        ] {
            assert_eq!(told(link), expected, "{link}");
        }
    }

    #[test]
    fn other_sites_that_are_known() {
        for (link, expected) in [
            ("https://youtu.be/abc?t=90", "YouTube | 1:30"),
            ("https://www.youtube.com/watch?v=abc&t=1h2m3s", "YouTube | 1:02:03"),
            ("https://open.spotify.com/intl-de/track/abc", "Spotify | Track"),
            ("https://en.wikipedia.org/wiki/Liquid_glass", "Liquid glass"),
            ("https://www.google.com/maps/place/Torre+de+Bel%C3%A9m/@38.6,-9.2", "Torre de Belém"),
            ("https://us02web.zoom.us/j/123456?pwd=x", "Zoom | 123456"),
            ("https://www.reddit.com/r/rust/comments/abc/a_new_way/", "r/rust | A new way"),
            ("https://stackoverflow.com/questions/1/how-to-exit-vim", "How to exit vim"),
            ("https://x.com/someone/status/123", "@someone | Post"),
            ("https://acme.slack.com/archives/C1", "Slack | acme"),
        ] {
            assert_eq!(told(link), expected, "{link}");
        }
    }

    #[test]
    fn every_other_link_has_a_name() {
        for (link, expected) in [
            ("https://example.org/blog/2026/the-first-day.html", "The first day"),
            ("https://example.org/", "example.org"),
            ("https://example.org/p/8f3a91c2", "example.org"),
            ("https://example.org/%E2%9C%93-done%zz", "✓ done%zz"),
            ("www.example.org/about-us?x=%", "About us"),
        ] {
            assert_eq!(told(link), expected, "{link}");
        }
        assert_eq!(read("https://www.example.org/a").host, "example.org");
    }
}
