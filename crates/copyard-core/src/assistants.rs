//! AI assistants: which clips they may see, what they did, and how to connect them.

pub mod access;
pub mod sessions;
pub mod setup;

pub use access::Access;
pub use sessions::{Session, Sessions};
pub use setup::{Client, Program};
