//! The dropdown lists of Control Room as real popups on Wayland (lot CR-01b, ADR 0029): the
//! list leaves the window, under its field, and the compositor flips or slides it at the
//! screen's edges. Under winit, the dropdowns stay iced's `pick_list`.

use iced::widget::container;
use iced::{Element, Length, Task, window};
use iced_exwlshell::actions::IcedNewPopupSettings;
use iced_exwlshell::reexport::{PixelSize, PopupAnchor, PopupGravity, Position};
use sherlock_ui::component as ui;
use sherlock_ui::list_button::{self, List};
use sherlock_ui::surface::Elevation;

use crate::app::{App, Message};

/// Rows of a list shown at most: the others scroll.
pub const ROWS: usize = 12;

impl App {
    /// A dropdown: its list in a popup on Wayland, iced's `pick_list` under winit. Choosing
    /// gives `on_choose`'s message, and closes the list.
    pub(crate) fn dropdown<'a, T>(
        &self,
        choices: Vec<T>,
        chosen: Option<T>,
        on_choose: impl Fn(T) -> Message + 'a,
        width: f32,
    ) -> Element<'a, Message>
    where
        T: ToString + PartialEq + Clone + 'a,
    {
        if !self.lists_in_popups() {
            return ui::dropdown(choices, chosen, on_choose, width);
        }
        list_button::list_button(
            choices,
            chosen,
            move |choice| Message::Picked(Box::new(on_choose(choice))),
            width,
            |list| Message::OpenList(Box::new(list)),
        )
    }

    /// Whether the lists are popups of their own: on Wayland, with `iced_exwlshell`.
    pub(crate) fn lists_in_popups(&self) -> bool {
        self.main.is_some()
    }

    /// Opens `list` under its field, in a popup that takes the keyboard (a grab): a click
    /// elsewhere closes it.
    pub(crate) fn open_list(&mut self, list: List<Message>) -> Task<Message> {
        let close = self.close_list();
        let Some(main) = self.main else {
            return close;
        };
        let margins = Elevation::Menu.margins();
        let height = list_button::list_height(list.labels.len(), ROWS);
        let size = PixelSize::try_px(
            (list.width + margins.left + margins.right).ceil() as u32,
            (height + margins.top + margins.bottom).ceil() as u32,
        );
        // The popup's corner where the list's box goes under the field, its shadow around;
        // flipped above the field at the bottom of the screen.
        let field = list.field;
        let anchor = (
            (field.x - margins.left).round() as i32,
            (field.y - margins.top).round() as i32,
            (field.width + margins.left + margins.right)
                .round()
                .max(1.0) as u32,
            (field.height + margins.top + margins.bottom)
                .round()
                .max(1.0) as u32,
        );
        let (Some(size), Some(rect)) = (size, PixelSize::try_px(anchor.2, anchor.3)) else {
            return close;
        };
        let settings =
            IcedNewPopupSettings::new(main, size, Position::new(anchor.0, anchor.1), rect)
                .anchor(PopupAnchor::BottomLeft)
                .gravity(PopupGravity::BottomRight);
        let id = window::Id::unique();
        self.list = Some((id, list));
        Task::batch([close, Task::done(Message::NewPopUp { settings, id })])
    }

    /// Closes the open list, if any.
    pub(crate) fn close_list(&mut self) -> Task<Message> {
        match self.list.take() {
            Some((id, _)) => Task::done(Message::RemoveWindow(id)),
            None => Task::none(),
        }
    }

    /// The compositor closed a popup (a click elsewhere): the list goes.
    pub(crate) fn popup_closed(&mut self, id: window::Id) {
        if self.list.as_ref().is_some_and(|(list, _)| *list == id) {
            self.list = None;
        }
    }

    /// The view of the list's popup, or `None` when `id` is not it.
    pub(crate) fn list_view(&self, id: window::Id) -> Option<Element<'_, Message>> {
        let (_, list) = self.list.as_ref().filter(|(list, _)| *list == id)?;
        let margins = Elevation::Menu.margins();
        Some(
            container(list_button::list_view(list, ROWS))
                .padding(margins)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        )
    }
}
