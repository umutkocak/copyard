//! What becomes of a selection: a picture on the clipboard and in the history, a file, or
//! only the words in it.

use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

use copyard_core::{Capture, Format, Millis, Payload, SourceApp, t, time};
use copyard_platform::{
    clock, ocr,
    screen::{self, AppWindow},
};
use gpui::{App, AppContext, AsyncApp, Context, Entity, SvgRenderer, WeakEntity, Window};

use super::{
    badge,
    flatten::Order,
    reading::Reading,
    view::{Event, Goal, Overlay},
};
use crate::{
    floating,
    model::{Change, Model},
    request::Request,
};

/// Why there is no picture, in words for the user.
#[derive(Debug, thiserror::Error)]
enum Trouble {
    #[error("{}", t!("The picture could not be made"))]
    Picture,
    #[error("{}", not_saved(.0))]
    File(#[from] std::io::Error),
    #[error("{}", t!("There is no folder for screenshots"))]
    Folder,
}

fn not_saved(problem: &std::io::Error) -> String {
    t!("The picture could not be saved: {problem}", problem)
}

impl Overlay {
    pub(super) fn deliver(&mut self, goal: Goal, _: &mut Window, cx: &mut Context<Self>) {
        if self.reading.is_some() || self.is_done {
            return;
        }
        let window = self.taken_window();
        let Some(mut order) = self.order() else { return };
        if goal == Goal::Words {
            // Drawings only confuse the reader. What is blurred stays unreadable.
            order.marks.clear();
            return self.read_words(order, cx);
        }
        self.is_done = true;
        if goal == Goal::Keep {
            return self.keep(order, window, cx);
        }
        let model = self.model.clone();
        // The screen is free again right away. The rest happens in the background.
        cx.emit(Event::Closed);
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let source = cx.background_spawn(async move { window.and_then(|window| window.app()) });
            if let Err(trouble) = hand_over(order, source.await, goal == Goal::Save, &model, cx).await {
                model.update(cx, |_, cx| cx.emit(Change::Problem(trouble.to_string().into())));
            }
        })
        .detach();
    }

    /// The picture stays on the screen, and goes into the history. The clipboard stays as it is.
    fn keep(&mut self, order: Order, window: Option<AppWindow>, cx: &mut Context<Self>) {
        let (frame, model, at) = (self.on_desktop(order.area), self.model.clone(), time::now());
        let renderer = order.renderer.clone();
        let made = cx.background_spawn(async move {
            let picture = order.picture()?;
            let png = Arc::<[u8]>::from(picture.png().ok()?);
            Some((picture.image()?, png, window.and_then(|window| window.app())))
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let made = made.await;
            if let Some((image, png, _)) = &made {
                // The card is there before the frozen screen goes, so the picture never blinks.
                floating::keep_picture(image.clone(), png.clone(), frame, &model, cx).await;
            }
            let _ = this.update(cx, |_, cx| cx.emit(Event::Closed));
            model.update(cx, |model, cx| match made {
                Some((_, png, source)) => {
                    remember(model, Payload::new(Format::Png, png), false, source, at, renderer, cx);
                }
                None => cx.emit(Change::Problem(Trouble::Picture.to_string().into())),
            });
        })
        .detach();
    }

    fn read_words(&mut self, order: Order, cx: &mut Context<Self>) {
        self.message = None;
        let words = cx.background_spawn(async move {
            let png = order
                .picture()
                .and_then(|picture| picture.png().ok())
                .ok_or(t!("The picture could not be made"))?;
            ocr::recognize(&png).map_err(|error| {
                log::warn!("no words were read: {error}");
                t!("This system cannot read words in pictures")
            })
        });
        self.reading =
            Some(Reading::new(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let words = words.await;
                let _ = this.update(cx, |this, cx| this.words_read(words, cx));
            })));
        self.settle(cx);
    }

    fn words_read(&mut self, words: Result<String, &'static str>, cx: &mut Context<Self>) {
        self.reading = None;
        match words {
            Ok(words) if !words.trim().is_empty() => {
                let renderer = cx.svg_renderer();
                self.model.update(cx, |model, cx| {
                    cx.emit(Request::CopyText(words.clone().into()));
                    remember(model, Payload::text(&words), true, None, time::now(), renderer, cx);
                });
                cx.emit(Event::Closed);
            }
            Ok(_) => self.message = Some(t!("No words found here").into()),
            Err(trouble) => self.message = Some(trouble.into()),
        }
        self.settle(cx);
    }

    /// The colour under the pointer becomes a clip, while the magnifier shows it.
    pub(super) fn copy_color(&mut self, cx: &mut Context<Self>) {
        let Some(color) = self.pointed_color().filter(|_| self.stage.selection().is_none()) else { return };
        let renderer = cx.svg_renderer();
        self.model.update(cx, |model, cx| {
            cx.emit(Request::CopyText(color.clone().into()));
            remember(model, Payload::text(&color), true, None, time::now(), renderer, cx);
        });
        cx.emit(Event::Closed);
    }
}

