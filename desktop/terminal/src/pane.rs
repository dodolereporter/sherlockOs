//! One terminal: alacritty's grid, the shell on its pseudo-terminal, and the thread that reads
//! it. What the thread reads changes the grid under a lock; the window is told through a
//! channel (`Note`), at most one wake-up waiting at a time, so that a flood of output costs one
//! frame, not one message per read. The answers the programs ask for (the cursor's place, a
//! color, the size) are written back on the reading thread, without waiting for the window.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{self, Term, TermMode};
use alacritty_terminal::tty;
use alacritty_terminal::vte::ansi;
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use sherlock_ui::terminal as look;

use crate::blocks::{BlockEvent, Tracker};
use crate::colors;
use crate::marks::Scanner;
use crate::reader::{Input, Writer};

/// A pane's number, unique in the program.
pub type PaneId = u64;

/// What a pane tells the window.
#[derive(Debug, Clone)]
pub enum Note {
    /// The grid changed: draw it again.
    Wakeup,
    Title(String),
    ResetTitle,
    /// A program asked to copy (OSC 52): the clipboard, or the primary selection.
    Copy(String, bool),
    Bell,
    /// The shell ended, with its code when it gave one.
    Exited(Option<i32>),
    /// A mark of the shell around its prompt and commands.
    Block(BlockEvent),
}

/// The size of the grid, in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSize {
    pub columns: usize,
    pub lines: usize,
}

impl Dimensions for GridSize {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

impl GridSize {
    /// The cells that fit `width` × `height` pixels with cells of `cell`, two at least each way.
    pub fn fitting(width: f32, height: f32, cell: (f32, f32)) -> Self {
        let count = |room: f32, side: f32| ((room / side).floor() as usize).max(2);
        Self {
            columns: count(width, cell.0),
            lines: count(height, cell.1),
        }
    }

    fn window(self, cell: (f32, f32)) -> WindowSize {
        let clamp = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        WindowSize {
            num_lines: clamp(self.lines),
            num_cols: clamp(self.columns),
            cell_width: cell.0.round() as u16,
            cell_height: cell.1.round() as u16,
        }
    }
}

/// The thread's side of a pane: it tells the window, and answers the programs.
#[derive(Clone)]
pub struct Listener {
    id: PaneId,
    notes: Option<UnboundedSender<(PaneId, Note)>>,
    /// A wake-up is on its way: no other until the window takes it.
    waking: Arc<AtomicBool>,
    /// Where answers go: set once the reading thread exists.
    writer: Arc<std::sync::OnceLock<Writer>>,
    size: Arc<FairMutex<WindowSize>>,
}

impl Listener {
    pub(crate) fn note(&self, note: Note) {
        if let Some(notes) = &self.notes {
            let _ = notes.unbounded_send((self.id, note));
        }
    }

    fn answer(&self, text: String) {
        if let Some(writer) = self.writer.get() {
            writer.send(Input::Bytes(Cow::Owned(text.into_bytes())));
        }
    }
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange => {
                if !self.waking.swap(true, Ordering::AcqRel) {
                    self.note(Note::Wakeup);
                }
            }
            Event::Title(title) => self.note(Note::Title(title)),
            Event::ResetTitle => self.note(Note::ResetTitle),
            Event::ClipboardStore(kind, text) => {
                let primary = kind == term::ClipboardType::Selection;
                self.note(Note::Copy(text, primary));
            }
            // A program never reads the clipboard: OSC 52 only copies (`term::Osc52`).
            Event::ClipboardLoad(..) => {}
            Event::ColorRequest(index, format) => {
                let tint = colors::requested(index);
                self.answer(format(tint));
            }
            Event::PtyWrite(text) => self.answer(text),
            Event::TextAreaSizeRequest(format) => {
                let size = *self.size.lock();
                self.answer(format(size));
            }
            Event::Bell => self.note(Note::Bell),
            // After `ChildExit` when the child gave its code.
            Event::Exit => self.note(Note::Exited(None)),
            Event::ChildExit(status) => self.note(Note::Exited(status.code())),
        }
    }
}

/// Where a pane's shell runs, when not on the machine itself: its tab says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inside {
    Container(String),
    Sandbox(String),
}

/// What to run in a new pane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    /// The program and its arguments; the user's shell when empty.
    pub command: Vec<String>,
    pub directory: Option<PathBuf>,
    pub inside: Option<Inside>,
}

