//! Tagging the selection with a colour (lot E-18): the entries change at once, the files are
//! written off the interface thread, and a file that refuses is said in the status bar.

use std::path::PathBuf;

use iced::Task;
use iced::widget::{Column, mouse_area};
use sherlock_ui::component as ui;
use sherlock_ui::texts::evidence as texts;

use super::{App, Location, Message, Notice};
use crate::filter::Scope;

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

    /// The search for a tag through the home folder and its subfolders: the sidebar's
    /// « Étiquettes » section.
    pub(super) fn show_tag(&mut self, color: usize) -> Task<Message> {
        let Some(name) = self.tag_names.0.get(color).cloned() else {
            return Task::none();
        };
        let go = self.go(Location::Folder(self.config.home.clone()));
        self.filters.tags = [name].into();
        self.filters.scope = Scope::Subfolders;
        Task::batch([go, self.walk_subfolders()])
    }

    /// Whether the sidebar's tag of colour `color` is what is shown.
    fn showing_tag(&self, color: usize) -> bool {
        self.location == Location::Folder(self.config.home.clone())
            && self.filters.scope == Scope::Subfolders
            && self.filters.tags.len() == 1
            && self.filters.tags.contains(&self.tag_names.0[color])
    }

    /// A colour renamed: the names are kept, and the files under the home folder that had the
    /// old name get the new one, off the interface thread.
    pub(super) fn rename_tag(&mut self) -> Task<Message> {
        let Some((color, value)) = self.renaming_tag.take() else {
            return Task::none();
        };
        let Some(name) = crate::tags::valid(&value) else {
            return Task::none();
        };
        let old = std::mem::replace(&mut self.tag_names.0[color], name.clone());
        if old == name || self.tag_names.0.iter().filter(|n| **n == name).count() > 1 {
            self.tag_names.0[color] = old;
            return Task::none();
        }
        for entry in &mut self.entries {
            for tag in entry.tags.iter_mut().filter(|t| **t == old) {
                tag.clone_from(&name);
            }
        }
        let names = self.tag_names.clone();
        let file = self.tag_names_file.clone();
        let home = self.config.home.clone();
        Task::perform(
            async move {
                let saved = file.is_none_or(|f| names.write(&f).is_ok());
                let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                let tagged = crate::filter::walk(&home, "", &[old.clone()].into(), true, &stop);
                let refused = tagged
                    .iter()
                    .filter(|entry| {
                        let tags: Vec<String> = entry
                            .tags
                            .iter()
                            .map(|t| if *t == old { name.clone() } else { t.clone() })
                            .collect();
                        crate::tags::write(&entry.path, &tags).is_err()
                    })
                    .count();
                refused + usize::from(!saved)
            },
            Message::TagsWritten,
        )
    }

    /// The sidebar's « Étiquettes »: a dot and a name per colour; a click searches the tag, a
    /// right click renames it.
    pub(crate) fn tags_section<'a>(&'a self, mut nav: Column<'a, Message>) -> Column<'a, Message> {
        nav = nav.push(ui::nav_section(texts::TAGS.get()));
        for (i, color) in sherlock_ui::evidence::TAG_COLORS.iter().enumerate() {
            let dot = ui::tag_dots(&[*color], sherlock_ui::evidence::TAG_DOT, *color);
            let dot = iced::widget::container(dot).center(sherlock_ui::metrics::ICON_SIZE);
            if let Some((_, value)) = self.renaming_tag.as_ref().filter(|(c, _)| *c == i) {
                let field = ui::text_field("", value, Some(Message::RenameTagInput))
                    .id(TAG_NAME)
                    .on_submit(Message::RenameTagSubmit);
                nav = nav.push(
                    iced::widget::row![dot, field]
                        .spacing(sherlock_ui::metrics::GAP_ICON)
                        .align_y(iced::Alignment::Center),
                );
                continue;
            }
            let item = ui::nav_item_with(
                dot,
                self.tag_names.0[i].as_str(),
                None,
                self.showing_tag(i),
                Some(Message::ShowTag(i)),
            );
            nav = nav.push(mouse_area(item).on_right_press(Message::RenameTag(i)));
        }
        nav
    }
}

/// The field of a colour's name, while it is renamed.
pub const TAG_NAME: &str = "tag-name";
