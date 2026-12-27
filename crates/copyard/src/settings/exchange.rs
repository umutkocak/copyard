//! Bringing clips in from other programs and files, and taking everything along.

#[cfg(any(test, feature = "snapshots"))]
use std::path::PathBuf;
use std::{path::Path, sync::atomic::Ordering};

#[cfg(feature = "snapshots")]
use copyard_core::exchange::{Exported, Progress, Skipped};
use copyard_core::{
    Import, ImportId,
    exchange::{
        App as Program, End, Error, Found, Outcome,
        summary::{
            arrived, file_name, how_far, left_out, number_of, reading_failed, stayed_behind, writing_failed,
        },
    },
    t, time,
    words::{capitalized, count},
};
use copyard_platform::clock;
use gpui::{
    AnyElement, AsyncApp, Context, ElementId, Entity, IntoElement, ParentElement, PathPromptOptions, Render,
    SharedString, Styled, Subscription, WeakEntity, Window, prelude::FluentBuilder, px,
};

use super::{
    Content,
    page::{Section, Setting, Tone, bar, sections, tile},
};
use crate::{
    clip::when,
    model::{
        Change, Model,
        exchange::{Origin, documents},
        job::Job,
    },
    theme::{ActiveTheme, Theme},
    ui::{Button, Icon, Switch, is_second, row},
};

pub struct ExchangePage {
    model: Entity<Model>,
    /// Clips from earlier imports that are still here.
    imports: Vec<Import>,
    /// Asks before this import is taken out.
    asked: Option<ImportId>,
    /// Passwords go into the file too.
    secrets: bool,
    _changes: [Subscription; 2],
}

impl Content for ExchangePage {
    fn new(model: Entity<Model>, _: &mut Window, cx: &mut Context<Self>) -> ExchangePage {
        let changes = [
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.subscribe(&model, |page, _, change: &Change, cx| {
                if matches!(change, Change::Clips) {
                    page.load(cx);
                }
            }),
        ];
        let imports = model.update(cx, |model, cx| {
            model.look_for_clips(cx);
            model.imports(cx)
        });
        ExchangePage { model, imports, asked: None, secrets: false, _changes: changes }
    }
}

impl ExchangePage {
    fn load(&mut self, cx: &mut Context<Self>) {
        self.imports = self.model.update(cx, |model, cx| model.imports(cx));
        cx.notify();
    }

