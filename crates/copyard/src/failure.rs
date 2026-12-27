//! What Copyard says when it cannot start. It has no window of its own then.

use std::{error::Error, path::Path};

use copyard_core::{StoreError, lang::text, mark, t};
use copyard_platform::alert;
use gpui::{App, AppContext, AsyncApp};

const TITLE: &str = mark!("Copyard cannot start");

/// Says why, and waits until somebody read it.
pub fn show(reason: &str) {
    alert::show(text(TITLE), reason);
}

/// Says why, and ends Copyard once somebody read it.
pub fn end(error: &(dyn Error + 'static), folder: &Path, cx: &mut App) {
    let text = explain(error, folder);
    let read = cx.background_spawn(async move { show(&text) });
    cx.spawn(async move |cx: &mut AsyncApp| {
        read.await;
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// Why the history in this folder is out of reach.
pub fn explain(error: &(dyn Error + 'static), folder: &Path) -> String {
    let reason = match error.downcast_ref::<StoreError>() {
        Some(StoreError::TooNew) => t!(
            "Your history was written by a newer version of Copyard. Install the newest version to open it."
        )
        .to_owned(),
        Some(error) if error.is_disk_full() => {
            t!("The disk is full. Make some room, then start Copyard again.").to_owned()
        }
        Some(error) if error.is_denied() => {
            t!("Something keeps Copyard from opening your history. It may be a backup, a virus scanner or \
             another program that uses it. Wait a moment, then start Copyard again.")
            .to_owned()
        }
        _ => t!("Your history could not be opened, because {error}.", error),
    };
    format!("{reason}\n\n{}", t!("Your clips are in {folder}", folder = folder.display()))
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};

    use super::*;

    #[test]
    fn it_says_what_is_wrong_and_where() {
        let file = |kind: ErrorKind| StoreError::File(io::Error::from(kind));
        for (error, beginning) in [
            (StoreError::TooNew, "Your history was written by a newer version"),
            (file(ErrorKind::StorageFull), "The disk is full."),
            (file(ErrorKind::PermissionDenied), "Something keeps Copyard from opening your history."),
            (file(ErrorKind::Other), "Your history could not be opened, because a clip file could not"),
        ] {
            let text = explain(&error, Path::new("C:\\Copyard\\clips"));
            assert!(text.starts_with(beginning), "{text}");
            assert!(text.ends_with("\n\nYour clips are in C:\\Copyard\\clips"), "{text}");
        }
    }
}
