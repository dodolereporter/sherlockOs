//! Drag and drop and the clipboard of files, on the side of the application (lot E-03): a press
//! on an item that becomes a drag out of the window (lot E-21: anywhere on its row or tile, never
//! a lasso, which starts on the background only), files dropped on the window (moved,
//! or copied with Ctrl) into the folder under the pointer or the one shown, the folder that
//! lights up and opens when the pointer rests on it, and Ctrl + C, X and V with the other
//! applications. The Wayland side is in `crate::dnd`.

use std::path::PathBuf;
use std::time::Instant;

use iced::{Point, Task};
use sherlock_ui::{color, drag};

use super::{App, Clip, Location, Message, done};
use crate::dnd::{self, Action, Command, Event, Link};
use crate::listing::Kind;
use crate::ops;
use crate::selection::Click;
use crate::transfer::Mode;
use sherlock_ui::texts::evidence as texts;

/// The application's share of drag and drop.
#[derive(Default)]
pub(crate) struct Dnd {
    link: Option<Link>,
    /// A press on an item, where it was, and the click that waits for the release (pressed on
    /// a selected item, whose selection a drag carries whole).
    press: Option<(Point, Option<(usize, Click)>)>,
    /// A drag started here, with what it carries.
    out: Option<Vec<PathBuf>>,
    /// Files dragged over the window.
    pub(crate) over: Option<Over>,
    /// The sidebar's places and where they are, asked when a drag starts or comes in (lot
    /// E-19): a drop on one goes into it, or to the trash.
    pub(crate) places: Vec<(Place, iced::Rectangle)>,
}

/// A place of the sidebar that takes a drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Folder(PathBuf),
    Trash,
}

/// The id of a place's row in the sidebar: a favourite by its index, the trash.
pub fn place_id(favorite: Option<usize>) -> iced::advanced::widget::Id {
    match favorite {
        Some(i) => iced::advanced::widget::Id::from(format!("place-{i}")),
        None => iced::advanced::widget::Id::new("place-trash"),
    }
}

/// Finds the places' rows in the window.
struct FindPlaces {
    favorites: Vec<PathBuf>,
    found: Vec<(Place, iced::Rectangle)>,
}

impl iced::advanced::widget::Operation<Vec<(Place, iced::Rectangle)>> for FindPlaces {
    fn traverse(
        &mut self,
        operate: &mut dyn FnMut(
            &mut dyn iced::advanced::widget::Operation<Vec<(Place, iced::Rectangle)>>,
        ),
    ) {
        operate(self);
    }

    fn container(&mut self, id: Option<&iced::advanced::widget::Id>, bounds: iced::Rectangle) {
        let Some(id) = id else {
            return;
        };
        if *id == place_id(None) {
            self.found.push((Place::Trash, bounds));
        }
        for (i, path) in self.favorites.iter().enumerate() {
            if *id == place_id(Some(i)) {
                self.found.push((Place::Folder(path.clone()), bounds));
            }
        }
    }

    fn finish(&self) -> iced::advanced::widget::operation::Outcome<Vec<(Place, iced::Rectangle)>> {
        iced::advanced::widget::operation::Outcome::Some(self.found.clone())
    }
}

/// Files dragged over the window.
pub(crate) struct Over {
    /// The folder row under the pointer, if a drop there is allowed, and since when.
    pub(crate) target: Option<usize>,
    /// The sidebar's place under the pointer.
    pub(crate) place: Option<Place>,
    pub(crate) since: Instant,
    /// A drop lands somewhere: in that folder, or in the folder shown.
    pub(crate) allowed: bool,
}

impl Dnd {
    /// `false`: no thread to send to (not on Wayland).
    fn send(&self, command: Command) -> bool {
        match &self.link {
            Some(link) => {
                link.send(command);
                true
            }
            None => false,
        }
    }
}

impl App {
    /// Asks where the sidebar's places are.
    pub(super) fn find_places(&self) -> Task<Message> {
        let favorites = self
            .config
            .favorites
            .iter()
            .map(|p| p.path.clone())
            .collect();
        iced::advanced::widget::operate(FindPlaces {
            favorites,
            found: Vec::new(),
        })
        .map(Message::PlaceBounds)
    }

