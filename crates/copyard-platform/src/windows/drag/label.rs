//! What hangs at the pointer while clips are dragged through other programs: a patch of denim
//! with a few words on it, or a small picture. It has a window of its own, because the picture
//! that Windows can show by itself disappears over every program that does not ask for it.

use std::{ptr, slice};

use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, POINT, RECT, SIZE},
        Graphics::{
            Direct2D::{
                Common::{
                    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
                },
                D2D1_BITMAP_BRUSH_PROPERTIES, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
                D2D1_BRUSH_PROPERTIES, D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_CUSTOM,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_EXTEND_MODE_CLAMP,
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
                D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
                ID2D1SolidColorBrush,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_METRICS,
                DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWriteCreateFactory, IDWriteFactory,
                IDWriteFontCollection, IDWriteTextLayout,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{
                AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
                CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush,
                HBITMAP, HDC, SelectObject,
            },
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
            SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{BOOL, PCWSTR, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

use super::pointer;
use crate::drag::{Label, Picture};

// All sizes are logical pixels.

/// Around the patch, for its shadow.
const ROOM: f32 = 24.;
/// From the pointer to the corner of the patch.
const GRIP: (f32, f32) = (14., 18.);
const TEXT_SIZE: f32 = 12.5;
const WIDEST_TEXT: f32 = 214.;
/// Three lines.
const HIGHEST_TEXT: f32 = 52.;
const PADDING: (f32, f32) = (14., 11.);
const LARGEST_PICTURE: (f32, f32) = (208., 148.);
const SMALLEST_PICTURE: f32 = 24.;
const RADIUS: f32 = 9.;
/// The seam runs this far inside the edge.
const SEAM: f32 = 3.75;
/// Paper around a picture.
const PAPER: f32 = 3.;
const BADGE: f32 = 10.;
/// How far the patches behind the first one look out.
const BEHIND: f32 = 4.;

const FONTS: [PCWSTR; 2] = [w!("Segoe UI Variable Text"), w!("Segoe UI")];

pub struct Card {
    window: HWND,
    /// From the pointer to the corner of the window, in physical pixels.
    grip: (i32, i32),
}

impl Card {
    pub fn show(label: &Label) -> Result<Card> {
        let canvas = draw(label)?;
        let styles = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let window = unsafe {
            CreateWindowExW(styles, w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)?
        };
        let physical = |logical: f32| (logical * label.scale).round() as i32;
        let card = Card { window, grip: (physical(GRIP.0 - ROOM), physical(GRIP.1 - ROOM)) };
        let place = card.place(pointer());
        let size = SIZE { cx: canvas.width, cy: canvas.height };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                window,
                None,
                Some(&place),
                Some(&size),
                Some(canvas.context),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )?;
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        }
        Ok(card)
    }

    pub fn follow(&self, pointer: POINT) {
        let POINT { x, y } = self.place(pointer);
        let flags = SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, 0, 0, flags) };
    }

    fn place(&self, pointer: POINT) -> POINT {
        POINT { x: pointer.x + self.grip.0, y: pointer.y + self.grip.1 }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// A bitmap that both Direct2D and we can draw into. Its colours are multiplied with alpha.
struct Canvas {
    context: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Result<Canvas> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative: the first row is the top one.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = ptr::null_mut();
        unsafe {
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let context = CreateCompatibleDC(None);
            SelectObject(context, bitmap.into());
            Ok(Canvas { context, bitmap, bits: bits.cast(), width, height })
        }
    }

    fn pixels(&mut self) -> &mut [u8] {
        unsafe {
            let _ = GdiFlush();
            slice::from_raw_parts_mut(self.bits, (self.width * self.height * 4) as usize)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.context);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

/// Something with round corners, in logical pixels.
#[derive(Clone, Copy)]
struct Patch {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
}

impl Patch {
    fn inside(self, by: f32) -> Patch {
        Patch {
            x: self.x + by,
            y: self.y + by,
            width: self.width - 2. * by,
            height: self.height - 2. * by,
            radius: (self.radius - by).max(0.),
        }
    }

    fn shifted(self, by: f32) -> Patch {
        Patch { x: self.x + by, y: self.y + by, ..self }
    }

    fn outline(self) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: self.x,
                top: self.y,
                right: self.x + self.width,
                bottom: self.y + self.height,
            },
            radiusX: self.radius,
            radiusY: self.radius,
        }
    }

    /// How far a point is outside. Negative inside.
    fn distance(self, x: f32, y: f32) -> f32 {
        let (half_width, half_height) = (self.width / 2., self.height / 2.);
        let across = (x - self.x - half_width).abs() - half_width + self.radius;
        let down = (y - self.y - half_height).abs() - half_height + self.radius;
        across.max(0.).hypot(down.max(0.)) + across.max(down).min(0.) - self.radius
    }
}

