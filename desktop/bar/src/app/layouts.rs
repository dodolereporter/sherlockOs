//! The keyboard layout menu (lot I-02e), as macOS's Input menu: when the session has several
//! layouts, the one in use shows among the indicators (« FR »), and a click opens the list of
//! the layouts, the one in use checked; picking one asks the compositor for it
//! (`set_keyboard_layout` of `sherlock_shell_v1` version 7). No shortcut: the menu only. With a
//! single layout, nothing shows.
//!
//! The menu is shown by the popups of the global menu, as the menu of an icon of the
//! notification area: its tree is built here, under an address no application has.

use iced::widget::container;
use iced::{Element, Rectangle, Task};
use sherlock_ui::component::{self as ui};
use sherlock_ui::{color, panels, strings, typography};

use super::{Bar, Message};
use crate::dbusmenu::{Item, Toggle};
use crate::global_menu::{self, Anchor, ItemMenu};
use crate::locate::locate;
use crate::source::workspaces::{AppMenu, Layouts};

/// The address the keyboard menu is shown under: no bus name, so no application has it.
pub fn address() -> AppMenu {
    AppMenu {
        service: String::new(),
        path: String::from("/sherlockos/keyboard"),
        gtk: None,
    }
}

/// The menu of `layouts`: one entry each, by its name in the interface's language, the one in
/// use checked. Entry `i + 1` is layout `i`; the root is 0.
pub fn tree(layouts: &Layouts) -> Item {
    let children = layouts
        .list
        .iter()
        .enumerate()
        .map(|(index, (layout, variant))| Item {
            id: entry_id(index),
            label: strings::top_bar::keyboard_layout(layout, variant),
            toggle: Toggle::Radio(index == layouts.active),
            ..Item::default()
        })
        .collect();
    Item {
        id: 0,
        submenu: true,
        children,
        ..Item::default()
    }
}

fn entry_id(index: usize) -> i32 {
    i32::try_from(index).map_or(i32::MAX, |i| i.saturating_add(1))
}

/// The layout an entry of the menu stands for.
pub fn layout_of(entry: i32) -> Option<usize> {
    usize::try_from(entry.checked_sub(1)?).ok()
}

impl Bar {
    /// The layouts, when there are several: the indicator and its menu show only then.
    pub fn keyboard_layouts(&self) -> Option<&Layouts> {
        let layouts = &self.desktop.as_ref()?.keyboard;
        layouts.several().then_some(layouts)
    }

    /// The keyboard menu is the one shown.
    pub fn keyboard_menu_open(&self) -> bool {
        let shown = self.global.item.as_ref().map(|item| &item.address);
        shown == Some(&address()) && !self.global.levels.is_empty()
    }

    /// A click on the indicator: the menu opens under it, or closes.
    pub(super) fn toggle_keyboard_menu(&mut self) -> Task<Message> {
        if self.keyboard_menu_open() {
            return self.close_app_menus();
        }
        let (Some(layouts), Some(button)) = (self.keyboard_layouts(), self.keyboard_button) else {
            return Task::none();
        };
        let root = tree(layouts);
        // Under the button, slid left as much as the bar's right end asks: never past it.
        let entries: Vec<&Item> = root.shown().collect();
        let width = global_menu::width(&entries, &global_menu::measure);
        let x = button.x.min(self.bar_width() - width).max(0.0);
        let closed = self.drop_app_menus();
        self.global.item = Some(ItemMenu {
            address: address(),
            root: Some(root),
            anchor: Anchor::Bar(x),
        });
        closed.chain(self.open_level(0, 0, None))
    }

    /// The layout `index` picked: the compositor makes it the one in use, and tells it back.
    pub(super) fn pick_keyboard_layout(&mut self, index: usize) -> Task<Message> {
        tracing::debug!(index, "keyboard layout picked");
        crate::source::shell::set_keyboard_layout(index);
        self.close_app_menus()
    }

    /// The layout in use among the indicators, « FR », as a button that opens the menu.
    pub(super) fn view_keyboard(&self) -> Option<Element<'static, Message>> {
        let (layout, _) = self.keyboard_layouts()?.current()?;
        let p = color::palette();
        let code = ui::body(strings::top_bar::keyboard_code(layout))
            .font(typography::UI_SEMIBOLD)
            .color(p.text_secondary);
        let open = self.keyboard_menu_open();
        let button = panels::bar_button(container(code), open, Some(Message::ToggleKeyboardMenu));
        Some(locate(button, Message::KeyboardButton))
    }

    pub(super) fn keyboard_button_at(&mut self, bounds: Rectangle) {
        self.keyboard_button = Some(bounds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_lists_the_layouts_and_checks_the_one_in_use() {
        let layouts = Layouts::parse("us,fr", ",bepo", 1);
        assert!(layouts.several());
        let root = tree(&layouts);
        let labels: Vec<_> = root.shown().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["Anglais (États-Unis)", "Français – bepo"]);
        let checked: Vec<_> = root.shown().map(|i| i.toggle).collect();
        assert_eq!(checked, [Toggle::Radio(false), Toggle::Radio(true)]);
        assert_eq!(
            root.shown().map(|i| layout_of(i.id)).collect::<Vec<_>>(),
            [Some(0), Some(1)]
        );
        assert_eq!(layout_of(0), None, "the root is no layout");
        assert!(!Layouts::parse("fr", "", 0).several());
        assert!(!Layouts::parse("", "", 0).several());
    }
}
