//! The output of a finished block: its copied rows drawn as the grid draws its cells, as tall
//! as them. A drag selects text in it; the selection goes to the primary selection and stays
//! for « Copier » (Ctrl + Shift + C) until another one.

use alacritty_terminal::grid::Row;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::cell::{Cell, Flags};
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, mouse};
use sherlock_ui::terminal as look;

use crate::app::Message;
use crate::grid::cell_size;
use crate::paint::{Geometry, Painter, fill, styled_row};
use crate::pane::GridSize;

pub struct Output<'a> {
    rows: &'a [Row<Cell>],
    font_size: f32,
    /// What a selection reports: the pane and block.
    owner: (u64, u64),
}

pub fn output(rows: &[Row<Cell>], font_size: f32, owner: (u64, u64)) -> Output<'_> {
    Output {
        rows,
        font_size,
        owner,
    }
}

#[derive(Default)]
struct State {
    /// The cell pressed and the one under the pointer, while and after a drag.
    anchor: Option<(usize, usize)>,
    head: Option<(usize, usize)>,
    dragging: bool,
}

impl Output<'_> {
    fn columns(&self) -> usize {
        self.rows.iter().map(Row::len).max().unwrap_or(1)
    }

    fn geometry(&self, bounds: Rectangle) -> Geometry {
        Geometry {
            origin: bounds.position(),
            cell: cell_size(self.font_size),
            size: GridSize {
                columns: self.columns().max(1),
                lines: self.rows.len().max(1),
            },
        }
    }

    /// The text from `start` to `end` (line, column), both included, in reading order.
    fn text(&self, start: (usize, usize), end: (usize, usize)) -> String {
        let (start, end) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        let mut out = String::new();
        let last = end.0.min(self.rows.len().saturating_sub(1));
        for (line, row) in self.rows.iter().enumerate().take(last + 1).skip(start.0) {
            let from = if line == start.0 { start.1 } else { 0 };
            let to = if line == end.0 {
                end.1.min(row.len().saturating_sub(1))
            } else {
                row.len().saturating_sub(1)
            };
            let mut text = String::new();
            for column in from..=to {
                let cell = &row[Column(column)];
                if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER) {
                    text.push(cell.c);
                }
            }
            out.push_str(text.trim_end());
            let wrapped = row
                .last()
                .is_some_and(|c| c.flags.contains(Flags::WRAPLINE));
            if line != end.0 && !wrapped {
                out.push('\n');
            }
        }
        out
    }
}

impl Widget<Message, Theme, Renderer> for Output<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        let height = self.rows.len() as f32 * cell_size(self.font_size).1;
        Size::new(Length::Fill, Length::Fixed(height))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = self.size();
        layout::Node::new(limits.resolve(size.width, size.height, Size::ZERO))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let geometry = self.geometry(layout.bounds());
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(at) = cursor.position_over(layout.bounds()) {
                    let (line, column, _) = geometry.cell_at(at);
                    state.anchor = Some((line, column));
                    state.head = None;
                    state.dragging = true;
                    shell.request_redraw();
                } else if state.anchor.is_some() {
                    state.anchor = None;
                    state.head = None;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                if let Some(at) = cursor.position() {
                    let (line, column, _) = geometry.cell_at(at);
                    state.head = Some((line, column));
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                if let (Some(anchor), Some(head)) = (state.anchor, state.head)
                    && anchor != head
                {
                    let text = self.text(anchor, head);
                    shell.publish(Message::OutputSelected(self.owner, text));
                } else {
                    state.anchor = None;
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let Some(visible) = bounds.intersection(viewport) else {
            return;
        };
        let colors = look::colors();
        let geometry = self.geometry(bounds);
        let first = ((visible.y - bounds.y) / geometry.cell.1).floor().max(0.0) as usize;
        let last = (((visible.y + visible.height - bounds.y) / geometry.cell.1).ceil() as usize)
            .min(self.rows.len());
        let lines: Vec<_> = (first..last)
            .map(|line| (line, styled_row(&self.rows[line], colors)))
            .collect();
        let mut painter = Painter {
            renderer,
            geometry: &geometry,
            colors,
            font_size: self.font_size,
            clip: bounds,
        };
        for (line, row) in &lines {
            painter.backgrounds(*line, row);
        }
        if let (Some(anchor), Some(head)) = (state.anchor, state.head) {
            let (start, end) = if anchor <= head {
                (anchor, head)
            } else {
                (head, anchor)
            };
            for line in start.0.max(first)..=end.0.min(last.saturating_sub(1)) {
                let from = if line == start.0 { start.1 } else { 0 };
                let to = if line == end.0 {
                    end.1
                } else {
                    geometry.size.columns - 1
                };
                if to >= from {
                    fill(
                        painter.renderer,
                        geometry.snapped(line, from, to - from + 1),
                        colors.selection,
                    );
                }
            }
        }
        for (line, row) in &lines {
            painter.texts(*line, row);
        }
    }
}

impl<'a> From<Output<'a>> for Element<'a, Message> {
    fn from(output: Output<'a>) -> Self {
        Element::new(output)
    }
}
