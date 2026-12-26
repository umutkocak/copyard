//! Shows the tray icon and prints what is chosen from it:
//!
//! ```text
//! cargo run -p copyard-platform --example tray
//! ```
//!
//! What to try:
//!
//! - A click, a double click and the Enter key each print `Open` once.
//! - The menu is dark when the system is dark. It has a check mark at everything that is on.
//! - The tooltip counts the clips in the stack; collecting adds one per second.
//! - On Windows, end Explorer in Task Manager and start it again: the icon comes back.

use std::{
    sync::mpsc::{RecvTimeoutError, channel},
    time::Duration,
};

use copyard_platform::{
    Result,
    tray::{Tray, TrayEvent, TrayState},
};

fn main() -> Result<()> {
    if cfg!(target_os = "macos") {
        println!("On macOS the icon needs the event loop of the app, so start Copyard itself.");
        return Ok(());
    }
    let mut state = TrayState {
        shortcut: "Ctrl+Shift+V".to_owned(),
        screenshot_shortcut: Some("Ctrl+PrtSc".to_owned()),
        ..Default::default()
    };
    let (sender, events) = channel();
    let tray = Tray::new(state.clone(), move |event| {
        let _ = sender.send(event);
    })?;
    println!("The icon is there. Quit from its menu.");
    loop {
        match events.recv_timeout(Duration::from_secs(1)) {
            Ok(TrayEvent::Quit) => return Ok(()),
            Ok(event) => {
                println!("{event:?}");
                match event {
                    TrayEvent::TogglePause => state.paused = !state.paused,
                    TrayEvent::ToggleStack if state.stack.is_none() => state.stack = Some(0),
                    TrayEvent::ToggleStack => state.stack = None,
                    _ => {}
                }
            }
            Err(RecvTimeoutError::Timeout) => state.stack = state.stack.map(|clips| clips + 1),
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        tray.update(state.clone());
    }
}
