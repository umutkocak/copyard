//! macOS, from version 13 on. The releases do not start on older ones.

use std::{
    thread,
    time::{Duration, Instant},
};

pub mod autostart;
mod bitmap;
mod carbon;
pub mod clipboard;
pub mod dirs;
pub mod drag;
pub mod foreground;
pub mod hotkey;
pub mod instance;
mod keyboard;
mod keycode;
mod languages;
mod launch_agent;
pub mod memory;
mod menu_key;
pub mod ocr;
pub mod others;
pub mod paste;
mod pasteboard;
pub mod recorder;
pub mod screen;
pub mod tray;
mod types;
pub mod typing;
#[path = "../unix/mod.rs"]
mod unix;

/// Copyard's bundle identifier.
const APP_ID: &str = "io.github.umutkocak.copyard";

/// Asks every few milliseconds until the answer is yes. Returns whether it came in time.
fn wait_until(limit: Duration, is_done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while !is_done() {
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}
