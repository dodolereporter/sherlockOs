//! Captures of the moods the lock screen uses, in the round bubble, dark and light, at two
//! sizes, and three sequences of 8 frames: eyes closing, eyes closing while the head bends
//! toward the field below as a key is typed, and peeking at the field; and each seasonal outfit
//! found next to the model, at rest, with a sheet of them all (lot M-02). They go
//! to `target/tmp/sherlock-3d/captures/`, never into the repository.
//!
//! Picking the Vulkan driver changes the environment, which needs a single thread: this test
//! runs without libtest's harness (`harness = false`).

mod support;

use std::sync::Arc;

use sherlock_3d::{Animator, Camera, Cut, Frame, Mood, Renderer, headless};
use sherlock_ui::color::{Color, Palette};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Mood, seconds played, whether he looks at the password field, file name.
const STATES: [(Mood, f32, bool, &str); 9] = [
    (Mood::Idle, 1.0, false, "repos"),
    // Mid-gesture: the hand up.
    (Mood::Wave, 0.7, false, "salut"),
    (Mood::EyesClosed, 1.0, false, "yeux-fermes"),
    (Mood::Peek, 1.0, false, "peek"),
    (Mood::Sorry, 1.0, false, "desole"),
    // What the panel shows while a request runs and after an answer (lot A-24e).
    (Mood::Think, 1.5, false, "reflechit"),
    (Mood::Success, 0.8, false, "reussite"),
    // As on the lock screen: the eyes, parallel, turned a little toward the field below.
    (Mood::Idle, 1.0, true, "repos-champ"),
    (Mood::Peek, 1.0, true, "peek-champ"),
];
/// Bubble sides in pixels: about the lock screen's at scale 1, and at scale 2.
const SIDES: [u32; 2] = [170, 340];
/// Frames of the sequences, at 30 per second from the change of mood.
const SEQUENCE: [usize; 8] = [0, 2, 3, 4, 5, 8, 15, 30];
/// Where the password field lies, below the bubble, in normalized device coordinates.
const FIELD: glam::Vec2 = glam::Vec2::new(0.0, -2.6);

fn srgb(color: Color) -> [f32; 4] {
    let c = |v: u8| f32::from(v) / 255.0;
    [c(color.r), c(color.g), c(color.b), color.a]
}

