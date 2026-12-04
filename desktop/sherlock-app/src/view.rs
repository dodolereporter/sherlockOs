//! The window: its title bar, the list of the conversations on the left, the conversation open
//! on the right with the field at the bottom.

use iced::widget::{Column, Space, column, container, mouse_area, row, space, svg, text};
use iced::{Alignment, Element, Length, Padding};
use sherlock_ui::app_icon::AppIcon;
use sherlock_ui::component as ui;
use sherlock_ui::launcher::sherlock::text as steps;
use sherlock_ui::sherlock::steps as stream;
use sherlock_ui::sherlock_app::{self as look, text as t};
use sherlock_ui::{color, metrics, theme, typography};

use crate::app::{App, Message, WindowAction};
use crate::project::Edit;
use crate::thread::{Failure, Part, Thread};
use sherlock_conversations::Source;

/// The field's id, for the focus; the search's; the new name's.
pub const FIELD: &str = "request";
pub const SEARCH: &str = "search";
pub const RENAME: &str = "rename";

impl App {
    /// The window of the Wayland daemon: there is only one.
    pub fn view_window(&self, _window: iced::window::Id) -> Element<'_, Message> {
        self.view()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let body = row![self.sidebar(), self.conversation()].height(Length::Fill);
        container(column![self.title_bar(), body])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window)
            .into()
    }

    fn title_bar(&self) -> Element<'_, Message> {
        let icon = AppIcon::Sherlock.at(metrics::APP_BADGE, 1.0);
        let badge = svg(svg::Handle::from_memory(icon.as_bytes()))
            .width(metrics::APP_BADGE)
            .height(metrics::APP_BADGE);
        let title = self
            .open_summary()
            .map(|s| s.title.clone())
            .filter(|title| !title.is_empty());
        let controls = ui::window_controls(
            [t::MINIMIZE.get(), t::MAXIMIZE.get(), t::CLOSE.get()],
            [
                Message::Window(WindowAction::Minimize),
                Message::Window(WindowAction::Maximize),
                Message::Window(WindowAction::Close),
            ],
        );
        let line = row![
            badge,
            ui::body(t::APP_NAME.get()).font(typography::UI_SEMIBOLD),
            ui::ellipsis(title.unwrap_or_default()).color(color::palette().text_tertiary),
            space::horizontal(),
            controls,
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        let (left, right) = metrics::TITLE_BAR_PADDING;
        let bar = container(line)
            .width(Length::Fill)
            .height(metrics::TITLE_BAR_HEIGHT)
            .padding(Padding {
                left,
                right,
                ..Padding::ZERO
            })
            .align_y(Alignment::Center)
            .style(theme::title_bar);
        mouse_area(bar)
            .on_press(Message::Window(WindowAction::Drag))
            .on_double_click(Message::Window(WindowAction::Maximize))
            .into()
    }

    /// « Nouvelle conversation », the search, the projects, then the conversations, the most
    /// recent first under their day (lot A-31c), or those found with the line where the first
    /// word is.
    fn sidebar(&self) -> Element<'_, Message> {
        let new: Element<'_, Message> = ui::primary_button(t::NEW.get(), Some(Message::New))
            .width(Length::Fill)
            .into();
        let width = look::SIDEBAR_WIDTH - 2.0 * look::SIDEBAR_PADDING;
        let search = ui::search_field(
            t::SEARCH.get(),
            &self.query,
            Some(Message::Search),
            SEARCH,
            width,
        );
        let shown = self.shown();
        let mut list = Column::new().spacing(look::ROW_GAP);
        list = list.push(self.projects_section());
        let section = self
            .picked()
            .map_or_else(|| t::CONVERSATIONS.get().to_owned(), |p| p.name.clone());
        list = list.push(ui::nav_section(&section));
        if shown.is_empty() {
            let empty = match self.hits {
                Some(_) => t::NOTHING_FOUND,
                None => t::NO_CONVERSATION,
            };
            list = list.push(
                container(ui::description(empty.get())).padding([0.0, metrics::NAV_ITEM_PADDING]),
            );
        }
        let today = day(appearance_config::epoch_now());
        let mut last_day = None;
        for (summary, excerpt) in shown {
            let when = today
                .zip(day(summary.updated))
                .map(|(t, d)| look::Day::of(t, d));
            // Under their day, unless a search ranks them.
            if self.hits.is_none()
                && let Some(when) = when
                && last_day.replace(when) != Some(when)
            {
                let label = text(when.label())
                    .size(look::EXCERPT_SIZE)
                    .font(typography::UI_SEMIBOLD)
                    .color(color::palette().text_tertiary);
                list = list.push(container(label).padding(Padding {
                    top: look::DAY_PADDING,
                    bottom: 2.0,
                    left: metrics::NAV_ITEM_PADDING,
                    right: 0.0,
                }));
            }
            let active = self
                .open
                .as_ref()
                .is_some_and(|id| id.as_str() == summary.id);
            let title = if summary.title.is_empty() {
                t::UNTITLED.get().to_owned()
            } else {
                summary.title.clone()
            };
            let id = sherlock_conversations::Id::parse(&summary.id);
            list = list.push(look::conversation_row(
                title,
                second_line(summary, excerpt, when),
                active,
                id.map(Message::Open),
            ));
        }
        let list = sherlock_ui::scroll::scroll(list).height(Length::Fill);
        let side = column![new, search, list]
            .spacing(metrics::GAP_TIGHT)
            .padding(look::SIDEBAR_PADDING);
        let rule = container(Space::new())
            .width(metrics::BORDER_WIDTH)
            .height(Length::Fill)
            .style(look::divider);
        row![
            container(side)
                .width(look::SIDEBAR_WIDTH)
                .height(Length::Fill)
                .style(theme::sidebar),
            rule,
        ]
        .into()
    }

    /// Above the conversation open: its title, « Renommer » and « Supprimer »; the new name's
    /// field while it is renamed; the confirmation of a deletion.
    fn header(&self) -> Element<'_, Message> {
        let title = self
            .open_summary()
            .map(|s| s.title.clone())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| t::UNTITLED.get().to_owned());
        let line: Element<'_, Message> = match &self.renaming {
            Some(name) => row![
                ui::text_field(t::RENAME_FIELD.get(), name, Some(Message::RenameInput))
                    .id(RENAME)
                    .on_submit(Message::RenameDone),
                ui::primary_button(t::RENAME_DONE.get(), Some(Message::RenameDone)),
            ]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center)
            .into(),
            None if self.confirm_delete => row![
                ui::description(t::DELETE_LINE.get()).width(Length::Fill),
                ui::danger_button(t::DELETE_CONFIRM.get(), Some(Message::ConfirmDelete)),
            ]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center)
            .into(),
            None => row![
                self.heading(title),
                // Into a project, or out of any (lot A-28g).
                ui::dropdown(
                    self.places(),
                    self.place(),
                    |place| Message::Project(Edit::Move(place)),
                    look::PLACE_WIDTH,
                ),
                // The journal of the conversation, or of everything (lot A-28e).
                ui::chip(
                    steps::JOURNAL.get(),
                    self.journal.is_some(),
                    Some(Message::Journal)
                ),
                ui::secondary_button(t::RENAME.get(), Some(Message::Rename)),
                ui::danger_button(t::DELETE.get(), Some(Message::Delete)),
            ]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center)
            .into(),
        };
        let header = container(line)
            .height(look::HEADER_HEIGHT)
            .width(Length::Fill)
            .padding([0.0, look::HEADER_PADDING])
            .center_y(look::HEADER_HEIGHT);
        // A hairline under it: the conversation scrolls below.
        let rule = container(Space::new())
            .height(metrics::BORDER_WIDTH)
            .width(Length::Fill)
            .style(look::divider);
        column![header, rule].into()
    }

    /// The title of the conversation open, in the titles' font, and where it is: its project,
    /// or the launcher it came from.
    fn heading(&self, title: String) -> Element<'_, Message> {
        let summary = self.open_summary();
        let project = summary
            .and_then(|s| s.project.as_ref())
            .and_then(|id| self.projects.iter().find(|p| &p.id == id))
            .map(|p| p.name.clone());
        let from_launcher = summary.is_some_and(|s| s.source == Source::Launcher);
        let place = project.or_else(|| from_launcher.then(|| t::FROM_LAUNCHER.get().to_owned()));
        let mut heading = column![
            ui::ellipsis(title)
                .font(typography::TITLE)
                .size(look::HEADER_TITLE_SIZE)
        ];
        if let Some(place) = place {
            heading = heading.push(
                ui::ellipsis(place)
                    .size(look::EXCERPT_SIZE)
                    .color(color::palette().text_tertiary),
            );
        }
        heading.width(Length::Fill).into()
    }

    /// The conversation open, or the welcome, and the field; or a project's settings.
    fn conversation(&self) -> Element<'_, Message> {
        if let Some(settings) = &self.settings {
            return container(self.project_settings(settings))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(look::thread)
                .into();
        }
        let content: Element<'_, Message> =
            if let (None, Some(project)) = (&self.open, self.picked()) {
                let open = Message::Project(Edit::Open(Some(project.id.clone())));
                let welcome = column![
                    text(project.name.clone())
                        .font(typography::TITLE)
                        .size(look::WELCOME_SIZE),
                    ui::description(t::PROJECT_LINE.get()),
                    ui::secondary_button(t::PROJECT_SETTINGS.get(), Some(open)),
                ]
                .spacing(metrics::GAP_TIGHT)
                .align_x(Alignment::Center);
                container(welcome).center(Length::Fill).into()
            } else if self.open.is_none() {
                let welcome = column![
                    text(t::WELCOME.get())
                        .font(typography::TITLE)
                        .size(look::WELCOME_SIZE),
                    ui::description(t::WELCOME_LINE.get()),
                ]
                .spacing(metrics::GAP_TIGHT)
                .align_x(Alignment::Center);
                container(welcome).center(Length::Fill).into()
            } else if self.journal.is_some() {
                self.journal_view()
            } else {
                let parts = thread(&self.thread, self.now);
                let parts = container(parts)
                    .max_width(look::THREAD_MAX_WIDTH)
                    .padding(look::THREAD_PADDING);
                // A conversation opened fades in.
                let t = stream::arrived(self.opened, self.now);
                let parts = sherlock_ui::animated::reveal(parts)
                    .opacity(t)
                    .offset(0.0, stream::APPEAR_OFFSET * (1.0 - t));
                sherlock_ui::scroll::scroll(container(parts).center_x(Length::Fill))
                    .anchor_bottom()
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .into()
            };
        let mut side = Column::new().height(Length::Fill);
        if self.open.is_some() {
            side = side.push(self.header());
        }
        let side = side.push(content).push(self.composer());
        container(side)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(look::thread)
            .into()
    }

    /// The field, and « Envoyer » or « Arrêter »; what went wrong under it.
    fn composer(&self) -> Element<'_, Message> {
        let waiting = self.thread.running || self.sending;
        let mut field = ui::text_field(t::FIELD.get(), &self.composer, None)
            .id(FIELD)
            .size(look::TEXT_SIZE);
        if !waiting {
            field = field.on_input(Message::Compose).on_submit(Message::Send);
        }
        let action: Element<'_, Message> = if self.thread.running {
            ui::secondary_button(t::STOP.get(), Some(Message::Stop)).into()
        } else {
            let send = (!self.composer.trim().is_empty() && !waiting).then_some(Message::Send);
            ui::primary_button(t::SEND.get(), send).into()
        };
        let line = row![field, action]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center);
        let card = container(line)
            .padding(look::REQUEST_PADDING)
            .width(Length::Fill)
            .style(look::composer);
        // Raised above the conversation.
        let card = sherlock_ui::surface::shadowed(
            card,
            look::COMPOSER_RADIUS,
            sherlock_ui::surface::Elevation::Menu,
        );
        let mut under = Column::new().spacing(metrics::GAP_TIGHT);
        if !self.attached.is_empty() {
            under = under.push(self.attachments());
        }
        let mut under = under.push(card);
        if let Some(notice) = self.notice {
            under = under.push(ui::description(notice.get()));
        }
        container(container(under).max_width(look::THREAD_MAX_WIDTH))
            .center_x(Length::Fill)
            .padding(look::COMPOSER_PADDING)
            .into()
    }
}