    /// The sidebar's place under `at`.
    fn place_at(&self, at: Point) -> Option<Place> {
        self.dnd
            .places
            .iter()
            .find(|(_, bounds)| bounds.contains(at))
            .map(|(place, _)| place.clone())
    }

    /// The drag and drop thread started with the connection, taken as the application is built:
    /// a press on a row right after the window shows, before its `Opened` comes back, already
    /// may become a drag (lot Q-87).
    pub(super) fn dnd_early(&mut self) -> Task<Message> {
        let Some((link, events)) = dnd::early() else {
            return Task::none();
        };
        self.dnd.link = Some(link);
        Task::run(events, Message::Dnd)
    }

    /// The window's Wayland handles: the thread gets the window's surface, or starts on them.
    pub(super) fn dnd_ready(&mut self, handles: Option<dnd::Handles>) -> Task<Message> {
        if self.dnd.link.is_some() {
            if let Some(handles) = handles {
                self.dnd.send(Command::Surface(handles));
            }
            return Task::none();
        }
        let Some((link, events)) = handles.and_then(dnd::start) else {
            tracing::info!("no drag and drop with the other applications (not on Wayland)");
            return Task::none();
        };
        self.dnd.link = Some(link);
        Task::run(events, Message::Dnd)
    }

    /// A press on the item `index`, anywhere on its row or tile: moved past `drag::THRESHOLD`,
    /// it takes the item, with the selection if it is part of it (lot E-21). `true`: its click
    /// waits for the release, as in the Finder: pressed on an item of a multiple selection, or
    /// with Ctrl on a selected item, a drag carries the selection whole, and a click without a
    /// move selects the item alone, or takes it out.
    pub(super) fn dnd_press(&mut self, index: usize, how: Click) -> bool {
        let wait = self.selection.contains(index)
            && match how {
                Click::Only => self.selection.len() > 1,
                Click::Toggle => true,
                Click::Range | Click::AddRange => false,
            };
        self.dnd.press = Some((self.pointer, wait.then_some((index, how))));
        wait
    }

    /// The press is forgotten: the item opened (a double click).
    pub(super) fn dnd_forget(&mut self) {
        self.dnd.press = None;
    }

    /// The left button went up: a press kept for a drag was a click after all.
    pub(super) fn dnd_release(&mut self) {
        if let Some((_, Some((index, how)))) = self.dnd.press.take() {
            self.selection.click(index, how);
        }
    }

    /// The pointer moved: a press on an item far enough becomes a drag of what is selected.
    pub(super) fn dnd_moved(&mut self) {
        let Some((at, _)) = self.dnd.press else {
            return;
        };
        let (dx, dy) = (self.pointer.x - at.x, self.pointer.y - at.y);
        if dx.hypot(dy) <= drag::THRESHOLD {
            return;
        }
        self.dnd.press = None;
        self.lasso = None;
        if !matches!(self.location, Location::Folder(_)) {
            tracing::info!("drag not started: the trash's items are not dragged out");
            return;
        }
        let selected: Vec<_> = self
            .selection
            .iter()
            .filter_map(|i| self.entries.get(i))
            .collect();
        if selected.is_empty() {
            return;
        }
        let paths: Vec<PathBuf> = selected.iter().map(|e| e.path.clone()).collect();
        let items = selected
            .iter()
            .take(drag::STACK)
            .map(|e| crate::drag_image::Item {
                glyph: self.type_glyph(e),
                type_icon: match e.kind {
                    Kind::Folder => self
                        .folder_icon(crate::places::face(&self.config.faces, &e.path))
                        .map(|(path, _)| path.clone()),
                    _ => self.type_icons.found(e).map(|(path, _)| path.clone()),
                },
                folder: (e.kind == Kind::Folder)
                    .then(|| crate::places::face(&self.config.faces, &e.path)),
                tint: match e.kind {
                    Kind::Folder => color::palette().blue_light,
                    _ => color::palette().text_secondary,
                },
                photo: e.is_image().then(|| e.path.clone()),
            })
            .collect();
        tracing::info!(files = paths.len(), "drag out");
        if self.dnd.send(Command::Drag(paths.clone(), items)) {
            self.dnd.out = Some(paths);
        } else {
            tracing::warn!(
                "drag not started: no drag and drop thread (not on Wayland, or it did not start)"
            );
        }
    }

