//! What two devices of the same user say to each other while they are connected.

use std::{collections::HashSet, sync::Arc, time::Duration};

use copyard_core::{
    SourceApp,
    store::sync::{Changes, ClipChange, Head},
    time,
};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use tokio::{
    sync::watch,
    time::{Instant, sleep, timeout},
};

use crate::{
    Error, Event, Outcome, broken,
    engine::Engine,
    wire::{self, Hello, MAX_CONTENT, Reached, Request},
};

/// Clips that are told at once.
const PART: usize = 500;

const MAX_ANSWER: usize = 16 << 20;
const MAX_ICON: usize = 1 << 20;

/// Nobody should wait for an answer longer than this, also not for a large picture.
const PATIENCE: Duration = Duration::from_secs(60);

/// Several changes at once, such as of a whole folder, are told together.
const BREATH: Duration = Duration::from_millis(40);

/// While many clips arrive, the list is drawn again this often.
const SHOWN_EVERY: Duration = Duration::from_millis(400);

/// Talks until the connection ends or something goes wrong.
pub(crate) async fn talk(engine: &Arc<Engine>, connection: &Connection, is_mine: bool) -> Outcome<()> {
    let (mut say, mut hear) = if is_mine {
        connection.open_bi().await.map_err(broken)?
    } else {
        timeout(PATIENCE, connection.accept_bi()).await.map_err(|_| Error::Late)?.map_err(broken)?
    };
    // A stream only reaches the other side once something is said on it.
    let mut news = engine.news();
    let mut said = hello(engine).await?;
    wire::say(&mut say, &said).await?;

    let (heard, heads) = watch::channel(Head::default());
    tokio::select! {
        result = async {
            loop {
                news.changed().await.map_err(|_| Error::Ended)?;
                sleep(BREATH).await;
                news.borrow_and_update();
                let now = hello(engine).await?;
                if now != said {
                    wire::say(&mut say, &now).await?;
                    said = now;
                }
            }
        } => result,
        result = listen(engine, connection, &mut hear, &heard) => result,
        result = answer(engine, connection) => result,
        result = ask(engine, connection, heads) => result,
        error = connection.closed() => Err(broken(error)),
    }
}

async fn hello(engine: &Engine) -> Outcome<Hello> {
    let (head, devices) = engine.store(|store| Ok((store.head()?, store.device_changes()?))).await?;
    Ok(Hello { head, devices, places: engine.places(), known: engine.known_places() })
}

/// Hears what is new on the other device.
async fn listen(
    engine: &Arc<Engine>,
    connection: &Connection,
    stream: &mut RecvStream,
    heads: &watch::Sender<Head>,
) -> Outcome<()> {
    let id = connection.remote_id();
    loop {
        let hello: Hello = wire::hear(stream).await?;
        let Some(device) = engine.device(id) else { return Ok(()) };
        let moved = Reached::read(&device.places).places != hello.places;
        let is_new = engine
            .store(move |store| {
                if moved || device.seen_at.is_none() {
                    let reached = Reached { at: time::now(), places: hello.places };
                    store.set_seen(device.id, reached.at, &reached.write())?;
                }
                store.apply_devices(&hello.devices)
            })
            .await?;
        if is_new || moved {
            engine.read_devices().await;
            // A third device may not know it yet.
            engine.has_news();
        }
        engine.learn_places(hello.known).await?;
        heads.send_replace(hello.head);
    }
}

/// Answers what the other device asks.
async fn answer(engine: &Arc<Engine>, connection: &Connection) -> Outcome<()> {
    let id = connection.remote_id();
    loop {
        let (say, hear) = connection.accept_bi().await.map_err(broken)?;
        let engine = engine.clone();
        tokio::spawn(async move {
            if let Err(error) = answer_one(&engine, id, say, hear).await {
                log::debug!("a question of another device was not answered: {error}");
            }
        });
    }
}

async fn answer_one(engine: &Engine, id: iroh::EndpointId, say: SendStream, hear: RecvStream) -> Outcome<()> {
    let request = wire::read_all(hear, 64 << 10).await?;
    // It may have been taken away since the connection was made.
    let Some(device) = engine.device(id) else { return Ok(()) };
    let bytes = match serde_json::from_slice(&request)? {
        Request::Changes { since, below, limit } => {
            let limit = limit.clamp(1, PART);
            let changes =
                engine.store(move |store| store.changes(since, below, Some(device.id), limit)).await?;
            serde_json::to_vec(&changes)?
        }
        Request::Content(hash) => {
            let payloads = engine.store(move |store| store.content_of(&hash)).await?;
            payloads.map(|payloads| wire::pack(&payloads)).unwrap_or_default()
        }
        Request::Icon(app) => engine.store(move |store| store.icon_of(&app)).await?.unwrap_or_default(),
    };
    let bytes = if bytes.len() > MAX_CONTENT { Vec::new() } else { bytes };
    wire::send(say, &bytes).await
}

