//! App icons, from files and from windows.

use std::{fs, path::Path};

use image::RgbaImage;

use super::{icon_theme, svg};

/// The icon a desktop entry names: a file with its full path, or a name in the icon themes.
pub fn load(name: &str, size: u32) -> Option<RgbaImage> {
    let file = if name.starts_with('/') { Path::new(name).to_owned() } else { icon_theme::find(name, size)? };
    let content = fs::read(&file).ok()?;
    match image::load_from_memory(&content) {
        Ok(picture) => Some(picture.into_rgba8()),
        Err(_) => svg::draw(&content, size),
    }
}

/// The icons of a window property: width, height and then the pixels as `0xAARRGGBB`, one
/// icon after the other. Picks the smallest that has at least `size` pixels, or the largest.
pub fn from_window_property(data: &[u32], size: u32) -> Option<RgbaImage> {
    let mut best: Option<(u32, u32, &[u32])> = None;
    let mut rest = data;
    while let [width, height, tail @ ..] = rest {
        let pixels = (*width as usize).checked_mul(*height as usize)?;
        let Some((icon, next)) = tail.split_at_checked(pixels) else {
            break;
        };
        rest = next;
        let is_better =
            best.is_none_or(
                |(best, ..)| {
                    if best >= size { *width >= size && *width < best } else { *width > best }
                },
            );
        if pixels > 0 && is_better {
            best = Some((*width, *height, icon));
        }
    }
    let (width, height, pixels) = best?;
    let bytes = pixels.iter().flat_map(|pixel| {
        let [alpha, red, green, blue] = pixel.to_be_bytes();
        [red, green, blue, alpha]
    });
    RgbaImage::from_raw(width, height, bytes.collect())
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn property(sizes: &[u32]) -> Vec<u32> {
        sizes
            .iter()
            .flat_map(|size| [vec![*size, *size], vec![0x8010_2030; (size * size) as usize]].concat())
            .collect()
    }

    #[test]
    fn picks_the_nearest_size() {
        let width = |sizes: &[u32]| from_window_property(&property(sizes), 64).map(|icon| icon.width());
        assert_eq!(width(&[16, 32, 48]), Some(48));
        assert_eq!(width(&[256, 128, 32]), Some(128));
        assert_eq!(width(&[64, 128]), Some(64));
        assert_eq!(width(&[]), None);
    }

    #[test]
    fn reads_colours_and_transparency() {
        let icon = from_window_property(&[1, 1, 0x8010_2030], 64).unwrap();
        assert_eq!(*icon.get_pixel(0, 0), Rgba([0x10, 0x20, 0x30, 0x80]));
    }

    #[test]
    fn broken_properties_do_no_harm() {
        assert!(from_window_property(&[5], 64).is_none());
        assert!(from_window_property(&[5, 5, 1, 2], 64).is_none());
        assert!(from_window_property(&[0, 0, 0, 0], 64).is_none());
        assert!(from_window_property(&[u32::MAX, u32::MAX, 1], 64).is_none());
    }
}