    /// Ctrl held or released during a drop over the window: copy or move.
    pub(super) fn dnd_modifiers(&mut self) {
        if self.dnd.over.is_some() {
            self.dnd.send(Command::Prefer(self.drop_action()));
        }
    }

    fn drop_action(&self) -> Action {
        match self.modifiers.control() {
            true => Action::Copy,
            false => Action::Move,
        }
    }

    /// The selection goes to the clipboard of the session too, for the other applications.
    pub(super) fn dnd_clip(&mut self, mode: Clip, paths: &[PathBuf]) {
        let mode = match mode {
            Clip::Copy => Mode::Copy,
            Clip::Cut => Mode::Cut,
        };
        self.dnd.send(Command::Clip(mode, paths.to_vec()));
    }

    /// Ctrl + V: the files of the session's clipboard, which may come from another application.
    /// `false`: no thread to ask, the clipboard of Evidence is pasted.
    pub(super) fn dnd_paste(&mut self) -> bool {
        matches!(self.location, Location::Folder(_)) && self.dnd.send(Command::Paste)
    }

    /// The folder row under `at` (window coordinates), if any.
    fn folder_at(&self, at: Point) -> Option<usize> {
        let (x, y) = self.in_list(at);
        let top = sherlock_ui::metrics::LIST_TOP_GAP;
        if x < 0.0 || y < top || at.y < self.list_origin().y {
            return None;
        }
        let index = self.item_at(x, y)?;
        let entry = self.entries.get(index)?;
        let dragged = self
            .dnd
            .out
            .as_ref()
            .is_some_and(|out| out.contains(&entry.path));
        (entry.kind == Kind::Folder && !dragged).then_some(index)
    }

    /// Where a drop at `target` lands.
    fn drop_dir(&self, target: Option<usize>) -> Option<PathBuf> {
        match target {
            Some(i) => self.entries.get(i).map(|e| e.path.clone()),
            None => match &self.location {
                Location::Folder(dir) => Some(dir.clone()),
                Location::Trash => None,
            },
        }
    }

