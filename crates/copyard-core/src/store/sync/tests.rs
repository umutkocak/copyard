use super::{
    super::tests::{app, capture, check, copy, list, png, search, stored},
    *,
};
use crate::Query;

/// Some devices that are all connected with each other.
struct Devices(Vec<Store>);

const NAMES: [&str; 3] = ["Desk", "Laptop", "Phone"];

impl Devices {
    fn new(stores: Vec<Store>) -> Devices {
        let mut devices = Devices(stores);
        for (store, name) in devices.0.iter_mut().zip(NAMES) {
            store.start_sync(name, name, "linux", 1_000).unwrap();
        }
        let all: Vec<DeviceChange> =
            devices.0.iter().flat_map(|store| store.device_changes().unwrap()).collect();
        for store in &mut devices.0 {
            store.apply_devices(&all).unwrap();
        }
        devices
    }

    fn empty(count: usize) -> Devices {
        Devices::new((0..count).map(|_| Store::in_memory().unwrap()).collect())
    }

    /// `to` asks `from` what is new. Says how many changes it heard.
    fn pull(&mut self, from: usize, to: usize) -> usize {
        self.pull_within(from, to, &History { max_days: 0, max_clips: 0, ..History::default() })
    }

    fn pull_within(&mut self, from: usize, to: usize, limits: &History) -> usize {
        let number = |store: &Store, name: &str| {
            store.devices().unwrap().into_iter().find(|device| device.key == name).unwrap()
        };
        let (me, other) = (number(&self.0[from], NAMES[to]), number(&self.0[to], NAMES[from]));
        let head = self.0[from].head().unwrap();
        let since = if other.heard.history == head.history { other.heard.seq } else { 0 };
        let (mut below, mut heard) = (None, 0);
        loop {
            // Small parts, so that there is always more than one.
            let changes = self.0[from].changes(since, below, Some(me.id), 2).unwrap();
            let sent = serde_json::to_string(&changes).unwrap();
            let changes: Changes = serde_json::from_str(&sent).unwrap();
            heard += changes.clips.len() + changes.groups.len();
            let applied = self.0[to].apply(other.id, &changes, limits, 9_000).unwrap();
            for clip in &applied.wanted {
                let content = self.0[from].content_of(&clip.hash).unwrap().unwrap();
                assert!(self.0[to].receive(other.id, clip, content).unwrap().is_some());
            }
            below = changes.below;
            if below.is_none() {
                break;
            }
        }
        self.0[to].set_heard(other.id, &head).unwrap();
        heard
    }

    /// Everyone asks everyone until nothing is new.
    fn sync(&mut self) {
        for _ in 0..4 {
            for from in 0..self.0.len() {
                for to in 0..self.0.len() {
                    if from != to {
                        self.pull(from, to);
                    }
                }
            }
        }
        let first = seen(&self.0[0]);
        for store in &self.0 {
            check(store);
            assert_eq!(seen(store), first);
        }
    }
}

/// What a user sees in a store.
fn seen(store: &Store) -> Vec<String> {
    let groups = store.groups().unwrap();
    let path = |mut id: Option<GroupId>| {
        let mut names = Vec::new();
        while let Some(group) = groups.iter().find(|group| Some(group.id) == id) {
            names.insert(0, format!("{}:{:?}", group.name, group.color));
            id = group.parent;
        }
        names.join("/")
    };
    let clips = store.page(&Query::default(), 0, 99).unwrap().rows.into_iter().map(|row| {
        let detail = store.detail(row.id).unwrap();
        format!(
            "{} {:?} {:?} {} {} {} {}",
            row.preview,
            row.title,
            detail.note,
            row.pinned,
            row.used_at,
            row.copied_at,
            path(row.group)
        )
    });
    // Clips from the same millisecond can come in any order.
    let mut seen: Vec<String> = clips.chain(groups.iter().map(|group| path(Some(group.id)))).collect();
    seen.sort();
    seen
}

