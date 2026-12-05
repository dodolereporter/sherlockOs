//! Sherlock menu: its entries (Menus design board), the size of its surface and its keyboard
//! navigation.

use iced::Padding;
use iced::keyboard::{self, Key as IcedKey, key::Named};
use sherlock_ui::component::Trailing;
use sherlock_ui::surface::Elevation;
use sherlock_ui::{metrics, strings::top_bar as text};

/// The menu entries. An entry that does nothing would mislead (D-20f): « Mode jeu » is shown
/// only where `sherlockos-mode` is installed (ADR 0062).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Sherlock's panel (lot A-32); its label says what he is doing (`head::menu_label`).
    AskSherlock,
    About,
    Settings,
    /// « Mises à jour »: Control Room's updates page, a badge says how many wait.
    Updates,
    /// « Mode jeu »: `sherlockos-mode game`, after a question while windows are open.
    GameMode,
    Lock,
    /// « Changer d'utilisateur » (ADR 0056): `sherlockos-switch-user`, which locks first.
    SwitchUser,
    LogOut,
    Reboot,
    PowerOff,
}

impl Action {
    pub const ALL: [Self; 10] = [
        Self::AskSherlock,
        Self::About,
        Self::Settings,
        Self::Updates,
        Self::GameMode,
        Self::Lock,
        Self::SwitchUser,
        Self::LogOut,
        Self::Reboot,
        Self::PowerOff,
    ];

    /// The entries shown: all of them, but « Mode jeu » where the game mode is not installed.
    pub fn shown(game_mode: bool) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|a| game_mode || *a != Self::GameMode)
            .collect()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AskSherlock => text::ASK_SHERLOCK.get(),
            Self::About => text::ABOUT.get(),
            Self::Settings => text::SETTINGS.get(),
            Self::Updates => text::UPDATES.get(),
            Self::GameMode => text::GAME_MODE.get(),
            Self::Lock => text::LOCK.get(),
            Self::SwitchUser => text::SWITCH_USER.get(),
            Self::LogOut => text::LOG_OUT.get(),
            Self::Reboot => text::REBOOT.get(),
            Self::PowerOff => text::POWER_OFF.get(),
        }
    }

    /// The shortcuts the compositor binds, shown on their right as on macOS: Super+, and Super+L
    /// (lot Q-31). The board's Super+G for the game mode is not shown until the compositor binds it.
    pub fn trailing(self) -> Trailing<'static> {
        match self {
            Self::Settings => Trailing::Shortcut(text::SETTINGS_KEYS),
            Self::Lock => Trailing::Shortcut(text::LOCK_KEYS),
            _ => Trailing::None,
        }
    }

    /// The page of Control Room an entry opens: « À propos » shows the About page, « Réglages » the
    /// first one.
    pub fn page(self) -> Option<&'static str> {
        match self {
            Self::About => Some(crate::programs::ABOUT_PAGE),
            Self::Updates => Some(crate::programs::UPDATES_PAGE),
            _ => None,
        }
    }

    /// Something runs behind every entry shown.
    pub fn enabled(self) -> bool {
        true
    }

    /// Logging out and powering off lose unsaved work: a second click confirms them.
    pub fn needs_confirmation(self) -> bool {
        matches!(self, Self::LogOut | Self::Reboot | Self::PowerOff)
    }

    /// First entry of a group: a separator comes before it.
    pub fn starts_group(self) -> bool {
        matches!(self, Self::About | Self::Lock)
    }
}

/// How many updates wait, from the state the updater leaves (`available=N` of a result that is
/// `available`): 0 when the file is missing or says nothing.
pub fn pending_updates(state: &str) -> u32 {
    let mut result = "";
    let mut available = 0;
    for (key, value) in state.lines().filter_map(|line| line.split_once('=')) {
        match key {
            "result" => result = value,
            "available" => available = value.trim().parse().unwrap_or(0),
            _ => {}
        }
    }
    if result == "available" { available } else { 0 }
}

/// Room around the menu in its surface. In software, only the gap below the bar: the surface
/// is opaque there and holds no shadow (ADR 0018). On the GPU, the blurred shadow of the Menus
/// board, cut on the left where the screen ends.
pub fn margins(gpu: bool) -> Padding {
    if !gpu {
        return Padding {
            top: metrics::TOP_BAR_MENU_GAP,
            ..Padding::ZERO
        };
    }
    let shadow = Elevation::Menu.margins();
    Padding {
        left: shadow
            .left
            .min(metrics::TOP_BAR_MARGIN_SIDE + metrics::TOP_BAR_PADDING.0),
        ..shadow
    }
}