async fn request(connection: &Connection, request: &Request, limit: usize) -> Outcome<Vec<u8>> {
    let asking = async {
        let (say, hear) = connection.open_bi().await.map_err(broken)?;
        wire::send(say, &serde_json::to_vec(request)?).await?;
        wire::read_all(hear, limit).await
    };
    timeout(PATIENCE, asking).await.map_err(|_| Error::Late)?
}

/// Asks for what is new whenever the other device says that something is.
async fn ask(engine: &Arc<Engine>, connection: &Connection, mut heads: watch::Receiver<Head>) -> Outcome<()> {
    loop {
        heads.changed().await.map_err(|_| Error::Ended)?;
        let head = heads.borrow_and_update().clone();
        if head != Head::default() {
            catch_up(engine, connection, head).await?;
        }
    }
}

async fn catch_up(engine: &Arc<Engine>, connection: &Connection, head: Head) -> Outcome<()> {
    let id = connection.remote_id();
    let Some(device) = engine.device(id) else { return Ok(()) };
    // What was heard last stands in the store; the list of devices may be older.
    let number = device.id;
    let heard = engine
        .store(move |store| Ok(store.devices()?.into_iter().find(|device| device.id == number)))
        .await?
        .map(|device| device.heard)
        .unwrap_or_default();
    if heard == head {
        return Ok(());
    }
    let since = if heard.history == head.history { heard.seq } else { 0 };
    let mut below = None;
    loop {
        let question = Request::Changes { since, below, limit: PART };
        let changes: Changes = serde_json::from_slice(&request(connection, &question, MAX_ANSWER).await?)?;
        below = changes.below;
        let limits = engine.limits();
        let applied = engine.store(move |store| store.apply(number, &changes, &limits, time::now())).await?;
        if applied.changed {
            engine.has_news();
            engine.tell(Event::Changed);
        }
        fetch(engine, connection, number, applied.wanted).await?;
        if below.is_none() {
            break;
        }
    }
    engine.store(move |store| store.set_heard(number, &head)).await
}

/// Gets the content of clips one after the other, the newest first.
async fn fetch(
    engine: &Arc<Engine>,
    connection: &Connection,
    from: i64,
    wanted: Vec<ClipChange>,
) -> Outcome<()> {
    if wanted.is_empty() {
        return Ok(());
    }
    let id = connection.remote_id();
    let mut apps: HashSet<(String, String)> = HashSet::new();
    let (mut shown, mut is_shown) = (Instant::now(), true);
    for (place, clip) in wanted.iter().enumerate() {
        let size = clip.now.as_ref().map_or(0, |now| now.size);
        if size > MAX_CONTENT as u64 {
            continue;
        }
        let bytes = request(connection, &Request::Content(clip.hash), MAX_CONTENT + 1024).await?;
        // It may be gone from there by now.
        let Some(payloads) = wire::unpack(&bytes) else { continue };
        let taken = clip.clone();
        let row = match engine.store(move |store| store.receive(from, &taken, payloads)).await {
            Ok(row) => row,
            // One broken picture must not keep the other clips from coming.
            Err(Error::Store(error)) if !error.is_disk_full() && !error.is_denied() => {
                log::warn!("a clip from another device was not stored: {error}");
                continue;
            }
            Err(error) => return Err(error),
        };
        if row.is_some() {
            is_shown = false;
            apps.extend(clip.now.as_ref().and_then(|now| now.app.clone()));
        }
        if !is_shown && (place == 0 || shown.elapsed() > SHOWN_EVERY) {
            (shown, is_shown) = (Instant::now(), true);
            engine.set_coming(id, wanted.len() - place - 1);
            engine.tell(Event::Changed);
        }
    }
    engine.set_coming(id, 0);
    fetch_icons(engine, connection, apps).await?;
    engine.has_news();
    engine.tell(Event::Changed);
    Ok(())
}

async fn fetch_icons(
    engine: &Engine,
    connection: &Connection,
    apps: HashSet<(String, String)>,
) -> Outcome<()> {
    let keys: Vec<String> = apps.iter().map(|(key, _)| key.clone()).collect();
    let missing = engine.store(move |store| store.without_icon(&keys)).await?;
    for (key, name) in apps {
        if !missing.contains(&key) {
            continue;
        }
        let png = request(connection, &Request::Icon(key.clone()), MAX_ICON).await?;
        if !png.is_empty() {
            engine.store(move |store| store.set_app_icon(&SourceApp { key, name }, &png)).await?;
        }
    }
    Ok(())
}