fn draw(label: &Label) -> Result<Canvas> {
    let words = Words::new()?;
    let text = words.layout(&label.text, TEXT_SIZE, DWRITE_FONT_WEIGHT_MEDIUM)?;
    let size = match &label.picture {
        Some(picture) => {
            let (width, height) = fit(picture);
            (width + 2. * PAPER, height + 2. * PAPER)
        }
        None => {
            let (width, height) = extent(&text)?;
            (width + 2. * PADDING.0, height + 2. * PADDING.1)
        }
    };
    let patch = Patch { x: ROOM, y: ROOM, width: size.0.ceil(), height: size.1.ceil(), radius: RADIUS };
    let behind = if label.count > 1 { BEHIND } else { 0. };
    let physical = |logical: f32| (logical * label.scale).ceil() as i32;
    let mut canvas =
        Canvas::new(physical(patch.width + behind + 2. * ROOM), physical(patch.height + behind + 2. * ROOM))?;
    let brushes = Brushes::new(&canvas, label)?;
    unsafe { brushes.target.BeginDraw() };
    if label.count > 1 {
        brushes.fill(patch.shifted(BEHIND), &brushes.behind);
    }
    match &label.picture {
        Some(picture) => brushes.picture(picture, patch)?,
        None => {
            brushes.fill(patch, &brushes.ground);
            brushes.seam(patch.inside(SEAM))?;
            let corner = Vector2 { X: patch.x + PADDING.0, Y: patch.y + PADDING.1 };
            brushes.text(corner, &text, &brushes.ink);
        }
    }
    if label.count > 1 {
        let count = label.count.to_string();
        let count = words.layout(&count, 11., DWRITE_FONT_WEIGHT_BOLD)?;
        brushes.badge(patch, &count)?;
    }
    unsafe { brushes.target.EndDraw(None, None)? };
    let (width, scale) = (canvas.width as usize, label.scale);
    add_shadow(canvas.pixels(), width, scale, patch);
    Ok(canvas)
}

/// The size to show a picture in: as it is, unless it is too large.
fn fit(picture: &Picture) -> (f32, f32) {
    let (width, height) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
    let by = (LARGEST_PICTURE.0 / width).min(LARGEST_PICTURE.1 / height).min(1.);
    ((width * by).max(SMALLEST_PICTURE).round(), (height * by).max(SMALLEST_PICTURE).round())
}

/// Puts a soft shadow below what is drawn already.
fn add_shadow(pixels: &mut [u8], width: usize, scale: f32, patch: Patch) {
    const DOWN: f32 = 6.;
    const SOFTNESS: f32 = 15.;
    const STRENGTH: f32 = 0.34;
    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if pixel[3] == 255 {
            continue;
        }
        let x = ((index % width) as f32 + 0.5) / scale;
        let y = ((index / width) as f32 + 0.5) / scale - DOWN;
        let far = (patch.distance(x, y) / SOFTNESS).clamp(-1., 1.);
        let near = (1. - far) / 2.;
        let shadow = STRENGTH * near * near * (3. - 2. * near);
        let covered = f32::from(pixel[3]) / 255.;
        pixel[3] = ((covered + shadow * (1. - covered)) * 255.).round() as u8;
    }
}

struct Words {
    factory: IDWriteFactory,
    font: PCWSTR,
}

impl Words {
    fn new() -> Result<Words> {
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let mut fonts = None;
        unsafe { factory.GetSystemFontCollection(&mut fonts, false)? };
        let is_there = |fonts: &IDWriteFontCollection, name: PCWSTR| {
            let (mut place, mut found) = (0, BOOL::default());
            let asked = unsafe { fonts.FindFamilyName(name, &mut place, &mut found) };
            asked.is_ok() && found.as_bool()
        };
        let font = FONTS.into_iter().find(|name| fonts.as_ref().is_some_and(|fonts| is_there(fonts, *name)));
        Ok(Words { factory, font: font.unwrap_or(FONTS[1]) })
    }

