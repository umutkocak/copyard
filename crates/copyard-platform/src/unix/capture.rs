//! From an offer on the clipboard to the event Copyard reports. The same for X11 and Wayland.

use copyard_core::{Capture, SourceApp};

use super::offer::{self, Fetch};
use crate::clipboard::{Event, WatchOptions};

/// A program that has just copied something.
pub struct Source {
    /// The types it offers.
    pub offer: Vec<String>,
    pub app: Option<SourceApp>,
}

/// Decides whether a copy may be read, and reads it. `None` when there is nothing to tell.
pub fn read(source: Source, options: &WatchOptions, fetch: &mut Fetch) -> Option<Event> {
    let Source { offer, app } = source;
    if offer.is_empty() || offer::is_own(&offer) {
        return None;
    }
    let is_ignored = app.as_ref().is_some_and(|app| options.ignored_apps.contains(&app.key));
    if options.paused || is_ignored || (options.respect_private && offer::is_private(&offer, fetch)) {
        return Some(Event::Private);
    }
    let contents = offer::read(&offer, options, fetch);
    if contents.payloads.is_empty() {
        return None;
    }
    Some(Event::Copied(Box::new(Capture {
        payloads: contents.payloads,
        source: app,
        source_url: contents.source_url,
        at: copyard_core::time::now(),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTIONS: WatchOptions = WatchOptions {
        paused: false,
        text: true,
        formatting: true,
        images: true,
        files: true,
        max_text: 1000,
        max_pixels: 1000,
        respect_private: true,
        ignored_apps: Vec::new(),
    };

    fn copy(types: &[&str], app: &str, options: &WatchOptions) -> (Option<Event>, usize) {
        let source = Source {
            offer: types.iter().map(ToString::to_string).collect(),
            app: Some(SourceApp { key: app.to_owned(), name: app.to_owned() }),
        };
        let mut asked = 0;
        let event = read(source, options, &mut |name, _| {
            asked += 1;
            Some(if name.starts_with("x-kde") { b"secret".to_vec() } else { b"hello".to_vec() })
        });
        (event, asked)
    }

    #[test]
    fn reports_a_copy_with_its_source() {
        let (Some(Event::Copied(capture)), _) = copy(&["text/plain"], "editor", &OPTIONS) else {
            panic!("no copy")
        };
        assert_eq!(capture.payloads[0].as_str(), Some("hello"));
        assert_eq!(capture.source.unwrap().key, "editor");
        assert!(capture.at > 0);
    }

    #[test]
    fn a_secret_is_never_read() {
        let types = ["text/plain", "x-kde-passwordManagerHint"];
        let (event, asked) = copy(&types, "keepassxc", &OPTIONS);
        assert!(matches!(event, Some(Event::Private)));
        assert_eq!(asked, 1, "only the hint");

        let open = WatchOptions { respect_private: false, ..OPTIONS };
        assert!(matches!(copy(&types, "keepassxc", &open).0, Some(Event::Copied(_))));
    }

    #[test]
    fn an_ignored_app_is_not_asked() {
        let options = WatchOptions { ignored_apps: vec!["bank".to_owned()], ..OPTIONS };
        let (event, asked) = copy(&["text/plain"], "bank", &options);
        assert!(matches!(event, Some(Event::Private)));
        assert_eq!(asked, 0);
        assert!(matches!(copy(&["text/plain"], "editor", &options).0, Some(Event::Copied(_))));
    }

    #[test]
    fn nothing_is_read_during_a_pause() {
        let paused = WatchOptions { paused: true, ..OPTIONS };
        let (event, asked) = copy(&["text/plain"], "a", &paused);
        assert!(matches!(event, Some(Event::Private)));
        assert_eq!(asked, 0);
        assert!(copy(&["text/plain", "application/x-copyard-clip"], "a", &paused).0.is_none());
    }

    #[test]
    fn nothing_to_tell() {
        assert!(copy(&[], "a", &OPTIONS).0.is_none());
        assert!(copy(&["text/plain", "application/x-copyard-clip"], "a", &OPTIONS).0.is_none());
        assert!(copy(&["application/unknown"], "a", &OPTIONS).0.is_none());
    }
}
