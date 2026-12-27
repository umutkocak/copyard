//! Everything that can be done with one or several clips, as a menu and as the code behind
//! it.

use std::{path::PathBuf, rc::Rc};

use copyard_core::{
    ClipDetail, ClipId, Kind, lang, mark,
    split::{self, Part, Split},
    t,
    transform::Transform,
};
use copyard_platform::{foreground, typing};
use gpui::{App, AppContext, AsyncApp, Entity, Window};

use super::{
    file::{self, File},
    pieces,
    words::count,
};
use crate::{
    floating,
    model::{
        Model,
        stack::{Entry, Stack},
    },
    request::{Form, Request},
    ui::{
        Icon,
        menu::{Builder, Item, Menu},
    },
};

/// Nobody wants to wait for a longer text to be typed.
const MAX_TYPED: usize = 10_000;

const REVEAL: &str =
    if cfg!(target_os = "macos") { mark!("Show in Finder") } else { mark!("Show in folder") };
/// What the Finder takes too. Many keyboards of a Mac have no key that deletes forwards.
const DELETE: &str = if cfg!(target_os = "macos") { "cmd-backspace" } else { "delete" };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Paste(Form),
    Copy(Form),
    /// Type it key by key, for places that refuse a paste.
    Type,
    /// Paste only this one of [`pieces::of`] the clip.
    PastePiece(usize),
    /// Open a link, a file or a picture in its own app.
    Open,
    /// Open the page it was copied from.
    OpenPage,
    /// Show a file in its folder.
    Reveal,
    SaveAs,
    Pin(bool),
    /// Choose a folder.
    Move,
    Rename,
    Note,
    Edit,
    /// Show the clips copied before and after it.
    Around,
    /// Let it stay on the screen, above all windows.
    KeepOnScreen,
    /// Paste the clips one after another, or the parts of one clip taken apart like this.
    OneByOne(Option<Part>),
    Join,
    Delete,
}

type Run = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// The menu for `clips`. `run` gets what the user chose.
pub fn menu(clips: &[ClipId], model: &Model, run: impl Fn(Act, &mut Window, &mut App) + 'static) -> Builder {
    let run: Run = Rc::new(run);
    let item = |label: &str, icon: Icon, act: Act| {
        let run = run.clone();
        Item::new(label.to_owned(), move |window, cx| run(act, window, cx)).icon(icon)
    };
    let details: Vec<ClipDetail> = clips.iter().filter_map(|clip| model.detail(*clip)).collect();
    let [detail] = details.as_slice() else {
        return for_several(&details, item);
    };

    let clip = &detail.row;
    let has_text = !detail.text.is_empty();
    let mut menu = Menu::build()
        .filter(t!("Do something with this clip"))
        .width(gpui::px(290.))
        .item(item(t!("Paste"), Icon::Paste, Act::Paste(Form::Original)).keys("enter"));
    if has_text {
        let label = if clip.kind == Kind::Files { t!("Paste the paths") } else { t!("Paste as plain text") };
        menu = menu.item(item(label, Icon::Text, Act::Paste(Form::Plain)).keys("shift-enter"));
    }
    if can_type(detail) {
        menu = menu.item(item(t!("Type it out"), Icon::Keyboard, Act::Type).keys("secondary-shift-enter"));
    }
    for (index, split) in splits(detail).iter().enumerate() {
        let number = split.count() as u32;
        let parts = match split.part {
            Part::Cell => count(number, "cell"),
            Part::Value => count(number, "value"),
            Part::Line => count(number, "line"),
            Part::Item => count(number, "part"),
        };
        let label = t!("Paste {parts} one by one", parts);
        let item = item(&label, Icon::Stack, Act::OneByOne(Some(split.part)));
        menu = menu.item(if index == 0 { item.keys("secondary-enter") } else { item });
    }
    menu = menu.item(item(t!("Copy"), Icon::Copy, Act::Copy(Form::Original)).keys("secondary-c")).line();

    menu = match clip.kind {
        Kind::Link => menu.item(item(t!("Open link"), Icon::Open, Act::Open).keys("secondary-o")),
        Kind::Email => menu.item(item(t!("Write an email"), Icon::Mail, Act::Open).keys("secondary-o")),
        Kind::Image => menu.item(item(t!("Open picture"), Icon::Open, Act::Open).keys("secondary-o")),
        Kind::Files => menu
            .item(item(t!("Open", in "a button"), Icon::Open, Act::Open).keys("secondary-o"))
            .item(item(lang::text(REVEAL), Icon::Folder, Act::Reveal)),
        _ => menu,
    };
    if clip.site.is_some() {
        menu = menu.item(item(t!("Open the page it is from"), Icon::Globe, Act::OpenPage));
    }
    menu = menu
        .item(
            match clip.pinned {
                true => item(t!("Unpin"), Icon::PinFilled, Act::Pin(false)),
                false => item(t!("Pin"), Icon::Pin, Act::Pin(true)),
            }
            .keys("secondary-p"),
        )
        .item(item(t!("Move to folder"), Icon::FolderAdd, Act::Move).keys("secondary-g"))
        .item(item(t!("Give it a name"), Icon::Rename, Act::Rename).keys("f2"))
        .item(item(
            if clip.has_note { t!("Change the note") } else { t!("Add a note") },
            Icon::Note,
            Act::Note,
        ));
    if !matches!(clip.kind, Kind::Image | Kind::Files) {
        menu = menu.item(item(t!("Edit text"), Icon::Edit, Act::Edit).keys("secondary-e"));
    }
    if floating::suits(clip.kind, clip.sensitive) {
        menu = menu
            .item(item(t!("Keep on screen"), Icon::OnScreen, Act::KeepOnScreen).keys("secondary-shift-p"));
    }
    menu = menu
        .item(item(t!("Show copies around it"), Icon::Clock, Act::Around).keys("alt-enter"))
        .item(item(t!("Save as file"), Icon::Save, Act::SaveAs).keys("secondary-s"))
        .line()
        .item(item(t!("Delete"), Icon::Delete, Act::Delete).keys(DELETE).danger());

    let pieces = pieces::of(detail);
    if !pieces.is_empty() {
        menu = menu.section(t!("Paste only")).items(pieces.iter().enumerate().map(|(index, piece)| {
            let keys = pieces::KEYS.get(index).copied().unwrap_or_default();
            item(&pieces::label(piece), pieces::icon(piece.kind), Act::PastePiece(index))
                .also(lang::text(piece.kind.label()))
                .keys(keys)
        }));
    }
    if has_text && clip.kind != Kind::Files {
        menu = with_transforms(menu, &detail.text, item);
    }
    menu
}

