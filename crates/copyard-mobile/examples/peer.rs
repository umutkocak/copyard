//! A second device on a computer, to try the phone with: shows a code to connect with, connects with a
//! code that is typed, copies everything else, and prints the clips whenever they change.
//!
//! `cargo run --package copyard-mobile --example peer -- <folder> [--everywhere]`

use std::{io::BufRead, path::Path, sync::mpsc, thread, time::Duration};

use copyard_mobile::Mobile;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().expect("a folder for its clips");
    let (told, changes) = mpsc::channel();
    let mobile = Mobile::open(
        Path::new(&folder),
        "Peer",
        Box::new(move |what| {
            let _ = told.send(what.to_owned());
        }),
    )
    .unwrap();
    if arguments.next().is_some() {
        mobile.call(r#"{"do":"change_settings","settings":{"anywhere":true}}"#);
    }
    mobile.call(r#"{"do":"connect","on":true}"#);
    mobile.call(r#"{"do":"add_device","on":true}"#);
    thread::scope(|scope| {
        scope.spawn(|| {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if line.starts_with("copyard://") {
                    mobile.call(&format!(r#"{{"do":"use_ticket","ticket":"{line}"}}"#));
                    continue;
                }
                let text = line.replace('\\', "\\\\").replace('"', "\\\"");
                mobile.call(&format!(r#"{{"do":"add","text":"{text}"}}"#));
            }
        });
        loop {
            while let Ok(what) = changes.recv_timeout(Duration::from_millis(300)) {
                if what == "devices" {
                    println!("devices {}", mobile.call(r#"{"do":"devices"}"#));
                }
            }
            println!(
                "clips {}",
                mobile.call(r#"{"do":"list","limit":3}"#).chars().take(400).collect::<String>()
            );
            let Ok(what) = changes.recv() else { return };
            println!("changed: {what}");
        }
    });
}
