//! Work that takes a while. It runs on a thread of its own, and the model hears how far it is.

use std::{
    fmt::Display,
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use copyard_core::exchange::{self, Progress};
use futures::{StreamExt, channel::mpsc};
use gpui::{AsyncApp, Context, WeakEntity};

use super::Model;

/// Work that takes a while, and how it ended.
pub enum Job<R, E = exchange::Error> {
    Running { progress: Progress, stop: Arc<AtomicBool> },
    Done(R),
    Failed(E),
}

/// What the thread says while it works.
pub enum Report<R, E = exchange::Error> {
    Progress(Progress),
    End(Result<R, E>),
}

/// The interface hears about the progress no more often than this.
const PAUSE: Duration = Duration::from_millis(80);

impl<R, E> Job<R, E> {
    pub fn is_running(&self) -> bool {
        matches!(self, Job::Running { .. })
    }

    pub fn stop(&self) {
        if let Job::Running { stop, .. } = self {
            stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn hear(&mut self, report: Report<R, E>) {
        match report {
            Report::Progress(now) => {
                if let Job::Running { progress, .. } = self {
                    *progress = now;
                }
            }
            Report::End(Ok(result)) => *self = Job::Done(result),
            Report::End(Err(error)) => *self = Job::Failed(error),
        }
    }
}

/// Runs `work` on a thread of its own and tells the model what it says.
pub fn in_background<R: Send + 'static, E: From<io::Error> + Display + Send + 'static>(
    name: &'static str,
    work: impl FnOnce(&mut dyn FnMut(Progress)) -> Result<R, E> + Send + 'static,
    cx: &mut Context<Model>,
    mut hear: impl FnMut(&mut Model, Report<R, E>, &mut Context<Model>) + 'static,
) {
    let (reports, mut inbox) = mpsc::unbounded();
    let sender = reports.clone();
    let started = thread::Builder::new().name(name.to_owned()).spawn(move || {
        let mut last: Option<Instant> = None;
        let result = work(&mut |progress| {
            if last.is_none_or(|last| last.elapsed() >= PAUSE) {
                last = Some(Instant::now());
                let _ = sender.unbounded_send(Report::Progress(progress));
            }
        });
        let _ = sender.unbounded_send(Report::End(result));
    });
    if let Err(error) = started {
        let _ = reports.unbounded_send(Report::End(Err(error.into())));
    }
    drop(reports);
    cx.spawn(async move |this: WeakEntity<Model>, cx: &mut AsyncApp| {
        let mut ended = false;
        while !ended {
            // The thread always says how it ended, unless it broke down.
            let lost = || Report::End(Err(io::Error::other("the work broke off").into()));
            let report = inbox.next().await.unwrap_or_else(lost);
            ended = matches!(report, Report::End(_));
            if let Report::End(Err(error)) = &report {
                log::warn!("{name}: {error}");
            }
            if this.update(cx, |this, cx| hear(this, report, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
}
