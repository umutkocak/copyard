//! Two devices get to know each other.
//!
//! Either one reads the ticket of the other: whoever knows the secret in it has seen the screen.
//! Or they find each other in the network, and the user compares a number on both. The number
//! comes from both keys and from something random of each side. The side that asks has to settle
//! on its random part before it sees the other one, so that nobody in between can try until the
//! numbers are the same.

use std::time::Duration;

use copyard_core::store::sync::DeviceChange;
use iroh::{
    EndpointId,
    endpoint::{Connection, RecvStream, SendStream},
};
use serde::{Deserialize, Serialize};
use tokio::{sync::mpsc, time::timeout};

use crate::{
    AddError, Asking, Outcome, Ticket, broken,
    engine::Engine,
    wire::{self, PAIR, end},
};

type Added = Result<Vec<DeviceChange>, AddError>;

/// How long a message may take. People need more time.
const PATIENCE: Duration = Duration::from_secs(15);
const TIME_TO_COMPARE: Duration = Duration::from_secs(120);

/// How the other device wants to be known.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Way {
    /// It has read the ticket.
    Ticket { proof: String },
    /// Its random part, hashed.
    Number { promise: String },
}

#[derive(Serialize, Deserialize)]
struct Request {
    name: String,
    system: String,
    way: Way,
}

#[derive(Serialize, Deserialize)]
struct Answer {
    name: String,
    system: String,
    /// The random part of the side that was asked.
    random: String,
}

/// Connects to the device that shows a ticket.
pub async fn with_ticket(engine: &Engine, ticket: Ticket) -> Added {
    if ticket.place.id == engine.endpoint.id() {
        return Err(AddError::NoTicket);
    }
    let id = ticket.place.id;
    let connection =
        engine.connect_to(ticket.place.clone(), PAIR).await.map_err(|_| AddError::Unreachable)?;
    let proof = proof(&ticket.secret, engine.endpoint.id(), id).to_hex().to_string();
    let asked = async {
        let (mut say, mut hear) = connection.open_bi().await.map_err(broken)?;
        wire::say(&mut say, &me(engine, Way::Ticket { proof })).await?;
        let answer: Answer = wire::hear(&mut hear).await?;
        exchange(engine, &mut say, &mut hear, id, &answer.name, &answer.system).await
    };
    let added = timeout(PATIENCE, asked).await;
    finish(&connection, added.ok().and_then(Outcome::ok)).await
}

/// Connects to a device in the same network. The user has to compare the numbers.
pub async fn with_number(engine: &Engine, id: EndpointId) -> Added {
    let connection = engine.connect(id, PAIR).await.map_err(|_| AddError::Unreachable)?;
    let mine = random();
    let begun = async {
        let (mut say, mut hear) = connection.open_bi().await.map_err(broken)?;
        let promise = blake3::hash(mine.as_bytes()).to_hex().to_string();
        wire::say(&mut say, &me(engine, Way::Number { promise })).await?;
        let answer: Answer = wire::hear(&mut hear).await?;
        wire::say(&mut say, &mine).await?;
        Outcome::Ok((say, hear, answer))
    };
    let Ok(Ok((mut say, mut hear, answer))) = timeout(PATIENCE, begun).await else {
        return Err(AddError::Refused);
    };
    let code = number(engine.endpoint.id(), id, &mine, &answer.random);
    let asking =
        Asking { name: answer.name.clone(), system: answer.system.clone(), code, is_confirmed: false };
    let Some(answers) = engine.ask(asking) else { return Err(AddError::Refused) };
    let added = agree(engine, &mut say, &mut hear, answers, id, &answer.name, &answer.system).await;
    finish(&connection, added).await
}

