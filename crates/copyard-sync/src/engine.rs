//! Finds the devices and keeps them connected.

use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, atomic::Ordering},
    time::{Duration, Instant},
};

use copyard_core::{
    Store, StoreError,
    store::sync::{Device, DeviceChange},
    time,
};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey, TransportAddr,
    endpoint::{Connection, QuicTransportConfig, VarInt, presets},
};
use iroh_mdns_address_lookup::{DiscoveryEvent, MdnsAddressLookup};
use tokio::{
    sync::{Notify, mpsc, oneshot, watch},
    time::{sleep, timeout},
};

use crate::{
    AddError, Adding, Asking, Command, DeviceStatus, Error, Event, Home, LEAVING, Me, Nearby, Outcome, Reach,
    Status, Ticket, broken, link, pair,
    wire::{PAIR, Reached, SYNC, end},
};

/// Always the same port, so that a device is found again where it was. Another one is taken if
/// it is not free.
const PORT: u16 = 41817;

/// So long it waits for that port when the connection before is not over yet.
const TIME_TO_LEAVE: Duration = Duration::from_secs(3);

const TIME_TO_CONNECT: Duration = Duration::from_secs(15);

/// A device that is away is looked for again after this time, and then less and less often.
const FIRST_WAIT: Duration = Duration::from_secs(3);
const LAST_WAIT: Duration = Duration::from_secs(5 * 60);

/// A connection of this age that the other side makes again is a dead one.
const SETTLED: Duration = Duration::from_secs(8);

/// Every few seconds both sides say that they are still there.
const HEARTBEAT: Duration = Duration::from_secs(12);
const SILENCE: Duration = Duration::from_secs(40);

/// What all parts share.
pub(crate) struct Engine {
    pub me: Me,
    pub endpoint: Endpoint,
    home: Arc<dyn Home>,
    state: Mutex<State>,
    /// Counts the changes in the store and in the list of devices, so that every connection
    /// tells of them.
    news: watch::Sender<u64>,
    /// Wakes those that wait before they look for a device again.
    look_again: Notify,
}

#[derive(Default)]
struct State {
    devices: Vec<Device>,
    links: HashMap<EndpointId, Link>,
    /// Devices someone looks for at the moment.
    wanted: HashMap<EndpointId, Arc<Notify>>,
    /// Devices that said in this network that they add another one.
    nearby: HashMap<EndpointId, Nearby>,
    adding: Option<Open>,
    problem: Option<String>,
    told: Option<Status>,
    is_over: bool,
}

/// A connection to another device.
struct Link {
    connection: Connection,
    /// This device made it, and not the other one.
    is_mine: bool,
    since: Instant,
    coming: usize,
}

/// A device is being added.
struct Open {
    ticket: Ticket,
    asking: Option<(Asking, mpsc::Sender<bool>)>,
    result: Option<Result<String, AddError>>,
}

pub(crate) async fn run(
    me: Me,
    reach: Reach,
    home: Arc<dyn Home>,
    mut inbox: mpsc::UnboundedReceiver<Command>,
) {
    let (endpoint, problem) = match bind(&me, &reach).await {
        Ok(endpoint) => (endpoint, None),
        Err(error) => {
            log::warn!("no connection to other devices: {error}");
            let status = Status { problem: Some(error.to_string()), ..Status::default() };
            home.tell(Event::Status(status));
            return;
        }
    };
    let engine = Arc::new(Engine {
        me,
        endpoint,
        home,
        state: Mutex::new(State { problem, ..State::default() }),
        news: watch::Sender::new(0),
        look_again: Notify::new(),
    });
    let nearby = match MdnsAddressLookup::builder().build(engine.endpoint.id()) {
        Ok(nearby) => {
            if let Ok(lookup) = engine.endpoint.address_lookup() {
                lookup.add(nearby.clone());
            }
            Some(nearby)
        }
        Err(error) => {
            log::warn!("devices in this network cannot be found: {error}");
            None
        }
    };
    if let Some(nearby) = nearby {
        tokio::spawn(engine.clone().watch_network(nearby));
    }
    let key = engine.me.key();
    match engine.store(move |store| store.forget_other_self(&key)).await {
        Ok(true) => log::warn!("this device has a new key, so the others have to be connected again"),
        Ok(false) => {}
        Err(error) => log::warn!("the devices cannot be read: {error}"),
    }
    tokio::spawn(engine.clone().accept());
    engine.read_devices().await;

    while let Some(command) = inbox.recv().await {
        if engine.clone().obey(command).await {
            break;
        }
    }
    engine.state().is_over = true;
    // The others notice at once that this device is gone, instead of waiting for it.
    let _ = timeout(Duration::from_secs(1), engine.endpoint.close()).await;
}

