//! Copyard, a fast clipboard manager.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod clip;
mod failure;
mod feed;
mod floating;
mod groups;
mod island;
mod logging;
mod main_menu;
mod model;
mod panel;
mod phrase;
mod request;
mod settings;
mod shell;
mod shot;
#[cfg(feature = "snapshots")]
mod snapshot;
mod terminal;
#[cfg(all(test, feature = "snapshots"))]
mod testing;
mod theme;
mod ui;
mod welcome;

use std::{error::Error, path::Path, time::Duration};

use copyard_core::{
    Store, StoreError, exchange, lang,
    message::Message,
    settings::{PATIENCE, SettingsFile},
};
use copyard_platform::{
    dirs, foreground,
    instance::{self, Instance},
    language, window,
};
use futures::channel::mpsc;
use gpui::{App, AppContext, Application, QuitMode, WindowingRequest};

use model::{
    Model, damaged,
    lent::{self, Lent},
    worker::Worker,
};
use request::{Order, UnknownOrder};
use shell::{Signal, Start};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // Nothing else runs yet.
    unsafe { dirs::follow(&arguments) };
    #[cfg(feature = "snapshots")]
    if let Some(position) = arguments.iter().position(|argument| argument == "--snapshots") {
        let dir = arguments.get(position + 1).cloned().unwrap_or_else(|| "snapshots".into());
        let only = arguments.get(position + 2).cloned();
        application().run(move |cx: &mut App| {
            cx.set_quit_mode(QuitMode::Explicit);
            // English, unless the pictures are to show how a translation fits.
            lang::choose(&std::env::var("COPYARD_LANGUAGE").unwrap_or_default(), &[]);
            start_interface(cx);
            snapshot::run(dir.into(), only, cx);
        });
        return;
    }
    if let Some(code) = terminal::run(&arguments) {
        std::process::exit(code);
    }
    let has = |name: &str| arguments.iter().any(|argument| argument == name);
    let order = arguments.iter().find(|argument| !argument.starts_with('-')).map(String::as_str);
    let order = match order.map(str::parse) {
        Some(Ok(order)) => order,
        Some(Err(UnknownOrder)) => {
            eprintln!("Copyard knows these words: {}", Order::words().join(", "));
            std::process::exit(2);
        }
        None => Order::Open,
    };
    // Until the settings are read, and for good when they cannot be.
    lang::choose("", &language::preferred());
    let data = dirs::data();
    if let Err(error) = std::fs::create_dir_all(&data) {
        eprintln!("{} cannot be used: {error}", data.display());
        failure::show(&failure::explain(&StoreError::from(error), &data));
        std::process::exit(1);
    }

    let (signals, receiver) = mpsc::unbounded();
    let sender = signals.clone();
    let instance = Instance::acquire(order.word(), move |message| {
        let _ = sender.unbounded_send(match Message::parse(&message) {
            Some(message) => Signal::Message(message),
            None => Signal::Order(message.parse().unwrap_or(Order::Open)),
        });
    });
    let Some(instance) = instance.filter(|_| !order.ends_something()) else {
        // Another Copyard is running and does it now. Whoever replaces or removes the program,
        // such as the installer, has to know when it is gone.
        let is_done = order != Order::Quit || instance::wait_for_end(Duration::from_secs(10));
        std::process::exit(i32::from(!is_done));
    };

    logging::start(&data);
    log::debug!("start: this is the only Copyard");
    if let Err(error) = window::check_session() {
        eprintln!("{error}");
        failure::show(&error.to_string());
        std::process::exit(1);
    }
    let order = (!has("--background")).then_some(order);
    let opened_again = signals.clone();
    // The installer of a newer version says so when Copyard started it.
    let is_updated = has("--updated");
    application().run(move |cx: &mut App| {
        cx.set_quit_mode(QuitMode::Explicit);
        log::debug!("start: the interface runs");
        start_interface(cx);
        // Opened from the Finder, a Mac app does not start twice. The one that is running hears of it.
        instance::on_opened_again(move || {
            let _ = opened_again.unbounded_send(Signal::Order(Order::Open));
        });
        match open_model(&data, cx) {
            Ok(model) => {
                log::debug!("start: the history is open");
                let signals = (signals, receiver);
                shell::start(Start { model, instance, signals, order, is_updated }, cx);
            }
            Err(error) => {
                log::error!("Copyard cannot start: {error}");
                failure::end(&*error, &shell::clips_dir(), cx);
            }
        }
    });
}

/// On a Mac, Copyard lives in the menu bar. GPUI would give it a place in the Dock as well, whatever
/// `Info.plist` says, and no window of such an app can lie over another app that fills the screen.
fn application() -> Application {
    let application = gpui_platform::application().with_assets(ui::icon::Assets);
    if cfg!(target_os = "macos") {
        // There it only means to stay out of the Dock. Elsewhere there would be no windows.
        application.with_windowing(WindowingRequest::Headless)
    } else {
        application
    }
}

/// Sets up everything views rely on. Our key bindings come last, so they win over the ones
/// of the text fields.
fn start_interface(cx: &mut App) {
    gpui_base::init(cx);
    ui::load_fonts(cx);
    ui::menu::bind_keys(cx);
    ui::form::bind_keys(cx);
    panel::keys::bind_keys(cx);
    settings::bind_keys(cx);
    shot::bind_keys(cx);
    if cfg!(target_os = "macos") {
        main_menu::set_up(cx);
    }
}

fn open_model(data: &Path, cx: &mut App) -> Result<gpui::Entity<Model>, Box<dyn Error>> {
    let (settings_file, settings) = SettingsFile::open(data.join("settings.json"), PATIENCE);
    lang::choose(&settings.general.language, &language::preferred());
    let clips = shell::clips_dir();
    let store = damaged::open_store(&clips)?;
    let reader = Store::open_reader(&clips)?;
    let lent = Lent::new(lent::folder());
    let (worker, events) = Worker::start(store, settings.clone(), lent, foreground::app_icon)?;
    cx.background_spawn(async { exchange::remove_leftovers() }).detach();
    Ok(cx.new(|cx| {
        let folder = Some(data.to_owned());
        let mut model = Model::new(settings, Some(settings_file), folder, reader, worker, events, cx);
        model.set_damaged(damaged::unseen(&clips));
        model
    }))
}
