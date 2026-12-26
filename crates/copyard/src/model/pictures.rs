//! Decoded app icons and image previews, kept only while something shows them.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

use copyard_core::{AppId, ClipId};
use gpui::{App, RenderImage};
use image::{Frame, imageops::FilterType};
use smallvec::smallvec;

#[derive(Clone)]
pub enum Picture {
    Loading,
    Ready(Arc<RenderImage>),
    /// There is none, or it could not be read.
    Missing,
}

impl Picture {
    pub fn ready(&self) -> Option<Arc<RenderImage>> {
        match self {
            Picture::Ready(image) => Some(image.clone()),
            _ => None,
        }
    }
}

/// Previews kept at the same time. A screen shows about ten.
const MAX_PREVIEWS: usize = 60;

#[derive(Default)]
pub struct Pictures {
    icons: HashMap<AppId, Picture>,
    previews: HashMap<ClipId, Picture>,
    /// Previews in the order they were asked for, oldest first.
    order: VecDeque<ClipId>,
}

impl Pictures {
    pub fn icon(&self, app: AppId) -> Option<&Picture> {
        self.icons.get(&app)
    }

    pub fn set_icon(&mut self, app: AppId, picture: Picture) {
        self.icons.insert(app, picture);
    }

    /// Icons that were not there before may be stored by now.
    pub fn retry_missing_icons(&mut self) {
        self.icons.retain(|_, picture| !matches!(picture, Picture::Missing));
    }

    pub fn preview(&self, clip: ClipId) -> Option<&Picture> {
        self.previews.get(&clip)
    }

    pub fn set_preview(&mut self, clip: ClipId, picture: Picture, cx: &mut App) {
        if self.previews.insert(clip, picture).is_none() {
            self.order.push_back(clip);
        }
        while self.order.len() > MAX_PREVIEWS {
            let Some(oldest) = self.order.pop_front() else { break };
            self.drop_preview(oldest, cx);
        }
    }

    fn drop_preview(&mut self, clip: ClipId, cx: &mut App) {
        if let Some(Picture::Ready(image)) = self.previews.remove(&clip) {
            cx.drop_image(image, None);
        }
    }

    /// Gives the memory of all previews back, on the graphics card too.
    pub fn clear_previews(&mut self, cx: &mut App) {
        for clip in std::mem::take(&mut self.order) {
            self.drop_preview(clip, cx);
        }
    }
}

/// Reads a PNG into the form GPUI draws. With `side`, scales it to that many pixels first,
/// so small icons stay sharp.
pub fn decode(png: &[u8], side: Option<u32>) -> Picture {
    let image = match image::load_from_memory_with_format(png, image::ImageFormat::Png) {
        Ok(image) => image,
        Err(error) => {
            log::warn!("a stored picture could not be read: {error}");
            return Picture::Missing;
        }
    };
    let image = match side {
        Some(side) if side < image.width().max(image.height()) => {
            image.resize(side, side, FilterType::Lanczos3)
        }
        _ => image,
    };
    let mut pixels = image.into_rgba8();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Picture::Ready(Arc::new(RenderImage::new(smallvec![Frame::new(pixels)])))
}
