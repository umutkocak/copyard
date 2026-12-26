//! Tests that need a clipboard, a taskbar or a message box. They run in a window station of
//! their own, see `station.rs`.

#![cfg_attr(not(windows), allow(unused))]

/// Names functions for the test runner.
macro_rules! tests {
    ($($name:ident,)*) => {
        &[$((concat!(module_path!(), "::", stringify!($name)), $name)),*]
    };
}

#[cfg(windows)]
mod alert;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod foreground;
#[cfg(windows)]
mod foreign;
#[cfg(windows)]
mod station;
#[cfg(windows)]
mod touch;
#[cfg(windows)]
mod tray;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    if std::env::args().nth(1).as_deref() == Some(foreign::MODE) {
        return foreign::main();
    }
    station::run_isolated(clipboard::probe, run)
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn run() -> std::process::ExitCode {
    let filter = std::env::args().nth(3).unwrap_or_default();
    let (mut passed, mut failed) = (0, 0);
    let tests = [alert::TESTS, clipboard::TESTS, foreground::TESTS, touch::TESTS, tray::TESTS];
    for (name, test) in tests.into_iter().flatten() {
        if !name.contains(&filter) {
            continue;
        }
        let is_ok = std::panic::catch_unwind(test).is_ok();
        *(if is_ok { &mut passed } else { &mut failed }) += 1;
        println!("test {name} ... {}", if is_ok { "ok" } else { "FAILED" });
    }
    println!("\ntest result: {passed} passed; {failed} failed\n");
    u8::from(failed > 0).into()
}