fn texts_of(store: &Store) -> Vec<String> {
    store.page(&Query::default(), 0, 99).unwrap().rows.iter().map(|row| row.preview.to_string()).collect()
}

#[test]
fn nothing_is_noted_before_it_is_turned_on() {
    let mut store = Store::in_memory().unwrap();
    let clip = copy(&mut store, "a");
    store.set_pinned(&[clip], true).unwrap();
    store.add_group("Work", Default::default(), None).unwrap();
    assert_eq!(store.head().unwrap(), Head::default());
    assert_eq!(store.changes(0, None, None, 9).unwrap(), Changes::default());
    assert!(!store.is_syncing().unwrap());
}

#[test]
fn two_histories_become_one() {
    let mut stores = [Store::in_memory().unwrap(), Store::in_memory().unwrap()];
    for (store, texts) in stores.iter_mut().zip([["one", "both", "two"], ["three", "both", "four"]]) {
        let group = store.add_group("Work", Default::default(), None).unwrap();
        for text in texts {
            let clip = copy(store, text);
            store.set_group(&[clip], Some(group)).unwrap();
        }
    }
    let [mut first, mut second] = stores;
    // Pinned on one device and older there, named on the other.
    let both = [search(&first, "both")[0], search(&second, "both")[0]];
    first.set_pinned(&[both[0]], true).unwrap();
    second.touch(both[1], 50).unwrap();
    second.set_title(both[1], "Name").unwrap();

    let mut devices = Devices::new(vec![first, second]);
    devices.sync();
    assert_eq!(texts_of(&devices.0[0]).len(), 5);
    assert_eq!(devices.0[0].groups().unwrap().len(), 1, "two folders with one name are one");
    let row = devices.0[0].row(both[0]).unwrap();
    assert_eq!((row.pinned, row.title.as_deref(), row.used_at), (true, Some("Name"), 50));
}

#[test]
fn every_change_arrives_and_then_it_is_quiet() {
    let mut devices = Devices::empty(3);
    let clips = ["a", "b", "c", "d", "e"].map(|text| copy(&mut devices.0[0], text));
    devices.sync();

    let store = &mut devices.0[0];
    let work = store.add_group("Work", GroupColor::Red, None).unwrap();
    let inner = store.add_group("Inner", GroupColor::Blue, Some(work)).unwrap();
    store.add_group("Other", GroupColor::Green, None).unwrap();
    store.set_group(&[clips[0]], Some(inner)).unwrap();
    store.set_pinned(&[clips[1]], true).unwrap();
    store.set_note(clips[2], "a note").unwrap();
    store.set_text(clips[3], "another text").unwrap();
    store.delete(&[clips[4]], 20).unwrap();
    devices.sync();
    assert_eq!(texts_of(&devices.0[2]).len(), 4);

    let laptop = &mut devices.0[1];
    let groups = laptop.groups().unwrap();
    let by_name = |name: &str| groups.iter().find(|group| &*group.name == name).unwrap().id;
    laptop.update_group(by_name("Work"), "Job", GroupColor::Pink).unwrap();
    laptop.move_group(by_name("Inner"), Some(by_name("Other")), 0).unwrap();
    let clip = search(laptop, "b")[0];
    laptop.set_pinned(&[clip], false).unwrap();
    laptop.touch(clip, 90).unwrap();
    devices.sync();

    for (from, to) in [(0, 1), (1, 2), (2, 0)] {
        assert_eq!(devices.pull(from, to), 0, "from {from} to {to}");
    }
}

#[test]
fn the_later_change_wins_wherever_it_was_made() {
    let mut devices = Devices::empty(2);
    copy(&mut devices.0[0], "a");
    devices.sync();
    let ids = [0, 1].map(|device: usize| search(&devices.0[device], "a")[0]);
    devices.0[1].set_title(ids[1], "earlier").unwrap();
    devices.0[1].set_pinned(&[ids[1]], true).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    devices.0[0].set_title(ids[0], "later").unwrap();
    devices.sync();
    let row = devices.0[1].row(ids[1]).unwrap();
    assert_eq!((row.title.as_deref(), row.pinned), (Some("later"), true));
}