/// Size of the menu surface, `margins` included.
pub fn surface_size(margins: Padding, game_mode: bool) -> (u32, u32) {
    let (top, _, bottom) = metrics::MENU_HEADER_PADDING;
    let header = top + metrics::MENU_AVATAR + bottom;
    let separator = metrics::BORDER_WIDTH + 2.0 * metrics::MENU_SEPARATOR_MARGIN.0;
    let separators = 1 + Action::ALL.iter().filter(|a| a.starts_group()).count();
    let items = Action::shown(game_mode).len() as f32 * metrics::MENU_ITEM_HEIGHT;
    let height = 2.0 * metrics::MENU_PADDING + header + separators as f32 * separator + items;
    (
        (metrics::MENU_WIDTH + margins.left + margins.right) as u32,
        (height + margins.top + margins.bottom).ceil() as u32,
    )
}

/// Anchor rectangle of the menu surface in the bar surface (x, y, width, height). The menu
/// itself must land 6 below the Sherlock button, but its shadow starts left of and above the
/// bar surface, where xdg_positioner forbids an anchor rectangle. So the rectangle ends where
/// the surface starts, at the centre of its top edge, and the popup grows down from that point,
/// centred (anchor and gravity `Bottom`).
pub fn anchor_rect(margins: Padding) -> (i32, i32, u32, u32) {
    let (width, _) = surface_size(margins, false);
    let left = metrics::TOP_BAR_PADDING.0 - margins.left;
    let top = metrics::TOP_BAR_HEIGHT + metrics::TOP_BAR_MENU_GAP - margins.top;
    let centre = left as i32 + (width / 2) as i32;
    (centre - 1, 0, 2, top as u32)
}

/// The menu itself in its surface (x, y, width, height): the input region of the popup.
pub fn input_rect(margins: Padding, game_mode: bool) -> (i32, i32, i32, i32) {
    let (width, height) = surface_size(margins, game_mode);
    (
        margins.left as i32,
        margins.top as i32,
        width as i32 - (margins.left + margins.right) as i32,
        height as i32 - (margins.top + margins.bottom) as i32,
    )
}

/// A key that matters in the open menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Next,
    Previous,
    First,
    Last,
    Activate,
    Close,
    /// Left and Right: the menus of an application, from one to the next and into a submenu.
    Left,
    Right,
}

/// Menu keys: arrows, Home, End, Enter, Space, Escape. Tab goes through focus.
pub fn key(event: keyboard::Event) -> Option<Key> {
    let keyboard::Event::KeyPressed { key, .. } = event else {
        return None;
    };
    let IcedKey::Named(named) = key else {
        return None;
    };
    Some(match named {
        Named::ArrowDown => Key::Next,
        Named::ArrowUp => Key::Previous,
        Named::Home => Key::First,
        Named::End => Key::Last,
        Named::Enter | Named::Space => Key::Activate,
        Named::Escape => Key::Close,
        Named::ArrowLeft => Key::Left,
        Named::ArrowRight => Key::Right,
        _ => return None,
    })
}

