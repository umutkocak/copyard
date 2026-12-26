//! Pictures that are worth keeping from one frame to the next.

use std::{mem, sync::Arc};

use gpui::RenderImage;

use super::stamp::Stamp;

pub struct Pictures<K> {
    kept: Vec<Kept<K>>,
}

struct Kept<K> {
    key: K,
    stamp: Stamp,
    is_used: bool,
}

impl<K> Default for Pictures<K> {
    fn default() -> Self {
        Pictures { kept: Vec::new() }
    }
}

impl<K: PartialEq> Pictures<K> {
    /// The picture for this key, made now if there is none yet.
    pub fn get(&mut self, key: K, make: impl FnOnce() -> Option<Stamp>) -> Option<Stamp> {
        if let Some(kept) = self.kept.iter_mut().find(|kept| kept.key == key) {
            kept.is_used = true;
            return Some(kept.stamp.clone());
        }
        let stamp = make()?;
        self.kept.push(Kept { key, stamp: stamp.clone(), is_used: true });
        Some(stamp)
    }

    /// Forgets all pictures nobody asked for since the last time, and hands them out so that
    /// the graphics card can forget them as well.
    pub fn sweep(&mut self) -> Vec<Arc<RenderImage>> {
        let (used, unused) = mem::take(&mut self.kept).into_iter().partition(|kept| kept.is_used);
        self.kept = used;
        self.kept.iter_mut().for_each(|kept| kept.is_used = false);
        let unused: Vec<Kept<K>> = unused;
        unused.into_iter().map(|kept| kept.stamp.image).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::{frozen::picture, geometry::Area};

    fn stamp() -> Option<Stamp> {
        Some(Stamp { area: Area::default(), image: picture(1, 1, vec![0; 4])? })
    }

    #[test]
    fn pictures_live_as_long_as_they_are_used() {
        let mut pictures = Pictures::default();
        pictures.get("a", stamp).unwrap();
        pictures.get("b", stamp).unwrap();
        assert!(pictures.sweep().is_empty());
        pictures.get("a", || panic!("it is there already")).unwrap();
        assert_eq!(pictures.sweep().len(), 1);
        assert_eq!(pictures.sweep().len(), 1);
        assert!(pictures.sweep().is_empty());
    }
}
