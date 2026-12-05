//! Sherlock's application (ADR 0058, lot A-28d): its sizes, styles and texts. A window in the
//! manner of the conversation applications: the conversations on the left, the one open on the
//! right, the field at the bottom. No board draws it: it follows the rules of the identity, the
//! Sherlock board for the plan and the requests, and the window of Control Room. See
//! `docs/sherlock-app.md`.

use crate::i18n::Tr;

/// Default size of the window, and its smallest.
pub const WINDOW: (f32, f32) = (1100.0, 720.0);
pub const MIN_WINDOW: (f32, f32) = (560.0, 420.0);
/// Width of the list of the conversations.
pub const SIDEBAR_WIDTH: f32 = 260.0;
/// Widest the conversation grows: its lines stay readable on a wide window.
pub const THREAD_MAX_WIDTH: f32 = 760.0;
/// Padding of the conversation, gap between its parts.
pub const THREAD_PADDING: f32 = 24.0;
pub const PART_GAP: f32 = 14.0;
/// Sherlock's words and the requests.
pub const TEXT_SIZE: f32 = 14.0;
/// A request's bubble: its padding and radius; it takes at most this share of the width.
pub const REQUEST_PADDING: f32 = 12.0;
pub const REQUEST_RADIUS: f32 = 14.0;
/// The field at the bottom: its padding around, its least height, its radius.
pub const COMPOSER_PADDING: f32 = 16.0;
pub const COMPOSER_HEIGHT: f32 = 48.0;
pub const COMPOSER_RADIUS: f32 = 16.0;
/// A conversation in the list: its height with its second line (lot A-31c), the gap between
/// rows, the sidebar's padding, the room above a day of the list.
pub const ROW_HEIGHT: f32 = 44.0;
pub const ROW_GAP: f32 = 2.0;
pub const SIDEBAR_PADDING: f32 = 12.0;
pub const DAY_PADDING: f32 = 8.0;
/// The empty conversation: Sherlock's welcome, its title size.
pub const WELCOME_SIZE: f32 = 26.0;
/// Markdown (lot A-28d2): the gap between its blocks, the padding of a code block and of
/// inline code.
pub const MARKDOWN_SPACING: f32 = 10.0;
pub const CODE_PADDING: f32 = 12.0;
pub const INLINE_CODE_PADDING: f32 = 2.0;
/// The header of the conversation open: its height, its padding on the sides, its title.
pub const HEADER_HEIGHT: f32 = 56.0;
pub const HEADER_PADDING: f32 = 20.0;
pub const HEADER_TITLE_SIZE: f32 = 17.0;
/// Sherlock's mark above his words (lot A-31).
pub const MARK_SIZE: f32 = 18.0;
/// The excerpt under a conversation found.
pub const EXCERPT_SIZE: f32 = 12.0;
/// A project's settings (lot A-28g): their width at most, and the instructions' height.
pub const SETTINGS_MAX_WIDTH: f32 = 640.0;
pub const INSTRUCTIONS_HEIGHT: f32 = 160.0;
/// The column of the times in the journal (lot A-28e), as in the launcher.
pub const JOURNAL_TIME: f32 = 52.0;
/// The dropdown that moves a conversation into a project.
pub const PLACE_WIDTH: f32 = 180.0;

/// The texts of the application (`sherlock-app.ftl`).
pub mod text {
    use super::Tr;

