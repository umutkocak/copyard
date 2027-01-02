//! The part of Copyard that has no window: what a clip is, how clips are stored,
//! searched, recognised, grouped and transformed.
//!
//! Nothing in this crate talks to the operating system's clipboard and nothing here
//! draws. That keeps it fast to test on every platform.

pub mod assistants;
pub mod classify;
pub mod exchange;
pub mod face;
pub mod lang;
pub mod meaning;
pub mod message;
pub mod model;
pub mod page;
pub mod pieces;
pub mod search;
pub mod secrets;
pub mod settings;
pub mod smart;
pub mod split;
pub mod store;
pub mod time;
pub mod topics;
pub mod transform;
pub mod words;

pub use model::*;
pub use store::{Store, StoreError};