/// A terminal and its shell.
pub struct Pane {
    pub id: PaneId,
    pub term: Arc<FairMutex<Term<Listener>>>,
    writer: Option<Writer>,
    listener: Listener,
    size: GridSize,
    cell: (f32, f32),
    /// The shell's process, for its folder.
    pid: Option<u32>,
    pub title: Option<String>,
    /// The shell ended: its code, and the pane shows it.
    pub exited: Option<Option<i32>>,
    /// Its command blocks, when the shell marks them.
    pub session: crate::blocks::Session,
    /// The shell it runs, and what its folder holds.
    pub shell: crate::integration::Shell,
    pub context: crate::context::Context,
    /// A command to type at the next prompt (a recipe launched while another ran).
    pub pending: Option<String>,
    /// The container or sandbox it opened in, for its tab's name.
    pub inside: Option<Inside>,
    /// The marks and the parser of `feed_marked`, and the notes a detached pane keeps.
    fed: std::sync::Mutex<(Scanner, Tracker, ansi::Processor)>,
    kept: Option<std::sync::Mutex<UnboundedReceiver<(PaneId, Note)>>>,
}

/// The engine's settings: the scrollback, OSC 52 for copying only.
fn config() -> term::Config {
    term::Config {
        scrolling_history: look::SCROLLBACK,
        osc52: term::Osc52::OnlyCopy,
        ..term::Config::default()
    }
}