async fn bind(me: &Me, reach: &Reach) -> Outcome<Endpoint> {
    let start = Instant::now();
    while LEAVING.load(Ordering::SeqCst) > 0 && start.elapsed() < TIME_TO_LEAVE {
        sleep(Duration::from_millis(30)).await;
    }
    let mut problem = None;
    for port in [PORT, 0] {
        let transport = QuicTransportConfig::builder()
            .keep_alive_interval(HEARTBEAT)
            .default_path_keep_alive_interval(HEARTBEAT)
            .max_idle_timeout(Some(SILENCE.try_into().expect("a short time")))
            .build();
        let builder = match reach {
            Reach::Nearby => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
            Reach::Anywhere => Endpoint::builder(presets::N0),
            Reach::Relay(relay) => {
                let relay = relay.parse().map_err(broken)?;
                Endpoint::builder(presets::N0).relay_mode(RelayMode::custom([relay]))
            }
        };
        let builder = builder
            .secret_key(SecretKey::from_bytes(&me.secret))
            .alpns(vec![SYNC.to_vec(), PAIR.to_vec()])
            .transport_config(transport)
            .clear_ip_transports()
            .bind_addr(SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)))
            .map_err(broken)?
            .bind_addr_with_opts(
                SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)),
                iroh::endpoint::BindOpts::default().set_is_required(false),
            )
            .map_err(broken)?;
        match builder.bind().await {
            Ok(endpoint) => return Ok(endpoint),
            Err(error) => problem = Some(broken(error)),
        }
    }
    Err(problem.expect("there was an attempt"))
}