    fn bring_in(&mut self, from: Origin, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.bring_in(from, cx));
    }

    fn take_out(&mut self, import: ImportId, cx: &mut Context<Self>) {
        self.asked = None;
        self.model.update(cx, |model, cx| model.take_out(import, cx));
    }

    pub fn ask(&mut self, import: Option<ImportId>, cx: &mut Context<Self>) {
        self.asked = import;
        cx.notify();
    }

    fn choose(&mut self, folder: bool, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: false,
            prompt: Some(t!("Bring in").into()),
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            // Nothing comes back when the user changes their mind.
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| this.bring_in(Origin::Chosen(path), cx));
        })
        .detach();
    }

    fn save_as(&mut self, cx: &mut Context<Self>) {
        let now = time::now();
        let name = file_name(now, clock::utc_offset_minutes_at(now));
        let chosen = cx.prompt_for_new_path(&documents(), Some(&name));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(Ok(Some(path))) = chosen.await else { return };
            let path = if path.extension().is_some() { path } else { path.with_extension("zip") };
            let _ = this.update(cx, |this, cx| {
                let secrets = this.secrets;
                this.model.update(cx, |model, cx| model.export(path, secrets, cx));
            });
        })
        .detach();
    }

    /// Everything clips can come from, one line each.
    fn render_sources(&self, cx: &Context<Self>) -> Section {
        let theme = *cx.theme();
        let model = self.model.read(cx);
        let exchange = model.exchange();
        let busy = exchange.is_importing() || exchange.leaving.is_some();
        let mut lines = Vec::new();
        let mut elsewhere = None;
        if let Some((from @ Origin::Chosen(path), job)) = &exchange.import {
            elsewhere = Some(self.render_job("chosen", from, Lead::File, last_part(path), job, cx));
        }
        match &exchange.found {
            None => lines.push(
                Setting::new(t!("Looking for other clipboard managers"))
                    .help(t!("Only in the places where they usually keep their clips."))
                    .lead(Lead::Looking.tile(&theme)),
            ),
            Some(found) if found.is_empty() => lines.push(
                Setting::new(t!("No other clipboard manager was found"))
                    .help(if cfg!(windows) {
                        t!("Copyard knows Ditto, CopyQ, EcoPaste, KwikPaste and the clipboard history of Windows.")
                    } else if cfg!(target_os = "macos") {
                        t!(
                            "Copyard knows Maccy, CopyQ, EcoPaste and KwikPaste, and Ditto from Windows if you \
                             choose its file."
                        )
                    } else {
                        t!(
                            "Copyard knows CopyQ, EcoPaste and KwikPaste, and Ditto from Windows if you choose \
                             its file."
                        )
                    })
                    .lead(Lead::Looking.tile(&theme)),
            ),
            Some(found) => lines.extend(found.iter().enumerate().map(|(index, found)| {
                let from = Origin::Program(found.app, found.path.clone());
                let lead = Lead::Program(found.app);
                let id = ("program", index);
                match &exchange.import {
                    Some((running, job)) if *running == from => {
                        self.render_job(id, &from, lead, name_of(found.app).into(), job, cx)
                    }
                    _ => Setting::new(name_of(found.app)).help(offer(found)).lead(lead.tile(&theme)).control(
                        Button::new(id, t!("Bring them in"))
                            .when(!busy, Button::primary)
                            .tab()
                            .disabled(busy)
                            .on_click(cx.listener(move |page, _, _, cx| page.bring_in(from.clone(), cx))),
                    ),
                }
            })),
        }
        let choose = row()
            .flex_none()
            .gap(px(6.))
            .child(
                Button::new("choose-file", t!("Choose a file"))
                    .tab()
                    .disabled(busy)
                    .on_click(cx.listener(|page, _, _, cx| page.choose(false, cx))),
            )
            .child(
                Button::new("choose-folder", t!("Choose a folder"))
                    .tab()
                    .disabled(busy)
                    .on_click(cx.listener(|page, _, _, cx| page.choose(true, cx))),
            );
        Section::new(t!("Bring clips in"))
            .note(t!("Copyard only reads them. The other app keeps everything as it is."))
            .lines(lines)
            .line(
                Setting::new(t!("From somewhere else"))
                    .help(t!(
                        "A file from Copyard, Ditto, EcoPaste or Maccy, a folder of CopyQ, or any folder with \
                         texts and pictures."
                    ))
                    .lead(Lead::Elsewhere.tile(&theme))
                    .control(choose),
            )
            .lines(elsewhere)
    }

    /// An import that is running or has just ended. The button has the same `id` as the one
    /// that started it, so it keeps the focus.
    fn render_job(
        &self,
        id: impl Into<ElementId>,
        from: &Origin,
        lead: Lead,
        name: SharedString,
        job: &Job<Outcome>,
        cx: &Context<Self>,
    ) -> Setting {
        let theme = *cx.theme();
        let id = id.into();
        let again = |id: ElementId, label: &'static str| {
            let from = from.clone();
            Button::new(id, label)
                .tab()
                .on_click(cx.listener(move |page, _, _, cx| page.bring_in(from.clone(), cx)))
        };
        match job {
            Job::Running { progress, stop } => {
                let stopping = stop.load(Ordering::Relaxed);
                Setting::new(name)
                    .help(how_far(*progress, stopping, t!("Looking through it")))
                    .lead(lead.tile(&theme))
                    .control(Button::new(id, t!("Stop")).tab().disabled(stopping).on_click(cx.listener(
                        |page, click, _, cx| {
                            if is_second(click) {
                                return;
                            }
                            page.model.update(cx, |model, cx| {
                                model.exchange().stop_import();
                                cx.notify();
                            });
                        },
                    )))
                    .below(Some(bar(t!("Bringing clips in"), *progress, &theme)))
            }
            Job::Done(outcome) => {
                let import = outcome.import;
                let leaving = self.model.read(cx).exchange().leaving.is_some();
                let nothing = outcome.added + outcome.known == 0;
                let is_program = matches!(from, Origin::Program(..));
                Setting::new(arrived(outcome, &name))
                    .map(|line| match stayed_behind(outcome) {
                        words if words.is_empty() => line,
                        words => line.help(words),
                    })
                    .lead(if matches!(outcome.end, End::Finished) { Lead::Done } else { lead }.tile(&theme))
                    .map(|line| match nothing {
                        true if is_program => line.control(again(id, t!("Try again"))),
                        true => line,
                        false => line.control(Button::new(id, t!("Undo")).tab().disabled(leaving).on_click(
                            cx.listener(move |page, click, _, cx| {
                                if !is_second(click) {
                                    page.take_out(import, cx);
                                }
                            }),
                        )),
                    })
            }
            Job::Failed(error) => {
                // Another try would not change what is in the file.
                let is_final = matches!(error, Error::Unknown(_) | Error::TooNew | Error::Zip(_));
                Setting::new(name)
                    .help(reading_failed(error))
                    .lead(Lead::Problem.tile(&theme))
                    .when(!is_final, |line| line.control(again(id, t!("Try again"))))
            }
        }
    }

    /// Earlier imports, which can still be taken out.
    fn render_earlier(&self, cx: &Context<Self>) -> Option<Section> {
        let theme = *cx.theme();
        let exchange = self.model.read(cx).exchange();
        let shown = match &exchange.import {
            Some((_, Job::Done(outcome))) => Some(outcome.import),
            _ => None,
        };
        // The one that is coming in at the moment is not an earlier one.
        let running = exchange.is_importing().then(|| self.imports.first().map(|import| import.id)).flatten();
        let busy = exchange.is_importing() || exchange.leaving.is_some();
        let now = time::now();
        let earlier = self.imports.iter().filter(|import| ![shown, running].contains(&Some(import.id)));
        let lines: Vec<AnyElement> = earlier
            .map(|import| {
                let id = import.id;
                let clips = count(import.clips, "clip");
                let lead = Lead::of(&import.source).tile(&theme);
                if self.asked == Some(id) {
                    Setting::new(question(&import.source, &clips))
                        .lead(lead)
                        .help(t!("Folders that came with them go too, if nothing else is in them."))
                        .control(
                            row()
                                .flex_none()
                                .gap(px(6.))
                                .child(
                                    Button::new("keep", t!("Cancel"))
                                        .quiet()
                                        .tab()
                                        .on_click(cx.listener(|page, _, _, cx| page.ask(None, cx))),
                                )
                                .child(
                                    Button::new("remove", t!("Remove"))
                                        .danger()
                                        .tab()
                                        .on_click(cx.listener(move |page, _, _, cx| page.take_out(id, cx))),
                                ),
                        )
                } else {
                    let line = Setting::new(capitalized(place(&import.source))).lead(lead);
                    line.help(format!("{clips}, {}", when::ago(import.at, now))).control(
                        Button::new(("remove", id.0 as usize), t!("Remove"))
                            .tab()
                            .disabled(busy)
                            .on_click(cx.listener(move |page, _, _, cx| page.ask(Some(id), cx))),
                    )
                }
                .into_any_element()
            })
            .collect();
        (!lines.is_empty()).then(|| Section::new(t!("Brought in earlier")).lines(lines))
    }

    fn render_export(&self, cx: &Context<Self>) -> Section {
        let theme = *cx.theme();
        let model = self.model.read(cx);
        let clips = model.counts().all;
        let export = &model.exchange().export;
        let running = export.as_ref().is_some_and(|(_, job)| job.is_running());
        let save = |label: &'static str| {
            Button::new("save-as", label)
                .tab()
                .disabled(clips == 0)
                .on_click(cx.listener(|page, _, _, cx| page.save_as(cx)))
        };
        let all = match clips {
            0 => t!("No clips yet").to_owned(),
            1 => count(1, "clip"),
            clips => t!("All {clips}", clips = count(clips, "clip")),
        };
        let line = match export {
            None => Setting::new(all)
                .help(t!("With their folders, titles, notes and pins."))
                .lead(Lead::Everything.tile(&theme))
                .control(save(t!("Save as"))),
            Some((path, Job::Running { progress, stop })) => {
                let stopping = stop.load(Ordering::Relaxed);
                Setting::new(last_part(path))
                    .help(how_far(*progress, stopping, t!("Starting")))
                    .lead(Lead::Everything.tile(&theme))
                    .control(Button::new("save-as", t!("Stop")).tab().disabled(stopping).on_click(
                        cx.listener(|page, click, _, cx| {
                            if is_second(click) {
                                return;
                            }
                            page.model.update(cx, |model, cx| {
                                model.exchange().stop_export();
                                cx.notify();
                            });
                        }),
                    ))
                    .below(Some(bar(t!("Saving clips"), *progress, &theme)))
            }
            Some((path, Job::Done(exported))) => {
                let shown = path.clone();
                Setting::new(t!(
                    "Saved {clips} in {file}",
                    clips = number_of(exported.clips),
                    file = last_part(path)
                ))
                .help(left_out(exported))
                .lead(Lead::Done.tile(&theme))
                .control(
                    row().flex_none().gap(px(6.)).child(save(t!("Save again")).quiet()).child(
                        Button::new("show-file", t!("Show file"))
                            .tab()
                            .on_click(move |_, _, cx| cx.reveal_path(&shown)),
                    ),
                )
            }
            Some((_, Job::Failed(error))) => Setting::new(t!("The file was not saved"))
                .help(writing_failed(error))
                .lead(Lead::Problem.tile(&theme))
                .control(save(t!("Try again"))),
        };
        let passwords = t!("Include passwords");
        let page = cx.weak_entity();
        Section::new(t!("Take everything along"))
            .note(t!(
                "One ZIP file that opens without Copyard too. Copyard can bring it in again, on any computer."
            ))
            .line(
                Setting::new(passwords)
                    .help(t!("Clips that look like passwords. Whoever has the file can read them."))
                    .lead(Lead::Passwords.tile(&theme))
                    .control(
                        Switch::new("passwords", passwords, self.secrets, move |on, _, cx| {
                            let _ = page.update(cx, |page, cx| {
                                page.secrets = on;
                                cx.notify();
                            });
                        })
                        .disabled(running),
                    ),
            )
            .line(line)
    }
}

