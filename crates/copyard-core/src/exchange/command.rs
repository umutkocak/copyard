//! `copyard import` and `copyard export`: the same as in the settings, for a terminal.

use std::{path::Path, sync::atomic::AtomicBool};

use super::{
    App, Error, Export, Exported, Homes, Outcome, Progress, Result, Source, export as write, find, open,
    recognise, run,
};
use crate::{Group, GroupId, Scope, Store, settings, time};

/// Brings clips in from `what`: the name of a program, a file or a folder.
///
/// The store may be open in a running Copyard at the same time.
pub fn import(
    store: &mut Store,
    what: &str,
    homes: &Homes,
    settings: &settings::Capture,
    progress: &mut dyn FnMut(Progress),
) -> Result<Outcome> {
    bring(store, &mut *source(what, homes)?, settings, progress)
}

/// Brings in what a source has, such as the clipboard history of Windows.
pub fn bring(
    store: &mut Store,
    source: &mut dyn Source,
    settings: &settings::Capture,
    progress: &mut dyn FnMut(Progress),
) -> Result<Outcome> {
    let (now, preparer) = (time::now(), store.preparer(settings));
    run(source, &mut (store, now), &preparer, now, &AtomicBool::new(false), progress)
}

fn source(what: &str, homes: &Homes) -> Result<Box<dyn Source>> {
    // A file called "ditto" would need "./ditto".
    match App::PROGRAMS.into_iter().find(|app| app.name().eq_ignore_ascii_case(what.trim())) {
        Some(app) => {
            let found = find(homes).into_iter().find(|found| found.app == app);
            open(app, &found.ok_or(Error::NotFound(app.name()))?.path)
        }
        None => recognise(Path::new(what)),
    }
}

/// Writes the whole history, or one folder of it, into a ZIP file. A folder inside another
/// one is named like a path, "Work/Letters".
pub fn export(
    store: &Store,
    path: &Path,
    folder: Option<&str>,
    secrets: bool,
    offset_minutes: i32,
    progress: &mut dyn FnMut(Progress),
) -> Result<Exported> {
    let scope = match folder {
        Some(name) => Scope::Group(folder_named(&store.groups()?, name).ok_or(Error::NoFolder)?),
        None => Scope::All,
    };
    write(store, path, &Export { scope, secrets, offset_minutes }, &AtomicBool::new(false), progress)
}

fn folder_named(groups: &[Group], name: &str) -> Option<GroupId> {
    let is_same = |group: &Group, name: &str| group.name.to_lowercase() == name.trim().to_lowercase();
    // A name can have a slash in it, so the whole of it comes first.
    if let Some(group) = groups.iter().find(|group| is_same(group, name)) {
        return Some(group.id);
    }
    let mut parent = None;
    for part in name.split('/') {
        parent = Some(groups.iter().find(|group| group.parent == parent && is_same(group, part))?.id);
    }
    parent
}
