//! The drawings of the guide: a sheet with nine moments of each, and their frames for the moving
//! pictures of the README.

use std::path::Path;

use copyard_core::settings::Settings;
use gpui::{App, AsyncApp, Context, Window, WindowHandle};

use super::{Error, HasPanes, Scene, draw_frame, open, save, settle};
use crate::settings::guide::demo::{self, Sheet};

/// Size of a drawing, and the space between two of them.
const STAGE: (f32, f32) = (604., 268.);
const GAP: f32 = 8.;
/// Drawings in a row and rows on a sheet.
const SIDE: usize = 3;
/// How large the drawings of moving pictures are, and how many there are in a second.
const LARGE: f32 = 1.5;
const FRAMES: f32 = 30.;

impl HasPanes for Sheet {
    fn panes(&self) -> String {
        "[]".to_owned()
    }

    fn is_loading(&self, _: &App) -> bool {
        false
    }
}

/// `Say what you look for` becomes `say-what-you-look-for`.
fn slug(name: &str) -> String {
    name.to_lowercase().replace(',', "").replace(' ', "-")
}

fn theme(dark: bool) -> &'static str {
    if dark { "dark" } else { "light" }
}

async fn window(
    chapter: usize,
    size: (f32, f32),
    dark: bool,
    cx: &mut AsyncApp,
) -> Result<WindowHandle<Sheet>, Error> {
    let settings: fn(&mut Settings) = |_| {};
    let prepare: fn(&mut Sheet, &mut Window, &mut Context<Sheet>) = |_, _, _| {};
    let scene = Scene { name: "guide", size, settings, prepare };
    let window = open(&scene, "guide", dark, Sheet::new, cx).await?;
    window.update(cx, |sheet, _, _| sheet.chapter = chapter)?;
    Ok(window)
}

pub async fn draw_all(dir: &Path, dark: bool, only: Option<&str>, cx: &mut AsyncApp) -> Result<(), Error> {
    for (chapter, name) in demo::names().into_iter().enumerate() {
        let name = format!("guide-{}-{}", slug(name), theme(dark));
        if only.is_some_and(|only| !name.contains(only)) {
            continue;
        }
        let long = |side: f32| SIDE as f32 * (side + GAP) - GAP;
        let window = window(chapter, (long(STAGE.0), long(STAGE.1)), dark, cx).await?;
        window.update(cx, |sheet, _, cx| {
            let count = SIDE * SIDE;
            sheet.columns = SIDE;
            sheet.moments =
                (0..count).map(|index| sheet.length() * (index as f32 + 0.6) / count as f32).collect();
            cx.notify();
        })?;
        settle(window, cx).await?;
        save(window, &name, dir, cx)?;
        window.update(cx, |_, window, _| window.remove_window())?;
    }
    Ok(())
}

/// Every frame of one drawing after the other, and the moment that says the most as `-rest`.
pub async fn film(dir: &Path, only: Option<&str>, cx: &mut AsyncApp) -> Result<(), Error> {
    for (chapter, name) in demo::names().into_iter().enumerate() {
        for dark in [false, true] {
            let name = format!("film-guide-{}-{}", slug(name), theme(dark));
            if only.is_some_and(|only| !name.contains(only)) {
                continue;
            }
            let window = window(chapter, (STAGE.0 * LARGE, STAGE.1 * LARGE), dark, cx).await?;
            window.update(cx, |sheet, _, _| sheet.scale = LARGE)?;
            settle(window, cx).await?;
            let count = (window.update(cx, |sheet, _, _| sheet.length())? * FRAMES).round() as usize;
            let rest = window.update(cx, |sheet, _, _| sheet.rest())?;
            let frames = (0..count).map(|frame| (format!("{frame:04}"), frame as f32 / FRAMES));
            for (part, moment) in frames.chain([("rest".to_owned(), rest)]) {
                window.update(cx, |sheet, _, cx| {
                    sheet.moments = vec![moment];
                    cx.notify();
                })?;
                draw_frame(window, cx)?;
                save(window, &format!("{name}-{part}"), dir, cx)?;
            }
            window.update(cx, |_, window, _| window.remove_window())?;
        }
    }
    Ok(())
}