fn main() -> Result {
    if support::listed("captures") {
        return Ok(());
    }
    // SAFETY: no harness, so no other thread exists yet.
    let Some(driver) = (unsafe { support::pick_driver() }) else {
        support::skip("no Vulkan driver for the AMD chip, and no lavapipe");
        return Ok(());
    };
    let Some(model) = support::model() else {
        return Ok(());
    };
    let model = Arc::new(model);
    let (device, queue, _) = headless::device()?;
    support::say(&format!("captures with {driver}"));
    let dir = support::captures()?.join("captures");
    std::fs::create_dir_all(&dir)?;

    let mut renderer = Renderer::new(&device, &queue, &model, wgpu::TextureFormat::Rgba8Unorm);
    let mut eyes = Vec::new();
    for (mood, seconds, gaze, name) in STATES {
        let mut animator = Animator::new(model.clone());
        if gaze {
            animator.look_at(Some(Camera::UPPER_BODY.unproject(FIELD, 1.0, 4.0)));
        }
        animator.set_mood(mood);
        for _ in 0..(seconds * 30.0).round() as usize {
            animator.advance(1.0 / 30.0);
        }
        let joints = animator.joints();
        for (theme, palette) in [("dark", Palette::DARK), ("light", Palette::LIGHT)] {
            for side in SIDES {
                let frame = Frame {
                    size: [side, side],
                    joints: &joints,
                    camera: Camera::UPPER_BODY,
                    cut: Cut::Circle { radius: 1.0 },
                    background: srgb(palette.system_discs[1]),
                };
                let image =
                    renderer.capture(&device, &queue, &frame, srgb(palette.system_screen))?;
                image.save(dir.join(format!("{name}-{theme}-{side}.png")))?;
                // The screen's background outside the bubble, opaque everywhere.
                let corner = image.get_pixel(1, 1).0;
                let screen = palette.system_screen;
                assert_eq!(
                    corner,
                    [screen.r, screen.g, screen.b, 255],
                    "{name} {theme}"
                );
                if theme == "dark" && side == SIDES[1] {
                    eyes.push((name, image));
                }
            }
        }
    }

    // The pointer's gaze (lot M-01): the head and the eyes toward a pointer far to the left, to
    // the right, above and below the bubble, as on the lock screen.
    for (name, at) in [
        ("gaze-left", glam::Vec2::new(-6.0, 0.0)),
        ("gaze-right", glam::Vec2::new(6.0, 0.0)),
        ("gaze-up", glam::Vec2::new(0.0, 3.0)),
        ("gaze-down", glam::Vec2::new(0.0, -3.0)),
    ] {
        let mut animator = Animator::new(model.clone());
        animator.look_at(Some(Camera::UPPER_BODY.unproject(at, 1.0, 4.0)));
        for _ in 0..45 {
            animator.advance(1.0 / 30.0);
        }
        let joints = animator.joints();
        let palette = Palette::DARK;
        let frame = Frame {
            size: [SIDES[1], SIDES[1]],
            joints: &joints,
            camera: Camera::UPPER_BODY,
            cut: Cut::Circle { radius: 1.0 },
            background: srgb(palette.system_discs[1]),
        };
        let image = renderer.capture(&device, &queue, &frame, srgb(palette.system_screen))?;
        image.save(dir.join(format!("{name}.png")))?;
    }

    // The eyes differ: open at rest, both closed, one closed in Peek.
    let region = |image: &image::RgbaImage| -> Vec<u8> {
        let (w, h) = image.dimensions();
        let mut bytes = Vec::new();
        for y in h * 30 / 100..h * 50 / 100 {
            for x in w * 20 / 100..w * 80 / 100 {
                bytes.extend_from_slice(&image.get_pixel(x, y).0);
            }
        }
        bytes
    };
    let find = |wanted: &str| {
        eyes.iter()
            .find(|(name, _)| *name == wanted)
            .map(|(_, image)| region(image))
            .ok_or(format!("no capture {wanted}"))
    };
    let (rest, closed, peek) = (find("repos")?, find("yeux-fermes")?, find("peek")?);
    assert_ne!(rest, closed);
    assert_ne!(rest, peek);
    assert_ne!(closed, peek);
    // The panel's moods (lot A-24e): thinking and happy, each away from rest.
    assert_ne!(find("reflechit")?, rest);
    assert_ne!(find("reussite")?, rest);

    // The sequences, dark, at the larger size.
    let palette = Palette::DARK;
    let side = SIDES[1];
    // While typing (lot D-24d), his head bends toward the field, eyes closed or peeking.
    for (mood, gaze, name) in [
        (Mood::EyesClosed, false, "seq-yeux-fermes"),
        (Mood::EyesClosed, true, "seq-frappe"),
        (Mood::Peek, true, "seq-peek"),
    ] {
        let mut animator = Animator::new(model.clone());
        for _ in 0..15 {
            animator.advance(1.0 / 30.0);
        }
        if gaze {
            let field = Camera::UPPER_BODY.unproject(FIELD, 1.0, 4.0);
            animator.look_at(Some(field));
        }
        animator.set_mood(mood);
        let mut played = 0;
        for (index, frame) in SEQUENCE.into_iter().enumerate() {
            while played < frame {
                animator.advance(1.0 / 30.0);
                played += 1;
            }
            let joints = animator.joints();
            let frame = Frame {
                size: [side, side],
                joints: &joints,
                camera: Camera::UPPER_BODY,
                cut: Cut::Circle { radius: 1.0 },
                background: srgb(palette.system_discs[1]),
            };
            let image = renderer.capture(&device, &queue, &frame, srgb(palette.system_screen))?;
            image.save(dir.join(format!("{name}-{index}.png")))?;
            // Once the eyes are shut, no reflection (pure white) is left in their band.
            if mood == Mood::EyesClosed && played >= 6 {
                let (w, h) = image.dimensions();
                for y in h * 25 / 100..h * 55 / 100 {
                    for x in w * 15 / 100..w * 85 / 100 {
                        let p = image.get_pixel(x, y).0;
                        assert!(
                            p[..3].iter().any(|&c| c < 250),
                            "{name}-{index}: a reflection shows at {x}, {y}"
                        );
                    }
                }
            }
        }
    }
    // The seasonal outfits (lot M-02), at rest, dark, each in its bubble and all on a sheet.
    let side = SIDES[0];
    let mut outfits = Vec::new();
    let plain = sherlock_3d::locate::find().ok_or("no model")?;
    for theme in sherlock_3d::season::Theme::ALL {
        let file = sherlock_3d::locate::season_file(&plain, theme);
        if !file.is_file() {
            continue;
        }
        let outfit = Arc::new(sherlock_3d::Model::open(&file)?);
        let mut renderer = Renderer::new(&device, &queue, &outfit, wgpu::TextureFormat::Rgba8Unorm);
        let mut animator = Animator::new(outfit);
        for _ in 0..30 {
            animator.advance(1.0 / 30.0);
        }
        let joints = animator.joints();
        let frame = Frame {
            size: [side, side],
            joints: &joints,
            camera: Camera::UPPER_BODY,
            cut: Cut::Circle { radius: 1.0 },
            background: srgb(palette.system_discs[1]),
        };
        let image = renderer.capture(&device, &queue, &frame, srgb(palette.system_screen))?;
        image.save(dir.join(format!("season-{}.png", theme.name())))?;
        outfits.push(image);
    }
    if !outfits.is_empty() {
        let columns = outfits.len().min(5) as u32;
        let rows = (outfits.len() as u32).div_ceil(columns);
        let mut sheet = image::RgbaImage::new(columns * side, rows * side);
        for (index, outfit) in outfits.iter().enumerate() {
            let index = index as u32;
            let (x, y) = ((index % columns) * side, (index / columns) * side);
            image::imageops::replace(&mut sheet, outfit, x.into(), y.into());
        }
        sheet.save(dir.join("seasons.png"))?;
    }
    support::say(&format!("captures in {}", dir.display()));
    Ok(())
}
