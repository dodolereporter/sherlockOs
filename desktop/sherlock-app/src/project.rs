//! Projects in the application (lot A-28g, ADR 0058 section 5): a section of the list, the
//! project chosen there (its conversations listed, a new one made in it), its settings (name,
//! folder, instructions, the facts of its memory), and a conversation moved into or out of a
//! project. The service keeps the projects; the project's memory is the file sherlockd's memory
//! server writes, read and changed here as Control Room does the general memory.

use std::path::PathBuf;

use iced::Task;
use iced::widget::text_editor;
use sherlock_conversations::Id;
use sherlock_conversations::projects::{Fields, Project};
use sherlock_ui::sherlock_app::text as t;

use crate::app::{App, Message, notice};

/// What the user does with the projects.
#[derive(Debug, Clone)]
pub enum Edit {
    /// The projects read again, or the service's word for why not.
    Listed(Result<Vec<Project>, String>),
    /// A project chosen in the list, or `None` for every conversation.
    Pick(Option<String>),
    /// The settings of a project, or of a new one.
    Open(Option<String>),
    Name(String),
    Folder(String),
    Instructions(text_editor::Action),
    Save,
    Saved(Result<Project, String>),
    /// A fact of the project's memory forgotten.
    Forget(usize),
    Delete,
    /// Deletion confirmed: its conversations with it when `true`.
    ConfirmDelete(bool),
    Deleted(Result<(), String>),
    Cancel,
    /// The conversation open moved into a project, or out of any.
    Move(Place),
    Moved(Result<(), String>),
}

/// A project's settings being written.
#[derive(Debug, Default)]
pub struct Settings {
    /// `None` for a new project.
    pub id: Option<String>,
    pub name: String,
    pub folder: String,
    pub instructions: text_editor::Content,
    /// The facts of its memory.
    pub facts: Vec<String>,
    /// « Supprimer le projet » pressed once: the conversations' question shows.
    pub confirm_delete: bool,
    /// The service refused the fields.
    pub invalid: bool,
}

impl Settings {
    /// What the service is handed.
    pub fn fields(&self) -> Fields {
        let folder = self.folder.trim();
        Fields {
            name: self.name.trim().to_owned(),
            folder: (!folder.is_empty()).then(|| folder.to_owned()),
            instructions: self.instructions.text().trim().to_owned(),
        }
    }
}

/// Where a conversation may go: a project, or none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub id: Option<String>,
    pub name: String,
}

impl std::fmt::Display for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

impl App {
    /// The project's memory file: `<root>/projects/<id>/memoire.md`.
    pub fn memory_of(&self, id: &str) -> Option<PathBuf> {
        let id = Id::parse(id)?;
        let root = self.root.as_ref()?;
        Some(root.join("projects").join(id.as_str()).join("memoire.md"))
    }

    /// The project chosen in the list, as the service has it.
    pub fn picked(&self) -> Option<&Project> {
        let id = self.project.as_ref()?;
        self.projects.iter().find(|p| &p.id == id)
    }

    /// The places a conversation may go, « Aucun projet » first.
    pub fn places(&self) -> Vec<Place> {
        let none = Place {
            id: None,
            name: t::NO_PROJECT.get().to_owned(),
        };
        std::iter::once(none)
            .chain(self.projects.iter().map(|p| Place {
                id: Some(p.id.clone()),
                name: p.name.clone(),
            }))
            .collect()
    }

    /// The place of the conversation open: « Aucun projet » until the list has it.
    pub fn place(&self) -> Option<Place> {
        let project = self.open_summary().and_then(|s| s.project.clone());
        self.places().into_iter().find(|p| p.id == project)
    }

