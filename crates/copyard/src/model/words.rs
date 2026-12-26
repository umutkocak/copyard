//! The word list, which the user can add. It knows what words mean. With it, folders are also
//! suggested for clips that share no word with the others in there, and a search whose words
//! are in no clip finds some that are about the same.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use copyard_core::{
    Query, Store,
    exchange::Progress,
    smart::{Meanings, VectorsError, WordVectors},
    store::Result as StoreResult,
};
use copyard_platform::download;
use futures::{FutureExt, future::Shared};
use gpui::{AppContext, AsyncApp, Context, Task, WeakEntity};

use super::{
    Model,
    job::{Job, Report, in_background},
};

/// Where the list is on the internet. It has a release of its own, because it does not change
/// with every version of Copyard.
const ADDRESS: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/download/words-1/copyard-words.bin");

/// The size and the checksum of what has to be there.
pub const BYTES: u64 = 10_696_168;
const CHECKSUM: [u8; 32] = [
    0x57, 0x2a, 0x57, 0x34, 0x96, 0xc5, 0x78, 0x84, 0x44, 0x4c, 0xa7, 0xbf, 0xab, 0x9e, 0x0a, 0x5c, 0x40,
    0x8f, 0xe3, 0xed, 0xff, 0x2b, 0x9a, 0x84, 0x93, 0x7b, 0x66, 0x15, 0x9b, 0xd1, 0x08, 0x76,
];

/// The name of a list that lies next to the program.
const NEIGHBOR: &str = "copyard-words.bin";

/// So many of the newest clips are searched by what they mean.
const CLIPS: usize = 10_000;

#[derive(Default)]
pub struct Words {
    /// Where the list is kept. Tests and pictures have no place for it.
    file: Option<PathBuf>,
    list: Option<Arc<WordVectors>>,
    /// The list on its way here, or why it did not arrive.
    pub arrival: Option<Job<Arc<WordVectors>, Trouble>>,
    /// What the clips mean. It is read when a search begins, and only good until clips change.
    meanings: Option<Reading>,
}

type Reading = Shared<Task<Option<Arc<Meanings>>>>;

/// Where a list comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Internet,
    File(PathBuf),
}

