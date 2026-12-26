//! Which display servers this session has. Most Wayland sessions also run an X server for
//! older apps.

use std::env;

pub fn is_wayland() -> bool {
    is_set("WAYLAND_DISPLAY")
}

pub fn has_x11() -> bool {
    is_set("DISPLAY")
}

fn is_set(name: &str) -> bool {
    env::var_os(name).is_some_and(|value| !value.is_empty())
}
