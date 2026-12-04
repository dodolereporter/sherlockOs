//! The covers and heroes of the library cache, decoded and scaled down off the interface thread:
//! a grid of a hundred games keeps a few tens of megabytes of pixels.

use std::path::Path;

use iced::widget::image::Handle;

/// Bytes of a picture read at most: Steam's are far smaller.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The picture at `path`, scaled to `height` pixels at most.
pub fn decode(path: &Path, height: u32) -> Option<Handle> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    let picture = if picture.height() > height {
        let width = (u64::from(picture.width()) * u64::from(height) / u64::from(picture.height()))
            .max(1) as u32;
        picture.thumbnail(width, height)
    } else {
        picture
    };
    let rgba = picture.into_rgba8();
    Some(Handle::from_rgba(
        rgba.width(),
        rgba.height(),
        rgba.into_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_a_cover_down() {
        let dir = std::env::temp_dir().join(format!("games-picture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("library_600x900.png");
        image::RgbaImage::from_pixel(60, 90, image::Rgba([40, 80, 120, 255]))
            .save(&path)
            .unwrap();
        assert!(decode(&path, 45).is_some());
        assert!(decode(&dir.join("missing.jpg"), 45).is_none());
        std::fs::write(dir.join("broken.jpg"), b"not a picture").unwrap();
        assert!(decode(&dir.join("broken.jpg"), 45).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