impl Render for ExchangePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        sections()
            .child(self.render_sources(cx))
            .children(self.render_earlier(cx))
            .child(self.render_export(cx))
    }
}

/// The picture at the start of a line.
#[derive(Clone, Copy)]
enum Lead {
    Program(Program),
    Looking,
    Elsewhere,
    File,
    Passwords,
    Everything,
    Done,
    Problem,
}

impl Lead {
    /// For the source an import remembers.
    fn of(source: &str) -> Lead {
        match Program::PROGRAMS
            .into_iter()
            .chain([Program::WindowsHistory])
            .find(|program| program.name() == source)
        {
            Some(program) => Lead::Program(program),
            None if source == Program::Copyard.name() => Lead::Everything,
            None => Lead::Elsewhere,
        }
    }

    fn tile(self, theme: &Theme) -> impl IntoElement + use<> {
        let tone = match self {
            Lead::Done => Tone::Done,
            Lead::Problem => Tone::Problem,
            _ => Tone::Normal,
        };
        let tile = tile(tone, theme);
        let icon = match self {
            Lead::Program(Program::WindowsHistory) => Icon::History,
            // Icons of other programs are theirs, so their first letter has to do.
            Lead::Program(program) => {
                return tile.child(program.name().chars().take(1).collect::<String>());
            }
            Lead::Looking => Icon::Search,
            Lead::Elsewhere => Icon::Folder,
            Lead::File => Icon::Document,
            Lead::Passwords => Icon::Password,
            Lead::Everything => Icon::Archive,
            Lead::Done => Icon::Check,
            Lead::Problem => Icon::Warning,
        };
        tile.child(icon.size(px(18.)))
    }
}

