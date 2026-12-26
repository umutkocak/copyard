//! A message of the system, for when Copyard has no window to say something in.

/// Shows a message and waits until it is closed.
#[cfg(windows)]
pub fn show(title: &str, text: &str) {
    use windows::{
        Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_SETFOREGROUND, MessageBoxW},
        core::HSTRING,
    };
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), MB_ICONERROR | MB_SETFOREGROUND);
    }
}

/// Shows a message and waits until it is closed.
#[cfg(target_os = "macos")]
pub fn show(title: &str, text: &str) {
    let script =
        ["on run argv", "display alert (item 1 of argv) message (item 2 of argv) as critical", "end run"];
    let shown = std::process::Command::new("/usr/bin/osascript")
        .args(script.iter().flat_map(|line| ["-e", line]))
        .args([title, text])
        .status();
    if let Err(error) = shown {
        log::warn!("a message could not be shown: {error}");
    }
}

/// Shows a message. Desktops have no box for that, but most keep an urgent notification until
/// it is closed.
#[cfg(target_os = "linux")]
pub fn show(title: &str, text: &str) {
    use std::collections::HashMap;

    use zbus::{Connection, Variant};

    const SERVICE: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";
    let shown = zbus::block_on(async {
        let hints = HashMap::from([("urgency", Variant::from(2_u8))]);
        // No buttons, and it stays as long as the desktop likes.
        let message = ("Copyard", 0_u32, "dialog-error", title, text, [""; 0].as_slice(), hints, 0_i32);
        let desktop = Connection::session().await?;
        desktop.call_method(Some(SERVICE), PATH, Some(SERVICE), "Notify", &message).await
    });
    if let Err(error) = shown {
        log::warn!("a message could not be shown: {error}");
    }
}
