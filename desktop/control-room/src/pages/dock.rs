//! The « Dock » page (lot D-26l): its size, its magnification, when it hides and its edge,
//! moved from « Apparence »; Sherlock and the downloads in it, and how the downloads stack shows
//! and opens. All in `dock.conf`, which the dock follows live (D-21k2: the same keys as the
//! stack's own menu).

use dock_config::stack::{Display, Sort, View};
use dock_config::{AutoHide, Position};
use iced::Element;
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::dock::text as dock;

use crate::app::{App, Change, Message};
use crate::search::Setting;
use crate::settings::File;

/// An order of the stack, as its menu shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortChoice(pub Sort);

impl std::fmt::Display for SortChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            Sort::Name => dock::SORT_NAME.get(),
            Sort::Added => dock::SORT_ADDED.get(),
            Sort::Modified => dock::SORT_MODIFIED.get(),
            Sort::Created => dock::SORT_CREATED.get(),
            Sort::Kind => dock::SORT_KIND.get(),
        })
    }
}

/// A way the stack opens, as its menu shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewChoice(pub View);

impl std::fmt::Display for ViewChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            View::Fan => dock::VIEW_FAN.get(),
            View::Grid => dock::VIEW_GRID.get(),
            View::List => dock::VIEW_LIST.get(),
            View::Automatic => dock::VIEW_AUTOMATIC.get(),
        })
    }
}

impl App {
    pub(crate) fn dock_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let s = &self.settings;
        let set = |change| self.message(change);
        let d = &s.dock;
        let hide = [
            (t::HIDE_NEVER, AutoHide::Never),
            (t::HIDE_SMART, AutoHide::Smart),
            (t::HIDE_ALWAYS, AutoHide::Always),
        ]
        .map(|(label, h)| (label, h == d.auto_hide, set(Change::AutoHide(h))));
        let edges = [
            (t::BOTTOM, Position::Bottom),
            (t::LEFT, Position::Left),
            (t::RIGHT, Position::Right),
            (t::TOP, Position::Top),
        ]
        .map(|(label, p)| (label, p == d.position, set(Change::Position(p))));
        let size = ui::slider(
            self.dock_size(),
            self.enabled(File::Dock, |v| Message::Set(Change::DockSize(v))),
        );
        let magnify = ui::toggle(
            d.magnification,
            self.enabled(File::Dock, |on| Message::Set(Change::Magnification(on))),
        );
        let factor = ui::slider(
            self.magnification_factor(),
            self.enabled(File::Dock, |v| Message::Set(Change::MagnificationFactor(v)))
                .filter(|_| d.magnification),
        );
        let dock_rows = vec![
            self.row(
                Setting::DockSize,
                width,
                t::DOCK_SIZE_HELP.get(),
                size,
                true,
            ),
            self.row(
                Setting::Magnification,
                width,
                t::MAGNIFICATION_HELP.get(),
                magnify.into(),
                false,
            ),
            self.row(
                Setting::MagnificationFactor,
                width,
                t::MAGNIFICATION_FACTOR_HELP.get(),
                factor,
                true,
            ),
            self.row(
                Setting::AutoHide,
                width,
                t::AUTO_HIDE_HELP.get(),
                ui::segmented(hide.to_vec()),
                true,
            ),
            self.row(
                Setting::Position,
                width,
                t::POSITION_HELP.get(),
                ui::segmented(edges.to_vec()),
                true,
            ),
        ];

        let switch = |on: bool, change: fn(bool) -> Message| -> Element<'_, Message> {
            ui::toggle(on, self.enabled(File::Dock, change)).into()
        };
        let stack = d.stack;
        let inside = vec![
            self.row(
                Setting::DockSherlock,
                width,
                t::DOCK_SHERLOCK_HELP.get(),
                switch(d.sherlock, |on| Message::Set(Change::DockSherlock(on))),
                false,
            ),
            self.row(
                Setting::StackShown,
                width,
                t::STACK_SHOWN_HELP.get(),
                switch(stack.shown, |on| Message::Set(Change::StackShown(on))),
                false,
            ),
        ];
        // How the stack shows and opens means nothing while it is out of the dock.
        let shown = |change| self.message(change).filter(|_| stack.shown);
        let displays = [
            (dock::DISPLAY_STACK, Display::Stack),
            (dock::DISPLAY_FOLDER, Display::Folder),
        ]
        .map(|(label, v)| (label, v == stack.display, shown(Change::StackDisplay(v))));
        let menus = self.can_change(File::Dock) && stack.shown;
        let view: Element<'_, Message> = match menus {
            true => self.dropdown(
                View::ALL.map(ViewChoice).to_vec(),
                Some(ViewChoice(stack.view)),
                |choice| Message::Set(Change::StackView(choice.0)),
                cr::DELAY_WIDTH,
            ),
            false => ui::description(ViewChoice(stack.view).to_string()).into(),
        };
        let sort: Element<'_, Message> = match menus {
            true => self.dropdown(
                Sort::ALL.map(SortChoice).to_vec(),
                Some(SortChoice(stack.sort)),
                |choice| Message::Set(Change::StackSort(choice.0)),
                cr::DELAY_WIDTH,
            ),
            false => ui::description(SortChoice(stack.sort).to_string()).into(),
        };
        let stack_rows = vec![
            self.row(
                Setting::StackView,
                width,
                t::STACK_VIEW_HELP.get(),
                view,
                false,
            ),
            self.row(
                Setting::StackDisplay,
                width,
                t::STACK_DISPLAY_HELP.get(),
                ui::segmented(displays.to_vec()),
                true,
            ),
            self.row(
                Setting::StackSort,
                width,
                t::STACK_SORT_HELP.get(),
                sort,
                false,
            ),
        ];
        vec![
            self.card(None, dock_rows),
            self.card(Some(t::IN_THE_DOCK.get()), inside),
            self.card(Some(t::DOWNLOADS_STACK.get()), stack_rows),
        ]
    }
}