    pub const APP_NAME: Tr = Tr("sherlock-app-name");
    pub const NEW: Tr = Tr("sherlock-app-new");
    pub const CONVERSATIONS: Tr = Tr("sherlock-app-conversations");
    pub const NO_CONVERSATION: Tr = Tr("sherlock-app-no-conversation");
    pub const UNTITLED: Tr = Tr("sherlock-app-untitled");
    pub const WELCOME: Tr = Tr("sherlock-app-welcome");
    pub const WELCOME_LINE: Tr = Tr("sherlock-app-welcome-line");
    pub const FIELD: Tr = Tr("sherlock-app-field");
    pub const SEND: Tr = Tr("sherlock-app-send");
    pub const STOP: Tr = Tr("sherlock-app-stop");
    pub const STOPPED: Tr = Tr("sherlock-app-stopped");
    pub const INTERRUPTED: Tr = Tr("sherlock-app-interrupted");
    pub const THINKING: Tr = Tr("sherlock-app-thinking");
    pub const NO_SERVICE: Tr = Tr("sherlock-app-no-service");
    pub const BUSY: Tr = Tr("sherlock-app-busy");
    pub const FULL: Tr = Tr("sherlock-app-full");
    pub const NEWER: Tr = Tr("sherlock-app-newer");
    pub const MINIMIZE: Tr = Tr("sherlock-app-minimize");
    pub const MAXIMIZE: Tr = Tr("sherlock-app-maximize");
    pub const CLOSE: Tr = Tr("sherlock-app-close");
    /// The button of a code block (lot A-28d2).
    pub const COPY: Tr = Tr("sherlock-app-copy");
    /// The search of the list, renaming and deleting a conversation (lot A-28d3).
    pub const SEARCH: Tr = Tr("sherlock-app-search");
    pub const NOTHING_FOUND: Tr = Tr("sherlock-app-nothing-found");
    pub const RENAME: Tr = Tr("sherlock-app-rename");
    pub const RENAME_FIELD: Tr = Tr("sherlock-app-rename-field");
    pub const RENAME_DONE: Tr = Tr("sherlock-app-rename-done");
    pub const DELETE: Tr = Tr("sherlock-app-delete");
    pub const DELETE_CONFIRM: Tr = Tr("sherlock-app-delete-confirm");
    pub const DELETE_LINE: Tr = Tr("sherlock-app-delete-line");
    /// The files attached above the field (lot A-28f), and the button that takes one off.
    pub const ATTACHED: Tr = Tr("sherlock-app-attached");
    pub const REMOVE: Tr = Tr("sherlock-app-remove");
    /// Projects (lot A-28g): the list's section, a project's settings, a conversation moved,
    /// and the mark of a conversation started in the launcher.
    pub const PROJECTS: Tr = Tr("sherlock-app-projects");
    pub const NEW_PROJECT: Tr = Tr("sherlock-app-new-project");
    pub const ALL_CONVERSATIONS: Tr = Tr("sherlock-app-all-conversations");
    pub const PROJECT_LINE: Tr = Tr("sherlock-app-project-line");
    pub const PROJECT_SETTINGS: Tr = Tr("sherlock-app-project-settings");
    pub const PROJECT_NAME: Tr = Tr("sherlock-app-project-name");
    pub const PROJECT_FOLDER_LABEL: Tr = Tr("sherlock-app-project-folder-label");
    pub const PROJECT_FOLDER: Tr = Tr("sherlock-app-project-folder");
    pub const PROJECT_FOLDER_LINE: Tr = Tr("sherlock-app-project-folder-line");
    pub const PROJECT_INSTRUCTIONS: Tr = Tr("sherlock-app-project-instructions");
    pub const PROJECT_INSTRUCTIONS_LINE: Tr = Tr("sherlock-app-project-instructions-line");
    pub const PROJECT_MEMORY: Tr = Tr("sherlock-app-project-memory");
    pub const PROJECT_MEMORY_EMPTY: Tr = Tr("sherlock-app-project-memory-empty");
    pub const FORGET: Tr = Tr("sherlock-app-forget");
    pub const PROJECT_SAVE: Tr = Tr("sherlock-app-project-save");
    pub const PROJECT_CANCEL: Tr = Tr("sherlock-app-project-cancel");
    pub const PROJECT_DELETE: Tr = Tr("sherlock-app-project-delete");
    pub const PROJECT_DELETE_LINE: Tr = Tr("sherlock-app-project-delete-line");
    pub const PROJECT_DELETE_ALL: Tr = Tr("sherlock-app-project-delete-all");
    pub const PROJECT_DELETE_KEEP: Tr = Tr("sherlock-app-project-delete-keep");
    pub const PROJECT_INVALID: Tr = Tr("sherlock-app-project-invalid");
    pub const NO_PROJECT: Tr = Tr("sherlock-app-no-project");
    pub const FROM_LAUNCHER: Tr = Tr("sherlock-app-from-launcher");
    /// The days of the list (lot A-31c).
    pub const TODAY: Tr = Tr("sherlock-app-today");
    pub const YESTERDAY: Tr = Tr("sherlock-app-yesterday");
    pub const THIS_WEEK: Tr = Tr("sherlock-app-this-week");
    pub const OLDER: Tr = Tr("sherlock-app-older");
}

