//! The covers and heroes of the library cache, decoded and scaled down off the interface thread:
//! a grid of a hundred games keeps a few tens of megabytes of pixels.

use std::path::Path;

use iced::widget::image::Handle;

/// A decoded picture and its size in pixels, so that the view can crop it to the shape it is
/// drawn in.
#[derive(Debug, Clone)]
pub struct Pic {
    pub handle: Handle,
    pub width: u32,
    pub height: u32,
    /// Its pixels, kept to crop it: the renderers draw a whole picture, scaled.
    pixels: std::sync::Arc<Vec<u8>>,
}

impl Pic {
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let pixels = std::sync::Arc::new(rgba);
        Self {
            handle: Handle::from_rgba(width, height, pixels.as_ref().clone()),
            width,
            height,
            pixels,
        }
    }

    /// What tells this picture from the others while it is kept: its pixels' address.
    pub fn key(&self) -> usize {
        std::sync::Arc::as_ptr(&self.pixels) as usize
    }

    /// The part of the picture that fills a `width` by `height` box, as a picture of its own,
    /// its corners rounded by `radius` (in the box's units): the renderers round neither a
    /// picture's corners nor clip it everywhere.
    pub fn cropped(&self, width: f32, height: f32, radius: f32) -> Handle {
        let crop = self.cover(width, height);
        if (crop.width, crop.height) == (self.width, self.height) && radius <= 0.0 {
            return self.handle.clone();
        }
        let row = self.width as usize * 4;
        let mut out = Vec::with_capacity(crop.width as usize * crop.height as usize * 4);
        for y in crop.y..crop.y + crop.height {
            let start = y as usize * row + crop.x as usize * 4;
            out.extend_from_slice(&self.pixels[start..start + crop.width as usize * 4]);
        }
        round(
            &mut out,
            crop.width,
            crop.height,
            radius * crop.width as f32 / width.max(1.0),
        );
        Handle::from_rgba(crop.width, crop.height, out)
    }

    /// The part of the picture that fills a `width` by `height` box, centered: what
    /// `ContentFit::Cover` would show, without drawing outside the box.
    pub fn cover(&self, width: f32, height: f32) -> iced::Rectangle<u32> {
        let (w, h) = (self.width as f32, self.height as f32);
        if width <= 0.0 || height <= 0.0 || w <= 0.0 || h <= 0.0 {
            return iced::Rectangle {
                x: 0,
                y: 0,
                width: self.width,
                height: self.height,
            };
        }
        let wanted = width / height;
        let (cw, ch) = if w / h > wanted {
            (h * wanted, h)
        } else {
            (w, w / wanted)
        };
        iced::Rectangle {
            x: ((w - cw) / 2.0) as u32,
            y: ((h - ch) / 2.0) as u32,
            width: (cw as u32).max(1),
            height: (ch as u32).max(1),
        }
    }
}

/// Bytes of a picture read at most: Steam's are far smaller.
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The picture at `path`, scaled to `height` pixels at most.
pub fn decode(path: &Path, height: u32) -> Option<Pic> {
    rgba(&read(path)?, height)
}

/// The picture at `path` small and blurred, for the background of the screens: drawn across the
/// whole screen, its few pixels scaled up stay soft.
pub fn backdrop(path: &Path) -> Option<Pic> {
    let picture = read(path)?;
    let width = sherlock_ui::games::BACKDROP_PIXELS;
    let height = (u64::from(picture.height()) * u64::from(width)
        / u64::from(picture.width().max(1)))
    .max(1) as u32;
    let small = picture.thumbnail(width, height);
    let blurred =
        image::imageops::fast_blur(&small.into_rgba8(), sherlock_ui::games::BACKDROP_BLUR);
    Some(Pic::new(
        blurred.width(),
        blurred.height(),
        blurred.into_raw(),
    ))
}

/// Makes the corners of `pixels` (`width` by `height`, RGBA) transparent outside a quarter
/// circle of `radius` pixels, its edge smoothed over one pixel.
fn round(pixels: &mut [u8], width: u32, height: u32, radius: f32) {
    let r = radius.min(width as f32 / 2.0).min(height as f32 / 2.0);
    if r < 1.0 {
        return;
    }
    let span = r.ceil() as u32;
    for y in 0..span.min(height) {
        for x in 0..span.min(width) {
            // The distance of this pixel's centre from the corner circle's centre.
            let (dx, dy) = (r - (x as f32 + 0.5), r - (y as f32 + 0.5));
            let cover = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if cover >= 1.0 {
                continue;
            }
            for (cx, cy) in [
                (x, y),
                (width - 1 - x, y),
                (x, height - 1 - y),
                (width - 1 - x, height - 1 - y),
            ] {
                let at = (cy as usize * width as usize + cx as usize) * 4 + 3;
                pixels[at] = (f32::from(pixels[at]) * cover) as u8;
            }
        }
    }
}

fn read(path: &Path) -> Option<image::DynamicImage> {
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
    reader.decode().ok()
}

fn rgba(picture: &image::DynamicImage, height: u32) -> Option<Pic> {
    let picture = if picture.height() > height {
        let width = (u64::from(picture.width()) * u64::from(height) / u64::from(picture.height()))
            .max(1) as u32;
        picture.thumbnail(width, height)
    } else {
        picture.clone()
    };
    let rgba = picture.into_rgba8();
    Some(Pic::new(rgba.width(), rgba.height(), rgba.into_raw()))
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
        assert!(backdrop(&path).is_some());
        let pic = Pic::new(300, 100, vec![0; 300 * 100 * 4]);
        let crop = pic.cover(100.0, 100.0);
        assert_eq!(
            (crop.x, crop.y, crop.width, crop.height),
            (100, 0, 100, 100)
        );
        let crop = pic.cover(400.0, 100.0);
        assert_eq!((crop.x, crop.y, crop.width, crop.height), (0, 12, 300, 75));
        let iced::widget::image::Handle::Rgba { width, height, .. } =
            pic.cropped(100.0, 100.0, 10.0)
        else {
            panic!("pixels")
        };
        assert_eq!((width, height), (100, 100));
        assert!(decode(&dir.join("missing.jpg"), 45).is_none());
        std::fs::write(dir.join("broken.jpg"), b"not a picture").unwrap();
        assert!(decode(&dir.join("broken.jpg"), 45).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
