//! Sherlock's words as Markdown (lot A-28d2): the renderer the launcher shares
//! (`sherlock_ui::sherlock::markdown`, lot A-31c); a link opens on a click only, a code block
//! has its « Copier ».

use iced::Element;
use iced::widget::markdown::Item;
use sherlock_ui::sherlock::markdown::{self, Actions};

use crate::app::Message;

impl Actions for Message {
    fn link(url: String) -> Self {
        Message::Link(url)
    }

    fn copy(code: String) -> Option<Self> {
        Some(Message::Copy(code))
    }
}

/// `items` shown.
pub fn view(items: &[Item]) -> Element<'_, Message> {
    markdown::view(items, false)
}