/// Another device wants to connect. `None` if that is of no interest to the user.
pub async fn answer(engine: &Engine, connection: &Connection) -> Option<Added> {
    let id = connection.remote_id();
    let Some(ticket) = engine.open_ticket() else {
        connection.close(end::UNKNOWN.into(), b"closed");
        return None;
    };
    let begun = async {
        let (say, mut hear) = connection.accept_bi().await.map_err(broken)?;
        let request: Request = wire::hear(&mut hear).await?;
        Outcome::Ok((say, hear, request))
    };
    let Ok(Ok((mut say, mut hear, request))) = timeout(PATIENCE, begun).await else { return None };
    let mine = random();
    let answer =
        Answer { name: engine.me.name.clone(), system: engine.me.system.clone(), random: mine.clone() };
    match request.way {
        Way::Ticket { proof: theirs } => {
            let is_right = blake3::Hash::from_hex(&theirs)
                .is_ok_and(|theirs| theirs == proof(&ticket.secret, id, engine.endpoint.id()));
            if !is_right {
                connection.close(end::UNKNOWN.into(), b"another ticket");
                return None;
            }
            let added = async {
                wire::say(&mut say, &answer).await?;
                exchange(engine, &mut say, &mut hear, id, &request.name, &request.system).await
            };
            let added = timeout(PATIENCE, added).await.ok().and_then(Outcome::ok);
            Some(finish(connection, added).await)
        }
        Way::Number { promise } => {
            let theirs = async {
                wire::say(&mut say, &answer).await?;
                wire::hear::<String>(&mut hear).await
            };
            let theirs = timeout(PATIENCE, theirs).await.ok()?.ok()?;
            if blake3::hash(theirs.as_bytes()).to_hex().as_str() != promise {
                connection.close(end::UNKNOWN.into(), b"broken promise");
                return None;
            }
            let code = number(id, engine.endpoint.id(), &theirs, &mine);
            let (name, system) = (request.name, request.system);
            let asking = Asking { name: name.clone(), system: system.clone(), code, is_confirmed: false };
            let answers = engine.ask(asking)?;
            let added = agree(engine, &mut say, &mut hear, answers, id, &name, &system).await;
            Some(finish(connection, added).await)
        }
    }
}

/// Waits until the user said on both devices that the numbers are the same.
async fn agree(
    engine: &Engine,
    say: &mut SendStream,
    hear: &mut RecvStream,
    mut answers: mpsc::Receiver<bool>,
    id: EndpointId,
    name: &str,
    system: &str,
) -> Option<Vec<DeviceChange>> {
    let both = async {
        let mine = async {
            let is_same = answers.recv().await.unwrap_or(false);
            wire::say(say, &is_same).await?;
            if is_same { Ok(()) } else { Err(broken("the numbers are not the same")) }
        };
        let theirs = async {
            let is_same: bool = wire::hear(hear).await?;
            if is_same { Ok(()) } else { Err(broken("the numbers are not the same there")) }
        };
        tokio::try_join!(mine, theirs)
    };
    timeout(TIME_TO_COMPARE, both).await.ok()?.ok()?;
    timeout(PATIENCE, exchange(engine, say, hear, id, name, system)).await.ok()?.ok()
}

/// Both tell each other which devices they know. The one at the other end comes first.
async fn exchange(
    engine: &Engine,
    say: &mut SendStream,
    hear: &mut RecvStream,
    id: EndpointId,
    name: &str,
    system: &str,
) -> Outcome<Vec<DeviceChange>> {
    wire::say(say, &engine.device_changes().await?).await?;
    let theirs: Vec<DeviceChange> = wire::hear(hear).await?;
    // Only after this does either side write it down, so that not just one of them does.
    wire::say(say, &true).await?;
    let _: bool = wire::hear(hear).await?;
    let other = DeviceChange {
        key: id.to_string(),
        name: clean(name),
        system: clean(system),
        clock: 0,
        removed: false,
    };
    Ok(std::iter::once(other).chain(theirs).collect())
}

async fn finish(connection: &Connection, added: Option<Vec<DeviceChange>>) -> Added {
    // The last words have to arrive before the connection is closed.
    let _ = timeout(Duration::from_millis(300), connection.closed()).await;
    connection.close(end::DONE.into(), b"");
    added.ok_or(AddError::Refused)
}

fn me(engine: &Engine, way: Way) -> Request {
    Request { name: engine.me.name.clone(), system: engine.me.system.clone(), way }
}

fn clean(name: &str) -> String {
    name.chars().filter(|letter| !letter.is_control()).take(60).collect()
}

fn random() -> String {
    data_encoding::HEXLOWER.encode(&iroh::SecretKey::generate().to_bytes())
}

/// Only who knows the secret can say this, and only between these two devices.
fn proof(secret: &[u8; 16], asks: EndpointId, shows: EndpointId) -> blake3::Hash {
    let key = blake3::derive_key("copyard 2027 connect with a ticket", secret);
    let mut hasher = blake3::Hasher::new_keyed(&key);
    hasher.update(asks.as_bytes());
    hasher.update(shows.as_bytes());
    hasher.finalize()
}

/// The number both devices show.
fn number(asks: EndpointId, answers: EndpointId, first: &str, second: &str) -> String {
    let mut hasher = blake3::Hasher::new_derive_key("copyard 2027 number to compare");
    for part in [&asks.as_bytes()[..], answers.as_bytes(), first.as_bytes(), second.as_bytes()] {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    let hash = hasher.finalize();
    let (start, _) = hash.as_bytes().split_first_chunk::<8>().expect("a hash has 32 bytes");
    format!("{:06}", u64::from_le_bytes(*start) % 1_000_000)
}
