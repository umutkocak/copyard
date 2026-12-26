//! The screens of an X server, and what can be seen on them.

use x11rb::{
    connection::Connection,
    cookie::Cookie,
    errors::ReplyError,
    image::{ColorComponent, Image, PixelLayout},
    protocol::{
        randr::ConnectionExt as _,
        xproto::{
            Atom, AtomEnum, ConnectionExt as _, GetGeometryReply, GetImageReply, GetPropertyReply,
            GetWindowAttributesReply, ImageFormat, ImageOrder, MapState, TranslateCoordinatesReply, Visualid,
            Window, WindowClass,
        },
    },
    rust_connection::RustConnection,
};

use super::{Display, failed};
use crate::{Result, linux::session, screen::AppWindow, window::Frame};

/// Smaller windows are helpers of an app that nobody wants a picture of.
const SMALLEST: i32 = 24;
/// The desktop of a window that is on all of them.
const EVERY_DESKTOP: u32 = u32::MAX;
/// More of them than anybody has open, in units of four bytes.
const MAX_WINDOWS: u32 = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub frame: Frame,
    pub is_main: bool,
}

/// Every screen once, also when two of them show the same.
pub fn monitors(display: &Display) -> std::result::Result<Vec<Monitor>, ReplyError> {
    let mut monitors: Vec<Monitor> = Vec::new();
    for monitor in display.conn.randr_get_monitors(display.root, true)?.reply()?.monitors {
        let frame = Frame {
            x: monitor.x.into(),
            y: monitor.y.into(),
            width: monitor.width.into(),
            height: monitor.height.into(),
        };
        if !monitors.iter().any(|other| other.frame == frame) {
            monitors.push(Monitor { frame, is_main: monitor.primary });
        }
    }
    Ok(monitors)
}

/// XWayland only hears of the pointer while it is over the window of an X11 app.
pub fn pointer(display: &Display) -> std::result::Result<Option<(i32, i32)>, ReplyError> {
    let pointer = display.conn.query_pointer(display.root)?.reply()?;
    let is_known = !session::is_wayland() || pointer.child != x11rb::NONE;
    Ok(is_known.then(|| (pointer.root_x.into(), pointer.root_y.into())))
}

/// What can be seen in a part of the screens: blue, green, red and 255 for every pixel.
pub fn picture(display: &Display, part: Frame) -> Result<Vec<u8>> {
    let conn = &display.conn;
    let (width, height) = (part.width as u16, part.height as u16);
    // The root window holds what the user sees, also where a compositor draws it.
    let asked = conn.get_image(
        ImageFormat::Z_PIXMAP,
        display.root,
        part.x as i16,
        part.y as i16,
        width,
        height,
        u32::MAX,
    );
    let answer = asked.map_err(failed)?.reply().map_err(failed)?;
    let mut pixels = pixels(conn, answer, width, height)?;
    pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel[3] = 255);
    Ok(pixels)
}

/// Nearly every server already has the colours in the order that is needed. Some remote ones have
/// 16 bits for a pixel, and some screens 10 bits for a colour.
fn pixels(conn: &RustConnection, answer: GetImageReply, width: u16, height: u16) -> Result<Vec<u8>> {
    let setup = conn.setup();
    let part = |shift| ColorComponent::new(8, shift).map_err(failed);
    let wanted = PixelLayout::new(part(16)?, part(8)?, part(0)?);
    let given = layout(conn, answer.visual)?;
    let has_four_bytes = answer.data.len() == usize::from(width) * usize::from(height) * 4;
    if given == wanted && has_four_bytes && setup.image_byte_order == ImageOrder::LSB_FIRST {
        return Ok(answer.data);
    }
    let image = Image::get_from_reply(setup, width, height, answer).map_err(failed)?;
    let mut pixels = Vec::with_capacity(usize::from(width) * usize::from(height) * 4);
    for y in 0..height {
        for x in 0..width {
            pixels.extend(wanted.encode(given.decode(image.get_pixel(x, y))).to_le_bytes());
        }
    }
    Ok(pixels)
}

/// Which bits of a pixel are which colour.
fn layout(conn: &RustConnection, visual: Visualid) -> Result<PixelLayout> {
    let depths = conn.setup().roots.iter().flat_map(|root| &root.allowed_depths);
    let visual = depths.flat_map(|depth| &depth.visuals).find(|known| known.visual_id == visual);
    let visual = visual.ok_or_else(|| failed("a picture with unknown colours"))?;
    PixelLayout::from_visual_type(*visual).map_err(failed)
}

/// The windows of apps that can be seen, from front to back.
pub fn windows(display: &Display) -> std::result::Result<Vec<AppWindow>, ReplyError> {
    let Display { conn, root, atoms, .. } = display;
    let ask = |name, kind, count| conn.get_property(false, *root, name, kind, 0, count);
    let desktop = ask(atoms._NET_CURRENT_DESKTOP, AtomEnum::CARDINAL, 1)?;
    let stacked = ask(atoms._NET_CLIENT_LIST_STACKING, AtomEnum::WINDOW, MAX_WINDOWS)?;
    let desktop = numbers(&desktop.reply()?).first().copied();
    let mut stacked = numbers(&stacked.reply()?);
    if stacked.is_empty() {
        // Without a window manager all windows lie right on the root window.
        stacked = conn.query_tree(*root)?.reply()?.children;
    }
    // All questions first and then all answers, so that many windows take no longer than one.
    let asked = stacked.into_iter().rev().map(|window| Asked::about(window, display));
    let asked = asked.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(asked.into_iter().filter_map(|asked| asked.answer(display, desktop)).collect())
}

