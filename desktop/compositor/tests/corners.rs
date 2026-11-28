//! The continuous corners of the compositor (lot UI-14), drawn by Mesa's software renderer and
//! compared, pixel by pixel, with the curve of `sherlock_ui::corner`: the shader and the
//! function the regions, the pictures and the components use are the same shape.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use compositor::render::with_corners;
    use sherlock_ui::corner::{CORNER_SMOOTHING, signed_distance};
    use smithay::backend::{
        allocator::Fourcc,
        egl::{EGLContext, EGLDevice, EGLDisplay},
        renderer::{
            Bind as _, ExportMem as _, Offscreen as _,
            damage::OutputDamageTracker,
            element::Kind,
            gles::{
                GlesRenderer, GlesTexture, Uniform, UniformName, UniformType,
                element::PixelShaderElement,
            },
        },
    };
    use smithay::utils::{Rectangle, Transform};

    const SIZE: i32 = 96;
    const RADIUS: f32 = 24.0;

    fn renderer() -> Option<GlesRenderer> {
        let software = EGLDevice::enumerate()
            .ok()
            .and_then(|mut d| d.find(EGLDevice::is_software));
        let Some(device) = software else {
            assert!(
                std::env::var_os("CI").is_none(),
                "the CI has Mesa's EGL (libegl-mesa0): its software device must be found"
            );
            return None;
        };
        // SAFETY: the display lives as long as the renderer, in this test only.
        let display = unsafe { EGLDisplay::new(device) }.unwrap();
        let context = EGLContext::new(&display).unwrap();
        // SAFETY: the context was just made and is used by this renderer alone.
        Some(unsafe { GlesRenderer::new(context) }.unwrap())
    }

    /// The window shape of `SIZE` × `SIZE` with `smoothing`, white on black, read back: the
    /// coverage of each pixel, row by row from the top.
    fn draw(renderer: &mut GlesRenderer, smoothing: f32) -> Vec<f32> {
        let pixels = shape(renderer, (SIZE, RADIUS, 0.0), smoothing);
        pixels.chunks(4).map(|p| f32::from(p[0]) / 255.0).collect()
    }

    /// A white shape of `side` × `side` rounded by `radius`, with a grey border of `border`
    /// pixels, on black: its RGBA pixels.
    fn shape(
        renderer: &mut GlesRenderer,
        (side, radius, border): (i32, f32, f32),
        smoothing: f32,
    ) -> Vec<u8> {
        let uniform = |name, type_| UniformName::new(name, type_);
        let program = renderer
            .compile_custom_pixel_shader(
                with_corners(include_str!("../src/shaders/shape.frag")),
                &[
                    uniform("fill", UniformType::_4f),
                    uniform("border", UniformType::_4f),
                    uniform("radius", UniformType::_1f),
                    uniform("border_width", UniformType::_1f),
                    uniform("smoothing", UniformType::_1f),
                ],
            )
            .unwrap();
        let white = [1.0f32, 1.0, 1.0, 1.0];
        let grey = [0.45f32, 0.45, 0.45, 1.0];
        let element = PixelShaderElement::new(
            program,
            Rectangle::from_size((side, side).into()),
            None,
            1.0,
            vec![
                Uniform::new("fill", white),
                Uniform::new("border", grey),
                Uniform::new("radius", radius),
                Uniform::new("border_width", border),
                Uniform::new("smoothing", smoothing),
            ],
            Kind::Unspecified,
        );
        let size = (side, side);
        let mut texture: GlesTexture = renderer
            .create_buffer(Fourcc::Abgr8888, size.into())
            .unwrap();
        let mut target = renderer.bind(&mut texture).unwrap();
        let mut tracker = OutputDamageTracker::new(size, 1.0, Transform::Normal);
        tracker
            .render_output(renderer, &mut target, 0, &[&element], [0.0, 0.0, 0.0, 1.0])
            .unwrap();
        let mapping = renderer
            .copy_framebuffer(&target, Rectangle::from_size(size.into()), Fourcc::Abgr8888)
            .unwrap();
        renderer.map_texture(&mapping).unwrap().to_vec()
    }

    /// The coverage the curve gives at the center of the pixel (`x`, `y`).
    fn expected(x: i32, y: i32, smoothing: f32) -> f32 {
        let half = SIZE as f32 / 2.0;
        let p = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
        let d = signed_distance(p, (half, half), RADIUS, smoothing);
        (0.5 - d).clamp(0.0, 1.0)
    }

    #[test]
    fn a_window_corner_follows_the_continuous_curve() {
        let Some(mut renderer) = renderer() else {
            return;
        };
        for smoothing in [0.0, CORNER_SMOOTHING] {
            let drawn = draw(&mut renderer, smoothing);
            let mut worst = 0.0f32;
            // The four corners, each over the square its curve spans and a pixel more.
            let span = (RADIUS * 1.7).ceil() as i32;
            for y in (0..span).chain(SIZE - span..SIZE) {
                for x in (0..span).chain(SIZE - span..SIZE) {
                    // The frame may be read bottom up: the shape is symmetric.
                    let got = drawn[(y * SIZE + x) as usize];
                    worst = worst.max((got - expected(x, y, smoothing)).abs());
                }
            }
            assert!(worst < 0.08, "smoothing {smoothing}: off by {worst}");
        }
        // The two shapes do differ along the corner: the smoothed one leaves the edge further
        // from the angle, and cuts the diagonal about where the arc did.
        let (arc, smooth) = (
            draw(&mut renderer, 0.0),
            draw(&mut renderer, CORNER_SMOOTHING),
        );
        let differ = arc
            .iter()
            .zip(&smooth)
            .filter(|(a, s)| (*a - *s).abs() > 0.5)
            .count();
        assert!(differ > 8, "{differ} pixels differ");
    }

    /// Captures of a window's corner, before (circular arcs) and after (continuous corners),
    /// at scales 1 and 2, enlarged 6 times: `screenshots/corners-window-<scale>x.png`, the
    /// arc on the left.
    #[test]
    #[ignore = "needs Mesa's EGL; writes the captures: run it with --ignored"]
    fn captures_of_a_window_corner() {
        let mut renderer = renderer().expect("no software EGL device");
        let radius = sherlock_ui::metrics::WINDOW_RADIUS;
        for scale in [1, 2] {
            let side = 40 * scale;
            let spec = (side * 2, radius * scale as f32, scale as f32);
            let zoom = 6u32;
            let tile = side as u32 * zoom;
            let mut board = image::RgbaImage::new(tile * 2 + zoom * 2, tile);
            for (i, smoothing) in [0.0, CORNER_SMOOTHING].into_iter().enumerate() {
                let pixels = shape(&mut renderer, spec, smoothing);
                let full = image::RgbaImage::from_raw((side * 2) as u32, (side * 2) as u32, pixels)
                    .unwrap();
                let corner = image::imageops::crop_imm(&full, 0, 0, side as u32, side as u32);
                let big = image::imageops::resize(
                    &corner.to_image(),
                    tile,
                    tile,
                    image::imageops::FilterType::Nearest,
                );
                let x = i as u32 * (tile + zoom * 2);
                image::imageops::replace(&mut board, &big, i64::from(x), 0);
            }
            let path = format!(
                "{}/screenshots/corners-window-{scale}x.png",
                env!("CARGO_MANIFEST_DIR")
            );
            board.save(&path).unwrap();
        }
    }
}
