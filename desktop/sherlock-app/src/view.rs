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
use crate::thread::{Failure, Part, Thread};

/// The field's id, for the focus.
pub const FIELD: &str = "request";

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

    /// « Nouvelle conversation », then the conversations, the most recent first.
    fn sidebar(&self) -> Element<'_, Message> {
        let new: Element<'_, Message> = ui::secondary_button(t::NEW.get(), Some(Message::New))
            .width(Length::Fill)
            .into();
        let mut list = Column::new().spacing(metrics::GAP_TIGHT);
        if self.list.is_empty() {
            list = list.push(ui::description(t::NO_CONVERSATION.get()));
        }
        for summary in &self.list {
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
            let item = ui::nav_item_with(
                Space::new().width(0),
                title,
                None,
                active,
                id.map(Message::Open),
            );
            list = list.push(item);
        }
        let list = sherlock_ui::scroll::scroll(list).height(Length::Fill);
        let side = column![new, ui::nav_section(t::CONVERSATIONS.get()), list]
            .spacing(metrics::GAP_TIGHT)
            .padding(look::SIDEBAR_PADDING);
        container(side)
            .width(look::SIDEBAR_WIDTH)
            .height(Length::Fill)
            .style(theme::sidebar)
            .into()
    }

    /// The conversation open, or the welcome, and the field.
    fn conversation(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = if self.open.is_none() {
            let welcome = column![
                text(t::WELCOME.get())
                    .font(typography::TITLE)
                    .size(look::WELCOME_SIZE),
                ui::description(t::WELCOME_LINE.get()),
            ]
            .spacing(metrics::GAP_TIGHT)
            .align_x(Alignment::Center);
            container(welcome).center(Length::Fill).into()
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
        let side = column![content, self.composer()].height(Length::Fill);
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
        let mut under = column![card].spacing(metrics::GAP_TIGHT);
        if let Some(notice) = self.notice {
            under = under.push(ui::description(notice.get()));
        }
        container(container(under).max_width(look::THREAD_MAX_WIDTH))
            .center_x(Length::Fill)
            .padding(look::COMPOSER_PADDING)
            .into()
    }
}

/// The parts of a conversation, in order.
fn thread(thread: &Thread) -> Element<'_, Message> {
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
            Part::Plan(planned) => {
                let mut plan =
                    column![ui::section_label(steps::PLAN.get())].spacing(look::STEP_GAP);
                for (number, step) in planned.iter().enumerate() {
                    let line = format!("{}. {} · {}", number + 1, step.title, step.tool);
                    plan = plan.push(ui::body(line).font(typography::UI_SEMIBOLD));
                    if !step.description.is_empty() {
                        plan = plan.push(ui::description(step.description.clone()));
                    }
                }
                ui::card(plan).width(Length::Fill).into()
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