impl Engine {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Runs a job on the store and waits for it.
    pub async fn store<R: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Store) -> Result<R, StoreError> + Send + 'static,
    ) -> Outcome<R> {
        let (reply, result) = oneshot::channel();
        self.home.run(Box::new(move |store| {
            let _ = reply.send(job(store));
        }));
        Ok(result.await.map_err(|_| Error::Ended)??)
    }

    pub fn limits(&self) -> copyard_core::settings::History {
        self.home.limits()
    }

    pub fn tell(&self, event: Event) {
        self.home.tell(event);
    }

    /// A receiver that wakes when there is something to tell the other devices.
    pub fn news(&self) -> watch::Receiver<u64> {
        self.news.subscribe()
    }

    pub fn has_news(&self) {
        self.news.send_modify(|count| *count += 1);
    }

    async fn obey(self: Arc<Self>, command: Command) -> bool {
        match command {
            Command::Changed => self.has_news(),
            Command::Look => self.look_again.notify_waiters(),
            Command::Add(is_adding) => self.add(is_adding),
            Command::UseTicket(text) => {
                tokio::spawn(async move {
                    let result = match Ticket::read(&text) {
                        Some(ticket) => pair::with_ticket(&self, ticket).await,
                        None => Err(AddError::NoTicket),
                    };
                    self.added(result).await;
                });
            }
            Command::Pick(key) => {
                if let Ok(id) = key.parse() {
                    tokio::spawn(async move {
                        let result = pair::with_number(&self, id).await;
                        self.added(result).await;
                    });
                }
            }
            Command::Confirm(is_same) => {
                let mut state = self.state();
                if let Some((asking, answer)) = state.adding.as_mut().and_then(|open| open.asking.as_mut()) {
                    asking.is_confirmed = is_same;
                    let _ = answer.try_send(is_same);
                }
                drop(state);
                self.publish();
            }
            Command::Rename(key, name) => {
                self.change_devices(move |store| store.rename_device(&key, &name)).await;
            }
            Command::Remove(key) => {
                self.change_devices(move |store| store.remove_device(&key)).await;
            }
            Command::Leave(done) => {
                let me = self.me.key();
                // From here on it does not matter what the others say about this device.
                self.state().is_over = true;
                if self.store(move |store| store.remove_device(&me)).await.is_ok() {
                    self.has_news();
                }
                // Those that are connected get the time to hear of it.
                sleep(Duration::from_millis(if self.state().links.is_empty() { 0 } else { 700 })).await;
                let _ = self.store(|store| store.stop_sync()).await;
                let _ = done.send(());
                return true;
            }
            Command::Stop => return true,
        }
        false
    }

    async fn change_devices(
        self: &Arc<Self>,
        change: impl FnOnce(&mut Store) -> Result<(), StoreError> + Send + 'static,
    ) {
        if let Err(error) = self.store(change).await {
            log::warn!("a device was not changed: {error}");
        }
        self.read_devices().await;
        self.has_news();
    }

    /// Reads the list of devices again and looks for the new ones.
    pub async fn read_devices(self: &Arc<Self>) {
        let devices = match self.store(|store| store.devices()).await {
            Ok(devices) => devices,
            Err(error) => {
                log::warn!("the devices cannot be read: {error}");
                return;
            }
        };
        let me = self.me.key();
        if devices.iter().any(|device| device.key == me && device.is_removed) {
            self.was_removed().await;
            return;
        }
        let mut looking = Vec::new();
        {
            let mut state = self.state();
            state.devices = devices;
            let others = state.devices.iter().filter(|device| device.key != me && !device.is_removed);
            let others: Vec<EndpointId> = others.filter_map(|device| device.key.parse().ok()).collect();
            state.links.retain(|id, link| {
                let is_known = others.contains(id);
                if !is_known {
                    let connection = link.connection.clone();
                    // It should hear first that it was taken away.
                    tokio::spawn(async move {
                        sleep(Duration::from_millis(500)).await;
                        connection.close(end::REMOVED.into(), b"removed");
                    });
                }
                is_known
            });
            state.wanted.retain(|id, _| others.contains(id));
            for id in others {
                if let Entry::Vacant(place) = state.wanted.entry(id) {
                    let found = place.insert(Arc::new(Notify::new()));
                    looking.push((id, found.clone()));
                }
            }
        }
        for (id, found) in looking {
            self.start_looking(id, found);
        }
        self.publish();
    }

    fn start_looking(self: &Arc<Self>, id: EndpointId, found: Arc<Notify>) {
        tokio::spawn(self.clone().look_for(id, found));
    }

    /// Another device took this one away.
    pub async fn was_removed(&self) {
        {
            let mut state = self.state();
            if state.is_over {
                return;
            }
            state.is_over = true;
            state.wanted.clear();
            for link in state.links.drain().map(|(_, link)| link) {
                link.connection.close(end::DONE.into(), b"");
            }
        }
        if let Err(error) = self.store(|store| store.stop_sync()).await {
            log::warn!("the other devices were not forgotten: {error}");
        }
        self.tell(Event::Removed);
    }

    /// The devices the user has connected, as others are told about them.
    pub async fn device_changes(&self) -> Outcome<Vec<DeviceChange>> {
        self.store(|store| store.device_changes()).await
    }

    pub fn device(&self, id: EndpointId) -> Option<Device> {
        let key = id.to_string();
        self.state().devices.iter().find(|device| device.key == key && !device.is_removed).cloned()
    }

    /// Where the other devices were reached last.
    pub fn known_places(&self) -> BTreeMap<String, Reached> {
        let me = self.me.key();
        let state = self.state();
        let others = state.devices.iter().filter(|device| device.key != me && !device.is_removed);
        let known = others.map(|device| (device.key.clone(), Reached::read(&device.places)));
        known.filter(|(_, reached)| !reached.places.is_empty()).collect()
    }

    /// Takes in where another device has reached the others, if that is newer, and tries it there.
    pub async fn learn_places(self: &Arc<Self>, known: BTreeMap<String, Reached>) -> Outcome<()> {
        let me = self.me.key();
        let devices = self.state().devices.clone();
        let newer: Vec<(i64, String, String)> = devices
            .iter()
            .filter(|device| device.key != me && !device.is_removed)
            .filter_map(|device| {
                let reached = known.get(&device.key)?;
                let is_newer = reached.at > Reached::read(&device.places).at;
                is_newer.then(|| (device.id, device.key.clone(), reached.write()))
            })
            .collect();
        if newer.is_empty() {
            return Ok(());
        }
        let places = newer.clone();
        self.store(move |store| {
            places.iter().try_for_each(|(device, _, places)| store.set_places(*device, places))
        })
        .await?;
        self.read_devices().await;
        let state = self.state();
        for id in newer.iter().filter_map(|(_, key, _)| key.parse::<EndpointId>().ok()) {
            if let Some(found) = state.wanted.get(&id) {
                found.notify_one();
            }
        }
        drop(state);
        self.has_news();
        Ok(())
    }

    fn was_taken_away(&self, id: EndpointId) -> bool {
        let key = id.to_string();
        self.state().devices.iter().any(|device| device.key == key && device.is_removed)
    }

    /// Where this device can be reached at the moment.
    pub fn places(&self) -> Vec<String> {
        places(&self.endpoint.addr())
    }

    // Connections.

    async fn accept(self: Arc<Self>) {
        while let Some(incoming) = self.endpoint.accept().await {
            let engine = self.clone();
            tokio::spawn(async move {
                let connection = match timeout(TIME_TO_CONNECT, incoming).await {
                    Ok(Ok(connection)) => connection,
                    _ => return,
                };
                let id = connection.remote_id();
                if connection.alpn() == PAIR {
                    let result = pair::answer(&engine, &connection).await;
                    if let Some(result) = result {
                        engine.added(result).await;
                    }
                } else if engine.device(id).is_some() {
                    engine.link(connection, false).await;
                } else if engine.was_taken_away(id) {
                    connection.close(end::REMOVED.into(), b"removed");
                } else {
                    connection.close(end::UNKNOWN.into(), b"unknown");
                }
            });
        }
    }

    /// Connects to a device again whenever it is away.
    async fn look_for(self: Arc<Self>, id: EndpointId, found: Arc<Notify>) {
        let mut wait = FIRST_WAIT;
        loop {
            let is_wanted = self.state().wanted.get(&id).is_some_and(|current| Arc::ptr_eq(current, &found));
            if !is_wanted || self.state().is_over {
                return;
            }
            if self.state().links.contains_key(&id) {
                found.notified().await;
                wait = FIRST_WAIT;
                continue;
            }
            match self.connect(id, SYNC).await {
                Ok(connection) => {
                    wait = FIRST_WAIT;
                    self.link(connection, true).await;
                    continue;
                }
                Err(error) => log::debug!("a device does not answer: {error}"),
            }
            tokio::select! {
                () = sleep(wait) => wait = (wait * 2).min(LAST_WAIT),
                () = found.notified() => wait = FIRST_WAIT,
                () = self.look_again.notified() => wait = FIRST_WAIT,
            }
        }
    }

    pub async fn connect(&self, id: EndpointId, language: &[u8]) -> Outcome<Connection> {
        let places = self.device(id).map(|device| device.places).unwrap_or_default();
        self.connect_to(address(id, &Reached::read(&places).places), language).await
    }

    pub async fn connect_to(&self, place: EndpointAddr, language: &[u8]) -> Outcome<Connection> {
        let connecting = self.endpoint.connect(place, language);
        timeout(TIME_TO_CONNECT, connecting).await.map_err(|_| Error::Late)?.map_err(broken)
    }

    /// Talks to a device until the connection ends.
    async fn link(self: &Arc<Self>, connection: Connection, is_mine: bool) {
        let id = connection.remote_id();
        if !self.take_link(&connection, is_mine) {
            connection.close(end::DOUBLE.into(), b"double");
            // The other connection is the one that counts.
            sleep(Duration::from_millis(200)).await;
            return;
        }
        self.publish();
        let result = link::talk(self, &connection, is_mine).await;
        if let Err(error) = &result {
            log::debug!("a connection ended: {error}");
        }
        let reason = connection.close_reason();
        connection.close(end::DONE.into(), b"");
        {
            let mut state = self.state();
            let is_current = state
                .links
                .get(&id)
                .is_some_and(|link| link.connection.stable_id() == connection.stable_id());
            if is_current {
                state.links.remove(&id);
            }
            if let Some(found) = state.wanted.get(&id) {
                found.notify_one();
            }
        }
        let places = self.device(id).map(|device| (device.id, device.places));
        if let Some((number, places)) = places {
            let _ = self.store(move |store| store.set_seen(number, time::now(), &places)).await;
        }
        if was_ended_with(reason.as_ref(), end::REMOVED) {
            self.was_removed().await;
        } else {
            self.read_devices().await;
        }
    }

    /// Of two connections between the same devices, both sides have to keep the same one. That
    /// is the one the device with the smaller key made, unless the other one is a dead one.
    fn take_link(&self, connection: &Connection, is_mine: bool) -> bool {
        let id = connection.remote_id();
        let mut state = self.state();
        if state.is_over {
            return false;
        }
        if let Some(old) = state.links.get(&id) {
            let prefers_mine = self.endpoint.id() < id;
            let is_better = old.is_mine == is_mine
                || is_mine == prefers_mine
                || old.since.elapsed() > SETTLED
                || old.connection.close_reason().is_some();
            if !is_better {
                return false;
            }
            old.connection.close(end::DOUBLE.into(), b"double");
        }
        let link = Link { connection: connection.clone(), is_mine, since: Instant::now(), coming: 0 };
        state.links.insert(id, link);
        true
    }

    pub fn set_coming(&self, id: EndpointId, coming: usize) {
        if let Some(link) = self.state().links.get_mut(&id) {
            link.coming = coming;
        }
        self.publish();
    }

    // Adding a device.

    fn add(&self, is_adding: bool) {
        {
            let mut state = self.state();
            let is_open = state.adding.is_some();
            if is_adding && !is_open {
                let ticket = Ticket::new(self.endpoint.addr());
                state.adding = Some(Open { ticket, asking: None, result: None });
            } else if !is_adding {
                state.adding = None;
                state.nearby.clear();
            }
        }
        // The name is only told in the network while the user adds a device.
        let sign = Nearby { key: String::new(), name: self.me.name.clone(), system: self.me.system.clone() };
        let sign = is_adding.then(|| sign_of(&sign)).flatten();
        self.endpoint.set_user_data_for_address_lookup(sign);
        self.publish();
    }

    /// The ticket that is shown, if the user is adding a device.
    pub fn open_ticket(&self) -> Option<Ticket> {
        self.state().adding.as_ref().map(|open| open.ticket.clone())
    }

    /// Shows a number that has to be the same on both devices, and gives what the user says.
    pub fn ask(&self, asking: Asking) -> Option<mpsc::Receiver<bool>> {
        let (answer, answers) = mpsc::channel(1);
        {
            let mut state = self.state();
            let open = state.adding.as_mut()?;
            if open.asking.is_some() {
                return None;
            }
            open.asking = Some((asking, answer));
            open.result = None;
        }
        self.publish();
        Some(answers)
    }

    async fn added(self: &Arc<Self>, result: Result<Vec<DeviceChange>, AddError>) {
        let result = match result {
            Ok(devices) => self.join(devices).await,
            Err(error) => Err(error),
        };
        {
            let mut state = self.state();
            if let Some(open) = state.adding.as_mut() {
                open.asking = None;
                open.result = Some(result);
                // A ticket is good for one device.
                open.ticket = Ticket::new(self.endpoint.addr());
            }
        }
        self.publish();
    }

    /// The other device comes first in `devices`. Gives its name.
    async fn join(self: &Arc<Self>, devices: Vec<DeviceChange>) -> Result<String, AddError> {
        let me = self.me.clone();
        let Some(other) = devices.first().cloned() else { return Err(AddError::Refused) };
        let name = other.name.clone();
        let joined = self.store(move |store| {
            let is_first = !store.is_syncing()?;
            store.start_sync(&me.key(), &me.name, &me.system, time::now())?;
            store.apply_devices(&devices)?;
            // Later than everything that was said about them, such as that they were removed.
            store.add_device(&other.key, &other.name, &other.system)?;
            store.keep_device(&me.key())?;
            Ok(is_first)
        });
        match joined.await {
            Ok(is_first) => {
                if is_first {
                    self.tell(Event::Joined);
                }
                self.read_devices().await;
                self.has_news();
                Ok(name)
            }
            Err(error) => {
                log::warn!("a device was not added: {error}");
                Err(AddError::Unreachable)
            }
        }
    }

    /// Listens to what other devices in the same network say about themselves.
    async fn watch_network(self: Arc<Self>, network: MdnsAddressLookup) {
        let mut events = network.subscribe().await;
        while let Some(event) = next(&mut events).await {
            match event {
                DiscoveryEvent::Discovered { endpoint_info, .. } => {
                    let id = endpoint_info.endpoint_id;
                    let sign = endpoint_info.user_data().and_then(|data| read_sign(data.as_ref()));
                    let mut state = self.state();
                    if let Some(found) = state.wanted.get(&id) {
                        found.notify_one();
                    }
                    let before = state.nearby.len();
                    let is_new = match sign {
                        Some((name, system)) => {
                            let nearby = Nearby { key: id.to_string(), name, system };
                            state.nearby.insert(id, nearby.clone()) != Some(nearby)
                        }
                        None => state.nearby.remove(&id).is_some(),
                    };
                    let is_shown = state.adding.is_some() && (is_new || before != state.nearby.len());
                    drop(state);
                    if is_shown {
                        self.publish();
                    }
                }
                DiscoveryEvent::Expired { endpoint_id } => {
                    let was_shown = self.state().nearby.remove(&endpoint_id).is_some();
                    if was_shown {
                        self.publish();
                    }
                }
                _ => {}
            }
        }
    }

    /// Tells the app what is going on, if that is different from the last time.
    pub fn publish(&self) {
        let me = self.me.key();
        let mut state = self.state();
        let devices = state.devices.iter().filter(|device| device.key != me && !device.is_removed);
        let devices = devices.map(|device| {
            let link = device.key.parse().ok().and_then(|id: EndpointId| state.links.get(&id));
            DeviceStatus {
                key: device.key.clone(),
                name: device.name.clone(),
                system: device.system.clone(),
                is_connected: link.is_some(),
                seen_at: device.seen_at,
                coming: link.map_or(0, |link| link.coming),
            }
        });
        let adding = state.adding.as_ref().map(|open| {
            let known =
                |key: &str| state.devices.iter().any(|device| device.key == key && !device.is_removed);
            let mut nearby: Vec<Nearby> =
                state.nearby.values().filter(|nearby| !known(&nearby.key)).cloned().collect();
            nearby.sort_by(|a, b| (&a.name, &a.key).cmp(&(&b.name, &b.key)));
            Adding {
                ticket: open.ticket.write(),
                nearby,
                asking: open.asking.as_ref().map(|(asking, _)| asking.clone()),
                result: open.result.clone(),
            }
        });
        let status = Status { devices: devices.collect(), adding, problem: state.problem.clone() };
        if state.told.as_ref() != Some(&status) {
            state.told = Some(status.clone());
            drop(state);
            self.tell(Event::Status(status));
        }
    }
}