impl App {
    /// The files attached to the next request (lot A-28f): each by its name, with a button
    /// that takes it off, and the line that says Sherlock reads them.
    fn attachments(&self) -> Element<'_, Message> {
        let mut chips = iced::widget::Row::new().spacing(metrics::GAP_TIGHT);
        for (index, path) in self.attached.iter().enumerate() {
            let name = std::path::Path::new(path)
                .file_name()
                .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            let chip = row![
                ui::ellipsis(name),
                ui::icon_button(
                    sherlock_ui::icon::Icon::Close,
                    t::REMOVE.get(),
                    Some(Message::Remove(index))
                ),
            ]
            .spacing(metrics::GAP_TIGHT)
            .align_y(Alignment::Center);
            chips = chips.push(
                container(chip)
                    .padding([0.0, metrics::NAV_ITEM_PADDING])
                    .style(theme::card),
            );
        }
        column![chips.wrap(), ui::description(t::ATTACHED.get())]
            .spacing(metrics::GAP_TIGHT)
            .into()
    }
}

/// The parts of a conversation, in order: each request on the right; under it, Sherlock's
/// mark, the stream of his steps and his words. What came live comes in (lot A-31). Also
/// Inquiry's panel of Sherlock (lot T-01).
pub fn thread(thread: &Thread, now: std::time::Duration) -> Element<'_, Message> {
    let p = color::palette();
    let words = |said: &str| {
        text(said.to_owned())
            .size(look::TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph)
    };
    let mut parts = Column::new().spacing(look::PART_GAP).width(Length::Fill);
    let mut marked = false;
    for (place, part) in thread.parts.iter().enumerate() {
        let born = thread.born.get(&place).copied();
        let t = stream::arrived(born, now);
        // Sherlock's mark, once above what he says after a request.
        if !matches!(part, Part::Request(_)) && !std::mem::replace(&mut marked, true) {
            parts = parts.push(sherlock_ui::animated::reveal(mark()).opacity(t));
        }
        let shown: Element<'_, Message> = match part {
            Part::Request(asked) => {
                marked = false;
                let bubble = container(words(asked))
                    .padding(look::REQUEST_PADDING)
                    .style(look::request);
                container(bubble).align_right(Length::Fill).into()
            }
            Part::Said(said) => match thread.rendered.get(&place) {
                Some(rendered) => crate::markdown::view(rendered.items()),
                None => words(said).into(),
            },
            Part::Steps(steps) => stream::view(steps, now),
            Part::Failed(failure) => words(failure_text(*failure)).color(p.text_secondary).into(),
        };
        parts = parts.push(
            sherlock_ui::animated::reveal(shown)
                .opacity(t)
                .offset(0.0, stream::APPEAR_OFFSET * (1.0 - t)),
        );
    }
    if thread.running && !marked {
        parts = parts.push(mark());
    }
    // A step that runs says it already: « Sherlock réfléchit… » only when none does.
    let busy = thread
        .parts
        .last()
        .is_some_and(|part| matches!(part, Part::Steps(steps) if steps.busy(now)));
    if !thread.writing.is_empty() {
        let t = stream::arrived(thread.writing_born, now);
        parts = parts.push(
            sherlock_ui::animated::reveal(crate::markdown::view(thread.writing_rendered.items()))
                .opacity(t),
        );
    } else if thread.running && !busy {
        parts = parts.push(
            row![
                ui::spinner(stream::MARK),
                words(t::THINKING.get()).color(p.text_tertiary),
            ]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center),
        );
    }
    parts.into()
}