/// The name of a program that has clips. The one of Windows is not a name of its own.
fn name_of(app: Program) -> &'static str {
    match app {
        Program::WindowsHistory => t!("Windows clipboard history"),
        app => app.name(),
    }
}

/// Asks before clips from this source are taken out.
fn question(source: &str, clips: &str) -> String {
    match source {
        source if source == Program::Copyard.name() => t!("Remove {clips} from a file of Copyard?", clips),
        source if source == Program::Folder.name() => t!("Remove {clips} from a folder?", clips),
        source if source == Program::WindowsHistory.name() => {
            t!("Remove {clips} from the clipboard history of Windows?", clips)
        }
        source => t!("Remove {clips} from {program}?", clips, program = source),
    }
}

/// The source an import remembers, as part of a sentence.
fn place(source: &str) -> &str {
    match source {
        source if source == Program::Copyard.name() => t!("a file of Copyard"),
        source if source == Program::Folder.name() => t!("a folder"),
        source if source == Program::WindowsHistory.name() => t!("the clipboard history of Windows"),
        source => source,
    }
}

fn last_part(path: &Path) -> SharedString {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into()).into()
}

/// What could be brought in: "4,210 clips in 12 folders, newest from yesterday".
fn offer(found: &Found) -> String {
    let mut clips = number_of(found.clips);
    if found.folders > 0 {
        let folders = count(found.folders.try_into().unwrap_or(u32::MAX), "folder");
        clips = t!("{clips} in {folders}", clips, folders);
    }
    let Some(newest) = found.newest else { return clips };
    let now = time::now();
    let (day, today) = (when::Local::new(newest).day, when::Local::new(now).day);
    match today - day {
        0 => t!("{clips}, newest {ago}", clips, ago = when::ago(newest, now)),
        1 => t!("{clips}, newest from yesterday", clips),
        _ => t!("{clips}, newest from {day}", clips, day = when::day_name(day, today)),
    }
}