    /// Lines that end with three dots when there is more.
    fn layout(&self, text: &str, size: f32, weight: DWRITE_FONT_WEIGHT) -> Result<IDWriteTextLayout> {
        let units: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let format = self.factory.CreateTextFormat(
                self.font,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            let trimming =
                DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
            let dots = self.factory.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(&trimming, &dots)?;
            self.factory.CreateTextLayout(&units, &format, WIDEST_TEXT, HIGHEST_TEXT)
        }
    }
}

fn extent(text: &IDWriteTextLayout) -> Result<(f32, f32)> {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe { text.GetMetrics(&mut metrics)? };
    Ok((metrics.width.min(WIDEST_TEXT), metrics.height.min(HIGHEST_TEXT)))
}

struct Brushes {
    factory: ID2D1Factory,
    target: ID2D1DCRenderTarget,
    ground: ID2D1SolidColorBrush,
    /// The same denim in the shade.
    behind: ID2D1SolidColorBrush,
    ink: ID2D1SolidColorBrush,
    seam: ID2D1SolidColorBrush,
    on_seam: ID2D1SolidColorBrush,
    paper: ID2D1SolidColorBrush,
}

impl Brushes {
    fn new(canvas: &Canvas, label: &Label) -> Result<Brushes> {
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            // Nothing here is worth waking up the graphics card for.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96. * label.scale,
            dpiY: 96. * label.scale,
            ..Default::default()
        };
        let whole = RECT { left: 0, top: 0, right: canvas.width, bottom: canvas.height };
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&properties)?;
            target.BindDC(canvas.context, &whole)?;
            // The other kind of smooth letters needs to know what is behind them.
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = |color: D2D1_COLOR_F| target.CreateSolidColorBrush(&color, None);
            let colors = label.colors;
            let shade = colors.ground.map(|part| (f32::from(part) * 0.72) as u8);
            Ok(Brushes {
                ground: brush(color(colors.ground))?,
                behind: brush(color(shade))?,
                ink: brush(color(colors.ink))?,
                seam: brush(color(colors.seam))?,
                on_seam: brush(color(colors.on_seam))?,
                paper: brush(color([255; 3]))?,
                factory,
                target,
            })
        }
    }

    fn fill(&self, patch: Patch, brush: &ID2D1SolidColorBrush) {
        unsafe { self.target.FillRoundedRectangle(&patch.outline(), brush) };
    }

    fn text(&self, corner: Vector2, text: &IDWriteTextLayout, brush: &ID2D1SolidColorBrush) {
        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        unsafe { self.target.DrawTextLayout(corner, text, brush, options) };
    }

    fn seam(&self, patch: Patch) -> Result<()> {
        const WIDTH: f32 = 1.2;
        let properties = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            miterLimit: 10.,
            dashStyle: D2D1_DASH_STYLE_CUSTOM,
            ..Default::default()
        };
        // In widths of the line.
        let stitches = [3.4, 3.];
        unsafe {
            let style = self.factory.CreateStrokeStyle(&properties, Some(&stitches))?;
            self.target.DrawRoundedRectangle(&patch.outline(), &self.seam, WIDTH, &style);
        }
        Ok(())
    }

    fn picture(&self, picture: &Picture, patch: Patch) -> Result<()> {
        self.fill(patch, &self.paper);
        let place = patch.inside(PAPER);
        let properties = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.,
            dpiY: 96.,
        };
        let size = D2D_SIZE_U { width: picture.width, height: picture.height };
        if picture.pixels.len() < size.width as usize * size.height as usize * 4 {
            return Ok(());
        }
        let clamp = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        };
        let stretch = D2D1_BRUSH_PROPERTIES {
            opacity: 1.,
            transform: Matrix3x2 {
                M11: place.width / size.width as f32,
                M12: 0.,
                M21: 0.,
                M22: place.height / size.height as f32,
                M31: place.x,
                M32: place.y,
            },
        };
        unsafe {
            let bitmap = self.target.CreateBitmap(
                size,
                Some(picture.pixels.as_ptr().cast()),
                size.width * 4,
                &properties,
            )?;
            let brush = self.target.CreateBitmapBrush(&bitmap, Some(&clamp), Some(&stretch))?;
            self.target.FillRoundedRectangle(&place.outline(), &brush);
        }
        Ok(())
    }

    /// The number of clips, on the upper right corner.
    fn badge(&self, patch: Patch, count: &IDWriteTextLayout) -> Result<()> {
        let (width, height) = extent(count)?;
        let half = (width / 2. + 6.).max(BADGE);
        let middle = Vector2 { X: patch.x + patch.width - 3., Y: patch.y + 3. };
        let round = |half: f32, high: f32| Patch {
            x: middle.X - half,
            y: middle.Y - high,
            width: 2. * half,
            height: 2. * high,
            radius: high,
        };
        self.fill(round(half + 1.5, BADGE + 1.5), &self.paper);
        self.fill(round(half, BADGE), &self.seam);
        let corner = Vector2 { X: middle.X - width / 2., Y: middle.Y - height / 2. };
        self.text(corner, count, &self.on_seam);
        Ok(())
    }
}

