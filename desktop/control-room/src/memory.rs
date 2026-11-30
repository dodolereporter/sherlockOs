//! Sherlock's memory on the Sherlock page (lot A-23b, decision 3 of J4): the facts of
//! `sherlock-memory`'s file, each shown, changed in place or forgotten, and « Tout oublier »,
//! confirmed. The file is read and written by `sherlock_memory`'s own functions, off the
//! interface thread; a sentence it refuses is not written and the reason shows. Each change is
//! made on the file as it is when it is written (lot A-23c), by the fact's text, not on the list
//! read when the page opened: a fact Sherlock kept meanwhile, with the user's consent, or one
//! written by hand, stays.

use std::path::PathBuf;

use iced::Task;
use sherlock_ui::control_room::texts as t;

use crate::app::Message;

/// What the memory card shows and does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Memory {
    /// The file, `None` without a home folder.
    pub path: Option<PathBuf>,
    /// Its facts once read.
    pub facts: Option<Vec<String>>,
    /// The fact being changed and its new text.
    pub editing: Option<(usize, String)>,
    /// « Tout oublier » asked once: the second press erases.
    pub confirm: bool,
    /// Why the last change was not written.
    pub problem: Option<&'static str>,
}

/// A change of the memory card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Read(Vec<String>),
    Edit(usize),
    Text(String),
    Save,
    Cancel,
    Forget(usize),
    ForgetAll,
    Written(Result<Vec<String>, String>),
}

/// A change of the memory, by the facts' texts: made on the file as it is when written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// The fact `from` becomes `to`, in its place; gone meanwhile, `to` is added at the end.
    Change {
        from: String,
        to: String,
    },
    Forget(String),
    ForgetAll,
}

impl Edit {
    pub fn apply(self, facts: &mut Vec<String>) {
        match self {
            Self::Change { from, to } => {
                match facts.iter().position(|f| *f == from) {
                    Some(at) => facts[at] = to.clone(),
                    None => facts.push(to.clone()),
                }
                // Once: the new text may already be another fact.
                let mut seen = false;
                facts.retain(|f| *f != to || !std::mem::replace(&mut seen, true));
            }
            Self::Forget(fact) => facts.retain(|f| *f != fact),
            Self::ForgetAll => facts.clear(),
        }
    }
}

fn memory(change: Change) -> Message {
    Message::Memory(change)
}

impl Memory {
    /// At `path`.
    pub fn at(path: Option<PathBuf>) -> Self {
        Self {
            path,
            ..Self::default()
        }
    }

    /// Reads the facts again, off the interface thread.
    pub fn read(&self) -> Task<Message> {
        let Some(path) = self.path.clone() else {
            return Task::none();
        };
        Task::perform(async move { sherlock_memory::facts(&path) }, |facts| {
            memory(Change::Read(facts))
        })
    }

    /// `edit` made on the file as it is now, off the interface thread.
    fn write(&self, edit: Edit) -> Task<Message> {
        let Some(path) = self.path.clone() else {
            return Task::none();
        };
        Task::perform(
            async move {
                let mut facts = sherlock_memory::facts(&path);
                edit.apply(&mut facts);
                sherlock_memory::replace(&path, &facts)
                    .map(|()| facts)
                    .map_err(|e| e.to_string())
            },
            |written| memory(Change::Written(written)),
        )
    }

    pub fn update(&mut self, change: Change) -> Task<Message> {
        if !matches!(change, Change::ForgetAll) {
            self.confirm = false;
        }
        match change {
            Change::Read(facts) => self.facts = Some(facts),
            Change::Edit(index) => {
                let text = self.facts.as_ref().and_then(|f| f.get(index)).cloned();
                self.editing = text.map(|text| (index, text));
                self.problem = None;
            }
            Change::Text(text) => {
                if let Some((_, editing)) = &mut self.editing {
                    *editing = text;
                }
            }
            Change::Cancel => {
                self.editing = None;
                self.problem = None;
            }
            Change::Save => {
                let (Some((index, text)), Some(facts)) = (self.editing.clone(), &self.facts) else {
                    return Task::none();
                };
                // The same rules as Sherlock's: one line, bounded, nothing hidden.
                match sherlock_memory::sentence(&text) {
                    Ok(to) => {
                        let Some(from) = facts.get(index).cloned() else {
                            return Task::none();
                        };
                        self.editing = None;
                        self.problem = None;
                        return self.write(Edit::Change { from, to });
                    }
                    Err(invalid) => self.problem = Some(refused(invalid)),
                }
            }
            Change::Forget(index) => {
                let Some(facts) = &self.facts else {
                    return Task::none();
                };
                let Some(fact) = facts.get(index).cloned() else {
                    return Task::none();
                };
                self.editing = None;
                return self.write(Edit::Forget(fact));
            }
            Change::ForgetAll => {
                if !self.confirm {
                    self.confirm = true;
                    return Task::none();
                }
                self.confirm = false;
                self.editing = None;
                return self.write(Edit::ForgetAll);
            }
            Change::Written(Ok(facts)) => {
                self.facts = Some(facts);
                self.problem = None;
            }
            Change::Written(Err(error)) => {
                tracing::warn!(%error, "Sherlock's memory not written");
                self.problem = Some(t::MEMORY_NOT_WRITTEN.get());
                return self.read();
            }
        }
        Task::none()
    }
}