#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    #[error(transparent)]
    Download(#[from] download::Error),
    #[error(transparent)]
    List(#[from] VectorsError),
    #[error("something else is at the address of the list")]
    Changed,
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl Words {
    pub fn new(file: Option<PathBuf>) -> Words {
        Words { file, ..Words::default() }
    }

    pub fn list(&self) -> Option<&Arc<WordVectors>> {
        self.list.as_ref()
    }

    pub fn is_arriving(&self) -> bool {
        self.arrival.as_ref().is_some_and(Job::is_running)
    }

    /// Whether every word of a text is spelled as in the list.
    pub fn knows(&self, text: &str) -> bool {
        self.list().is_some_and(|list| list.knows(text))
    }
}

impl Model {
    pub fn words(&self) -> &Words {
        &self.words
    }

    #[cfg(feature = "snapshots")]
    pub fn words_mut(&mut self) -> &mut Words {
        &mut self.words
    }

    /// Reads the list, if there is one, and then learns from the folders.
    pub(super) fn open_words(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.words.file.clone().filter(|file| file.exists()) else {
            return self.learn_from_history(cx);
        };
        let opened = cx.background_spawn(async move { WordVectors::load(&file) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let opened = opened.await;
            let _ = this.update(cx, |this, cx| {
                let list = opened.map(Arc::new).map_err(|error| {
                    log::warn!("the word list cannot be used: {error}");
                    this.words.arrival = Some(Job::Failed(error.into()));
                });
                this.set_words(list.ok(), cx);
            });
        })
        .detach();
    }

    /// Uses this list from now on, or none.
    pub fn set_words(&mut self, list: Option<Arc<WordVectors>>, cx: &mut Context<Self>) {
        self.words.list = list;
        self.forget_meanings();
        self.learn_from_history(cx);
        cx.notify();
    }

    /// Gets the list and keeps it. Does nothing while it is on its way.
    pub fn add_words(&mut self, from: Origin, cx: &mut Context<Self>) {
        if self.words.is_arriving() {
            return;
        }
        let Some(file) = self.words.file.clone() else { return };
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Progress { done: 0, total: BYTES };
        self.words.arrival = Some(Job::Running { progress, stop: stop.clone() });
        cx.notify();
        let work = move |report: &mut dyn FnMut(Progress)| bring(&from, &file, &stop, report);
        in_background("words", work, cx, |this, report, cx| {
            match report {
                Report::End(Ok(list)) => {
                    this.words.arrival = None;
                    this.set_words(Some(list), cx);
                }
                Report::End(Err(Trouble::Download(download::Error::Stopped))) => this.words.arrival = None,
                report => {
                    if let Some(job) = &mut this.words.arrival {
                        job.hear(report);
                    }
                }
            }
            cx.notify();
        });
    }

    pub fn remove_words(&mut self, cx: &mut Context<Self>) {
        self.words.arrival = None;
        if let Some(file) = &self.words.file
            && let Err(error) = fs::remove_file(file)
            && error.kind() != io::ErrorKind::NotFound
        {
            // It would be back after the next start.
            self.words.arrival = Some(Job::Failed(error.into()));
            return cx.notify();
        }
        self.set_words(None, cx);
    }

    /// Lets go of what the clips mean, or meant before they changed.
    pub fn forget_meanings(&mut self) {
        self.words.meanings = None;
    }

    /// Reads what the clips mean, so that a search by meaning does not have to wait for it.
    pub fn read_meanings(&mut self, cx: &mut Context<Self>) {
        let Some(list) = self.words.list.clone().filter(|_| self.words.meanings.is_none()) else { return };
        let clips = self.worker.run(|store| store.beginnings(CLIPS));
        let read = cx.background_spawn(async move {
            let clips = clips.await.ok()?;
            let clips = clips.inspect_err(|error| log::warn!("nothing is searched by meaning: {error}"));
            Some(Arc::new(Meanings::new(list, &clips.ok()?)))
        });
        self.words.meanings = Some(read.shared());
    }

    /// Looks for clips that are about the same as one of these searches, the first that has
    /// some. They come as a query for them, with the words in them that say why.
    pub fn similar(&mut self, searches: Vec<Query>, cx: &mut Context<Self>) -> Task<Option<Query>> {
        self.read_meanings(cx);
        let Some(meanings) = self.words.meanings.clone() else { return Task::ready(None) };
        let worker = self.worker.clone();
        cx.background_spawn(async move {
            let meanings = meanings.await?;
            let found = worker.run(move |store| {
                let mut found = searches.iter().map(|search| closest(&meanings, store, search));
                found.find_map(Result::transpose).transpose()
            });
            found
                .await
                .ok()?
                .inspect_err(|error| log::warn!("nothing is searched by meaning: {error}"))
                .ok()?
        })
    }
}

fn closest(meanings: &Meanings, store: &Store, search: &Query) -> StoreResult<Option<Query>> {
    let within = store.within(search, CLIPS)?;
    let only = meanings.closest(&search.text, |clip| within.contains(&clip));
    let mut words = Vec::new();
    for clip in &only {
        let row = store.row(*clip)?;
        words.extend(meanings.same_word(&search.text, &row.preview).map(str::to_owned));
    }
    Ok((!only.is_empty()).then(|| Query { text: words.join(" "), only, ..Query::default() }))
}

/// The list next to the program, if one lies there.
pub fn neighbor() -> Option<PathBuf> {
    let file = env::current_exe().ok()?.with_file_name(NEIGHBOR);
    file.is_file().then_some(file)
}

fn bring(
    from: &Origin,
    file: &Path,
    stop: &AtomicBool,
    report: &mut dyn FnMut(Progress),
) -> Result<Arc<WordVectors>, Trouble> {
    // What did not arrive as a whole never gets the name of the list.
    let part = file.with_extension("part");
    let list = match from {
        Origin::Internet => {
            let mut report = |done| report(Progress { done, total: BYTES });
            download::fetch(ADDRESS, &part, BYTES, stop, &mut report).map_err(Trouble::from)
        }
        // Copied only if it is a list.
        Origin::File(chosen) => WordVectors::load(chosen).map_err(Trouble::from).and_then(|_| {
            fs::copy(chosen, &part)?;
            Ok(())
        }),
    }
    .and_then(|()| {
        let list = WordVectors::load(&part)?;
        if *from == Origin::Internet && *list.checksum() != CHECKSUM {
            return Err(Trouble::Changed);
        }
        fs::rename(&part, file)?;
        Ok(Arc::new(list))
    });
    if list.is_err() {
        let _ = fs::remove_file(part);
    }
    list
}