/// The environment of the shell: a terminal that knows 256 colors and true color.
fn environment() -> HashMap<String, String> {
    [
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("TERM_PROGRAM", "inquiry"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

impl Pane {
    /// A grid without shell: what the tests write into with `feed`.
    pub fn detached(id: PaneId, size: GridSize, cell: (f32, f32)) -> Self {
        let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
        let listener = Listener {
            id,
            notes: Some(sender),
            waking: Arc::new(AtomicBool::new(false)),
            writer: Arc::new(std::sync::OnceLock::new()),
            size: Arc::new(FairMutex::new(size.window(cell))),
        };
        let term = Term::new(config(), &size, listener.clone());
        Self {
            id,
            term: Arc::new(FairMutex::new(term)),
            writer: None,
            listener,
            size,
            cell,
            pid: None,
            title: None,
            exited: None,
            session: crate::blocks::Session::default(),
            shell: crate::integration::Shell::Other,
            context: crate::context::Context::default(),
            pending: None,
            inside: None,
            fed: std::sync::Mutex::new(Default::default()),
            kept: Some(std::sync::Mutex::new(receiver)),
        }
    }

    /// The shell of `launch` on a new pseudo-terminal, read on a thread of its own.
    pub fn spawn(
        id: PaneId,
        launch: &Launch,
        size: GridSize,
        cell: (f32, f32),
        notes: UnboundedSender<(PaneId, Note)>,
    ) -> std::io::Result<Self> {
        let mut pane = Self::detached(id, size, cell);
        pane.inside = launch.inside.clone();
        pane.listener.notes = Some(notes);
        pane.kept = None;
        *pane.term.lock() = Term::new(config(), &size, pane.listener.clone());
        let mut env = environment();
        let shell = match launch.command.split_first() {
            Some((program, args)) => Some(tty::Shell::new(program.clone(), args.to_vec())),
            // The user's shell, with our marks around its prompts and commands (lot T-02).
            None if crate::integration::enabled() => {
                let program = crate::integration::user_shell();
                pane.shell = crate::integration::Shell::of(&program);
                match crate::integration::prepare(&program, &crate::integration::runtime_dir()) {
                    Ok(Some(integrated)) => {
                        env.extend(integrated.env);
                        Some(tty::Shell::new(integrated.program, integrated.args))
                    }
                    Ok(None) => None,
                    Err(error) => {
                        tracing::warn!(%error, "the shell starts without its marks");
                        None
                    }
                }
            }
            None => None,
        };
        let options = tty::Options {
            shell,
            working_directory: launch.directory.clone().filter(|d| d.is_dir()),
            drain_on_exit: true,
            env,
        };
        let pty = tty::new(&options, size.window(cell), id)?;
        pane.pid = Some(pty.child().id());
        let writer = crate::reader::spawn(pty, Arc::clone(&pane.term), pane.listener.clone())?;
        let _ = pane.listener.writer.set(writer.clone());
        pane.writer = Some(writer);
        Ok(pane)
    }

    /// Writes into the grid as if the shell had: for the tests and the messages of the pane.
    pub fn feed(&self, bytes: &[u8]) {
        let mut parser: ansi::Processor = ansi::Processor::new();
        parser.advance(&mut *self.term.lock(), bytes);
    }

    /// `feed`, the shell's marks followed as the reading thread follows them: for the tests,
    /// which then take the notes with `drain_notes`.
    pub fn feed_marked(&self, bytes: &[u8]) {
        let mut fed = self
            .fed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (scanner, tracker, parser) = &mut *fed;
        let mut term = self.term.lock();
        let mut from = 0;
        for (end, mark) in scanner.scan(bytes) {
            parser.advance(&mut *term, &bytes[from..end]);
            from = end;
            tracker.mark(mark, &mut term, &self.listener);
        }
        parser.advance(&mut *term, &bytes[from..]);
    }

    /// The notes a detached pane sent, oldest first.
    pub fn drain_notes(&self) -> Vec<Note> {
        let Some(kept) = &self.kept else {
            return Vec::new();
        };
        let mut kept = kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut notes = Vec::new();
        while let Ok((_, note)) = kept.try_recv() {
            notes.push(note);
        }
        notes
    }

    /// Sends what the user typed or pasted to the shell; the view goes back to the bottom.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return;
        }
        {
            let mut term = self.term.lock();
            term.scroll_display(Scroll::Bottom);
            term.selection = None;
        }
        if let Some(writer) = &self.writer {
            writer.send(Input::Bytes(bytes));
        }
    }

    /// Pastes `text`: between the brackets of the mode a program may ask for, without the
    /// escapes that would end it early; with carriage returns, as a key would.
    pub fn paste(&self, text: &str) {
        let bracketed = self.mode().contains(TermMode::BRACKETED_PASTE);
        self.write(crate::input::pasted(text, bracketed).into_bytes());
    }

    pub fn mode(&self) -> TermMode {
        *self.term.lock().mode()
    }

    pub fn size(&self) -> GridSize {
        self.size
    }

    pub fn cell(&self) -> (f32, f32) {
        self.cell
    }

    /// Fits the grid to `size` cells of `cell` pixels: the grid reflows, the shell is told.
    pub fn resize(&mut self, size: GridSize, cell: (f32, f32)) {
        if size == self.size && cell == self.cell {
            return;
        }
        self.size = size;
        self.cell = cell;
        let window = size.window(cell);
        *self.listener.size.lock() = window;
        self.term.lock().resize(size);
        if let Some(writer) = &self.writer {
            writer.send(Input::Resize(window));
        }
    }

    /// The window took the last wake-up: the next one may come.
    pub fn woken(&self) {
        self.listener.waking.store(false, Ordering::Release);
    }

    /// The folder the shell is in, for a new tab or pane beside it.
    pub fn directory(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.pid?)).ok()
    }

    /// The branch of the shell's folder, as last read.
    pub fn branch(&self) -> Option<String> {
        self.context.branch()
    }

    /// The shell's folder: its last mark, else its process's.
    pub fn folder(&self) -> Option<PathBuf> {
        self.session.directory.clone().or_else(|| self.directory())
    }

    /// The rows of the screen in use: up to the cursor, or the last one with text below it.
    pub fn used_rows(&self) -> usize {
        let term = self.term.lock();
        let cursor = term.grid().cursor.point.line.0.max(0) as usize;
        let lines = term.screen_lines();
        let last = (0..lines)
            .rev()
            .find(|&line| !term.grid()[alacritty_terminal::index::Line(line as i32)].is_clear())
            .unwrap_or(0);
        cursor.max(last) + 1
    }

    /// The screen rows of a running command's output, from `start` (from the top of the
    /// history): the first one on the screen, and how many are in use.
    pub fn output_rows(&self, start: usize) -> (usize, usize) {
        let history = self.term.lock().grid().history_size();
        let first = start.saturating_sub(history);
        let used = self.used_rows();
        let first = first.min(used.saturating_sub(1));
        (first, used - first)
    }

    /// What the user typed at the prompt, and whether the cursor stands at its end.
    pub fn typed(&self) -> Option<(String, bool)> {
        let (line, column) = self.session.input?;
        let term = self.term.lock();
        let cursor = term.grid().cursor.point;
        let row = alacritty_terminal::index::Line(line as i32);
        if cursor.line != row {
            return None;
        }
        let mut text = String::new();
        let grid_row = &term.grid()[row];
        for c in column..term.columns() {
            text.push(grid_row[alacritty_terminal::index::Column(c)].c);
        }
        let typed = text.trim_end().to_owned();
        let at_end = cursor.column.0 >= column + typed.chars().count();
        Some((typed, at_end))
    }

    /// Types `command` and runs it, the line emptied first: a new block.
    pub fn run(&self, command: &str) {
        self.write(format!("\x05\x15{command}\r").into_bytes());
    }

    /// The name shown in a tab: the program's title, else the shell's folder.
    pub fn label(&self) -> Option<String> {
        if let Some(title) = self.title.as_ref().filter(|t| !t.trim().is_empty()) {
            return Some(title.clone());
        }
        let directory = self.directory()?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        if home.as_deref() == Some(directory.as_path()) {
            return Some("~".into());
        }
        directory
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
    }

    /// Scrolls the view by `lines`, up when positive.
    pub fn scroll(&self, lines: i32) {
        self.term.lock().scroll_display(Scroll::Delta(lines));
    }

    /// Clears the scrollback (the screen stays), as Ctrl + Shift + K.
    pub fn clear_history(&self) {
        let mut term = self.term.lock();
        term.grid_mut().clear_history();
        term.scroll_display(Scroll::Bottom);
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        // The reading thread ends, the pseudo-terminal closes: the shell gets its hang-up.
        if let Some(writer) = &self.writer {
            writer.send(Input::Shutdown);
        }
    }
}