/// Makes the picture and passes it on: first to the clipboard, because somebody is about to
/// press paste, then to the history and to a file.
async fn hand_over(
    order: Order,
    source: Option<SourceApp>,
    save: bool,
    model: &Entity<Model>,
    cx: &mut AsyncApp,
) -> Result<(), Trouble> {
    let at = time::now();
    let renderer = order.renderer.clone();
    let png = cx.background_spawn(async move {
        order.picture().and_then(|picture| picture.png().ok()).map(Arc::<[u8]>::from)
    });
    let png = png.await.ok_or(Trouble::Picture)?;
    let settings = model.update(cx, |model, cx| {
        cx.emit(Request::CopyPicture(png.clone()));
        remember(model, Payload::new(Format::Png, png.clone()), true, source, at, renderer, cx);
        model.settings().screenshots.clone()
    });
    if save || settings.save {
        cx.background_spawn(async move {
            let folder = settings.folder.or_else(|| screen::folder().ok()).ok_or(Trouble::Folder)?;
            save_file(&folder, &png, at).map(|_| ()).map_err(Trouble::from)
        })
        .await?;
    }
    Ok(())
}

/// Puts something into the history. The watcher of the clipboard ignores what Copyard writes
/// itself, and a paused history stays paused.
fn remember(
    model: &Model,
    payload: Payload,
    on_clipboard: bool,
    source: Option<SourceApp>,
    at: Millis,
    renderer: SvgRenderer,
    cx: &App,
) {
    if model.settings().capture.paused {
        return;
    }
    let worker = model.worker().clone();
    let source = source.unwrap_or_else(badge::source);
    cx.background_spawn(async move {
        if source == badge::source() {
            badge::keep(&worker, &renderer).await;
        }
        let capture = Capture { payloads: vec![payload], source: Some(source), source_url: None, at };
        if on_clipboard { worker.capture(capture) } else { worker.keep(capture) }
    })
    .detach();
}

/// Writes the picture under a name that is not taken yet.
fn save_file(folder: &Path, png: &[u8], at: Millis) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let name = t!("Screenshot {time}", time = time::file_stamp(at, clock::utc_offset_minutes_at(at)));
    for number in 1.. {
        let name = if number == 1 { format!("{name}.png") } else { format!("{name} ({number}).png") };
        let path = folder.join(name);
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(png)?;
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!("there is always another number")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_never_replace_each_other() {
        let folder = std::env::temp_dir().join(format!("copyard-shot-{}", std::process::id())).join("new");
        let at = 1_798_200_000_000;
        let paths = [1u8, 2, 3].map(|content| save_file(&folder, &[content], at).unwrap());
        assert_eq!(paths.each_ref().map(|path| std::fs::read(path).unwrap()), [[1], [2], [3]]);
        let names = paths.each_ref().map(|path| path.file_name().unwrap().to_string_lossy().into_owned());
        assert!(names[0].starts_with("Screenshot 2026-12-25 at ") && names[0].ends_with(".png"), "{names:?}");
        assert!(names[1].ends_with(" (2).png"), "{names:?}");
        std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    }
}
