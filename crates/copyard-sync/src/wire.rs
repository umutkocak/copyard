//! The messages between devices. All of them are JSON, so that a later version can add
//! something and an older one still understands the rest. Only the content of clips is sent as
//! it is.

use std::collections::BTreeMap;

use copyard_core::{
    Format, Millis, Payload,
    store::sync::{DeviceChange, Hash, Head},
};
use iroh::endpoint::{RecvStream, SendStream};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{Outcome, broken};

/// What devices speak that know each other.
pub const SYNC: &[u8] = b"copyard/sync/1";

/// What two devices speak that get to know each other.
pub const PAIR: &[u8] = b"copyard/pair/1";

/// The reasons for ending a connection.
pub mod end {
    pub const DONE: u32 = 0;
    /// There is another connection between the same devices.
    pub const DOUBLE: u32 = 1;
    /// The device was taken away from the others.
    pub const REMOVED: u32 = 2;
    pub const UNKNOWN: u32 = 3;
}

/// Larger messages are not read.
const MAX_MESSAGE: usize = 16 << 20;

/// Clips with more than this stay on the device they were copied on.
pub const MAX_CONTENT: usize = 48 << 20;

/// The first thing both sides say, and later whenever something in it changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub head: Head,
    pub devices: Vec<DeviceChange>,
    /// Where the device can be reached.
    #[serde(default)]
    pub places: Vec<String>,
    /// Where it has reached the others, by their keys. Two devices that only know each other from a third
    /// one find each other with this, also in a network that does not pass on what is said to everyone.
    #[serde(default)]
    pub known: BTreeMap<String, Reached>,
}

/// Where a device was, and when it said so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reached {
    pub at: Millis,
    pub places: Vec<String>,
}

impl Reached {
    /// Reads what the store keeps for a device.
    pub fn read(text: &str) -> Reached {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn write(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    /// Answered with `copyard_core::store::sync::Changes`.
    Changes { since: i64, below: Option<i64>, limit: usize },
    /// Answered with the content of a clip.
    Content(Hash),
    /// Answered with the icon of an app as PNG, or nothing.
    Icon(String),
}

/// Writes a message with its length, on a stream that stays open.
pub async fn say(stream: &mut SendStream, message: &impl Serialize) -> Outcome<()> {
    let bytes = serde_json::to_vec(message)?;
    stream.write_all(&(bytes.len() as u32).to_be_bytes()).await.map_err(broken)?;
    stream.write_all(&bytes).await.map_err(broken)
}

/// Reads what [`say`] wrote.
pub async fn hear<T: DeserializeOwned>(stream: &mut RecvStream) -> Outcome<T> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).await.map_err(broken)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_MESSAGE {
        return Err(broken("a message is too large"));
    }
    let mut bytes = vec![0; length];
    stream.read_exact(&mut bytes).await.map_err(broken)?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Sends the rest of a stream.
pub async fn send(mut stream: SendStream, bytes: &[u8]) -> Outcome<()> {
    stream.write_all(bytes).await.map_err(broken)?;
    stream.finish().map_err(broken)
}

pub async fn read_all(mut stream: RecvStream, limit: usize) -> Outcome<Vec<u8>> {
    stream.read_to_end(limit).await.map_err(broken)
}

/// Name and size of each format, then the bytes of all of them.
pub fn pack(payloads: &[Payload]) -> Vec<u8> {
    let list: Vec<(&str, usize)> =
        payloads.iter().map(|payload| (payload.format.as_str(), payload.data.len())).collect();
    let list = serde_json::to_vec(&list).expect("names and numbers can be written");
    let size = list.len() + payloads.iter().map(|payload| payload.data.len()).sum::<usize>() + 4;
    let mut bytes = Vec::with_capacity(size);
    bytes.extend((list.len() as u32).to_be_bytes());
    bytes.extend(list);
    for payload in payloads {
        bytes.extend(&payload.data[..]);
    }
    bytes
}

/// Reads what [`pack`] wrote.
pub fn unpack(bytes: &[u8]) -> Option<Vec<Payload>> {
    let (length, rest) = bytes.split_first_chunk::<4>()?;
    let (list, mut rest) = rest.split_at_checked(u32::from_be_bytes(*length) as usize)?;
    let list: Vec<(String, usize)> = serde_json::from_slice(list).ok()?;
    let mut payloads = Vec::with_capacity(list.len());
    for (format, size) in list {
        let (data, more) = rest.split_at_checked(size)?;
        payloads.push(Payload::new(Format::parse(&format), data));
        rest = more;
    }
    rest.is_empty().then_some(payloads)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_can_be_unpacked() {
        let payloads = vec![
            Payload::text("text"),
            Payload::new(Format::Html, "<b>text</b>".as_bytes()),
            Payload::new(Format::Other("app/x".into()), &[0, 255][..]),
        ];
        for count in 0..=3 {
            assert_eq!(unpack(&pack(&payloads[..count])).unwrap(), payloads[..count]);
        }
        let bytes = pack(&payloads);
        for end in 0..bytes.len() {
            assert_eq!(unpack(&bytes[..end]), None);
        }
        assert_eq!(unpack(&[bytes, vec![0]].concat()), None);
        assert_eq!(unpack(&[255; 9]), None);
    }
}
