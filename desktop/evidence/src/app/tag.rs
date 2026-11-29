//! Tagging the selection with a colour (lot E-18): the entries change at once, the files are
//! written off the interface thread, and a file that refuses is said in the status bar.

use std::path::PathBuf;

use iced::Task;
use sherlock_ui::texts::evidence as texts;

use super::{App, Message, Notice};

impl App {
    /// The tag of colour `color` given to every selected item, or taken from them all when
    /// each already has it, as the Finder does.
    pub(super) fn toggle_tag(&mut self, color: usize) -> Task<Message> {
        let Some(name) = self.tag_names.0.get(color).cloned() else {
            return Task::none();
        };
        let chosen: Vec<usize> = self
            .selection
            .iter()
            .filter(|i| *i < self.entries.len())
            .collect();
        if chosen.is_empty() {
            return Task::none();
        }
        let remove = chosen.iter().all(|i| self.entries[*i].tags.contains(&name));
        let mut writes: Vec<(PathBuf, Vec<String>)> = Vec::new();
        for i in chosen {
            let entry = &mut self.entries[i];
            entry.tags = crate::tags::toggled(&entry.tags, &name, remove);
            writes.push((entry.path.clone(), entry.tags.clone()));
        }
        Task::perform(
            async move {
                writes
                    .iter()
                    .filter(|(path, tags)| crate::tags::write(path, tags).is_err())
                    .count()
            },
            Message::TagsWritten,
        )
    }

    /// The files written: those that refused are said, and the folder read again.
    pub(super) fn tags_written(&mut self, refused: usize) {
        if refused > 0 {
            self.notice = Some(Notice {
                text: texts::tags_refused(refused),
                error: true,
            });
            self.folder_changed = true;
        }
    }

    /// Whether every selected item has the tag of colour `color`: its dot is ringed in the menu.
    pub(crate) fn selection_tagged(&self, color: usize) -> bool {
        let Some(name) = self.tag_names.0.get(color) else {
            return false;
        };
        let mut chosen = self
            .selection
            .iter()
            .filter_map(|i| self.entries.get(i))
            .peekable();
        chosen.peek().is_some() && chosen.all(|e| e.tags.contains(name))
    }

    /// The dots of an item's tags beside its name, if it has some of the colours'.
    pub(crate) fn tag_marks<'a>(
        &self,
        entry: &crate::listing::Entry,
    ) -> Option<iced::Element<'a, Message>> {
        let colors = self.tag_colors(&entry.tags);
        (!colors.is_empty()).then(|| {
            sherlock_ui::component::tag_dots(
                &colors,
                sherlock_ui::evidence::TAG_DOT,
                sherlock_ui::color::palette().window,
            )
        })
    }

    /// The colours of an item's tags, in their order.
    pub(crate) fn tag_colors(&self, tags: &[String]) -> Vec<sherlock_ui::color::Color> {
        self.tag_names
            .colors(tags)
            .into_iter()
            .filter_map(|c| sherlock_ui::evidence::TAG_COLORS.get(c).copied())
            .collect()
    }
}
