//! Turns any picture the user picks into what the console expects:
//! a non-interlaced 24-bit PNG of an exact size.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use image::{ImageReader, Limits, Rgba, RgbaImage, imageops, imageops::FilterType};

const MAX_FILE_BYTES: u64 = 25 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
pub const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "bmp", "webp"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    /// Square tile on the home screen (`icon0.png`).
    Icon,
    /// Wallpaper of the game (`pic1.png`).
    Background,
    /// Picture shown while the game starts (`pic0.png`).
    Loading,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Icon, Slot::Background, Slot::Loading];

    pub fn size(self) -> (u32, u32) {
        match self {
            Slot::Icon => (512, 512),
            Slot::Background | Slot::Loading => (1920, 1080),
        }
    }

    pub fn flag(self) -> &'static str {
        match self {
            Slot::Icon => "--icon",
            Slot::Background => "--bg",
            Slot::Loading => "--loading",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Slot::Icon => "icon0.png",
            Slot::Background => "pic1.png",
            Slot::Loading => "pic0.png",
        }
    }
}

/// Decodes with limits (a small file can declare an enormous picture) and fits it.
pub fn prepare(source: &Path, slot: Slot) -> Option<image::RgbImage> {
    let file = File::open(source).ok()?;
    if file.metadata().ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    let mut reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let picture = reader.decode().ok()?.into_rgba8();
    Some(fit(&picture, slot.size()))
}

/// Keeps the whole picture: when the proportions differ, the margins are filled
/// with a blurred, darkened copy (the same look as the converter's `--auto-art`).
fn fit(picture: &RgbaImage, (width, height): (u32, u32)) -> image::RgbImage {
    let mut canvas = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255]));
    let scale = f64::min(
        f64::from(width) / f64::from(picture.width()),
        f64::from(height) / f64::from(picture.height()),
    );
    let side = |v: u32, max: u32| ((f64::from(v) * scale).round() as u32).clamp(1, max);
    let (w, h) = (side(picture.width(), width), side(picture.height(), height));
    if (w, h) != (width, height) {
        // Blurring a small copy is much faster and looks the same once enlarged.
        let small = image::DynamicImage::ImageRgba8(picture.clone())
            .resize_to_fill(width / 8, height / 8, FilterType::Triangle)
            .into_rgba8();
        let mut fill = imageops::resize(
            &imageops::blur(&small, 3.0),
            width,
            height,
            FilterType::Triangle,
        );
        for pixel in fill.pixels_mut() {
            for channel in &mut pixel.0[..3] {
                *channel = (u16::from(*channel) * 55 / 100) as u8;
            }
        }
        imageops::overlay(&mut canvas, &fill, 0, 0);
    }
    let front = imageops::resize(picture, w, h, FilterType::CatmullRom);
    imageops::overlay(
        &mut canvas,
        &front,
        i64::from((width - w) / 2),
        i64::from((height - h) / 2),
    );
    image::DynamicImage::ImageRgba8(canvas).into_rgb8()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slot_gets_its_exact_size() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("cover.jpg");
        image::RgbImage::from_pixel(300, 450, image::Rgb([200, 10, 10]))
            .save(&source)
            .unwrap();
        for slot in Slot::ALL {
            let out = prepare(&source, slot).unwrap();
            assert_eq!(out.dimensions(), slot.size());
        }
    }

    #[test]
    fn transparency_is_flattened_and_nothing_is_cropped() {
        let mut picture = RgbaImage::from_pixel(100, 200, Rgba([0, 255, 0, 255]));
        picture.put_pixel(0, 0, Rgba([255, 0, 0, 0]));
        let out = fit(&picture, (512, 512));
        // The portrait picture sits in the middle; the margins are the darkened copy.
        assert_eq!(out.get_pixel(256, 256).0, [0, 255, 0]);
        assert!(out.get_pixel(10, 256).0[1] < 160);
        assert_eq!(out.get_pixel(128, 0).0[0], 0);
    }

    #[test]
    fn refuses_what_is_not_a_picture() {
        let folder = tempfile::tempdir().unwrap();
        let fake = folder.path().join("fake.png");
        std::fs::write(&fake, "not a picture").unwrap();
        assert!(prepare(&fake, Slot::Icon).is_none());
        let huge = folder.path().join("huge.png");
        std::fs::File::create(&huge)
            .unwrap()
            .set_len(MAX_FILE_BYTES + 1)
            .unwrap();
        assert!(prepare(&huge, Slot::Icon).is_none());
    }
}