    pub(crate) fn edit(&mut self, edit: Edit) -> Task<Message> {
        let project = |edit| Message::Project(edit);
        match edit {
            Edit::Listed(Ok(projects)) => {
                self.projects = projects;
                if self.picked().is_none() {
                    self.project = None;
                }
            }
            Edit::Listed(Err(why)) => self.notice = Some(notice(&why)),
            Edit::Pick(id) => {
                let _ = self.update(Message::New);
                self.project = id;
            }
            Edit::Open(id) => {
                let _ = self.update(Message::New);
                let found = id
                    .as_ref()
                    .and_then(|id| self.projects.iter().find(|p| &p.id == id));
                let mut settings = Settings::default();
                if let Some(found) = found {
                    settings.id = Some(found.id.clone());
                    settings.name = found.name.clone();
                    settings.folder = found.folder.clone().unwrap_or_default();
                    settings.instructions = text_editor::Content::with_text(&found.instructions);
                    settings.facts = self
                        .memory_of(&found.id)
                        .map(|path| sherlock_memory::facts(&path))
                        .unwrap_or_default();
                }
                self.settings = Some(settings);
            }
            Edit::Name(name) => {
                if let Some(settings) = &mut self.settings {
                    settings.name = name;
                }
            }
            Edit::Folder(folder) => {
                if let Some(settings) = &mut self.settings {
                    settings.folder = folder;
                }
            }
            Edit::Instructions(action) => {
                if let Some(settings) = &mut self.settings {
                    settings.instructions.perform(action);
                }
            }
            Edit::Save => {
                let Some(settings) = &self.settings else {
                    return Task::none();
                };
                let fields = settings.fields();
                if fields.name.is_empty() {
                    return Task::none();
                }
                let id = settings.id.as_deref().and_then(Id::parse);
                return self.call(
                    move |c| c.save_project(id.as_ref(), &fields),
                    move |saved| project(Edit::Saved(saved)),
                );
            }
            Edit::Saved(Ok(saved)) => {
                self.settings = None;
                self.project = Some(saved.id);
                return self.list_projects();
            }
            Edit::Saved(Err(why)) => match &mut self.settings {
                Some(settings) if why == "invalid" => settings.invalid = true,
                _ => self.notice = Some(notice(&why)),
            },
            Edit::Forget(index) => {
                let id = self.settings.as_ref().and_then(|s| s.id.clone());
                let path = id.and_then(|id| self.memory_of(&id));
                let Some(settings) = &mut self.settings else {
                    return Task::none();
                };
                if index >= settings.facts.len() {
                    return Task::none();
                }
                settings.facts.remove(index);
                let facts = settings.facts.clone();
                if let Some(path) = path
                    && let Err(error) = sherlock_memory::replace(&path, &facts)
                {
                    tracing::warn!(%error, "the project's memory not written");
                }
            }
            Edit::Delete => {
                if let Some(settings) = &mut self.settings {
                    settings.confirm_delete = true;
                }
            }
            Edit::ConfirmDelete(conversations) => {
                let id = self.settings.as_ref().and_then(|s| s.id.as_deref());
                let Some(id) = id.and_then(Id::parse) else {
                    return Task::none();
                };
                return self.call(
                    move |c| c.delete_project(&id, conversations),
                    move |done| project(Edit::Deleted(done)),
                );
            }
            Edit::Deleted(Ok(())) => {
                self.settings = None;
                self.project = None;
                return Task::batch([self.list_projects(), self.refresh()]);
            }
            Edit::Deleted(Err(why)) | Edit::Moved(Err(why)) => {
                self.notice = Some(notice(&why));
            }
            Edit::Cancel => self.settings = None,
            Edit::Move(place) => {
                let Some(id) = self.open.clone() else {
                    return Task::none();
                };
                let to = place.id.as_deref().and_then(Id::parse);
                return self.call(
                    move |c| c.move_to(&id, to.as_ref()),
                    move |done| project(Edit::Moved(done)),
                );
            }
            Edit::Moved(Ok(())) => return self.refresh(),
        }
        Task::none()
    }

    /// Reads the projects again.
    pub(crate) fn list_projects(&self) -> Task<Message> {
        self.call(
            |c| c.projects(),
            |listed| Message::Project(Edit::Listed(listed)),
        )
    }
}