type Answer<'a, T> = Cookie<'a, RustConnection, T>;

/// What has to be known about a window, on its way.
struct Asked<'a> {
    window: Window,
    attributes: Answer<'a, GetWindowAttributesReply>,
    size: Answer<'a, GetGeometryReply>,
    corner: Answer<'a, TranslateCoordinatesReply>,
    desktop: Answer<'a, GetPropertyReply>,
    kinds: Answer<'a, GetPropertyReply>,
    states: Answer<'a, GetPropertyReply>,
    border: Answer<'a, GetPropertyReply>,
    shadow: Answer<'a, GetPropertyReply>,
}

impl<'a> Asked<'a> {
    fn about(window: Window, display: &'a Display) -> std::result::Result<Asked<'a>, ReplyError> {
        let Display { conn, root, atoms, .. } = display;
        let ask = |name: Atom, kind: AtomEnum| conn.get_property(false, window, name, kind, 0, 32);
        Ok(Asked {
            window,
            attributes: conn.get_window_attributes(window)?,
            size: conn.get_geometry(window)?,
            corner: conn.translate_coordinates(window, *root, 0, 0)?,
            desktop: ask(atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL)?,
            kinds: ask(atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM)?,
            states: ask(atoms._NET_WM_STATE, AtomEnum::ATOM)?,
            border: ask(atoms._NET_FRAME_EXTENTS, AtomEnum::CARDINAL)?,
            shadow: ask(atoms._GTK_FRAME_EXTENTS, AtomEnum::CARDINAL)?,
        })
    }

    /// `None` when the user would not say that this is a window in the picture, or when it was
    /// closed meanwhile.
    fn answer(self, display: &Display, current: Option<u32>) -> Option<AppWindow> {
        let atoms = &display.atoms;
        let numbers = |answer: Answer<'_, GetPropertyReply>| answer.reply().map(|reply| numbers(&reply)).ok();
        let (attributes, size, corner) =
            (self.attributes.reply().ok()?, self.size.reply().ok()?, self.corner.reply().ok()?);
        let desktop = numbers(self.desktop)?.first().copied();
        let is_here = current.is_none()
            || desktop.is_none_or(|desktop| desktop == EVERY_DESKTOP || Some(desktop) == current);
        let is_seen = attributes.map_state == MapState::VIEWABLE
            && attributes.class == WindowClass::INPUT_OUTPUT
            && !numbers(self.states)?.contains(&atoms._NET_WM_STATE_HIDDEN);
        let is_desktop = numbers(self.kinds)?.contains(&atoms._NET_WM_WINDOW_TYPE_DESKTOP);
        if !is_here || !is_seen || is_desktop {
            return None;
        }
        let inside = Frame {
            x: corner.dst_x.into(),
            y: corner.dst_y.into(),
            width: size.width.into(),
            height: size.height.into(),
        };
        let frame = visible_frame(inside, &numbers(self.border)?, &numbers(self.shadow)?);
        let is_large = frame.width >= SMALLEST && frame.height >= SMALLEST;
        is_large.then_some(AppWindow { frame, id: self.window as isize })
    }
}

/// The window manager draws a title and a border around some windows. Others draw both themselves,
/// with a shadow inside the window. Both lists are: left, right, top, bottom.
fn visible_frame(inside: Frame, border: &[u32], shadow: &[u32]) -> Frame {
    let sides = |list: &[u32]| <[u32; 4]>::try_from(list).unwrap_or_default().map(|side| side as i32);
    let (border, shadow) = (sides(border), sides(shadow));
    let [left, right, top, bottom] = [0, 1, 2, 3].map(|side| border[side] - shadow[side]);
    Frame {
        x: inside.x - left,
        y: inside.y - top,
        width: inside.width + left + right,
        height: inside.height + top + bottom,
    }
}

fn numbers(reply: &GetPropertyReply) -> Vec<u32> {
    reply.value32().map(Iterator::collect).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const INSIDE: Frame = Frame { x: 100, y: 200, width: 640, height: 480 };

    #[test]
    fn a_title_belongs_to_the_window() {
        let frame = visible_frame(INSIDE, &[2, 2, 24, 2], &[]);
        assert_eq!(frame, Frame { x: 98, y: 176, width: 644, height: 506 });
    }

    #[test]
    fn a_shadow_that_an_app_draws_itself_does_not() {
        let frame = visible_frame(INSIDE, &[0, 0, 0, 0], &[26, 26, 23, 29]);
        assert_eq!(frame, Frame { x: 126, y: 223, width: 588, height: 428 });
    }

    #[test]
    fn a_window_without_either_is_what_it_is() {
        assert_eq!(visible_frame(INSIDE, &[], &[7]), INSIDE);
    }
}
