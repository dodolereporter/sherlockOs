//! The grid of a pane, drawn and driven by the widget of this module: the cells as runs of
//! text of one style (a line costs a few texts, not one per cell), the backgrounds merged, the
//! selection, the search's matches, the link under the pointer and the cursor. The keys go to
//! the shell, the window's shortcuts to the window; the mouse selects, scrolls, or is reported
//! to a program that asked for it (Shift held selects anyway).

use std::time::{Duration, Instant};

use alacritty_terminal::grid::Scroll;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::Match;
use alacritty_terminal::vte::ansi::CursorShape;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::keyboard::{self, Modifiers};
use iced::mouse::{self, ScrollDelta};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme};
use sherlock_ui::terminal as look;

use crate::app::Message;
use crate::input::{self, Action};
use crate::paint::{Geometry, Painter, Styled, fill};
use crate::pane::{GridSize, Pane};
use crate::urls::{Link, Links};

/// Two clicks closer than this, on the same cell, make a double click.
const MULTI_CLICK: Duration = Duration::from_millis(400);

/// What the grid tells the window.
#[derive(Debug, Clone, PartialEq)]
pub enum GridEvent {
    /// Pressed: this pane takes the keyboard.
    Focus,
    /// The pane's room changed: the cells that fit it, and their size.
    Resize(GridSize, (f32, f32)),
    Shortcut(Action),
    /// A selection ended: it goes to the primary selection.
    Selected(String),
    /// The right button, where it was pressed in the window, and the link under it.
    Menu(iced::Point, Option<String>),
    Open(String),
}

/// The size of a cell for `size`: the advance of JetBrains Mono, bundled (a test measures it
/// with the renderer), and a line of whole pixels.
pub fn cell_size(size: f32) -> (f32, f32) {
    (size * look::ADVANCE, look::cell_height(size))
}

/// The search's matches on the screen, and the one chosen.
#[derive(Debug, Clone, Default)]
pub struct Highlights {
    pub matches: Vec<Match>,
    pub current: Option<Match>,
}

/// The grid of `pane`.
pub struct Grid<'a> {
    pane: &'a Pane,
    focused: bool,
    font_size: f32,
    highlights: Option<Highlights>,
    /// The cells the pane's room holds: what the shell is told.
    size: GridSize,
    /// Only the first rows of the screen, as tall as them: the prompt or the running command
    /// of a pane that shows blocks. The whole room otherwise.
    rows: Option<usize>,
    padding: (f32, f32),
    /// The rest of a command from the history, drawn after the cursor; the right arrow types it.
    ghost: Option<String>,
    /// The shell waits at its prompt: Ctrl + K and Ctrl + R are the window's.
    at_prompt: bool,
    /// The first screen row shown.
    first: usize,
}

/// The grid of `pane`, `size` cells of the room it is given.
pub fn grid<'a>(
    pane: &'a Pane,
    focused: bool,
    font_size: f32,
    highlights: Option<Highlights>,
    size: GridSize,
) -> Grid<'a> {
    Grid {
        pane,
        focused,
        font_size,
        highlights,
        size,
        rows: None,
        padding: (look::PADDING, look::PADDING),
        ghost: None,
        at_prompt: false,
        first: 0,
    }
}

impl Grid<'_> {
    /// Shows the first `rows` rows only, without room around them.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = Some(rows.max(1));
        self.padding = (0.0, 0.0);
        self
    }

    /// Starts at screen row `first`: the rows above (the command's line) are the header's.
    pub fn from_row(mut self, first: usize) -> Self {
        self.first = first;
        self
    }

    /// At the prompt, with what the history suggests after the cursor.
    pub fn prompt(mut self, ghost: Option<String>) -> Self {
        self.at_prompt = true;
        self.ghost = ghost.filter(|g| !g.is_empty());
        self
    }

    pub fn padding(mut self, x: f32, y: f32) -> Self {
        self.padding = (x, y);
        self
    }

    fn geometry(&self, bounds: Rectangle) -> Geometry {
        let lift = self.first as f32 * self.cell().1;
        Geometry {
            origin: iced::Point::new(bounds.x + self.padding.0, bounds.y + self.padding.1 - lift),
            cell: self.cell(),
            size: GridSize {
                columns: self.size.columns,
                lines: (self.first + self.rows.unwrap_or(self.size.lines)).min(self.size.lines),
            },
        }
    }
}