/// Why a sentence is refused, in words.
fn refused(invalid: sherlock_memory::Invalid) -> &'static str {
    match invalid {
        sherlock_memory::Invalid::Length => t::MEMORY_LENGTH.get(),
        sherlock_memory::Invalid::Hidden => t::MEMORY_HIDDEN.get(),
        sherlock_memory::Invalid::Mark => t::MEMORY_MARK.get(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(memory: &mut Memory, facts: &[&str]) {
        let _ = memory.update(Change::Read(facts.iter().map(|f| f.to_string()).collect()));
    }

    #[test]
    fn a_fact_is_changed_in_place_and_a_refused_one_says_why() {
        let mut memory = Memory::at(None);
        read(
            &mut memory,
            &["Préfère le thème sombre", "Projet principal : front-next"],
        );
        let _ = memory.update(Change::Edit(1));
        assert_eq!(
            memory.editing,
            Some((1, "Projet principal : front-next".into()))
        );
        // Two lines: refused, the reason shown, still editing.
        let _ = memory.update(Change::Text("Projet\nprincipal".into()));
        let _ = memory.update(Change::Save);
        assert_eq!(memory.problem, Some(t::MEMORY_HIDDEN.get()));
        assert!(memory.editing.is_some());
        let _ = memory.update(Change::Text("- liste".into()));
        let _ = memory.update(Change::Save);
        assert_eq!(memory.problem, Some(t::MEMORY_MARK.get()));
        // A good sentence: the editing ends, the file's answer comes back.
        let _ = memory.update(Change::Text("Projet principal : sherlockOs".into()));
        let _ = memory.update(Change::Save);
        assert_eq!((memory.editing.clone(), memory.problem), (None, None));
        let written = vec![
            "Préfère le thème sombre".to_owned(),
            "Projet principal : sherlockOs".to_owned(),
        ];
        let _ = memory.update(Change::Written(Ok(written.clone())));
        assert_eq!(memory.facts, Some(written));
    }

    /// Lot A-23c: a fact Sherlock kept while the page was open stays when another is changed
    /// or forgotten; the changes go by the facts' texts, on the file as it is then.
    #[test]
    fn a_change_is_made_on_the_file_as_it_is_now() {
        let dir = std::env::temp_dir().join(format!("control-room-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sherlock/memoire.md");
        let kept = |facts: &[&str]| facts.iter().map(|f| f.to_string()).collect::<Vec<_>>();
        sherlock_memory::replace(&path, &kept(&["Un", "Deux"])).expect("memory");
        // The page read « Un », « Deux »; Sherlock keeps « Trois » meanwhile.
        assert!(sherlock_memory::remember(&path, "Trois").expect("kept"));
        let write = |edit: Edit| {
            let mut facts = sherlock_memory::facts(&path);
            edit.apply(&mut facts);
            sherlock_memory::replace(&path, &facts).expect("written");
            sherlock_memory::facts(&path)
        };
        let forget = Edit::Forget("Un".into());
        assert_eq!(write(forget), kept(&["Deux", "Trois"]));
        let change = Edit::Change {
            from: "Deux".into(),
            to: "Deux, changé".into(),
        };
        assert_eq!(write(change), kept(&["Deux, changé", "Trois"]));
        // Gone meanwhile: the new text is added; already there: kept once.
        let gone = Edit::Change {
            from: "Quatre".into(),
            to: "Trois".into(),
        };
        assert_eq!(write(gone), kept(&["Deux, changé", "Trois"]));
        assert_eq!(write(Edit::ForgetAll), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn forgetting_all_asks_twice_and_a_failed_write_reads_the_file_again() {
        let mut memory = Memory::at(None);
        read(&mut memory, &["Un", "Deux"]);
        let _ = memory.update(Change::ForgetAll);
        assert!(memory.confirm, "asked once");
        let _ = memory.update(Change::Edit(0));
        assert!(!memory.confirm, "anything else cancels it");
        let _ = memory.update(Change::ForgetAll);
        let _ = memory.update(Change::ForgetAll);
        assert!(!memory.confirm);
        let _ = memory.update(Change::Written(Err("disk full".into())));
        assert_eq!(memory.problem, Some(t::MEMORY_NOT_WRITTEN.get()));
    }
}
