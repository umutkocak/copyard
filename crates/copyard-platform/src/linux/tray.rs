//! The tray icon, a StatusNotifierItem on D-Bus.

use std::{
    sync::{OnceLock, mpsc},
    thread,
};

use image::RgbaImage;
use ksni::{
    Icon, MenuItem as Line, ToolTip,
    blocking::{Handle, TrayMethods},
    menu::{CheckmarkItem, StandardItem},
};

use super::{APP_ID, svg};
use crate::{
    Error, Result,
    tray::{self, MenuItem, TrayEvent, TrayState},
};

/// Panels pick the size that suits them.
const SIZES: [u32; 4] = [22, 32, 44, 64];
const DRAWING: &[u8] = include_bytes!("../../../copyard/assets/app/copyard-small.svg");

pub struct Tray {
    item: Handle<Item>,
}

struct Item {
    state: TrayState,
    events: mpsc::Sender<TrayEvent>,
}

impl Tray {
    pub fn new(state: TrayState, on_event: impl Fn(TrayEvent) + Send + 'static) -> Result<Tray> {
        // The thread of the icon has to stay free: an event may well change the icon.
        let (events, chosen) = mpsc::channel();
        thread::Builder::new()
            .name("copyard-tray".to_owned())
            .spawn(move || chosen.iter().for_each(on_event))
            .map_err(|error| Error::System(error.to_string()))?;
        // At login Copyard may be there before the panel is.
        let item = Item { state, events }.assume_sni_available(true).spawn();
        let item =
            item.map_err(|error| Error::System(format!("the tray icon could not be shown: {error}")))?;
        Ok(Tray { item })
    }

    pub fn update(&self, state: TrayState) {
        self.item.update(|item| item.state = state);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.item.shutdown();
    }
}

impl Item {
    fn choose(&self, event: TrayEvent) {
        // Without a receiver the app is about to quit.
        let _ = self.events.send(event);
    }
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        APP_ID.to_owned()
    }

    fn title(&self) -> String {
        "Copyard".to_owned()
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        self.choose(TrayEvent::Open);
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        icons(self.state.paused)
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip { title: tray::tooltip(&self.state), ..ToolTip::default() }
    }

    fn menu(&self) -> Vec<Line<Item>> {
        let mut lines = Vec::new();
        for item in tray::menu(&self.state) {
            if item.starts_section {
                lines.push(Line::Separator);
            }
            lines.push(line(&item));
        }
        lines
    }
}

fn line(item: &MenuItem) -> Line<Item> {
    let MenuItem { event, label, shortcut, checked, .. } = *item;
    match event {
        TrayEvent::ToggleStack | TrayEvent::TogglePause => Line::Checkmark(CheckmarkItem {
            label: label.to_owned(),
            checked,
            activate: Box::new(move |item, _| item.choose(event)),
            ..CheckmarkItem::default()
        }),
        _ => Line::Standard(StandardItem {
            label: label.to_owned(),
            shortcut: menu_shortcut(shortcut),
            activate: Box::new(move |item, _| item.choose(event)),
            ..StandardItem::default()
        }),
    }
}

/// `Ctrl+Shift+V` the way the menu protocol writes it.
fn menu_shortcut(shortcut: &str) -> Vec<Vec<String>> {
    if shortcut.is_empty() {
        return Vec::new();
    }
    let keys = shortcut.split('+').map(|key| if key == "Ctrl" { "Control" } else { key });
    vec![keys.map(str::to_owned).collect()]
}

/// The icon in all sizes, faded while recording is paused.
fn icons(paused: bool) -> Vec<Icon> {
    static PICTURES: OnceLock<Vec<RgbaImage>> = OnceLock::new();
    let pictures =
        PICTURES.get_or_init(|| SIZES.into_iter().filter_map(|size| svg::draw(DRAWING, size)).collect());
    pictures.iter().map(|picture| pixmap(picture, paused)).collect()
}

fn pixmap(picture: &RgbaImage, faded: bool) -> Icon {
    let data = picture.pixels().flat_map(|pixel| {
        let [red, green, blue, alpha] = pixel.0;
        [if faded { alpha / 2 } else { alpha }, red, green, blue]
    });
    Icon { width: picture.width() as i32, height: picture.height() as i32, data: data.collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_of_the_menu_protocol() {
        assert_eq!(menu_shortcut("Ctrl+Shift+V"), [["Control", "Shift", "V"]]);
        assert!(menu_shortcut("").is_empty());
    }

    #[test]
    fn there_is_an_icon_in_every_size() {
        let (bright, faded) = (icons(false), icons(true));
        assert_eq!(bright.len(), SIZES.len());
        for ((bright, faded), size) in bright.iter().zip(&faded).zip(SIZES) {
            assert_eq!(bright.data.len(), (size * size * 4) as usize);
            let middle = bright.data.len() / 2 + 2 * size as usize;
            assert!(bright.data[middle] > faded.data[middle]);
        }
    }
}
