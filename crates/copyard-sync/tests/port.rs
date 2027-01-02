//! This is a program of its own, because only one connection at a time can have the port.

use std::{
    net::{Ipv4Addr, UdpSocket},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use copyard_core::{Store, settings::History};
use copyard_sync::{Devices, Event, Home, Job, Me, Reach};

struct App(Mutex<Store>);

impl Home for App {
    fn run(&self, job: Job) {
        job(&mut self.0.lock().unwrap());
    }

    fn limits(&self) -> History {
        History::default()
    }

    fn tell(&self, _: Event) {}
}

fn is_free() -> bool {
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 41817)).is_ok()
}

fn until(is_done: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_done() {
        assert!(start.elapsed() < Duration::from_secs(20), "waited too long");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_connection_that_starts_again_keeps_the_port() {
    if !is_free() {
        return eprintln!("a Copyard on this computer has the port");
    }
    let me = Me { secret: Me::new_secret(), name: "Desk".into(), system: "linux".into() };
    let app = Arc::new(App(Mutex::new(Store::in_memory().unwrap())));
    let first = Devices::start(me.clone(), Reach::Nearby, app.clone()).unwrap();
    until(|| !is_free());
    drop(first);
    let second = Devices::start(me, Reach::Nearby, app).unwrap();
    // By now the first one is gone, so it is the second one that has it.
    thread::sleep(Duration::from_secs(4));
    assert!(!is_free());
    drop(second);
    until(is_free);
}