    pub(super) fn dnd_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Over(x, y) => {
                let at = Point::new(x, y);
                let place = self.place_at(at);
                let target = self.folder_at(at).filter(|_| place.is_none());
                let find = self.dnd.over.is_none().then(|| self.find_places());
                // Dropped back in the folder they come from, the files would not move.
                let here = self.drop_dir(None);
                let home = target.is_none()
                    && self
                        .dnd
                        .out
                        .as_ref()
                        .is_some_and(|out| out.iter().all(|p| p.parent() == here.as_deref()));
                let allowed = place.is_some() || !home && self.drop_dir(target).is_some();
                let changed = self.dnd.over.as_ref().map(|o| (o.target, o.allowed));
                if changed != Some((target, allowed)) {
                    tracing::debug!(x, y, ?target, allowed, "files dragged over the window");
                }
                if changed != Some((target, allowed)) {
                    let since = match self.dnd.over.as_ref() {
                        Some(o) if o.target == target => o.since,
                        _ => Instant::now(),
                    };
                    if changed.map(|c| c.1) != Some(allowed) {
                        self.dnd.send(Command::Accept(allowed));
                    }
                    if changed.is_none() {
                        self.dnd.send(Command::Prefer(self.drop_action()));
                    }
                    self.dnd.over = Some(Over {
                        target,
                        place,
                        since,
                        allowed,
                    });
                } else if let Some(over) = self.dnd.over.as_mut() {
                    over.place = place;
                }
                return find.unwrap_or_else(Task::none);
            }
            Event::Left => self.dnd.over = None,
            Event::Dropped(x, y, action, paths) => {
                let over = self.dnd.over.take();
                // From where it lands: the drag's `leave` may come before the files are read.
                let place = self.place_at(Point::new(x, y));
                tracing::info!(
                    files = paths.len(),
                    ?action,
                    ?place,
                    "files dropped on the window"
                );
                match place {
                    Some(Place::Trash) => return self.trash_paths(paths),
                    Some(Place::Folder(dir)) => return self.bring(dir, action, paths),
                    None => {}
                }
                let target = over.and_then(|o| o.target);
                let target = target.or_else(|| self.folder_at(Point::new(x, y)));
                let Some(dest) = self.drop_dir(target) else {
                    return Task::none();
                };
                return self.bring(dest, action, paths);
            }
            Event::DragEnded(taken) => {
                self.dnd.out = None;
                // Moved by another application: the listing shows it.
                if taken {
                    return self.load(&[]);
                }
            }
            Event::Pasted(Some((mode, paths))) => {
                let Some(dest) = self.drop_dir(None) else {
                    return Task::none();
                };
                let action = match mode {
                    Mode::Copy => Action::Copy,
                    Mode::Cut => {
                        // A cut item is pasted only once.
                        self.clipboard = None;
                        Action::Move
                    }
                };
                return self.bring(dest, action, paths);
            }
            Event::Pasted(None) => return self.paste(),
        }
        Task::none()
    }

    /// Copies or moves `paths` into `dest`, off the interface thread.
    fn bring(&mut self, dest: PathBuf, action: Action, paths: Vec<PathBuf>) -> Task<Message> {
        let paths: Vec<PathBuf> = paths
            .into_iter()
            // Moved where they are, nothing happens; a folder never goes into itself.
            .filter(|p| action == Action::Copy || p.parent() != Some(dest.as_path()))
            .filter(|p| !dest.starts_with(p))
            .collect();
        if paths.is_empty() {
            return Task::none();
        }
        match action {
            Action::Copy => self.spawn(texts::copying(paths.len()), move || {
                done(ops::copy_into(&paths, &dest)?)
            }),
            Action::Move => self.spawn(texts::moving(paths.len()), move || {
                done(ops::move_into(&paths, &dest)?)
            }),
        }
    }

    /// The folder under a drop has waited long enough: it opens (spring-loaded folders).
    pub(super) fn dnd_spring(&mut self) -> Task<Message> {
        let Some(over) = self.dnd.over.as_mut() else {
            return Task::none();
        };
        let Some(index) = over
            .target
            .filter(|_| over.since.elapsed() >= drag::SPRING_DELAY)
        else {
            return Task::none();
        };
        over.target = None;
        over.since = Instant::now();
        let Some(dir) = self.entries.get(index).map(|e| e.path.clone()) else {
            return Task::none();
        };
        self.update(Message::Go(Location::Folder(dir)))
    }

    /// A folder lit under a drop: the frames tick for its spring.
    pub(super) fn dnd_waiting(&self) -> bool {
        self.dnd.over.as_ref().is_some_and(|o| o.target.is_some())
    }

    /// How lit the drop target is, between 0 and 1: steady, then blinking before it opens.
    pub(crate) fn drop_light(&self) -> Option<(Option<usize>, f32)> {
        let over = self.dnd.over.as_ref().filter(|o| o.allowed)?;
        let Some(target) = over.target else {
            return Some((None, 1.0));
        };
        let waited = over.since.elapsed().as_secs_f32();
        let delay = drag::SPRING_DELAY.as_secs_f32();
        let blinking = delay * 0.6;
        let light = if waited < blinking {
            1.0
        } else {
            let t = (waited - blinking) / (delay - blinking) * drag::SPRING_BLINKS as f32;
            0.5 + 0.5 * (t * std::f32::consts::TAU).cos()
        };
        Some((Some(target), light))
    }
}

#[cfg(test)]
impl App {
    /// A drag and drop thread of the test: the commands sent to it come out of the receiver.
    pub(crate) fn dnd_for_tests(&mut self) -> std::sync::mpsc::Receiver<Command> {
        let (link, received) = Link::for_tests();
        self.dnd.link = Some(link);
        received
    }
}
