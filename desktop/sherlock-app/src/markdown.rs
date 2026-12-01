//! Sherlock's words as Markdown (lot A-28d2), with iced's own parser and widgets: paragraphs,
//! emphasis, lists, tables, links, inline code and code blocks. A link opens on a click only; a
//! code block has its « Copier ». No syntax colours: iced's highlighter would pull syntect.

use iced::widget::markdown::{self, Item, Settings, Style, Text};
use iced::widget::{button, column, container, rich_text, row, scrollable, space};
use iced::{Element, Length, Padding, border};
use sherlock_ui::sherlock_app::{self as look, text as t};
use sherlock_ui::{color, component as ui, theme, typography};

use crate::app::Message;

/// How Sherlock's words look: the interface's fonts and colours.
pub fn settings() -> Settings {
    let p = color::palette();
    let style = Style {
        font: typography::UI,
        inline_code_highlight: iced::advanced::text::Highlight {
            background: iced::Color::from(p.inset).into(),
            border: border::rounded(look::INLINE_CODE_PADDING * 2.0),
        },
        inline_code_padding: Padding::from([0.0, look::INLINE_CODE_PADDING]),
        inline_code_color: p.text_code.into(),
        inline_code_font: typography::CODE,
        code_block_font: typography::CODE,
        link_color: p.blue_light.into(),
    };
    let mut settings = Settings::with_text_size(look::TEXT_SIZE, style);
    settings.code_size = typography::CODE_SIZE.into();
    settings.spacing = look::MARKDOWN_SPACING.into();
    settings
}

/// The window's way of showing an item.
struct Viewer;

impl<'a> markdown::Viewer<'a, Message> for Viewer {
    fn on_link_click(url: markdown::Uri) -> Message {
        Message::Link(url)
    }

    fn code_block(
        &self,
        settings: Settings,
        _language: Option<&'a str>,
        code: &'a str,
        lines: &'a [Text],
    ) -> Element<'a, Message> {
        let copy = button(ui::description(t::COPY.get()))
            .on_press(Message::Copy(code.to_owned()))
            .style(theme::toolbar_button);
        // In the code font, scrolled sideways when a line is long; on the window's code area,
        // not iced's own block.
        let code = Style {
            font: typography::CODE,
            ..settings.style
        };
        let lines = column(lines.iter().map(|line| {
            rich_text(line.spans(code))
                .on_link_click(Message::Link)
                .font(typography::CODE)
                .size(settings.code_size)
                .into()
        }));
        let block = scrollable(container(lines).padding(look::CODE_PADDING / 2.0)).direction(
            scrollable::Direction::Horizontal(scrollable::Scrollbar::default()),
        );
        container(column![row![space::horizontal(), copy], block])
            .padding(look::CODE_PADDING / 2.0)
            .width(Length::Fill)
            .style(theme::code_block)
            .into()
    }
}

/// `items` shown.
pub fn view<'a>(items: &'a [Item]) -> Element<'a, Message> {
    markdown::view_with(items, settings(), &Viewer)
}
