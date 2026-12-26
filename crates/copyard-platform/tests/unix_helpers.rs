//! Runs the tests of the macOS and Linux helpers that need neither system, so that they
//! also run on Windows. On macOS and Linux they run with the crate itself.

#![cfg(windows)]
#![allow(dead_code)]

mod clipboard {
    pub use copyard_platform::clipboard::*;
}
mod hotkey {
    pub use copyard_platform::hotkey::*;
}
mod memory {
    pub use copyard_platform::memory::*;
}
/// The crate that draws SVG files is only there on Linux.
mod svg {
    pub fn draw(_: &[u8], _: u32) -> Option<image::RgbaImage> {
        None
    }
}
mod window {
    pub use copyard_platform::window::*;
}

#[path = "../src/linux/apps.rs"]
mod apps;
#[path = "../src/linux/clip.rs"]
mod clip;
#[path = "../src/linux/desktop_entry.rs"]
mod desktop_entry;
#[path = "../src/linux/dirs.rs"]
mod dirs;
#[path = "../src/linux/icon.rs"]
mod icon;
#[path = "../src/linux/icon_theme.rs"]
mod icon_theme;
#[path = "../src/macos/keycode.rs"]
mod keycode;
#[path = "../src/linux/keys.rs"]
mod keys;
#[path = "../src/macos/languages.rs"]
mod languages;
#[path = "../src/macos/launch_agent.rs"]
mod launch_agent;
#[path = "../src/macos/menu_key.rs"]
mod menu_key;
#[path = "../src/window/points.rs"]
mod points;
#[path = "../src/linux/smaps.rs"]
mod smaps;
#[path = "../src/macos/types.rs"]
mod types;
#[path = "../src/unix/mod.rs"]
mod unix;
