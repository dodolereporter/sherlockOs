//! Captures of the components' corners (lot UI-14b): a card of Control Room, a glass panel, a
//! menu and a dock tile, at two sizes, drawn by iced's software renderer as `iced_test` does.
//! Run with `--ignored`: the boards go to `screenshots/corners-<name>.png`. Run on the main
//! branch with `CORNERS_CAPTURE=before`, they are the « before » of the pull request.

// Test module: clippy allows unwrap and expect there, as in unit tests.
#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::path::PathBuf;

    use iced::widget::{column, container, row, space, text};
    use iced::{Element, Length, Pixels, Settings};
    use iced_test::simulator::Simulator;
    use sherlock_ui::{component as ui, metrics, theme, typography};

    fn settings() -> Settings {
        Settings {
            fonts: typography::FONTS.map(Cow::Borrowed).to_vec(),
            default_font: typography::UI,
            default_text_size: Pixels(typography::UI_SIZE),
            ..Settings::default()
        }
    }

    /// The four surfaces, `factor` times their size, on the desktop.
    fn board<'a>(factor: f32) -> Element<'a, ()> {
        let window = ui::card(text("Carte"))
            .width(220.0 * factor)
            .height(150.0 * factor);
        let panel = ui::glass_panel(text("Panneau"))
            .width(200.0 * factor)
            .height(150.0 * factor);
        let menu = ui::menu(
            [
                ui::menu_item("Ouvrir", ui::Trailing::None, Some(())).into(),
                ui::menu_item("Renommer", ui::Trailing::None, Some(())).into(),
            ],
            metrics::MENU_WIDTH * factor.min(1.25),
        );
        let side = metrics::DOCK_ICON * factor;
        let tile = container(space())
            .width(side)
            .height(side)
            .style(move |_: &iced::Theme| container::Style {
                background: Some(iced::Background::Color(
                    sherlock_ui::color::TILE_APPLICATIONS.into(),
                )),
                border: iced::border::rounded(side * metrics::DOCK_ICON_RADIUS_RATIO),
                ..container::Style::default()
            });
        let content = row![window, panel, menu, tile]
            .spacing(24.0)
            .align_y(iced::Alignment::Center);
        container(column![content].padding(24))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::desktop)
            .into()
    }

    #[test]
    #[ignore = "writes the captures: run it with --ignored"]
    fn captures_of_the_components_corners() {
        let when = std::env::var("CORNERS_CAPTURE").unwrap_or_else(|_| "after".into());
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("screenshots");
        std::fs::create_dir_all(&dir).unwrap();
        for (factor, size) in [(1.0f32, "small"), (1.5, "large")] {
            let width = (220.0 + 200.0 + metrics::MENU_WIDTH * 1.25 + metrics::DOCK_ICON) * factor
                + 4.0 * 24.0
                + 48.0;
            let height = 150.0 * factor + 48.0;
            let mut sim = Simulator::with_size(settings(), (width, height), board(factor));
            let snapshot = sim.snapshot(&theme::theme()).unwrap();
            let name = format!("corners-{when}-{size}");
            let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
            let written = path.with_file_name(format!("{name}-tiny-skia.png"));
            let _ = std::fs::remove_file(&written);
            let _ = snapshot.matches_image(&path).unwrap();
            std::fs::copy(&written, dir.join(format!("{name}.png"))).unwrap();
        }
    }
}
