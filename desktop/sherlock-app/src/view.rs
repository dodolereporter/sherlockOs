//! The window: its title bar, the list of the conversations on the left, the conversation open
//! on the right with the field at the bottom.

use iced::widget::{Column, Space, column, container, mouse_area, row, space, svg, text};
use iced::{Alignment, Element, Length, Padding};
use sherlock_ui::app_icon::AppIcon;
use sherlock_ui::component as ui;
use sherlock_ui::launcher::sherlock::state_line;
use sherlock_ui::launcher::sherlock::text as steps;
use sherlock_ui::sherlock_app::{self as look, text as t};
use sherlock_ui::{color, metrics, theme, typography};

use crate::app::{App, Message, WindowAction};
use crate::project::Edit;
use crate::thread::{Failure, Part, Planned, Step, Thread};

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

    /// « Nouvelle conversation », the search, then the conversations, the most recent first,
    /// or those found with the line where the first word is.
    fn sidebar(&self) -> Element<'_, Message> {
        let new: Element<'_, Message> = ui::secondary_button(t::NEW.get(), Some(Message::New))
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
        let mut list = Column::new().spacing(metrics::GAP_TIGHT);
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
            list = list.push(ui::description(empty.get()));
        }
        for (summary, excerpt) in shown {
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
            // A question of the launcher, kept in the history (the author's answer, ADR 0058).
            let mark = (summary.source == sherlock_conversations::Source::Launcher)
                .then(|| t::FROM_LAUNCHER.get().to_owned());
            list = list.push(ui::nav_item_with(
                Space::new().width(0),
                title,
                mark,
                active,
                id.map(Message::Open),
            ));
            // The line found, unless it only repeats the title.
            if let Some(excerpt) = excerpt.filter(|e| *e != summary.title) {
                let line = ui::ellipsis(excerpt.to_owned())
                    .size(look::EXCERPT_SIZE)
                    .color(color::palette().text_tertiary);
                list = list.push(container(line).padding([0.0, metrics::NAV_ITEM_PADDING]));
            }
        }
        let list = sherlock_ui::scroll::scroll(list).height(Length::Fill);
        let side = column![new, search, list]
            .spacing(metrics::GAP_TIGHT)
            .padding(look::SIDEBAR_PADDING);
        container(side)
            .width(look::SIDEBAR_WIDTH)
            .height(Length::Fill)
            .style(theme::sidebar)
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
                ui::ellipsis(title)
                    .font(typography::UI_SEMIBOLD)
                    .width(Length::Fill),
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
        container(line)
            .height(look::HEADER_HEIGHT)
            .width(Length::Fill)
            .padding([0.0, look::HEADER_PADDING])
            .center_y(look::HEADER_HEIGHT)
            .into()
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
                let parts = thread(&self.thread);
                let parts = container(parts)
                    .max_width(look::THREAD_MAX_WIDTH)
                    .padding(look::THREAD_PADDING);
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

/// The parts of a conversation, in order: also Inquiry's panel of Sherlock (lot T-01).
pub fn thread(thread: &Thread) -> Element<'_, Message> {
    let p = color::palette();
    let words = |said: &str| {
        text(said.to_owned())
            .size(look::TEXT_SIZE)
            .wrapping(text::Wrapping::WordOrGlyph)
    };
    let mut parts = Column::new().spacing(look::PART_GAP).width(Length::Fill);
    for (place, part) in thread.parts.iter().enumerate() {
        let shown: Element<'_, Message> = match part {
            Part::Request(asked) => {
                let bubble = container(words(asked))
                    .padding(look::REQUEST_PADDING)
                    .style(look::request);
                container(bubble).align_right(Length::Fill).into()
            }
            Part::Said(said) => match thread.rendered.get(&place) {
                Some(rendered) => crate::markdown::view(rendered.items()),
                None => words(said).into(),
            },
            Part::Plan(planned) => plan(planned, &thread.parts[place + 1..]),
            // A call that takes a step of the plan shows in the plan's card.
            Part::Step(step)
                if step
                    .plan
                    .is_some_and(|i| planned_before(&thread.parts[..place], i)) =>
            {
                continue;
            }
            Part::Step(step) => {
                let line = row![
                    ui::ellipsis(format!("{} {}", step.tool, step.summary)).width(Length::Fill),
                    ui::description(state_line(&step.state, step.read)),
                ]
                .spacing(metrics::GAP_ICON)
                .align_y(Alignment::Center);
                ui::card(line).width(Length::Fill).into()
            }
            Part::Failed(failure) => words(failure_text(*failure)).color(p.text_secondary).into(),
        };
        parts = parts.push(shown);
    }
    if !thread.writing.is_empty() {
        parts = parts.push(crate::markdown::view(thread.writing_rendered.items()));
    } else if thread.running {
        parts = parts.push(words(t::THINKING.get()).color(p.text_tertiary));
    }
    parts.into()
}

/// Whether a plan of the same request, before, has a step `index`.
fn planned_before(parts: &[Part], index: usize) -> bool {
    parts
        .iter()
        .rev()
        .take_while(|p| !matches!(p, Part::Request(_)))
        .any(|p| matches!(p, Part::Plan(planned) if index < planned.len()))
}

/// The plan as on the Sherlock board (lot A-28e): « Le plan de Sherlock » and its count, then
/// each step with its number, its title, its description, its tool, and the state of the call
/// that took it (`after`: the parts that follow, up to the next request); amber while it waits
/// for the consent.
fn plan<'a>(planned: &'a [Planned], after: &'a [Part]) -> Element<'a, Message> {
    let p = color::palette();
    let calls: Vec<&Step> = after
        .iter()
        .take_while(|p| !matches!(p, Part::Request(_)))
        .filter_map(|p| match p {
            Part::Step(step) => Some(step),
            _ => None,
        })
        .collect();
    let head = row![
        ui::section_label(steps::PLAN.get()),
        space::horizontal(),
        ui::description(look::plan_count(planned.len())).color(p.text_tertiary),
    ]
    .align_y(Alignment::Center);
    let mut card = column![head].spacing(look::STEP_GAP);
    for (number, step) in planned.iter().enumerate() {
        let taken = calls.iter().rev().find(|c| c.plan == Some(number));
        let state = taken.map_or("", |c| c.state.as_str());
        let disc = container(text((number + 1).to_string()).size(typography::SMALL_SIZE))
            .center(look::STEP_NUMBER)
            .style(look::step_number(state));
        let mut lines = column![ui::body(step.title.clone()).font(typography::UI_SEMIBOLD)]
            .spacing(look::STEP_LINE_GAP)
            .width(Length::Fill);
        if !step.description.is_empty() {
            lines = lines.push(ui::description(step.description.clone()));
        }
        lines = lines.push(
            text(step.tool.clone())
                .font(typography::CODE)
                .size(look::TOOL_SIZE)
                .color(p.text_tertiary),
        );
        let said = taken.map_or_else(
            || steps::PLANNED.get().to_owned(),
            |c| state_line(&c.state, c.read),
        );
        let line = row![disc, lines, ui::description(said)]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Start);
        card = card.push(
            container(line)
                .padding(look::STEP_PADDING)
                .width(Length::Fill)
                .style(look::step(state == "waiting")),
        );
    }
    ui::card(card).width(Length::Fill).into()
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
        let mut section = column![ui::nav_section(t::PROJECTS.get())].spacing(metrics::GAP_TIGHT);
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
            section = section.push(ui::nav_item_owned(
                sherlock_ui::icon::Icon::Folder,
                project.name.clone(),
                None,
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