#[test]
fn a_deleted_clip_goes_everywhere_and_comes_back_everywhere() {
    let mut devices = Devices::empty(3);
    let clip = copy(&mut devices.0[0], "a");
    devices.0[0].set_title(clip, "Name").unwrap();
    devices.sync();

    devices.0[0].delete(&[clip], 20).unwrap();
    // One of them has erased it by the time the user changes their mind.
    devices.sync();
    assert!(texts_of(&devices.0[2]).is_empty());
    devices.0[2].purge_deleted(Millis::MAX).unwrap();
    devices.0[0].restore(&[clip]).unwrap();
    devices.sync();
    assert_eq!(devices.0[2].page(&Query::default(), 0, 9).unwrap().rows[0].title.as_deref(), Some("Name"));

    // Copied again after it was deleted: a new clip without the old name.
    let id = search(&devices.0[2], "a")[0];
    devices.0[2].delete(&[id], 30).unwrap();
    devices.sync();
    copy(&mut devices.0[1], "a");
    devices.sync();
    assert_eq!(devices.0[0].page(&Query::default(), 0, 9).unwrap().rows[0].title, None);
}

#[test]
fn what_the_limits_erase_stays_on_the_others() {
    let mut devices = Devices::empty(2);
    for text in ["a", "b", "c", "d"] {
        copy(&mut devices.0[0], text);
    }
    devices.sync();
    let two = History { max_clips: 2, max_days: 0, ..History::default() };
    assert_eq!(devices.0[1].prune(&two, 99).unwrap().clips.len(), 2);
    for _ in 0..2 {
        devices.pull_within(1, 0, &two);
        devices.pull_within(0, 1, &two);
    }
    assert_eq!(texts_of(&devices.0[0]), ["d", "c", "b", "a"]);
    assert_eq!(texts_of(&devices.0[1]), ["d", "c"]);

    // Used again, so it is one of the last two.
    let old = search(&devices.0[0], "a")[0];
    devices.0[0].touch(old, 99).unwrap();
    devices.pull_within(0, 1, &two);
    assert_eq!(texts_of(&devices.0[1]), ["a", "d", "c"]);

    // Clearing on quitting is a matter of this device as well.
    devices.0[1].clear_quietly(100).unwrap();
    devices.0[1].purge_deleted(Millis::MAX).unwrap();
    devices.pull(1, 0);
    assert_eq!(texts_of(&devices.0[0]).len(), 4);
}

#[test]
fn a_small_device_only_asks_for_what_it_keeps() {
    let mut first = Store::in_memory().unwrap();
    let clips: Vec<ClipId> = ["a", "b", "c", "d", "e"].map(|text| copy(&mut first, text)).into();
    first.set_pinned(&clips[..1], true).unwrap();
    let mut devices = Devices::new(vec![first, Store::in_memory().unwrap()]);
    let two = History { max_clips: 2, max_days: 0, ..History::default() };
    devices.pull_within(0, 1, &two);
    let texts = texts_of(&devices.0[1]);
    assert!(texts.contains(&"a".to_owned()), "pinned clips come along");
    assert!(texts.len() < 5, "the first ones are the newest, and the others are not needed: {texts:?}");
}