/// What the widget keeps between frames.
#[derive(Default)]
struct State {
    modifiers: Modifiers,
    /// The left button is held: a selection or a report follows the pointer.
    dragging: bool,
    /// The last press: when, where, and how many in a row.
    last_click: Option<(Instant, Point, u8)>,
    /// The cell last reported to a program, so that a move inside it says nothing.
    reported: Option<Point>,
    /// Pixels of a smooth scroll not yet a line.
    scrolled: f32,
    hovered: Option<Link>,
    links: Links,
}

/// The point of the grid at screen line `line`, the view scrolled by `offset`.
fn grid_point(line: usize, column: usize, offset: usize) -> Point {
    Point::new(Line(line as i32 - offset as i32), Column(column))
}

/// xterm's code of a mouse button with the modifiers.
fn button_code(button: u8, modifiers: Modifiers) -> u8 {
    button
        + 4 * u8::from(modifiers.shift())
        + 8 * u8::from(modifiers.alt())
        + 16 * u8::from(modifiers.control())
}

/// A mouse report: SGR when the program asked for it (`released` ends with `m`), else the
/// classic bytes, in UTF-8 when asked for.
pub fn mouse_report(
    mode: TermMode,
    code: u8,
    line: usize,
    column: usize,
    released: bool,
) -> Option<Vec<u8>> {
    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if released { 'm' } else { 'M' };
        let text = format!("\x1b[<{code};{};{}{end}", column + 1, line + 1);
        return Some(text.into_bytes());
    }
    let code = if released { 3 + (code & !3) } else { code };
    let mut bytes = b"\x1b[M".to_vec();
    bytes.push(32 + code);
    for value in [column + 1, line + 1] {
        let value = 32 + value;
        if mode.contains(TermMode::UTF8_MOUSE) {
            let c = char::from_u32(u32::try_from(value).ok()?)?;
            let mut buffer = [0; 4];
            bytes.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
        } else {
            bytes.push(u8::try_from(value).ok()?);
        }
    }
    Some(bytes)
}