fn color(color: [u8; 3]) -> D2D1_COLOR_F {
    let [r, g, b] = color.map(|part| f32::from(part) / 255.);
    D2D1_COLOR_F { r, g, b, a: 1. }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        drag::Colors,
        windows::pixels::{self, Effort},
    };

    const DENIM: [u8; 3] = [0x2b, 0x5f, 0xd4];
    const COLORS: Colors =
        Colors { ground: DENIM, ink: [255; 3], seam: [0xff, 0xc0, 0x4d], on_seam: [0x3a, 0x22, 0] };

    fn label(text: &str, count: usize, scale: f32) -> Label {
        Label { text: text.to_owned(), picture: None, count, colors: COLORS, scale }
    }

    fn landscape(width: u32, height: u32) -> Picture {
        let pixels = (0..width * height).flat_map(|index| {
            let (x, y) = (index % width, index / width);
            [(255 - y * 200 / height) as u8, (x * 180 / width) as u8, (60 + y * 120 / height) as u8, 255]
        });
        Picture { width, height, pixels: pixels.collect() }
    }

    /// Draws a label. The variable COPYARD_PICTURES can name a folder that keeps the picture.
    fn drawn(name: &str, label: &Label) -> (i32, i32, Vec<u8>) {
        let mut canvas = draw(label).unwrap();
        let (width, height) = (canvas.width, canvas.height);
        let pixels = canvas.pixels().to_vec();
        if let Some(folder) = std::env::var_os("COPYARD_PICTURES") {
            let mut red_first = pixels.clone();
            pixels::swap_red_and_blue(&mut red_first);
            pixels::straighten_alpha(&mut red_first);
            let png = pixels::encode_png(width as u32, height as u32, &red_first, Effort::Fast).unwrap();
            std::fs::write(std::path::Path::new(&folder).join(format!("{name}.png")), png).unwrap();
        }
        (width, height, pixels)
    }

    #[test]
    fn a_label_is_a_patch_on_clear_ground() {
        for (name, scale) in [("text", 1.), ("text-large", 1.5)] {
            let label = label("Moda Cad. No: 14/3, Kadıköy 🙂", 1, scale);
            let (width, height, pixels) = drawn(name, &label);
            let at = |x: f32, y: f32| {
                let start = ((y * scale) as i32 * width + (x * scale) as i32) as usize * 4;
                &pixels[start..start + 4]
            };
            assert_eq!(at(0., 0.)[3], 0, "the corner is clear");
            let [red, green, blue] = DENIM;
            assert_eq!(at(ROOM + 9., ROOM + 9.), [blue, green, red, 255]);
            assert!(height as f32 / scale < 2. * ROOM + 45., "one line");
        }
    }

    #[test]
    fn long_texts_are_cut_and_large_pictures_shrink() {
        let words = "Can you send the revised quote before Thursday? ".repeat(9);
        let (width, height, _) = drawn("long", &label(&words, 3, 1.));
        assert!(width as f32 <= WIDEST_TEXT + 2. * (PADDING.0 + ROOM) + BEHIND + 1.);
        assert!(height as f32 <= HIGHEST_TEXT + 2. * (PADDING.1 + ROOM) + BEHIND + 1.);

        for (name, size) in [("wide", (480, 270)), ("tall", (90, 400)), ("tiny", (2, 2))] {
            let label = Label {
                picture: Some(landscape(size.0, size.1)),
                count: if name == "wide" { 12 } else { 1 },
                ..label("", 1, 1.)
            };
            let (width, height, _) = drawn(name, &label);
            assert!(width as f32 <= LARGEST_PICTURE.0 + 2. * (PAPER + ROOM) + BEHIND);
            assert!(height as f32 <= LARGEST_PICTURE.1 + 2. * (PAPER + ROOM) + BEHIND);
        }
    }

    #[test]
    fn a_picture_without_its_pixels_is_left_out() {
        let mut picture = landscape(40, 40);
        picture.pixels.truncate(100);
        let label = Label { picture: Some(picture), ..label("", 1, 1.) };
        assert!(draw(&label).is_ok());
    }
}