#[test]
fn secrets_and_files_stay_here() {
    let mut store = Store::in_memory().unwrap();
    let secret = "hT7#kQ9!xZ2pL";
    assert!(stored(&mut store, &Capture::text(secret, 1)).sensitive);
    let files = capture(vec![Payload::new(Format::Files, "/home/a.txt".as_bytes())], 2);
    let files = stored(&mut store, &files).id;
    let mut devices = Devices::new(vec![store, Store::in_memory().unwrap()]);

    let desk = &mut devices.0[0];
    let later = stored(desk, &Capture::text("9vT!x2@LmQ4zW", 3));
    assert!(later.sensitive);
    desk.set_title(later.id, "Key").unwrap();
    desk.set_pinned(&[files, later.id], true).unwrap();
    desk.delete(&[later.id], 4).unwrap();
    assert!(desk.changes(0, None, None, 9).unwrap().clips.is_empty());
    let hash =
        Hash(desk.conn.query_row("SELECT hash FROM clips WHERE id = 1", [], |row| row.get(0)).unwrap());
    assert_eq!(desk.content_of(&hash).unwrap(), None);

    // A clip that becomes a secret is taken back.
    let clip = copy(desk, "harmless");
    devices.pull(0, 1);
    assert_eq!(texts_of(&devices.0[1]), ["harmless"]);
    devices.0[0].set_text(clip, secret).unwrap();
    devices.pull(0, 1);
    assert!(texts_of(&devices.0[1]).is_empty());
}

#[test]
fn images_formats_and_apps_come_along() {
    let mut devices = Devices::empty(2);
    let image = png(8, 4);
    let mut picture = capture(vec![Payload::new(Format::Png, image.clone())], 5);
    picture.source = Some(app("paint", "Paint"));
    let picture = stored(&mut devices.0[0], &picture).id;
    let rich = vec![Payload::text("bold"), Payload::new(Format::Html, "<b>bold</b>".as_bytes())];
    stored(&mut devices.0[0], &capture(rich.clone(), 6));
    devices.0[0].set_app_icon(&app("paint", "Paint"), b"icon").unwrap();
    devices.sync();

    let rows = devices.0[1].page(&Query::default(), 0, 9).unwrap().rows;
    assert_eq!(devices.0[1].payloads(rows[0].id).unwrap(), rich);
    assert_eq!((rows[1].kind, rows[1].image), (Kind::Image, Some((8, 4))));
    assert_eq!(devices.0[1].payload(rows[1].id, &Format::Png).unwrap().unwrap(), image);
    let missing = devices.0[1].without_icon(&["paint".to_owned()]).unwrap();
    assert_eq!(missing, ["paint"]);
    assert_eq!(devices.0[0].icon_of("paint").unwrap().unwrap(), b"icon");

    // Only the first device can read images.
    devices.0[0].set_image_text(picture, "a sign").unwrap();
    devices.sync();
    assert_eq!(search(&devices.0[1], "sign"), [rows[1].id]);
    let names = devices.0[1].copied_elsewhere(&[rows[0].id, rows[1].id]).unwrap();
    assert_eq!(names.values().collect::<Vec<_>>(), ["Desk", "Desk"]);
}

#[test]
fn content_that_was_not_promised_is_refused() {
    let mut devices = Devices::empty(2);
    copy(&mut devices.0[0], "promised");
    let changes = devices.0[0].changes(0, None, None, 9).unwrap();
    let wanted = devices.0[1].apply(2, &changes, &History::default(), 9).unwrap().wanted;
    assert_eq!(devices.0[1].receive(2, &wanted[0], vec![Payload::text("other")]).unwrap(), None);
    assert_eq!(devices.0[1].receive(2, &wanted[0], Vec::new()).unwrap(), None);
    assert!(list(&devices.0[1], &Query::default()).is_empty());
}

#[test]
fn a_deleted_folder_spares_what_the_other_device_put_into_it() {
    let mut devices = Devices::empty(2);
    let work = devices.0[0].add_group("Work", GroupColor::Red, None).unwrap();
    let clip = copy(&mut devices.0[0], "a");
    devices.0[0].set_group(&[clip], Some(work)).unwrap();
    devices.sync();

    let there = devices.0[1].groups().unwrap()[0].id;
    devices.0[1].add_group("New", GroupColor::Blue, Some(there)).unwrap();
    let deleted = devices.0[0].delete_group(work).unwrap();
    devices.sync();
    let names = |store: &Store| -> Vec<String> {
        store.groups().unwrap().iter().map(|group| group.name.to_string()).collect()
    };
    assert_eq!(names(&devices.0[0]), ["New"]);
    assert_eq!(texts_of(&devices.0[1]), ["a"]);

    devices.0[0].restore_group(&deleted).unwrap();
    devices.sync();
    assert_eq!(names(&devices.0[1]).len(), 2);
    let row = &devices.0[1].page(&Query::default(), 0, 9).unwrap().rows[0];
    assert!(row.group.is_some(), "the undo put the clip back into it");
}