/// When a conversation was last spoken in, as the list groups them (lot A-31c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Today,
    Yesterday,
    ThisWeek,
    Older,
}

impl Day {
    /// The day of `day` (days since 1970, local) seen from `today`.
    pub fn of(today: i64, day: i64) -> Self {
        match today - day {
            ..=0 => Self::Today,
            1 => Self::Yesterday,
            2..=6 => Self::ThisWeek,
            _ => Self::Older,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Today => text::TODAY.get(),
            Self::Yesterday => text::YESTERDAY.get(),
            Self::ThisWeek => text::THIS_WEEK.get(),
            Self::Older => text::OLDER.get(),
        }
    }
}

#[cfg(feature = "iced")]
pub use styles::*;

#[cfg(feature = "iced")]
mod styles {
    use iced::widget::container;
    use iced::{Background, Theme, border};

    use crate::{metrics, theme};

    /// A request of the user: the soft accent, as in the launcher's panel.
    pub fn request(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.accent_soft.into())),
            border: border::width(metrics::BORDER_WIDTH)
                .color(p.accent_border)
                .rounded(super::REQUEST_RADIUS),
            text_color: Some(p.text_primary.into()),
            ..container::Style::default()
        }
    }

    /// The field at the bottom: a card, its border.
    pub fn composer(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.card.into())),
            border: border::width(metrics::BORDER_WIDTH)
                .color(p.card_border)
                .rounded(super::COMPOSER_RADIUS),
            ..container::Style::default()
        }
    }

    /// A conversation of the list (lot A-31c): its title, semibold when open, and a quiet
    /// second line (when, where it came from, or the line a search found); the navigation's
    /// veil, which fades in on hover and deepens while pressed, the green of the entry open.
    pub fn conversation_row<'a, M: Clone + 'a>(
        title: String,
        line: Option<String>,
        active: bool,
        on_press: Option<M>,
    ) -> crate::component::Control<'a, M> {
        use iced::Length;
        use iced::widget::column;
        let p = crate::color::palette();
        let font = match active {
            true => crate::typography::UI_SEMIBOLD,
            false => crate::typography::UI,
        };
        let mut lines = column![
            crate::ellipsis::ellipsis(title)
                .font(font)
                .color(p.text_primary)
                .width(Length::Fill)
        ]
        .spacing(1)
        .width(Length::Fill);
        if let Some(line) = line {
            lines = lines.push(
                crate::ellipsis::ellipsis(line)
                    .size(super::EXCERPT_SIZE)
                    .color(p.text_tertiary)
                    .width(Length::Fill),
            );
        }
        let content = iced::widget::container(lines)
            .height(Length::Fill)
            .align_y(iced::Alignment::Center);
        let mut control = crate::component::Control::new(
            content,
            theme::nav_item(active),
            on_press,
            metrics::NAV_ITEM_RADIUS,
        );
        control.button = control
            .button
            .width(Length::Fill)
            .height(super::ROW_HEIGHT)
            .padding([0.0, metrics::NAV_ITEM_PADDING]);
        control
    }

    /// The hairline under the header (lot A-31).
    pub fn divider(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.divider.into())),
            ..container::Style::default()
        }
    }

    /// A project's instructions: written as in a text field.
    pub fn editor(
        theme: &Theme,
        status: iced::widget::text_editor::Status,
    ) -> iced::widget::text_editor::Style {
        use iced::widget::{text_editor, text_input};
        let status = match status {
            text_editor::Status::Active => text_input::Status::Active,
            text_editor::Status::Hovered => text_input::Status::Hovered,
            text_editor::Status::Focused { is_hovered } => {
                text_input::Status::Focused { is_hovered }
            }
            text_editor::Status::Disabled => text_input::Status::Disabled,
        };
        let field = theme::text_field(theme, status);
        text_editor::Style {
            background: field.background,
            border: field.border,
            placeholder: field.placeholder,
            value: field.value,
            selection: field.selection,
        }
    }

    pub fn thread(theme: &Theme) -> container::Style {
        let p = theme::palette(theme);
        container::Style {
            background: Some(Background::Color(p.window.into())),
            ..container::Style::default()
        }
    }
}
