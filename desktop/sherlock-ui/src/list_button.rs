//! A dropdown whose list is a popup of its own (lot CR-01b): the closed field, which tells the
//! application where it is when pressed, so that the application opens the list under it, in
//! an `xdg_popup` (Control Room on Wayland). Under winit the dropdown stays iced's `pick_list`
//! (`component::dropdown`).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, renderer};
use iced::widget::{container, row, space};
use iced::{Alignment, Element, Event, Length, Rectangle, Renderer, Size, Theme};

use crate::animated::hoverable;
use crate::ellipsis::ellipsis;
use crate::icon::Icon;
use crate::{color, metrics, theme, typography};

/// The list of an open dropdown: the labels, the one chosen, and what choosing each does.
#[derive(Debug, Clone)]
pub struct List<Message> {
    pub labels: Vec<String>,
    pub chosen: Option<usize>,
    pub picks: Vec<Message>,
    /// The field, in the window: the list opens under it.
    pub field: Rectangle,
    pub width: f32,
}

/// The closed field of a dropdown: the chosen label and a chevron. A press on it gives the
/// list to `on_open`, with where the field is.
pub fn list_button<'a, T, Message>(
    choices: Vec<T>,
    chosen: Option<T>,
    on_choose: impl Fn(T) -> Message + 'a,
    width: f32,
    on_open: impl Fn(List<Message>) -> Message + 'a,
) -> Element<'a, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    Message: Clone + 'a,
{
    let index = chosen
        .as_ref()
        .and_then(|c| choices.iter().position(|choice| choice == c));
    let labels: Vec<String> = choices.iter().map(ToString::to_string).collect();
    let picks: Vec<Message> = choices.into_iter().map(&on_choose).collect();
    let label = index
        .and_then(|i| labels.get(i).cloned())
        .unwrap_or_default();
    let line = typography::UI_SIZE * typography::LINE_HEIGHT;
    let vertical = (metrics::BUTTON_HEIGHT - line) / 2.0;
    let field = container(
        row![
            ellipsis(label).font(typography::UI),
            space().width(Length::Fill),
            crate::component::icon(
                Icon::SortDown,
                metrics::ICON_SIZE,
                color::palette().text_tertiary
            ),
        ]
        .align_y(Alignment::Center),
    )
    .padding([vertical, metrics::BUTTON_PADDING])
    .width(width)
    .height(metrics::BUTTON_HEIGHT)
    .style(theme::list_field);
    let field = hoverable(field, color::palette().hover, metrics::BUTTON_RADIUS);
    Element::new(Bounded {
        content: field.into(),
        open: Box::new(move |field| {
            on_open(List {
                labels: labels.clone(),
                chosen: index,
                picks: picks.clone(),
                field,
                width,
            })
        }),
    })
}

/// `content`, telling where it is when pressed.
struct Bounded<'a, Message> {
    content: Element<'a, Message>,
    open: Box<dyn Fn(Rectangle) -> Message + 'a>,
}

impl<Message> Widget<Message, Theme, Renderer> for Bounded<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event
            && cursor.is_over(layout.bounds())
            && !shell.is_event_captured()
        {
            shell.publish((self.open)(layout.bounds()));
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

/// The open list: the labels as entries of a menu, the chosen one checked, at `width`; past
/// `rows` entries, they scroll.
pub fn list_view<'a, Message: Clone + 'a>(
    list: &'a List<Message>,
    rows: usize,
) -> Element<'a, Message> {
    let entries = list.labels.iter().enumerate().map(|(i, label)| {
        let trailing = if list.chosen == Some(i) {
            crate::component::Trailing::Checked
        } else {
            crate::component::Trailing::None
        };
        crate::component::menu_item(label, trailing, list.picks.get(i).cloned()).into()
    });
    let column = iced::widget::Column::with_children(entries);
    let shown = list.labels.len().min(rows) as f32 * metrics::MENU_ITEM_HEIGHT;
    let entries = crate::scroll::scroll(column).height(shown);
    crate::component::floating_menu([entries.into()], list.width)
}

/// Height of the open list's menu box, its rows shown at most `rows`.
pub fn list_height(count: usize, rows: usize) -> f32 {
    count.min(rows) as f32 * metrics::MENU_ITEM_HEIGHT
        + 2.0 * (metrics::MENU_PADDING + metrics::BORDER_WIDTH)
}
