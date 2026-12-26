//! Pictures of the system as PNG.

use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_foundation::{NSData, NSDictionary};

use super::unix::picture;

pub fn to_png(bitmap: &NSBitmapImageRep) -> Option<Vec<u8>> {
    // SAFETY: there are no properties that could have the wrong type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    png.map(|png| png.to_vec())
}

/// `None` when the picture has more than `max_pixels` bytes of pixels or cannot be read.
pub fn tiff_to_png(tiff: &NSData, max_pixels: u64) -> Option<Vec<u8>> {
    let bitmap = NSBitmapImageRep::imageRepWithData(tiff)?;
    let width = u32::try_from(bitmap.pixelsWide()).ok()?;
    let height = u32::try_from(bitmap.pixelsHigh()).ok()?;
    picture::fits((width, height), max_pixels).then(|| to_png(&bitmap)).flatten()
}