impl Grid<'_> {
    fn cell(&self) -> (f32, f32) {
        cell_size(self.font_size)
    }

    fn publish(&self, shell: &mut Shell<'_, Message>, event: GridEvent) {
        shell.publish(Message::Grid(self.pane.id, event));
    }

    /// Whether the mouse goes to the program rather than to the selection.
    fn reporting(&self, state: &State) -> bool {
        self.pane.mode().intersects(TermMode::MOUSE_MODE) && !state.modifiers.shift()
    }

    fn report(&self, code: u8, line: usize, column: usize, released: bool) {
        if let Some(bytes) = mouse_report(self.pane.mode(), code, line, column, released) {
            self.pane.write(bytes);
        }
    }

    fn keyboard(&self, event: &keyboard::Event, state: &mut State, shell: &mut Shell<'_, Message>) {
        match event {
            keyboard::Event::ModifiersChanged(modifiers) => state.modifiers = *modifiers,
            keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                text,
                ..
            } if self.focused && !shell.is_event_captured() => {
                let accept = matches!(key, keyboard::Key::Named(keyboard::key::Named::ArrowRight))
                    && modifiers.is_empty();
                if let (true, Some(ghost)) = (accept, &self.ghost) {
                    self.pane.write(ghost.clone().into_bytes());
                } else if let Some(action) = self
                    .at_prompt
                    .then(|| input::prompt_shortcut(key, *modifiers))
                    .flatten()
                {
                    self.publish(shell, GridEvent::Shortcut(action));
                } else if let Some(action) = input::shortcut(key, *physical_key, *modifiers) {
                    self.publish(shell, GridEvent::Shortcut(action));
                } else if let Some(bytes) =
                    input::bytes(key, text.as_deref(), *modifiers, self.pane.mode())
                {
                    self.pane.write(bytes);
                    state.hovered = None;
                }
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn press(
        &self,
        state: &mut State,
        geometry: &Geometry,
        at: iced::Point,
        button: mouse::Button,
        shell: &mut Shell<'_, Message>,
    ) {
        let (line, column, left) = geometry.cell_at(at);
        let side = if left { Side::Left } else { Side::Right };
        let offset = self.pane.term.lock().grid().display_offset();
        let point = grid_point(line, column, offset);
        if !self.focused {
            self.publish(shell, GridEvent::Focus);
        }
        if self.reporting(state) {
            let code = match button {
                mouse::Button::Left => 0,
                mouse::Button::Middle => 1,
                mouse::Button::Right => 2,
                _ => return,
            };
            if self.pane.mode().contains(TermMode::MOUSE_REPORT_CLICK)
                || self
                    .pane
                    .mode()
                    .intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
            {
                self.report(button_code(code, state.modifiers), line, column, false);
            }
            state.dragging = button == mouse::Button::Left;
            state.reported = Some(point);
            return;
        }
        match button {
            mouse::Button::Left => {
                if state.modifiers.control()
                    && let Some(link) = state.hovered.clone()
                {
                    self.publish(shell, GridEvent::Open(link.url));
                    return;
                }
                let now = Instant::now();
                let count = match state.last_click {
                    Some((when, last, count)) if now - when < MULTI_CLICK && last == point => {
                        count % 3 + 1
                    }
                    _ => 1,
                };
                state.last_click = Some((now, point, count));
                let kind = match count {
                    2 => SelectionType::Semantic,
                    3 => SelectionType::Lines,
                    _ if state.modifiers.control() => SelectionType::Block,
                    _ => SelectionType::Simple,
                };
                self.pane.term.lock().selection = Some(Selection::new(kind, point, side));
                state.dragging = true;
            }
            mouse::Button::Middle => self.publish(shell, GridEvent::Shortcut(Action::PastePrimary)),
            mouse::Button::Right => {
                let link = self.link_at(state, point).map(|l| l.url);
                self.publish(shell, GridEvent::Menu(at, link));
            }
            _ => {}
        }
        shell.request_redraw();
    }

    fn release(
        &self,
        state: &mut State,
        geometry: &Geometry,
        at: iced::Point,
        button: mouse::Button,
        shell: &mut Shell<'_, Message>,
    ) {
        let was_dragging = std::mem::take(&mut state.dragging);
        if self.reporting(state) {
            let (line, column, _) = geometry.cell_at(at);
            let code = match button {
                mouse::Button::Left => 0,
                mouse::Button::Middle => 1,
                mouse::Button::Right => 2,
                _ => return,
            };
            self.report(button_code(code, state.modifiers), line, column, true);
            return;
        }
        if button != mouse::Button::Left || !was_dragging {
            return;
        }
        let mut term = self.pane.term.lock();
        if term.selection.as_ref().is_some_and(Selection::is_empty) {
            term.selection = None;
        }
        if let Some(text) = term.selection_to_string().filter(|t| !t.is_empty()) {
            drop(term);
            self.publish(shell, GridEvent::Selected(text));
        }
        shell.request_redraw();
    }

    fn moved(
        &self,
        state: &mut State,
        geometry: &Geometry,
        at: iced::Point,
        shell: &mut Shell<'_, Message>,
    ) {
        let (line, column, left) = geometry.cell_at(at);
        let side = if left { Side::Left } else { Side::Right };
        let offset = self.pane.term.lock().grid().display_offset();
        let point = grid_point(line, column, offset);
        if self.reporting(state) {
            let mode = self.pane.mode();
            let wanted = mode.contains(TermMode::MOUSE_MOTION)
                || (state.dragging && mode.contains(TermMode::MOUSE_DRAG));
            if wanted && state.reported != Some(point) {
                // 32 marks a move; 3 with no button held.
                let button = if state.dragging { 0 } else { 3 };
                self.report(
                    button_code(32 + button, state.modifiers),
                    line,
                    column,
                    false,
                );
                state.reported = Some(point);
            }
            return;
        }
        if state.dragging {
            let mut term = self.pane.term.lock();
            if let Some(selection) = term.selection.as_mut() {
                selection.update(point, side);
            }
            // Past the top or the bottom, the view scrolls with the selection.
            if at.y < geometry.origin.y {
                term.scroll_display(Scroll::Delta(1));
            } else if at.y > geometry.origin.y + geometry.size.lines as f32 * geometry.cell.1 {
                term.scroll_display(Scroll::Delta(-1));
            }
            shell.request_redraw();
            return;
        }
        let hovered = self.link_at(state, point);
        if hovered != state.hovered {
            state.hovered = hovered;
            shell.request_redraw();
        }
    }

    fn link_at(&self, state: &mut State, point: Point) -> Option<Link> {
        let term = self.pane.term.lock();
        state.links.at(&*term, point)
    }

    fn wheel(
        &self,
        state: &mut State,
        geometry: &Geometry,
        at: iced::Point,
        delta: ScrollDelta,
        shell: &mut Shell<'_, Message>,
    ) {
        let lines = match delta {
            ScrollDelta::Lines { y, .. } => {
                state.scrolled = 0.0;
                y.round() as i32
            }
            ScrollDelta::Pixels { y, .. } => {
                state.scrolled += y;
                let whole = (state.scrolled / geometry.cell.1).trunc();
                state.scrolled -= whole * geometry.cell.1;
                whole as i32
            }
        };
        if lines == 0 {
            return;
        }
        let mode = self.pane.mode();
        if self.reporting(state) {
            let (line, column, _) = geometry.cell_at(at);
            let button = if lines > 0 { 64 } else { 65 };
            for _ in 0..lines.unsigned_abs() {
                self.report(button_code(button, state.modifiers), line, column, false);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            // less, man and their kind scroll with the arrows on the other screen.
            let arrow = match (lines > 0, mode.contains(TermMode::APP_CURSOR)) {
                (true, true) => "\x1bOA",
                (true, false) => "\x1b[A",
                (false, true) => "\x1bOB",
                (false, false) => "\x1b[B",
            };
            let count = lines.unsigned_abs() as usize * look::WHEEL_LINES as usize;
            self.pane.write(arrow.repeat(count).into_bytes());
        } else {
            let step = match delta {
                ScrollDelta::Lines { .. } => lines * look::WHEEL_LINES,
                ScrollDelta::Pixels { .. } => lines,
            };
            self.pane.scroll(step);
        }
        shell.request_redraw();
    }
}

impl Widget<Message, Theme, Renderer> for Grid<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        match self.rows {
            Some(rows) => Size::new(
                Length::Fill,
                Length::Fixed(rows as f32 * self.cell().1 + 2.0 * self.padding.1),
            ),
            None => Size::new(Length::Fill, Length::Fill),
        }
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
        let bounds = layout.bounds();
        let geometry = self.geometry(bounds);
        // The room changed (the window, a split, a zoom): the grid follows.
        if self.size != self.pane.size() || geometry.cell != self.pane.cell() {
            self.publish(shell, GridEvent::Resize(self.size, geometry.cell));
        }
        match event {
            Event::Keyboard(event) => self.keyboard(event, state, shell),
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                if let Some(at) = cursor.position_over(bounds) {
                    self.press(state, &geometry, at, *button, shell);
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(button)) => {
                if let Some(at) = cursor.position() {
                    self.release(state, &geometry, at, *button, shell);
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(at) = cursor.position()
                    && (state.dragging || cursor.is_over(bounds))
                {
                    self.moved(state, &geometry, at, shell);
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                // Among blocks, the wheel scrolls them, unless a program wants it.
                let ours = self.rows.is_none()
                    || self.reporting(state)
                    || self.pane.mode().contains(TermMode::ALT_SCREEN);
                if ours && let Some(at) = cursor.position_over(bounds) {
                    self.wheel(state, &geometry, at, *delta, shell);
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if !cursor.is_over(layout.bounds()) {
            mouse::Interaction::None
        } else if state.hovered.is_some() && state.modifiers.control() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Text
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
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let colors = look::colors();
        if self.rows.is_none() {
            fill(renderer, bounds, colors.background);
        }
        let geometry = self.geometry(bounds);
        let term = self.pane.term.lock();
        let content = term.renderable_content();
        let offset = content.display_offset;
        let mut painter = Painter {
            renderer,
            geometry: &geometry,
            colors,
            font_size: self.font_size,
            clip: bounds,
        };
        let visible = |point: Point| {
            let line = point.line.0 + offset as i32;
            (self.first as i32..geometry.size.lines as i32)
                .contains(&line)
                .then_some(line as usize)
        };
        let current_match = self.highlights.as_ref().and_then(|h| h.current.clone());
        let mut lines: Vec<(usize, Vec<Styled>)> = Vec::with_capacity(geometry.size.lines);
        let cursor_point = content.cursor.point;
        let mut under_cursor: Option<Styled> = None;
        for indexed in content.display_iter {
            let Some(line) = visible(indexed.point) else {
                continue;
            };
            if lines.last().is_none_or(|(l, _)| *l != line) {
                lines.push((line, Vec::with_capacity(geometry.size.columns)));
            }
            let Some(mut styled) =
                Styled::of(indexed.cell, indexed.point.column.0, colors, content.colors)
            else {
                continue;
            };
            // The chosen match is dark on amber.
            if current_match
                .as_ref()
                .is_some_and(|m| m.contains(&indexed.point))
            {
                styled.fg = colors.search_current_text;
            }
            if indexed.point == cursor_point {
                under_cursor = Some(styled.clone());
            }
            if let Some((_, row)) = lines.last_mut() {
                row.push(styled);
            }
        }
        // The backgrounds, then the search's matches and the selection, then the text over them.
        for (line, row) in &lines {
            painter.backgrounds(*line, row);
        }
        if let Some(highlights) = &self.highlights {
            for found in &highlights.matches {
                painter.range(found, offset, colors.search_match);
            }
            if let Some(found) = &highlights.current {
                painter.range(found, offset, colors.search_current);
            }
        }
        if let Some(selection) = content.selection {
            let range = selection.start..=selection.end;
            if selection.is_block {
                let (left, right) = (selection.start.column.0, selection.end.column.0);
                for line in selection.start.line.0..=selection.end.line.0 {
                    let point = Point::new(Line(line), Column(left));
                    if let Some(screen) = visible(point) {
                        let width = right.saturating_sub(left) + 1;
                        fill(
                            painter.renderer,
                            geometry.rect(screen, left, width),
                            colors.selection,
                        );
                    }
                }
            } else {
                painter.range(&range, offset, colors.selection);
            }
        }
        for (line, row) in &lines {
            painter.texts(*line, row);
        }
        if let Some(link) = &state.hovered {
            painter.underline(&link.range, offset, colors.link);
        }
        let shape = content.cursor.shape;
        if shape != CursorShape::Hidden
            && let Some(line) = visible(cursor_point)
        {
            let width = under_cursor.as_ref().map_or(1, |c| c.width);
            let rect = geometry.rect(line, cursor_point.column.0, width);
            let shape = if self.focused {
                shape
            } else {
                CursorShape::HollowBlock
            };
            painter.cursor(rect, shape, under_cursor);
            if let Some(ghost) = &self.ghost {
                let column = cursor_point.column.0 + 1;
                let width = ghost.chars().count();
                let tint = sherlock_ui::color::palette().text_line_number;
                painter.text(line, column, width, ghost.clone(), tint, Flags::empty());
            }
        }
    }
}

impl<'a> From<Grid<'a>> for Element<'a, Message> {
    fn from(grid: Grid<'a>) -> Self {
        Element::new(grid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_reports_in_sgr_and_in_the_classic_bytes() {
        let sgr = TermMode::SGR_MOUSE;
        assert_eq!(mouse_report(sgr, 0, 4, 9, false).unwrap(), b"\x1b[<0;10;5M");
        assert_eq!(mouse_report(sgr, 0, 4, 9, true).unwrap(), b"\x1b[<0;10;5m");
        assert_eq!(
            mouse_report(sgr, 64, 0, 0, false).unwrap(),
            b"\x1b[<64;1;1M"
        );
        let classic = TermMode::empty();
        assert_eq!(mouse_report(classic, 0, 0, 0, false).unwrap(), b"\x1b[M !!");
        // A release is button 3 in the classic encoding.
        assert_eq!(mouse_report(classic, 0, 0, 0, true).unwrap(), b"\x1b[M#!!");
        // Past column 223 only UTF-8 can say it.
        assert_eq!(mouse_report(classic, 0, 0, 300, false), None);
        let utf8 = mouse_report(TermMode::UTF8_MOUSE, 0, 0, 300, false).unwrap();
        assert_eq!(String::from_utf8(utf8).unwrap(), "\x1b[M \u{14d}!");
    }

    #[test]
    fn the_cell_under_the_pointer() {
        let geometry = Geometry {
            origin: iced::Point::new(8.0, 8.0),
            cell: (8.0, 18.0),
            size: GridSize {
                columns: 100,
                lines: 20,
            },
        };
        let (line, column, left) =
            geometry.cell_at(iced::Point::new(8.0 + 8.0 * 3.0 + 6.0, 8.0 + 18.0 * 2.0));
        assert_eq!((line, column, left), (2, 3, false));
        assert_eq!(button_code(0, Modifiers::CTRL), 16);
    }
}
