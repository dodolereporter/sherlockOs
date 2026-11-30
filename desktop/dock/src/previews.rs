//! When the dock asks the compositor for the previews of an application's windows (lot D-50),
//! as the taskbar of Windows shows them: the pointer resting `OPEN_DELAY` on an icon with two
//! windows or more. The compositor draws them and closes them by itself (`show_previews` of
//! `sherlock_shell_v1`, see "Window previews" in `docs/compositor.md`); the dock only says when
//! and where. Pure state, driven by the time.

use std::time::Duration;

use sherlock_ui::window_previews as ui;

use crate::items::Target;

/// What to ask the compositor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Show(Target),
    Hide,
    Nothing,
}

/// The icon under the pointer and the previews asked for.
#[derive(Debug, Default, Clone)]
pub struct Previews {
    /// The icon with several windows under the pointer, and since when.
    under: Option<(Target, Duration)>,
    /// The icon whose previews were asked for, while they may be shown.
    shown: Option<Target>,
    /// An icon clicked: no previews for it until the pointer leaves it.
    clicked: Option<Target>,
}

impl Previews {
    /// The pointer is over `icon` at `now`, with whether its application has several windows;
    /// `None` off the dock. Once the previews of an icon are shown, they follow the pointer at
    /// once to another icon with several windows, and go over an icon with fewer. Off the dock,
    /// on the way to the previews, the compositor decides.
    pub fn hover(&mut self, icon: Option<(Target, bool)>, now: Duration) -> Step {
        let target = icon.as_ref().map(|(t, _)| t);
        if self.clicked.as_ref() != target {
            self.clicked = None;
        }
        let Some((target, several)) = icon else {
            self.under = None;
            self.shown = None;
            return Step::Nothing;
        };
        if self.under.as_ref().is_some_and(|(t, _)| *t == target) {
            return Step::Nothing;
        }
        self.under = several.then(|| (target.clone(), now));
        match (&self.shown, several) {
            (Some(shown), true) if *shown != target => {
                self.shown = Some(target.clone());
                Step::Show(target)
            }
            (Some(_), false) => {
                self.shown = None;
                Step::Hide
            }
            _ => Step::Nothing,
        }
    }

    /// The icon whose previews open at `now`: the pointer has rested on it long enough.
    pub fn tick(&mut self, now: Duration) -> Option<Target> {
        let (target, since) = self.under.as_ref().filter(|_| self.waiting())?;
        if now < *since + ui::OPEN_DELAY {
            return None;
        }
        self.shown = Some(target.clone());
        self.shown.clone()
    }

    /// The pointer rests on an icon whose previews are not shown yet: the time is counted.
    pub fn waiting(&self) -> bool {
        let under = self.under.as_ref().map(|(t, _)| t);
        under.is_some() && self.shown.is_none() && self.clicked.as_ref() != under
    }

    /// The previews asked for, while they may be shown.
    pub fn shown(&self) -> Option<&Target> {
        self.shown.as_ref()
    }

    /// The icon `target` was clicked: its previews go and do not come back while the pointer
    /// stays on it.
    pub fn click(&mut self, target: Target) -> Step {
        self.clicked = Some(target);
        match self.shown.take() {
            Some(_) => Step::Hide,
            None => Step::Nothing,
        }
    }

    /// Opened from the keyboard on `target`.
    pub fn keyboard(&mut self, target: Target) {
        self.shown = Some(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str) -> Target {
        Target::App(String::from(id))
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_previews_open_after_the_pointer_rests_on_an_icon_with_several_windows() {
        let mut previews = Previews::default();
        assert_eq!(
            previews.hover(Some((app("one"), false)), ms(0)),
            Step::Nothing
        );
        assert!(!previews.waiting(), "a single window: nothing to wait for");
        assert_eq!(
            previews.hover(Some((app("browser"), true)), ms(100)),
            Step::Nothing
        );
        assert!(previews.waiting());
        assert_eq!(previews.tick(ms(400)), None);
        assert_eq!(previews.tick(ms(500)), Some(app("browser")));
        assert!(!previews.waiting());
        // Moving on the same icon changes nothing.
        assert_eq!(
            previews.hover(Some((app("browser"), true)), ms(600)),
            Step::Nothing
        );
        // Straight to another one with several windows, then to one with a single window.
        assert_eq!(
            previews.hover(Some((app("files"), true)), ms(700)),
            Step::Show(app("files"))
        );
        assert_eq!(
            previews.hover(Some((app("one"), false)), ms(800)),
            Step::Hide
        );
        assert_eq!(previews.shown(), None);
    }

    #[test]
    fn a_click_or_leaving_the_dock_keeps_them_from_coming_back() {
        let mut previews = Previews::default();
        previews.hover(Some((app("browser"), true)), ms(0));
        assert_eq!(previews.tick(ms(400)), Some(app("browser")));
        assert_eq!(previews.click(app("browser")), Step::Hide);
        assert_eq!(
            previews.tick(ms(2000)),
            None,
            "not again on the icon clicked"
        );
        // Off the dock: the compositor decides; back on the icon, they come again.
        assert_eq!(previews.hover(None, ms(2100)), Step::Nothing);
        previews.hover(Some((app("browser"), true)), ms(2200));
        assert_eq!(previews.tick(ms(2600)), Some(app("browser")));
    }
}