/// Sherlock's mark above his words: his logo and his name.
fn mark() -> Element<'static, Message> {
    row![
        ui::logo(sherlock_ui::logo::Logo::Color, look::MARK_SIZE),
        text(t::APP_NAME.get())
            .font(typography::UI_SEMIBOLD)
            .size(typography::SMALL_SIZE)
            .color(color::palette().text_secondary),
    ]
    .spacing(metrics::GAP_TIGHT)
    .align_y(Alignment::Center)
    .into()
}

/// Days since 1970 in the local time zone, for `epoch`.
fn day(epoch: i64) -> Option<i64> {
    let tm = appearance_config::local(epoch).ok()?;
    Some((epoch + tm.tm_gmtoff).div_euclid(86_400))
}

/// The second line of a conversation in the list: the line a search found, unless it only
/// repeats the title; else its time today or yesterday, and « lanceur » when it came from there.
fn second_line(
    summary: &sherlock_conversations::Summary,
    excerpt: Option<&str>,
    when: Option<look::Day>,
) -> Option<String> {
    if let Some(excerpt) = excerpt.filter(|e| *e != summary.title) {
        return Some(excerpt.to_owned());
    }
    let time = matches!(when, Some(look::Day::Today | look::Day::Yesterday))
        .then(|| appearance_config::local(summary.updated).ok())
        .flatten()
        .map(|tm| {
            sherlock_ui::i18n::Region::current().clock(
                u8::try_from(tm.tm_hour).unwrap_or_default(),
                u8::try_from(tm.tm_min).unwrap_or_default(),
            )
        });
    let from = (summary.source == Source::Launcher).then(|| t::FROM_LAUNCHER.get().to_owned());
    match (time, from) {
        (Some(time), Some(from)) => Some(format!("{time} · {from}")),
        (time, from) => time.or(from),
    }
}

