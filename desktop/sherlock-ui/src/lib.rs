//! Visual library of the desktop.
//!
//! The only place where colors, sizes and interface texts are written. The tokens (`color`,
//! `cursor`, `metrics`, `motion`, `strings`, `texts`, `typography`, `icon`, `app_icon`, `logo`,
//! `window`, `decorations`, `mission_control`, `click`, `osd`, `evidence`, `lock`, `greeter`,
//! `screen_off`, `control_room`, `blur`) depend on nothing, and neither does `gpu`, the choice
//! of the renderer. The theme and the iced components sit behind the `iced` feature, on by
//! default (among them `scroll`, the one scroll area), the `glass` that asks for the blur behind
//! the `layer-shell` feature; `panels`, `launcher` and `apps` hold both, their components behind
//! that feature. The gallery lives in `examples/gallery`. See
//! `docs/sherlock-ui.md`.

pub mod app_icon;
pub mod apps;
pub mod ask;
pub mod blur;
pub mod click;
pub mod clipboard;
pub mod color;
pub mod consent;
pub mod consent_steps;
pub mod control_room;
pub mod corner;
pub mod cursor;
pub mod decorations;
pub mod dock;
pub mod drag;
pub mod evidence;
pub mod games;
pub mod games_compat;
pub mod gpu;
pub mod greeter;
pub mod i18n;
pub mod icon;
pub mod installer;
pub mod launcher;
pub mod light;
pub mod lock;
pub mod logo;
pub mod metrics;
pub mod mission_control;
pub mod modules;
pub mod motion;
pub mod notifications;
pub mod osd;
pub mod panels;
pub mod pictograms;
pub mod presence;
pub mod projection;
pub mod screen_off;
pub mod screen_share;
pub mod screenshot;
pub mod screenshot_tool;
pub mod sherlock;
pub mod sherlock_app;
pub mod strings;
pub mod terminal;
pub mod texts;
pub mod tray;
pub mod typography;
pub mod wallpapers;
pub mod window;
pub mod window_previews;

#[cfg(feature = "iced")]
pub mod animated;
#[cfg(feature = "iced")]
pub mod component;
#[cfg(feature = "iced")]
pub mod controls;
#[cfg(feature = "iced")]
pub mod ellipsis;
#[cfg(feature = "iced")]
pub mod focus;
#[cfg(feature = "iced")]
pub mod folder;
#[cfg(feature = "layer-shell")]
pub mod glass;
#[cfg(feature = "iced")]
pub mod glass_motion;
#[cfg(feature = "iced")]
pub mod list_button;
#[cfg(feature = "iced")]
pub mod pointer;
#[cfg(feature = "iced")]
pub mod primary;
#[cfg(feature = "iced")]
pub mod raster;
#[cfg(feature = "iced")]
pub mod scroll;
#[cfg(feature = "iced")]
pub mod surface;
#[cfg(feature = "iced")]
pub mod theme;