fn with_transforms(mut menu: Builder, text: &str, item: impl Fn(&str, Icon, Act) -> Item) -> Builder {
    let mut section = "";
    for transform in Transform::ALL.iter().filter(|transform| transform.suits(text)) {
        if transform.section() != section {
            section = transform.section();
            menu = menu.section(t!("Paste as: {what}", what = lang::inner(lang::text(section))));
        }
        menu =
            menu.item(item(lang::text(transform.label()), Icon::Wand, Act::Paste(Form::Changed(*transform))));
    }
    menu
}

fn for_several(details: &[ClipDetail], item: impl Fn(&str, Icon, Act) -> Item) -> Builder {
    let all_pinned = details.iter().all(|detail| detail.row.pinned);
    let texts = details.iter().filter(|detail| !detail.text.is_empty()).count();
    let mut menu = Menu::build()
        .filter(t!("Do something with {clips}", clips = count(details.len() as u32, "clip")))
        .width(gpui::px(290.))
        .item(item(t!("Paste all"), Icon::Paste, Act::Paste(Form::Original)).keys("enter"))
        .item(item(t!("Paste one by one"), Icon::Stack, Act::OneByOne(None)).keys("secondary-enter"))
        .item(item(t!("Copy all"), Icon::Copy, Act::Copy(Form::Original)).keys("secondary-c"));
    if texts > 1 {
        menu = menu.item(item(t!("Join into a new clip"), Icon::Merge, Act::Join));
    }
    menu.line()
        .item(
            match all_pinned {
                true => item(t!("Unpin"), Icon::PinFilled, Act::Pin(false)),
                false => item(t!("Pin"), Icon::Pin, Act::Pin(true)),
            }
            .keys("secondary-p"),
        )
        .item(item(t!("Move to folder"), Icon::FolderAdd, Act::Move).keys("secondary-g"))
        .item(item(t!("Delete"), Icon::Delete, Act::Delete).keys(DELETE).danger())
}

pub fn can_type(detail: &ClipDetail) -> bool {
    let is_text = !matches!(detail.row.kind, Kind::Image | Kind::Files) && !detail.text.is_empty();
    typing::IS_AVAILABLE && is_text && detail.text.len() <= MAX_TYPED
}