/// Why a request has no answer, in the session's language.
fn failure_text(failure: Failure) -> &'static str {
    match failure {
        Failure::Offline => steps::OFFLINE.get(),
        Failure::NotInstalled => steps::NOT_INSTALLED.get(),
        Failure::NotLoggedIn => steps::NOT_LOGGED_IN.get(),
        Failure::NoSherlockd => steps::NO_SHERLOCKD.get(),
        Failure::Other => steps::FAILED_ANSWER.get(),
        Failure::Stopped => t::STOPPED.get(),
        Failure::Interrupted => t::INTERRUPTED.get(),
    }
}

impl App {
    /// « Projets »: each project, chosen by a click (a second click shows every
    /// conversation again), then « Nouveau projet » (lot A-28g).
    fn projects_section(&self) -> Element<'_, Message> {
        let mut section = column![ui::nav_section(t::PROJECTS.get())].spacing(look::ROW_GAP);
        if self.project.is_some() {
            section = section.push(ui::nav_item_with(
                Space::new().width(0),
                t::ALL_CONVERSATIONS.get(),
                None,
                false,
                Some(Message::Project(Edit::Pick(None))),
            ));
        }
        for project in &self.projects {
            let active = self.project.as_ref() == Some(&project.id);
            let pick = (!active).then(|| project.id.clone());
            // How many conversations it holds, on the right (lot A-31c).
            let count = self
                .list
                .iter()
                .filter(|s| s.project.as_ref() == Some(&project.id))
                .count();
            section = section.push(ui::nav_item_owned(
                sherlock_ui::icon::Icon::Folder,
                project.name.clone(),
                (count > 0).then(|| count.to_string()),
                active,
                Some(Message::Project(Edit::Pick(pick))),
            ));
        }
        section
            .push(ui::nav_item_with(
                Space::new().width(0),
                t::NEW_PROJECT.get(),
                None,
                false,
                Some(Message::Project(Edit::Open(None))),
            ))
            .into()
    }

    /// A project's settings: its name, its folder, its instructions, the facts of its memory;
    /// « Garder », « Annuler », « Supprimer le projet » and the question of its conversations.
    fn project_settings<'a>(
        &'a self,
        settings: &'a crate::project::Settings,
    ) -> Element<'a, Message> {
        fn name(value: String) -> Message {
            Message::Project(Edit::Name(value))
        }
        fn folder(value: String) -> Message {
            Message::Project(Edit::Folder(value))
        }
        let mut form = column![
            text(t::PROJECT_SETTINGS.get())
                .font(typography::TITLE)
                .size(look::WELCOME_SIZE),
            ui::section_label(t::PROJECT_NAME.get()),
            ui::text_field(t::PROJECT_NAME.get(), &settings.name, Some(name)),
            ui::section_label(t::PROJECT_FOLDER_LABEL.get()),
            ui::text_field(t::PROJECT_FOLDER.get(), &settings.folder, Some(folder)),
            ui::description(t::PROJECT_FOLDER_LINE.get()),
            ui::section_label(t::PROJECT_INSTRUCTIONS.get()),
            iced::widget::text_editor(&settings.instructions)
                .on_action(|action| Message::Project(Edit::Instructions(action)))
                .height(look::INSTRUCTIONS_HEIGHT)
                .style(look::editor),
            ui::description(t::PROJECT_INSTRUCTIONS_LINE.get()),
        ]
        .spacing(metrics::GAP_TIGHT);
        if settings.id.is_some() {
            form = form.push(ui::section_label(t::PROJECT_MEMORY.get()));
            if settings.facts.is_empty() {
                form = form.push(ui::description(t::PROJECT_MEMORY_EMPTY.get()));
            }
            for (index, fact) in settings.facts.iter().enumerate() {
                let forget = Message::Project(Edit::Forget(index));
                form = form.push(
                    row![
                        ui::body(fact.clone()).width(Length::Fill),
                        ui::secondary_button(t::FORGET.get(), Some(forget)),
                    ]
                    .spacing(metrics::GAP_ICON)
                    .align_y(Alignment::Center),
                );
            }
        }
        if settings.invalid {
            form = form.push(ui::description(t::PROJECT_INVALID.get()));
        }
        let save = (!settings.name.trim().is_empty()).then_some(Message::Project(Edit::Save));
        let mut actions = row![
            ui::primary_button(t::PROJECT_SAVE.get(), save),
            ui::secondary_button(
                t::PROJECT_CANCEL.get(),
                Some(Message::Project(Edit::Cancel))
            ),
            space::horizontal(),
        ]
        .spacing(metrics::GAP_ICON)
        .align_y(Alignment::Center);
        if settings.id.is_some() && !settings.confirm_delete {
            let delete = Message::Project(Edit::Delete);
            actions = actions.push(ui::danger_button(t::PROJECT_DELETE.get(), Some(delete)));
        }
        form = form.push(actions);
        if settings.confirm_delete {
            form = form.push(
                row![
                    ui::description(t::PROJECT_DELETE_LINE.get()).width(Length::Fill),
                    ui::danger_button(
                        t::PROJECT_DELETE_ALL.get(),
                        Some(Message::Project(Edit::ConfirmDelete(true)))
                    ),
                    ui::secondary_button(
                        t::PROJECT_DELETE_KEEP.get(),
                        Some(Message::Project(Edit::ConfirmDelete(false)))
                    ),
                ]
                .spacing(metrics::GAP_ICON)
                .align_y(Alignment::Center),
            );
        }
        let form = container(form)
            .max_width(look::SETTINGS_MAX_WIDTH)
            .padding(look::THREAD_PADDING);
        sherlock_ui::scroll::scroll(container(form).center_x(Length::Fill))
            .height(Length::Fill)
            .into()
    }
}

