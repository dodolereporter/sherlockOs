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
use iced::advanced::renderer::{self, Quad};
use iced::advanced::text::{self as core_text, Renderer as _};
use iced::advanced::widget::{Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget};
use iced::keyboard::{self, Modifiers};
use iced::mouse::{self, ScrollDelta};
use iced::widget::text::{LineHeight, Shaping, Wrapping};
use iced::{
    Background, Element, Event, Font, Length, Pixels, Rectangle, Renderer, Size, Theme, alignment,
    font,
};
use sherlock_ui::color::Color;
use sherlock_ui::terminal::{self as look, Colors};
use sherlock_ui::typography;

use crate::app::Message;
use crate::input::{self, Action};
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
}

pub fn grid<'a>(
    pane: &'a Pane,
    focused: bool,
    font_size: f32,
    highlights: Option<Highlights>,
) -> Grid<'a> {
    Grid {
        pane,
        focused,
        font_size,
        highlights,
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

/// Where the cells start inside the widget, and their size.
struct Geometry {
    origin: iced::Point,
    cell: (f32, f32),
    size: GridSize,
}

impl Geometry {
    fn of(bounds: Rectangle, cell: (f32, f32)) -> Self {
        let size = GridSize::fitting(
            bounds.width - 2.0 * look::PADDING,
            bounds.height - 2.0 * look::PADDING,
            cell,
        );
        Self {
            origin: iced::Point::new(bounds.x + look::PADDING, bounds.y + look::PADDING),
            cell,
            size,
        }
    }

    /// The cell under `position` on the screen (line 0 at the top), and its side.
    fn cell_at(&self, position: iced::Point) -> (usize, usize, Side) {
        let x = (position.x - self.origin.x).max(0.0);
        let y = (position.y - self.origin.y).max(0.0);
        let column = ((x / self.cell.0) as usize).min(self.size.columns - 1);
        let line = ((y / self.cell.1) as usize).min(self.size.lines - 1);
        let side = if x - column as f32 * self.cell.0 < self.cell.0 / 2.0 {
            Side::Left
        } else {
            Side::Right
        };
        (line, column, side)
    }

    fn rect(&self, line: usize, column: usize, width: usize) -> Rectangle {
        Rectangle {
            x: self.origin.x + column as f32 * self.cell.0,
            y: self.origin.y + line as f32 * self.cell.1,
            width: width as f32 * self.cell.0,
            height: self.cell.1,
        }
    }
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
                if let Some(action) = input::shortcut(key, *physical_key, *modifiers) {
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
        let (line, column, side) = geometry.cell_at(at);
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
        let (line, column, side) = geometry.cell_at(at);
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
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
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
        let geometry = Geometry::of(bounds, self.cell());
        // The room changed (the window, a split, a zoom): the grid follows.
        if geometry.size != self.pane.size() || geometry.cell != self.pane.cell() {
            self.publish(shell, GridEvent::Resize(geometry.size, geometry.cell));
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
                if let Some(at) = cursor.position_over(bounds) {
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
        fill(renderer, bounds, colors.background);
        let geometry = Geometry::of(bounds, self.cell());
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
            (0..geometry.size.lines as i32)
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
            let cell = indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let (mut fg, bg) =
                crate::colors::cell(colors, content.colors, cell.fg, cell.bg, cell.flags);
            // The chosen match is dark on amber.
            if current_match
                .as_ref()
                .is_some_and(|m| m.contains(&indexed.point))
            {
                fg = colors.search_current_text;
            }
            let mut text = String::from(cell.c);
            if let Some(extra) = cell.zerowidth() {
                text.extend(extra);
            }
            let styled = Styled {
                column: indexed.point.column.0,
                width: if cell.flags.contains(Flags::WIDE_CHAR) {
                    2
                } else {
                    1
                },
                text,
                fg,
                bg,
                flags: cell.flags,
            };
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
        }
    }
}

/// A cell ready to draw.
#[derive(Debug, Clone)]
struct Styled {
    column: usize,
    width: usize,
    text: String,
    fg: Color,
    bg: Color,
    flags: Flags,
}

impl Styled {
    /// Whether `next` continues this run of text: the same style, both plain narrow ASCII.
    fn joins(&self, next: &Self) -> bool {
        let style = Flags::BOLD | Flags::ITALIC | Flags::ALL_UNDERLINES | Flags::STRIKEOUT;
        self.fg == next.fg
            && (self.flags & style) == (next.flags & style)
            && self.width == 1
            && next.width == 1
            && next.column == self.column + 1
            && self.text.is_ascii()
            && next.text.is_ascii()
    }
}

/// Which arms a box-drawing character has, and whether they are heavy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxLines {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub heavy: bool,
}

/// The arms of the light and heavy lines, corners, tees and crosses (rounded corners as square
/// ones); `None` for any other character, left to the font.
pub fn box_lines(c: char) -> Option<BoxLines> {
    let arms = |left, right, up, down, heavy| BoxLines {
        left,
        right,
        up,
        down,
        heavy,
    };
    Some(match c {
        '─' => arms(true, true, false, false, false),
        '━' => arms(true, true, false, false, true),
        '│' => arms(false, false, true, true, false),
        '┃' => arms(false, false, true, true, true),
        '┌' | '╭' => arms(false, true, false, true, false),
        '┏' => arms(false, true, false, true, true),
        '┐' | '╮' => arms(true, false, false, true, false),
        '┓' => arms(true, false, false, true, true),
        '└' | '╰' => arms(false, true, true, false, false),
        '┗' => arms(false, true, true, false, true),
        '┘' | '╯' => arms(true, false, true, false, false),
        '┛' => arms(true, false, true, false, true),
        '├' => arms(false, true, true, true, false),
        '┣' => arms(false, true, true, true, true),
        '┤' => arms(true, false, true, true, false),
        '┫' => arms(true, false, true, true, true),
        '┬' => arms(true, true, false, true, false),
        '┳' => arms(true, true, false, true, true),
        '┴' => arms(true, true, true, false, false),
        '┻' => arms(true, true, true, false, true),
        '┼' => arms(true, true, true, true, false),
        '╋' => arms(true, true, true, true, true),
        _ => return None,
    })
}

fn fill(renderer: &mut Renderer, bounds: Rectangle, tint: Color) {
    if tint.a <= 0.0 {
        return;
    }
    <Renderer as renderer::Renderer>::fill_quad(
        renderer,
        Quad {
            bounds,
            ..Quad::default()
        },
        Background::Color(tint.into()),
    );
}

struct Painter<'a, 'b> {
    renderer: &'a mut Renderer,
    geometry: &'b Geometry,
    colors: &'b Colors,
    font_size: f32,
    clip: Rectangle,
}

impl Painter<'_, '_> {
    /// The backgrounds of a line, merged where they agree.
    fn backgrounds(&mut self, line: usize, cells: &[Styled]) {
        let mut start = 0;
        while start < cells.len() {
            let bg = cells[start].bg;
            let mut end = start;
            while end + 1 < cells.len()
                && cells[end + 1].bg == bg
                && cells[end + 1].column == cells[end].column + cells[end].width
            {
                end += 1;
            }
            if bg != self.colors.background {
                let first = cells[start].column;
                let last = cells[end].column + cells[end].width;
                fill(
                    self.renderer,
                    self.geometry.rect(line, first, last - first),
                    bg,
                );
            }
            start = end + 1;
        }
    }

    /// The runs of text of a line.
    fn texts(&mut self, line: usize, cells: &[Styled]) {
        let mut start = 0;
        while start < cells.len() {
            let mut end = start;
            while end + 1 < cells.len() && cells[end].joins(&cells[end + 1]) {
                end += 1;
            }
            let run = &cells[start..=end];
            // The lines of a frame are drawn, not taken from the font: they meet across cells.
            if let [cell] = run
                && let Some(lines) = cell.text.chars().next().and_then(box_lines)
            {
                let rect = self.geometry.rect(line, cell.column, 1);
                self.box_lines(rect, lines, cell.fg);
                start = end + 1;
                continue;
            }
            let text: String = run.iter().map(|c| c.text.as_str()).collect();
            let width = run.iter().map(|c| c.width).sum();
            self.text(line, run[0].column, width, text, run[0].fg, run[0].flags);
            start = end + 1;
        }
    }

    /// The arms of a box-drawing character, from the middle of its cell to its edges.
    fn box_lines(&mut self, rect: Rectangle, lines: BoxLines, tint: Color) {
        let width = if lines.heavy {
            2.0 * look::STROKE
        } else {
            look::STROKE
        };
        let middle_x = (rect.x + rect.width / 2.0 - width / 2.0).round();
        let middle_y = (rect.y + rect.height / 2.0 - width / 2.0).round();
        let (left, right) = (rect.x, rect.x + rect.width);
        let (top, bottom) = (rect.y, rect.y + rect.height);
        let mut arm = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let bounds = Rectangle::new(iced::Point::new(x0, y0), Size::new(x1 - x0, y1 - y0));
            fill(self.renderer, bounds, tint);
        };
        if lines.left {
            arm(left, middle_y, middle_x + width, middle_y + width);
        }
        if lines.right {
            arm(middle_x, middle_y, right, middle_y + width);
        }
        if lines.up {
            arm(middle_x, top, middle_x + width, middle_y + width);
        }
        if lines.down {
            arm(middle_x, middle_y, middle_x + width, bottom);
        }
    }

    fn text(
        &mut self,
        line: usize,
        column: usize,
        width: usize,
        text: String,
        fg: Color,
        flags: Flags,
    ) {
        let rect = self.geometry.rect(line, column, width);
        if flags.intersects(Flags::ALL_UNDERLINES) {
            self.stroke(rect, 0.84, fg);
        }
        if flags.contains(Flags::STRIKEOUT) {
            self.stroke(rect, 0.5, fg);
        }
        if text.trim().is_empty() {
            return;
        }
        let ascii = text.is_ascii();
        // Bold is drawn twice, a little apart: a bold face looked up may come from another
        // family, of other widths, when JetBrains Mono's is not installed.
        let font = Font {
            style: if flags.contains(Flags::ITALIC) {
                font::Style::Italic
            } else {
                font::Style::Normal
            },
            ..typography::CODE
        };
        let size = typography::at_least_a_pixel(self.font_size);
        let passes: &[f32] = if flags.contains(Flags::BOLD) {
            &[0.0, look::BOLD_OFFSET]
        } else {
            &[0.0]
        };
        for &offset in passes {
            self.renderer.fill_text(
                core_text::Text {
                    content: text.clone(),
                    // Room for a wider fallback glyph: what passes the cells is clipped by the pane.
                    bounds: Size::new(rect.width + self.geometry.cell.0, rect.height),
                    size: Pixels(size),
                    line_height: LineHeight::Absolute(Pixels(self.geometry.cell.1)),
                    font,
                    align_x: core_text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    // ASCII without shaping: no ligature ever joins two cells.
                    shaping: if ascii {
                        Shaping::Basic
                    } else {
                        Shaping::Advanced
                    },
                    wrapping: Wrapping::None,
                },
                rect.position() + iced::Vector::new(offset, 0.0),
                fg.into(),
                self.clip,
            );
        }
    }

    /// A line across `rect` at `at` of its height.
    fn stroke(&mut self, rect: Rectangle, at: f32, tint: Color) {
        let bounds = Rectangle {
            y: (rect.y + rect.height * at).round(),
            height: look::STROKE,
            ..rect
        };
        fill(self.renderer, bounds, tint);
    }

    /// Paints the cells of `range` (grid points), line by line.
    fn range(&mut self, range: &Match, offset: usize, tint: Color) {
        self.each_line(range, offset, |painter, rect| {
            fill(painter.renderer, rect, tint)
        });
    }

    fn underline(&mut self, range: &Match, offset: usize, tint: Color) {
        self.each_line(range, offset, |painter, rect| {
            painter.stroke(rect, 0.9, tint)
        });
    }

    fn each_line(
        &mut self,
        range: &Match,
        offset: usize,
        mut paint: impl FnMut(&mut Self, Rectangle),
    ) {
        let columns = self.geometry.size.columns;
        let (start, end) = (*range.start(), *range.end());
        for line in start.line.0..=end.line.0 {
            let screen = line + offset as i32;
            if !(0..self.geometry.size.lines as i32).contains(&screen) {
                continue;
            }
            let first = if line == start.line.0 {
                start.column.0
            } else {
                0
            };
            let last = if line == end.line.0 {
                end.column.0
            } else {
                columns - 1
            };
            if last < first {
                continue;
            }
            let rect = self.geometry.rect(screen as usize, first, last - first + 1);
            paint(self, rect);
        }
    }

    fn cursor(&mut self, rect: Rectangle, shape: CursorShape, under: Option<Styled>) {
        let tint = self.colors.cursor;
        match shape {
            CursorShape::Block => {
                fill(self.renderer, rect, tint);
                if let Some(cell) = under {
                    let line =
                        ((rect.y - self.geometry.origin.y) / self.geometry.cell.1).round() as usize;
                    let text_color = self.colors.cursor_text;
                    self.text(
                        line,
                        cell.column,
                        cell.width,
                        cell.text,
                        text_color,
                        cell.flags,
                    );
                }
            }
            CursorShape::Beam => fill(
                self.renderer,
                Rectangle {
                    width: look::CURSOR_BEAM,
                    ..rect
                },
                tint,
            ),
            CursorShape::Underline => fill(
                self.renderer,
                Rectangle {
                    y: rect.y + rect.height - look::CURSOR_BEAM,
                    height: look::CURSOR_BEAM,
                    ..rect
                },
                tint,
            ),
            CursorShape::HollowBlock => {
                let side = look::STROKE;
                let edges = [
                    Rectangle {
                        height: side,
                        ..rect
                    },
                    Rectangle {
                        y: rect.y + rect.height - side,
                        height: side,
                        ..rect
                    },
                    Rectangle {
                        width: side,
                        ..rect
                    },
                    Rectangle {
                        x: rect.x + rect.width - side,
                        width: side,
                        ..rect
                    },
                ];
                for edge in edges {
                    fill(self.renderer, edge, tint);
                }
            }
            CursorShape::Hidden => {}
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
    fn frames_are_drawn_and_other_characters_left_to_the_font() {
        let corner = box_lines('┌').unwrap();
        assert!(corner.right && corner.down && !corner.left && !corner.up && !corner.heavy);
        assert!(box_lines('╋').unwrap().heavy);
        assert_eq!(box_lines('a'), None);
        assert_eq!(box_lines('═'), None);
    }

    #[test]
    fn the_cells_that_fit() {
        let geometry = Geometry::of(
            Rectangle::new(iced::Point::ORIGIN, Size::new(816.0, 376.0)),
            (8.0, 18.0),
        );
        assert_eq!(
            geometry.size,
            GridSize {
                columns: 100,
                lines: 20
            }
        );
        let (line, column, side) =
            geometry.cell_at(iced::Point::new(8.0 + 8.0 * 3.0 + 6.0, 8.0 + 18.0 * 2.0));
        assert_eq!((line, column, side), (2, 3, Side::Right));
        assert_eq!(button_code(0, Modifiers::CTRL), 16);
    }
}