/// The ways to paste a clip one part after another, the most likely one first.
fn splits(detail: &ClipDetail) -> Vec<Split> {
    match detail.row.kind {
        kind @ (Kind::Text | Kind::Code) if !detail.row.sensitive => {
            split::splits(&detail.text, kind == Kind::Code)
        }
        _ => Vec::new(),
    }
}

/// What is pasted one by one: several clips, or the parts of the only one. Without `part` it
/// is taken apart in the most likely way.
fn stack(part: Option<Part>, clips: &[ClipId], model: &Model) -> Option<Stack> {
    let [clip] = clips else {
        return Some(Stack::of(clips.iter().map(|clip| Entry::Clip(*clip)).collect()));
    };
    let splits = splits(&model.detail(*clip)?);
    let split = splits.into_iter().find(|split| part.is_none_or(|part| split.part == part))?;
    Some(Stack::of_parts(*clip, split))
}

/// Does what does not need the view itself. Returns what is left for the running app.
pub fn perform(act: Act, clips: Vec<ClipId>, model: &Entity<Model>, cx: &mut App) -> Option<Request> {
    let first = clips.first().copied()?;
    if matches!(act, Act::Paste(Form::Original) | Act::Copy(Form::Original)) {
        model.update(cx, |model, cx| model.look_for_files(&clips, cx));
    }
    match act {
        Act::Paste(form) => return Some(Request::Paste(clips, form)),
        Act::Copy(form) => return Some(Request::Copy(clips, form)),
        Act::Type => return can_type(&model.read(cx).detail(first)?).then_some(Request::Type(first)),
        Act::PastePiece(index) => {
            let pieces = pieces::of(&model.read(cx).detail(first)?);
            return Some(Request::PasteText(first, pieces.get(index)?.to_paste().to_owned().into()));
        }
        Act::KeepOnScreen => return Some(Request::KeepOnScreen(first)),
        Act::Open => open(first, model, cx),
        Act::OpenPage => {
            if let Some(page) = model.read(cx).detail(first)?.source_url {
                cx.open_url(&page);
            }
        }
        Act::Reveal => {
            if let Some(path) = first_file(first, model, cx) {
                cx.reveal_path(&path);
            }
        }
        Act::SaveAs => save_as(first, model, cx),
        Act::Pin(pinned) => {
            model.update(cx, |model, cx| model.set_pinned(clips, pinned, cx));
        }
        Act::OneByOne(part) => return Some(Request::PasteStack(stack(part, &clips, model.read(cx))?)),
        Act::Join => model.update(cx, |model, cx| model.merge(clips, cx).detach()),
        Act::Delete => model.update(cx, |model, cx| model.delete(clips, cx)),
        Act::Move | Act::Rename | Act::Note | Act::Edit | Act::Around => {
            debug_assert!(false, "{act:?} belongs to the view");
        }
    }
    None
}

fn first_file(clip: ClipId, model: &Entity<Model>, cx: &App) -> Option<PathBuf> {
    model.read(cx).detail(clip)?.files.first().map(PathBuf::from)
}

fn open(clip: ClipId, model: &Entity<Model>, cx: &mut App) {
    let Some(detail) = model.read(cx).detail(clip) else { return };
    match detail.row.kind {
        Kind::Link => cx.open_url(&file::address(&detail.text)),
        Kind::Email => cx.open_url(&format!("mailto:{}", detail.text.trim())),
        Kind::Files => {
            if let Some(path) = first_file(clip, model, cx) {
                cx.open_with_system(&path);
            }
        }
        Kind::Image => model.update(cx, |model, cx| model.open_picture(clip, cx)),
        _ => {}
    }
}

fn save_as(clip: ClipId, model: &Entity<Model>, cx: &mut App) {
    // A single copied file is better opened in its folder; there is nothing to save.
    let Some(file) = File::of(clip, model.read(cx)) else { return };
    let folder = std::env::home_dir().unwrap_or_default();
    // The panel does not make Copyard the active app on macOS, and the dialog would be behind it.
    cx.activate(true);
    let chosen = cx.prompt_for_new_path(&folder, Some(&file.name));
    cx.spawn(async move |cx: &mut AsyncApp| {
        let chosen = chosen.await;
        foreground::step_back();
        let Ok(Ok(Some(path))) = chosen else { return };
        let written = cx.background_spawn(async move { std::fs::write(path, file.data) }).await;
        if let Err(error) = written {
            log::error!("the clip could not be saved: {error}");
        }
    })
    .detach();
}