/// Highlighted entry after `key`. Arrows wrap around and skip the entries that do nothing yet;
/// with no highlighted entry, Down takes the first one and Up the last one.
pub fn move_cursor(cursor: Option<usize>, key: Key, game_mode: bool) -> Option<usize> {
    let actions = Action::shown(game_mode);
    let usable: Vec<usize> = (0..actions.len())
        .filter(|i| actions[*i].enabled())
        .collect();
    let (first, last) = (*usable.first()?, *usable.last()?);
    let at = cursor.and_then(|c| usable.iter().position(|u| *u == c));
    match (key, at) {
        (Key::First, _) | (Key::Next, None) => Some(first),
        (Key::Last, _) | (Key::Previous, None) => Some(last),
        (Key::Next, Some(p)) => Some(usable.get(p + 1).copied().unwrap_or(first)),
        (Key::Previous, Some(0)) => Some(last),
        (Key::Previous, Some(p)) => Some(usable[p - 1]),
        (Key::Activate | Key::Close | Key::Left | Key::Right, _) => cursor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_walk_and_wrap() {
        assert_eq!(move_cursor(None, Key::Next, false), Some(0));
        assert_eq!(move_cursor(None, Key::Previous, false), Some(8));
        assert_eq!(move_cursor(Some(0), Key::Next, false), Some(1));
        assert_eq!(move_cursor(Some(8), Key::Next, false), Some(0));
        assert_eq!(move_cursor(Some(0), Key::Previous, false), Some(8));
        assert_eq!(move_cursor(Some(3), Key::First, false), Some(0));
        assert_eq!(move_cursor(Some(3), Key::Last, false), Some(8));
    }

    #[test]
    fn the_updates_waiting_are_read_from_the_updater_state() {
        assert_eq!(pending_updates("result=available\navailable=3\n"), 3);
        // Once installed or up to date, an old count says nothing.
        assert_eq!(pending_updates("result=installed\navailable=3\n"), 0);
        assert_eq!(pending_updates(""), 0);
        assert_eq!(pending_updates("result=available\navailable=x\n"), 0);
    }

    #[test]
    fn the_menu_follows_the_design_board() {
        let labels: Vec<_> = Action::shown(false).iter().map(|a| a.label()).collect();
        assert_eq!(labels[0], "Demander à Sherlock");
        assert_eq!(labels[1], "À propos de cet ordinateur");
        assert_eq!(labels[3], "Mises à jour");
        assert_eq!(labels[5], "Changer d'utilisateur");
        assert_eq!(labels[6], "Se déconnecter");
        assert_eq!(labels[7], "Redémarrer");
        assert_eq!(labels[8], "Éteindre");
        assert_eq!(Action::Lock.trailing(), Trailing::Shortcut(text::LOCK_KEYS));
        // Menus board: 256 wide; header of 54, three separators of 9 (under the header, before
        // « À propos » and before « Verrouiller »), nine entries of 30 without the game mode (the
        // board's seven, « Changer d'utilisateur » (ADR 0056), « Redémarrer » (lot D-71) and
        // « Demander à Sherlock » (lot A-32) added), padding of 6, plus the gap of 6 below the
        // bar.
        assert_eq!(
            surface_size(margins(false), false),
            (256, 6 + 12 + 54 + 27 + 270)
        );
    }

    #[test]
    fn the_game_mode_entry_comes_with_its_script_only() {
        assert_eq!(Action::shown(false).len(), 9);
        assert!(!Action::shown(false).contains(&Action::GameMode));
        let shown = Action::shown(true);
        assert_eq!(shown[4], Action::GameMode);
        assert_eq!(shown[4].label(), "Mode jeu");
        // One more entry of 30.
        let (_, without) = surface_size(margins(false), false);
        assert_eq!(surface_size(margins(false), true).1, without + 30);
        assert_eq!(move_cursor(Some(3), Key::Next, true), Some(4));
        assert_eq!(move_cursor(Some(3), Key::Next, false), Some(4));
        assert_eq!(move_cursor(Some(9), Key::Next, true), Some(0));
        assert_eq!(move_cursor(Some(8), Key::Next, false), Some(0));
    }

    /// Where the menu itself lands on the screen, from its surface and its margins.
    fn menu_on_screen(margins: Padding) -> (f32, f32) {
        let (width, _) = surface_size(margins, false);
        let (x, _, w, top) = anchor_rect(margins);
        assert_eq!(w, 2);
        assert_eq!(width % 2, 0, "an odd width cannot be centred exactly");
        let surface_left = metrics::TOP_BAR_MARGIN_SIDE + (x + 1) as f32 - (width / 2) as f32;
        let surface_top = metrics::TOP_BAR_MARGIN_TOP + top as f32;
        (surface_left + margins.left, surface_top + margins.top)
    }

    #[test]
    fn the_menu_lands_where_the_board_puts_it_with_or_without_its_shadow() {
        // Menus board: the menu at (18, 52).
        for gpu in [false, true] {
            assert_eq!(menu_on_screen(margins(gpu)), (18.0, 52.0), "gpu: {gpu}");
            let (x, y, _, height) = anchor_rect(margins(gpu));
            // xdg_positioner: the anchor rectangle stays inside the bar surface.
            assert!(x >= 0 && y >= 0 && height >= 1 && height as f32 <= metrics::TOP_BAR_HEIGHT);
        }
        // The input region is the menu alone: on the GPU, the room for the shadow lies over
        // the bar (from y 20 on the screen), which must keep its pointer.
        for gpu in [false, true] {
            let (x, y, width, _) = input_rect(margins(gpu), false);
            let (left, top) = menu_on_screen(margins(gpu));
            let surface_top = top - margins(gpu).top;
            assert_eq!((x, width), (margins(gpu).left as i32, 256));
            assert_eq!(surface_top + y as f32, 52.0);
            assert!(
                surface_top + y as f32 >= metrics::TOP_BAR_MARGIN_TOP + metrics::TOP_BAR_HEIGHT
            );
            assert_eq!(left, 18.0);
        }
        // On the GPU the surface holds the shadow: 54 of blur, offset 22 down, cut on the left
        // at the screen edge.
        let shadow = margins(true);
        assert_eq!(
            (shadow.left, shadow.top, shadow.right, shadow.bottom),
            (18.0, 32.0, 54.0, 76.0)
        );
    }
}
