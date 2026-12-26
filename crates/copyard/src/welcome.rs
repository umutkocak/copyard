//! A few clips to begin with, added on the very first start. Nobody has to go through a tour
//! before they can use the panel. The guide has everything else, for whoever wants to know.

use copyard_core::{Capture, SourceApp, time};
use copyard_platform::drag;

use crate::{
    model::worker::Worker,
    ui::{ENTER, LOGO, shortcut_label},
};

/// Fills an empty history.
pub fn greet(shortcut: &str, worker: &Worker) {
    let source = SourceApp { key: "copyard".into(), name: "Copyard".into() };
    let clips = clips(shortcut, &source);
    // First the icon, so that nobody looks for another one.
    drop(worker.run(move |store| store.set_app_icon(&source, LOGO)));
    clips.into_iter().for_each(|clip| worker.keep(clip));
}

/// Oldest first, so the greeting ends up at the top.
fn clips(shortcut: &str, source: &SourceApp) -> Vec<Capture> {
    let paste_plain = shortcut_label("shift-enter").replace(&*shortcut_label("enter"), ENTER);
    let folder = shortcut_label("secondary-g");
    let drag = if drag::is_available() {
        "\nOr drag a clip out of here and drop it into a text, an email or a folder."
    } else {
        ""
    };
    let texts = [
        "https://github.com/umutkocak/copyard".to_owned(),
        "#2B5FD4".to_owned(),
        "fn main() {\n    println!(\"Code keeps its colors and its line breaks.\");\n}".to_owned(),
        format!(
            "Type to search. {paste_plain} pastes without formatting.\nSpace shows a clip in full, {folder} puts it into a folder.{drag}"
        ),
        format!(
            "Welcome to Copyard\nEverything you copy shows up here. {shortcut} opens this list anywhere, {ENTER} pastes."
        ),
    ];
    let now = time::now();
    let captures = texts.iter().enumerate().map(|(index, text)| Capture {
        source: Some(source.clone()),
        ..Capture::text(text, now - (texts.len() - index) as i64)
    });
    captures.collect()
}