#[test]
fn a_third_device_hears_it_from_the_second() {
    let mut devices = Devices::empty(3);
    let clip = copy(&mut devices.0[0], "a");
    devices.pull(0, 1);
    devices.pull(1, 2);
    assert_eq!(texts_of(&devices.0[2]), ["a"]);
    let id = search(&devices.0[2], "a")[0];
    assert_eq!(devices.0[2].copied_elsewhere(&[id]).unwrap()[&id], "Desk");

    devices.0[0].delete(&[clip], 9).unwrap();
    devices.pull(0, 1);
    devices.pull(1, 2);
    assert!(texts_of(&devices.0[2]).is_empty());
}

#[test]
fn a_wrong_clock_does_not_win_for_ever() {
    let mut devices = Devices::empty(2);
    let clip = copy(&mut devices.0[0], "a");
    devices.0[0].conn.execute("UPDATE sync_state SET time = time + 9000000000", []).unwrap();
    devices.0[0].set_title(clip, "from the future").unwrap();
    devices.sync();
    let id = search(&devices.0[1], "a")[0];
    devices.0[1].set_title(id, "now").unwrap();
    devices.sync();
    assert_eq!(devices.0[0].row(clip).unwrap().title.as_deref(), Some("now"));
}

#[test]
fn starting_over_tells_everything_again() {
    let mut devices = Devices::empty(2);
    copy(&mut devices.0[0], "a");
    devices.sync();
    let before = devices.0[0].head().unwrap();
    devices.0[0].stop_sync().unwrap();
    copy(&mut devices.0[0], "b");
    devices.0[0].start_sync("Desk", "Desk", "linux", 2_000).unwrap();
    assert_ne!(devices.0[0].head().unwrap().history, before.history);
    let all = devices.0[1].device_changes().unwrap();
    devices.0[0].apply_devices(&all).unwrap();
    devices.sync();
    assert_eq!(texts_of(&devices.0[1]), ["b", "a"]);
}

#[test]
fn devices_are_known_by_all() {
    let mut devices = Devices::empty(3);
    devices.0[0].rename_device("Phone", "My phone").unwrap();
    devices.0[0].remove_device("Laptop").unwrap();
    let told = devices.0[0].device_changes().unwrap();
    assert!(devices.0[2].apply_devices(&told).unwrap());
    assert!(!devices.0[2].apply_devices(&told).unwrap(), "nothing of it is new any more");
    let known: Vec<_> =
        devices.0[2].devices().unwrap().into_iter().map(|device| (device.name, device.is_removed)).collect();
    let expected = [("Phone", false), ("Desk", false), ("Laptop", true)];
    let expected = expected.map(|(name, removed)| (name.replace("Phone", "My phone"), removed));
    assert_eq!(known, expected);

    devices.0[2].add_device("Laptop", "Laptop", "linux").unwrap();
    assert!(!devices.0[2].devices().unwrap()[2].is_removed);
    assert!(devices.0[2].remove_device("Nobody").is_err());
}

#[test]
fn old_deletions_are_forgotten() {
    let mut store = Store::in_memory().unwrap();
    store.start_sync("Desk", "Desk", "linux", 1).unwrap();
    let clip = copy(&mut store, "a");
    store.delete(&[clip], 2).unwrap();
    let now = crate::time::now();
    store.forget_deleted(now).unwrap();
    assert_eq!(store.changes(0, None, None, 9).unwrap().clips.len(), 1);
    store.forget_deleted(now + MEMORY_OF_DELETED + DAY).unwrap();
    assert!(store.changes(0, None, None, 9).unwrap().clips.is_empty());
}
