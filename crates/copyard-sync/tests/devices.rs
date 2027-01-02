//! Several devices on one computer that really talk to each other.

use std::{
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use copyard_core::{
    Capture, ClipId, Format, Payload, Query, Store,
    settings::{self, History},
};
use copyard_sync::{AddError, Adding, Devices, Event, Home, Job, Me, Reach, Status};

struct App {
    store: Mutex<Store>,
    events: Mutex<Vec<Event>>,
    status: Mutex<Status>,
}

impl Home for App {
    fn run(&self, job: Job) {
        job(&mut self.store());
    }

    fn limits(&self) -> History {
        History { max_days: 0, max_clips: 0, ..History::default() }
    }

    fn tell(&self, event: Event) {
        match event {
            Event::Status(status) => *self.status.lock().unwrap() = status,
            event => self.events.lock().unwrap().push(event),
        }
    }
}

impl App {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

struct Device {
    me: Me,
    app: Arc<App>,
    devices: Option<Devices>,
}

impl Device {
    fn new(name: &str) -> Device {
        let me = Me { secret: Me::new_secret(), name: name.into(), system: "linux".into() };
        let app = Arc::new(App {
            store: Mutex::new(Store::in_memory().unwrap()),
            events: Mutex::default(),
            status: Mutex::default(),
        });
        let mut device = Device { me, app, devices: None };
        device.turn_on();
        device
    }

    fn turn_on(&mut self) {
        self.devices = Some(Devices::start(self.me.clone(), Reach::Nearby, self.app.clone()).unwrap());
    }

    fn turn_off(&mut self) {
        self.devices = None;
        self.app.status.lock().unwrap().devices.clear();
    }

    fn devices(&self) -> &Devices {
        self.devices.as_ref().unwrap()
    }

    fn copy(&self, text: &str) -> ClipId {
        self.keep(vec![Payload::text(text)])
    }

    fn keep(&self, payloads: Vec<Payload>) -> ClipId {
        let at = copyard_core::time::now();
        let capture = Capture { payloads, source: None, source_url: None, at };
        let id = {
            let mut store = self.app.store();
            store.ingest(&capture, &settings::Capture::default()).unwrap();
            store.page(&Query::default(), 0, 1).unwrap().rows[0].id
        };
        self.devices().changed();
        id
    }

    fn texts(&self) -> Vec<String> {
        let rows = self.app.store().page(&Query::default(), 0, 2_000).unwrap().rows;
        let mut texts: Vec<String> = rows.iter().map(|row| row.preview.to_string()).collect();
        texts.sort();
        texts
    }

    fn status(&self) -> Status {
        self.app.status.lock().unwrap().clone()
    }

    fn adding(&self) -> Adding {
        self.status().adding.unwrap_or_default()
    }

    fn heard(&self, event: &Event) -> bool {
        self.app.events.lock().unwrap().contains(event)
    }

    /// The names of the devices that are connected.
    fn connected(&self) -> Vec<String> {
        let devices = self.status().devices.into_iter().filter(|device| device.is_connected);
        let mut names: Vec<String> = devices.map(|device| device.name).collect();
        names.sort();
        names
    }

    /// Lets `other` in by its ticket.
    fn join(&self, other: &Device) {
        other.devices().add(true);
        self.devices().add(true);
        until("a ticket", || !other.adding().ticket.is_empty());
        self.devices().use_ticket(other.adding().ticket);
        until("both are added", || {
            [self, other].iter().all(|device| matches!(device.adding().result, Some(Ok(_))))
        });
        other.devices().add(false);
        self.devices().add(false);
    }
}

fn until(what: &str, is_done: impl Fn() -> bool) {
    let start = Instant::now();
    while !is_done() {
        assert!(start.elapsed() < Duration::from_secs(25), "waited too long for: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn what_is_copied_on_one_device_is_on_the_other() {
    let (desk, phone) = (Device::new("Desk"), Device::new("Phone"));
    desk.copy("before");
    phone.copy("on the phone");
    assert!(!desk.app.store().is_syncing().unwrap(), "nothing is noted for nobody");

    phone.join(&desk);
    assert!(desk.heard(&Event::Joined) && phone.heard(&Event::Joined));
    until("the old clips", || desk.texts().len() == 2 && phone.texts().len() == 2);
    until("the connection", || desk.connected() == ["Phone"] && phone.connected() == ["Desk"]);

    let start = Instant::now();
    let clip = desk.copy("after");
    until("a new clip", || phone.texts().contains(&"after".into()));
    println!("a new clip took {:?}", start.elapsed());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(phone.heard(&Event::Changed));

    desk.app.store().delete(&[clip], copyard_core::time::now()).unwrap();
    desk.devices().changed();
    until("the deletion", || !phone.texts().contains(&"after".into()));

    let big = vec![b'x'; 3 << 20];
    desk.keep(vec![Payload::text("with a large part"), Payload::new(Format::Html, big.clone())]);
    until("a large clip", || phone.texts().contains(&"with a large part".into()));
    let store = phone.app.store();
    let id = store.page(&Query::default(), 0, 1).unwrap().rows[0].id;
    assert_eq!(store.payload(id, &Format::Html).unwrap().unwrap(), big);
}

#[test]
fn a_third_device_gets_to_know_all_and_can_be_taken_away() {
    let [desk, laptop, mut phone] = ["Desk", "Laptop", "Phone"].map(Device::new);
    laptop.join(&desk);
    desk.copy("first");
    until("the first clip", || laptop.texts().len() == 1);

    // It only ever saw the laptop.
    phone.join(&laptop);
    until("everyone knows everyone", || {
        desk.connected() == ["Laptop", "Phone"]
            && laptop.connected() == ["Desk", "Phone"]
            && phone.connected() == ["Desk", "Laptop"]
    });
    until("the first clip", || phone.texts().len() == 1);

    // What was copied while it was off comes as soon as it is on.
    phone.turn_off();
    until("it is gone", || desk.connected() == ["Laptop"]);
    desk.copy("second");
    phone.turn_on();
    until("the second clip", || phone.texts().len() == 2);

    desk.devices().rename(phone.me.key(), "Pixel".into());
    until("the new name", || laptop.status().devices.iter().any(|device| device.name == "Pixel"));

    desk.devices().remove(phone.me.key());
    until("it hears of it", || phone.heard(&Event::Removed));
    assert!(!phone.app.store().is_syncing().unwrap());
    until("nobody talks to it", || laptop.connected() == ["Desk"] && desk.connected() == ["Laptop"]);
    assert_eq!(phone.texts().len(), 2, "it keeps what it has");
    laptop.copy("third");
    until("the others go on", || desk.texts().len() == 3);
    assert_eq!(phone.texts().len(), 2);
}

#[test]
fn a_wrong_ticket_connects_nobody() {
    let (desk, phone) = (Device::new("Desk"), Device::new("Phone"));
    phone.devices().add(true);
    phone.devices().use_ticket("no ticket".into());
    until("an answer", || phone.adding().result == Some(Err(AddError::NoTicket)));

    desk.devices().add(true);
    until("a ticket", || !desk.adding().ticket.is_empty());
    let old = desk.adding().ticket;
    desk.devices().add(false);
    until("it is closed", || desk.status().adding.is_none());
    phone.devices().use_ticket(old.clone());
    until("a refusal", || phone.adding().result == Some(Err(AddError::Refused)));

    desk.devices().add(true);
    until("another ticket", || !desk.adding().ticket.is_empty());
    assert_ne!(desk.adding().ticket, old);
    phone.devices().add(false);
    phone.devices().add(true);
    phone.devices().use_ticket(old);
    until("a refusal", || phone.adding().result == Some(Err(AddError::Refused)));
    assert!(!desk.app.store().is_syncing().unwrap() && !phone.app.store().is_syncing().unwrap());
}

#[test]
fn a_device_that_leaves_is_forgotten_by_all() {
    let (desk, mut phone) = (Device::new("Desk"), Device::new("Phone"));
    phone.join(&desk);
    until("the connection", || desk.connected() == ["Phone"]);
    let _ = phone.devices.take().unwrap().leave().blocking_recv();
    until("it is forgotten", || desk.status().devices.is_empty());
    assert!(!phone.app.store().is_syncing().unwrap());

    // And it may come back.
    phone.turn_on();
    phone.join(&desk);
    phone.copy("again");
    until("its clip", || desk.texts() == ["again"]);
}

#[test]
fn a_device_with_a_new_key_can_be_connected_again() {
    let (mut desk, phone) = (Device::new("Desk"), Device::new("Phone"));
    phone.join(&desk);
    until("the connection", || desk.connected() == ["Phone"]);
    desk.turn_off();
    desk.me.secret = Me::new_secret();
    desk.turn_on();
    until("it starts over", || !desk.app.store().is_syncing().unwrap());

    phone.join(&desk);
    until("the connection", || desk.connected() == ["Phone"] && phone.connected() == ["Desk"]);
    phone.copy("again");
    until("its clip", || desk.texts() == ["again"]);
}

#[test]
fn many_clips_arrive_quickly() {
    let (desk, phone) = (Device::new("Desk"), Device::new("Phone"));
    {
        let mut store = desk.app.store();
        for number in 0..1_200 {
            let capture = Capture::text(&format!("clip number {number}"), number + 1);
            store.ingest(&capture, &settings::Capture::default()).unwrap();
        }
    }
    let start = Instant::now();
    phone.join(&desk);
    until("all clips", || phone.texts().len() == 1_200);
    println!("1,200 clips took {:?}", start.elapsed());
}

/// Needs a network in which devices can find each other, which CI does not have.
#[test]
#[ignore = "needs a network with multicast"]
fn devices_find_each_other_and_compare_a_number() {
    let (desk, phone) = (Device::new("Desk"), Device::new("Phone"));
    desk.devices().add(true);
    phone.devices().add(true);
    until("they see each other", || {
        desk.adding().nearby.iter().any(|nearby| nearby.name == "Phone")
            && phone.adding().nearby.iter().any(|nearby| nearby.name == "Desk")
    });
    phone.devices().pick(desk.me.key());
    until("both ask", || desk.adding().asking.is_some() && phone.adding().asking.is_some());
    let asking = desk.adding().asking.unwrap();
    assert_eq!((asking.name.as_str(), asking.code.len()), ("Phone", 6));
    assert_eq!(asking.code, phone.adding().asking.unwrap().code);
    phone.devices().confirm(true);
    thread::sleep(Duration::from_millis(300));
    assert!(!desk.app.store().is_syncing().unwrap(), "only one of them said yes");
    desk.devices().confirm(true);
    until("the connection", || desk.connected() == ["Phone"] && phone.connected() == ["Desk"]);
}