impl App {
    /// The journal (lot A-28e), as in the launcher's panel: « Tout ce que Sherlock fait est
    /// noté », « Cette conversation » or « Tout », then each decision, the newest first, with
    /// its time.
    fn journal_view(&self) -> Element<'_, Message> {
        let p = color::palette();
        let all = self.journal_all;
        let filters = row![
            ui::chip(
                steps::THIS_CONVERSATION.get(),
                !all,
                Some(Message::JournalAll(false))
            ),
            ui::chip(
                steps::EVERYTHING.get(),
                all,
                Some(Message::JournalAll(true))
            ),
        ]
        .spacing(metrics::GAP_TIGHT);
        let mut list = column![ui::section_label(steps::JOURNAL_SUBTITLE.get()), filters]
            .spacing(look::PART_GAP)
            .width(Length::Fill);
        let shown = self.journal_shown();
        if shown.is_empty() {
            list = list.push(ui::description(steps::JOURNAL_EMPTY.get()));
        }
        for entry in shown {
            list = list.push(
                row![
                    text(crate::journal::time(entry))
                        .size(typography::SMALL_SIZE)
                        .color(p.text_tertiary)
                        .width(look::JOURNAL_TIME),
                    ui::ellipsis(crate::journal::line(entry)).width(Length::Fill),
                ]
                .spacing(metrics::GAP_ICON)
                .align_y(Alignment::Center),
            );
        }
        let list = container(list)
            .max_width(look::THREAD_MAX_WIDTH)
            .padding(look::THREAD_PADDING);
        sherlock_ui::scroll::scroll(container(list).center_x(Length::Fill))
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
    }
}