/// States for pictures of the page.
#[cfg(feature = "snapshots")]
impl ExchangePage {
    pub fn demo(&mut self, change: impl FnOnce(&mut Demo), cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            change(&mut Demo(model.exchange_mut()));
            cx.notify();
        });
    }

    /// Really brings in the texts in a folder and saves everything into a file next to it.
    pub fn demo_work(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let (folder, file) = (folder.to_owned(), folder.with_extension("zip"));
        self.bring_in(Origin::Chosen(folder), cx);
        self.model.update(cx, |model, cx| model.export(file, false, cx));
    }

    pub fn demo_earlier(&mut self, cx: &mut Context<Self>) {
        let ago = |days: i64| time::now() - days * 24 * 60 * 60 * 1000;
        self.imports = vec![
            Import { id: ImportId(2), source: "EcoPaste".into(), at: ago(1), clips: 312 },
            Import { id: ImportId(1), source: "Folder".into(), at: ago(40), clips: 26 },
        ];
        cx.notify();
    }

    pub fn demo_secrets(&mut self, cx: &mut Context<Self>) {
        self.secrets = true;
        cx.notify();
    }
}

#[cfg(feature = "snapshots")]
pub struct Demo<'a>(&'a mut crate::model::exchange::Exchange);

#[cfg(feature = "snapshots")]
impl Demo<'_> {
    pub fn found(&mut self, programs: &[(Program, u64, u64, i64)]) {
        let found = programs.iter().map(|&(app, clips, folders, days)| Found {
            app,
            path: PathBuf::from(app.name()),
            clips,
            folders,
            newest: Some(time::now() - days * 24 * 60 * 60 * 1000),
            bytes: 0,
        });
        self.0.found = Some(found.collect());
    }

    pub fn importing(&mut self, from: &str, done: u64, total: u64) {
        self.0.import = Some((origin(from), running(done, total)));
    }

    pub fn imported(&mut self, from: &str, added: usize, known: usize, skipped: Skipped, end: End) {
        let outcome = Outcome { import: ImportId(3), added, known, skipped, end };
        self.0.import = Some((origin(from), Job::Done(outcome)));
    }

    pub fn import_failed(&mut self, from: &str, error: Error) {
        self.0.import = Some((origin(from), Job::Failed(error)));
    }

    pub fn exporting(&mut self, done: u64, total: u64) {
        self.0.export = Some((PathBuf::from("Copyard 2026-12-26.zip"), running(done, total)));
    }

    pub fn exported(&mut self, result: Result<Exported, Error>) {
        let job = match result {
            Ok(exported) => Job::Done(exported),
            Err(error) => Job::Failed(error),
        };
        self.0.export = Some((PathBuf::from("Copyard 2026-12-26.zip"), job));
    }
}

#[cfg(feature = "snapshots")]
fn origin(from: &str) -> Origin {
    match Program::PROGRAMS.into_iter().find(|program| program.name() == from) {
        Some(program) => Origin::Program(program, PathBuf::from(from)),
        None => Origin::Chosen(PathBuf::from(from)),
    }
}

#[cfg(feature = "snapshots")]
fn running<R>(done: u64, total: u64) -> Job<R> {
    Job::Running { progress: Progress { done, total }, stop: std::sync::Arc::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_says_how_much_there_is() {
        let mut found = Found {
            app: Program::Ditto,
            path: PathBuf::new(),
            clips: 4_210,
            folders: 12,
            newest: Some(time::now()),
            bytes: 0,
        };
        assert_eq!(offer(&found), "4,210 clips in 12 folders, newest just now");
        found.newest = Some(1_000);
        assert!(offer(&found).ends_with("newest from 1 January 1970"), "{}", offer(&found));
        (found.clips, found.folders, found.newest) = (1, 0, None);
        assert_eq!(offer(&found), "1 clip");
    }

    #[test]
    fn earlier_sources_have_names_for_people() {
        for (source, name) in [("Folder", "A folder"), ("Copyard", "A file of Copyard"), ("Ditto", "Ditto")] {
            assert_eq!(capitalized(place(source)), name);
        }
    }
}