pub(crate) fn places(address: &EndpointAddr) -> Vec<String> {
    let relays = address.relay_urls().map(|relay| relay.to_string());
    address.ip_addrs().map(|place| place.to_string()).chain(relays).collect()
}

fn address(id: EndpointId, places: &[String]) -> EndpointAddr {
    let places = places.iter().filter_map(|place| match place.parse() {
        Ok(place) => Some(TransportAddr::Ip(place)),
        Err(_) => place.parse().ok().map(TransportAddr::Relay),
    });
    EndpointAddr::from_parts(id, places)
}

fn was_ended_with(reason: Option<&iroh::endpoint::ConnectionError>, code: u32) -> bool {
    use iroh::endpoint::ConnectionError::ApplicationClosed;
    matches!(reason, Some(ApplicationClosed(close)) if close.error_code == VarInt::from_u32(code))
}

/// What a device says in the network while it adds another one.
fn sign_of(device: &Nearby) -> Option<iroh::address_lookup::UserData> {
    let name: String = device.name.chars().take(40).collect();
    format!("copyard:{}:{name}", device.system).try_into().ok()
}

fn read_sign(sign: &str) -> Option<(String, String)> {
    let (system, name) = sign.strip_prefix("copyard:")?.split_once(':')?;
    Some((name.to_owned(), system.to_owned()))
}

async fn next<S: futures_core::Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}
