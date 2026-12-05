//! A glyph is drawn the same whatever font was drawn before it (lot Q-158).
//!
//! iced's GPU renderer keeps one rasterizer (a `SwashCache`, and in it swash's `ScaleContext`)
//! for all the text of a window, and rasterizes a glyph once, the first time it is shown, into
//! its atlas. swash 0.2.10 kept the variation coordinates of the previous font in that context:
//! after a title in Space Grotesk, the Inter of the body came out with Space Grotesk's weight
//! as its optical size, its hinting off by a pixel ("Les" read "I es", the foot of the L gone).
//! The software renderer takes a new rasterizer for each text, so it did not show it.
//! `third_party/swash` clears them.

use iced::advanced::graphics::text::cosmic_text as ct;
use sherlock_ui::typography;

fn font_system() -> ct::FontSystem {
    let mut db = ct::fontdb::Database::new();
    for font in typography::FONTS {
        db.load_font_data(font.to_vec());
    }
    ct::FontSystem::new_with_locale_and_db("fr-FR".into(), db)
}

/// The glyphs of `text` in `family` at `size` and `weight`, as the renderers ask for them.
fn glyphs(
    fonts: &mut ct::FontSystem,
    text: &str,
    family: &str,
    size: f32,
    weight: u16,
) -> Vec<ct::CacheKey> {
    let mut buffer = ct::Buffer::new(fonts, ct::Metrics::new(size, size * 1.4));
    let attrs = ct::Attrs::new()
        .family(ct::Family::Name(family))
        .weight(ct::Weight(weight));
    buffer.set_text(fonts, text, &attrs, ct::Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let keys: Vec<_> = buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .map(|glyph| glyph.physical((0.0, 0.0), 1.0).cache_key)
        .collect();
    assert!(!keys.is_empty(), "{family}: no glyph");
    keys
}

/// The coverage of `key` and its placement.
type Raster = Option<(Vec<u8>, i32, i32, u32, u32)>;

fn raster(cache: &mut ct::SwashCache, fonts: &mut ct::FontSystem, key: ct::CacheKey) -> Raster {
    let image = cache.get_image_uncached(fonts, key)?;
    let p = image.placement;
    Some((image.data, p.left, p.top, p.width, p.height))
}

#[test]
fn a_glyph_does_not_depend_on_the_font_drawn_before() {
    let mut fonts = font_system();
    let body = glyphs(
        &mut fonts,
        "Les clés sont dans le firmware. Langue et région",
        typography::UI_FAMILY,
        typography::UI_SIZE,
        typography::WEIGHT_REGULAR,
    );
    let title = glyphs(
        &mut fonts,
        "Sécurité",
        typography::TITLE_FAMILY,
        typography::TITLE_SIZE,
        typography::WEIGHT_SEMIBOLD,
    );
    let code = glyphs(
        &mut fonts,
        "Boot",
        typography::CODE_FAMILY,
        typography::CODE_SIZE,
        typography::WEIGHT_REGULAR,
    );
    let medium = glyphs(
        &mut fonts,
        "Bluetooth",
        typography::UI_FAMILY,
        typography::UI_SIZE,
        typography::WEIGHT_MEDIUM,
    );

    // Each glyph alone, in a new rasterizer: what the software renderer draws.
    let alone = |fonts: &mut ct::FontSystem, keys: &[ct::CacheKey]| {
        keys.iter()
            .map(|&key| raster(&mut ct::SwashCache::new(), fonts, key))
            .collect::<Vec<_>>()
    };
    let expected = [
        alone(&mut fonts, &body),
        alone(&mut fonts, &title),
        alone(&mut fonts, &code),
        alone(&mut fonts, &medium),
    ];
    assert!(expected.iter().flatten().all(Option::is_some));

    // One rasterizer for all, as the GPU renderer has: a page of text in its three fonts and
    // two weights, in every order.
    let sets = [&body, &title, &code, &medium];
    for order in [
        [0, 1, 2, 3],
        [1, 0, 3, 2],
        [2, 0, 1, 3],
        [3, 1, 0, 2],
        [1, 2, 3, 0],
    ] {
        let mut shared = ct::SwashCache::new();
        for which in order {
            for (n, &key) in sets[which].iter().enumerate() {
                assert!(
                    raster(&mut shared, &mut fonts, key) == expected[which][n],
                    "glyph {} of set {which} differs after the sets {order:?}",
                    key.glyph_id
                );
            }
        }
    }
}
