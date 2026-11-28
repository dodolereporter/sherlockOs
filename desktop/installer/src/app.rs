//! The installer's window: one sheet of glass over the system screen, Sherlock above it with his
//! sentence for the page, the page's title, text and choices, then « Retour » and « Continuer »
//! with the dots of the steps between them. A page slides in on a spring.

use std::time::{Duration, Instant};

use iced::widget::{Space, button, column, container, row, stack, text};
use iced::{Alignment, Background, Border, Element, Length, Padding, Subscription, Task, window};
use install_engine::Step;
use install_engine::disks::{Disk, Kind};
use install_engine::plan::{KEYBOARDS, Language};
use lock::app::Mascot;
use lock::view::{Avatar, bubble};
use sherlock_3d::Mood;
use sherlock_ui::i18n::{self, Tr};
use sherlock_ui::icon::Icon;
use sherlock_ui::installer as ui;
use sherlock_ui::lock::screen::Colors;
use sherlock_ui::motion::Animation;
use sherlock_ui::{color, component, t, texts, typography};

use crate::model::{Choices, Page, Problem};
use crate::system::{self, Event};

#[derive(Debug, Clone)]
pub enum Message {
    Frame(Instant),
    Mascot(Option<Mascot>),
    Disks(Vec<Disk>),
    Online(bool),
    Language(Language),
    Keyboard(&'static str),
    Disk(usize),
    FullName(String),
    User(String),
    Password(String),
    Confirm(String),
    Typed(String),
    Next,
    Back,
    Install,
    Engine(Event),
    Restart,
}

/// Where the installation stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub step: Option<Step>,
    pub index: usize,
    pub count: usize,
    /// Of the step under way, when it says so (the copy of the system).
    pub fraction: f64,
    pub failed: Option<String>,
}

impl Progress {
    /// Of the whole installation, from 0 to 1: the copy of the system weighs half of it.
    pub fn overall(&self) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        let steps = self.count as f64 + 1.0;
        let copy = if self.step == Some(Step::WriteSystem) {
            self.fraction
        } else {
            0.0
        };
        let weight = |i: usize| if i > 3 { i as f64 + 1.0 } else { i as f64 };
        ((weight(self.index) + copy) / steps).clamp(0.0, 1.0) as f32
    }
}

pub struct Installer {
    page: Page,
    pub choices: Choices,
    disks: Vec<Disk>,
    /// The smallest disk the system fits on.
    minimum: u64,
    online: bool,
    progress: Progress,
    /// The problem shown under the page, once « Continuer » was pressed.
    problem: Option<Problem>,
    typed: String,
    mascot: Option<Mascot>,
    start: Instant,
    now: Duration,
    /// From 1 to 0 as a page arrives; its sign tells from which side.
    slide: Animation,
    direction: f32,
}

impl Installer {
    pub fn new(disks: Vec<Disk>, minimum: u64, online: bool) -> Self {
        let choices = Choices {
            language: match i18n::language() {
                i18n::Language::English => Language::En,
                _ => Language::Fr,
            },
            ..Choices::default()
        };
        Self {
            page: Page::Welcome,
            choices,
            disks,
            minimum,
            online,
            progress: Progress::default(),
            problem: None,
            typed: String::new(),
            mascot: None,
            start: Instant::now(),
            now: Duration::ZERO,
            slide: Animation::new(ui::PAGE_SPRING, 1.0, 0.0, Duration::ZERO),
            direction: 1.0,
        }
    }

    /// The window at its start: the disks, the network and Sherlock's model read off the
    /// interface's thread.
    pub fn boot() -> (Self, Task<Message>) {
        let minimum = install_engine::steps::minimum_disk(system::image_bytes());
        let installer = Self::new(Vec::new(), minimum, false);
        let disks =
            lock::in_background("disks", || Some(system::disks()), |d| d.map(Message::Disks));
        let online = lock::in_background(
            "network",
            || Some(system::online()),
            |o| o.map(Message::Online),
        );
        let mascot = lock::in_background(
            "mascot",
            || {
                let path = sherlock_3d::locate::find()?;
                sherlock_3d::Model::open(&path).ok()
            },
            |model| {
                Some(Message::Mascot(
                    model.map(|m| Mascot(std::sync::Arc::new(m))),
                ))
            },
        );
        let fullscreen =
            window::latest().and_then(|id| window::set_mode(id, window::Mode::Fullscreen));
        (installer, Task::batch([disks, online, mascot, fullscreen]))
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// Shows a page at once, its arrival done: the screenshots of the tests.
    pub fn show(&mut self, page: Page) {
        self.page = page;
        self.slide = Animation::new(ui::PAGE_SPRING, 0.0, 0.0, self.now);
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// Moves the clock of the animations, for the tests.
    pub fn set_elapsed(&mut self, elapsed: Duration) {
        self.now = elapsed;
    }

    fn animating(&self) -> bool {
        !self.slide.is_done(self.now, 0.002)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        if self.animating() {
            window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        }
    }

    fn go(&mut self, page: Page) {
        self.direction = if page > self.page { 1.0 } else { -1.0 };
        self.page = page;
        self.problem = None;
        self.slide = Animation::new(ui::PAGE_SPRING, 1.0, 0.0, self.now);
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Frame(at) => self.now = at.saturating_duration_since(self.start),
            Message::Mascot(mascot) => self.mascot = mascot,
            Message::Disks(disks) => {
                // One disk only: it is chosen for you, as macOS does.
                if disks.len() == 1 && self.choices.disk.is_none() {
                    self.choices.disk = disks.first().cloned();
                }
                self.disks = disks;
            }
            Message::Online(online) => self.online = online,
            Message::Language(language) => {
                self.choices.language = language;
                i18n::set_language(match language {
                    Language::Fr => i18n::Language::French,
                    Language::En => i18n::Language::English,
                });
            }
            Message::Keyboard(id) => self.choices.keyboard = id.to_owned(),
            Message::Disk(index) => self.choices.disk = self.disks.get(index).cloned(),
            Message::FullName(name) => self.choices.set_full_name(name),
            Message::User(user) => self.choices.set_user(user),
            Message::Password(password) => self.choices.password = password,
            Message::Confirm(confirm) => self.choices.confirm = confirm,
            Message::Typed(typed) => self.typed = typed,
            Message::Next => match self.choices.check(self.page, self.minimum) {
                Err(problem) => self.problem = Some(problem),
                Ok(()) => {
                    if let Some(next) = self.page.next(self.online) {
                        if next == Page::Network {
                            let online = lock::in_background(
                                "network",
                                || Some(system::online()),
                                |o| o.map(Message::Online),
                            );
                            self.go(next);
                            return online;
                        }
                        self.go(next);
                    }
                }
            },
            Message::Back => {
                if let Some(back) = self.page.back(self.online) {
                    self.go(back);
                }
            }
            Message::Install => return self.install(),
            Message::Engine(event) => self.follow(event),
            Message::Restart => system::restart(),
        }
        Task::none()
    }

    /// Nothing is written before this: the summary's button.
    fn install(&mut self) -> Task<Message> {
        let hash = match system::hash(&self.choices.password) {
            Ok(hash) => hash,
            Err(err) => {
                self.go(Page::Installing);
                self.progress.failed = Some(err);
                return Task::none();
            }
        };
        let Some(plan) = self.choices.plan(hash) else {
            return Task::none();
        };
        self.go(Page::Installing);
        Task::run(system::install(&plan), Message::Engine)
    }

    fn follow(&mut self, event: Event) {
        match event {
            Event::Step { step, index, count } => {
                self.progress.step = Some(step);
                self.progress.index = index;
                self.progress.count = count;
                self.progress.fraction = 0.0;
            }
            Event::Progress { fraction, .. } => self.progress.fraction = fraction,
            Event::Done => self.go(Page::Done),
            Event::Failed { message, .. } | Event::Stopped(message) => {
                self.progress.failed = Some(message);
            }
        }
    }

    fn mood(&self) -> Mood {
        match self.page {
            Page::Welcome => Mood::Wave,
            Page::Installing if self.progress.failed.is_some() => Mood::Sorry,
            Page::Installing => Mood::Think,
            Page::Done => Mood::Success,
            _ => Mood::Idle,
        }
    }

    fn saying(&self) -> &'static str {
        Tr(match self.page {
            Page::Welcome => "installer-sherlock-welcome",
            Page::Keyboard => "installer-sherlock-keyboard",
            Page::Network => "installer-sherlock-network",
            Page::Disk => "installer-sherlock-disk",
            Page::Account => "installer-sherlock-account",
            Page::Summary => "installer-sherlock-summary",
            Page::Installing if self.progress.failed.is_some() => "installer-sherlock-failed",
            Page::Installing => "installer-sherlock-installing",
            Page::Done => "installer-sherlock-done",
        })
        .get()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let palette = color::palette();
        let colors = Colors::of(palette);
        let avatar = Avatar {
            mascot: self.mascot.as_ref(),
            mood: self.mood(),
            gaze: None,
            paused: false,
        };
        let saying = container(
            text(self.saying())
                .size(ui::SAYING_SIZE)
                .color(palette.text_on_cream),
        )
        .padding(ui::SAYING_PADDING)
        .max_width(ui::SAYING_MAX_WIDTH)
        .style(|_| container::Style {
            background: Some(Background::Color(color::palette().cream.into())),
            border: Border::default().rounded(ui::SAYING_RADIUS),
            ..container::Style::default()
        });
        let sherlock = row![bubble(avatar, ui::MASCOT, 1.0, &colors), saying]
            .spacing(ui::MASCOT_GAP)
            .align_y(Alignment::Center);
        let offset = self.slide.value(self.now) as f32 * ui::PAGE_SLIDE * self.direction;
        let page = container(self.page_view())
            .padding(
                Padding::default()
                    .left(offset.max(0.0))
                    .right((-offset).max(0.0)),
            )
            .height(Length::Fill);
        let sheet = container(column![page, self.buttons()].spacing(ui::CONTENT_GAP))
            .padding(ui::SHEET_PADDING)
            .width(Length::Fixed(ui::SHEET_WIDTH))
            .height(Length::Fixed(ui::SHEET_HEIGHT))
            .style(|_| {
                let palette = color::palette();
                container::Style {
                    background: Some(Background::Color(palette.glass.into())),
                    border: Border::default()
                        .rounded(ui::SHEET_RADIUS)
                        .width(1.0)
                        .color(palette.border),
                    ..container::Style::default()
                }
            });
        let content = column![sherlock, sheet]
            .spacing(ui::MASCOT_GAP)
            .align_x(Alignment::Center);
        let background =
            container(Space::new().width(Length::Fill).height(Length::Fill)).style(|_| {
                container::Style {
                    background: Some(Background::Color(color::palette().system_screen.into())),
                    ..container::Style::default()
                }
            });
        stack![background, container(content).center(Length::Fill)].into()
    }

    fn page_view(&self) -> Element<'_, Message> {
        let (title, intro) = match self.page {
            Page::Welcome => ("installer-welcome-title", "installer-welcome-text"),
            Page::Keyboard => ("installer-keyboard-title", "installer-keyboard-text"),
            Page::Network if self.online => ("installer-network-title", "installer-network-online"),
            Page::Network => ("installer-network-title", "installer-network-text"),
            Page::Disk => ("installer-disk-title", "installer-disk-text"),
            Page::Account => ("installer-account-title", "installer-account-text"),
            Page::Summary => ("installer-summary-title", "installer-summary-text"),
            Page::Installing => ("installer-installing-title", "installer-installing-text"),
            Page::Done => ("installer-done-title", "installer-done-text"),
        };
        let head = column![
            text(Tr(title).get())
                .font(typography::TITLE)
                .size(ui::TITLE_SIZE),
            component::description(Tr(intro).get()),
        ]
        .spacing(ui::TEXT_GAP);
        let body: Element<'_, Message> = match self.page {
            Page::Welcome => self.languages(),
            Page::Keyboard => self.keyboards(),
            Page::Network => Space::new().into(),
            Page::Disk => self.disks(),
            Page::Account => self.account(),
            Page::Summary => self.summary(),
            Page::Installing => self.installing(),
            Page::Done => Space::new().into(),
        };
        let mut page = column![head, body].spacing(ui::CONTENT_GAP);
        if let Some(problem) = self.problem {
            page = page.push(text(self.problem_text(problem)).color(color::palette().salmon_text));
        }
        page.into()
    }

    fn problem_text(&self, problem: Problem) -> String {
        match problem {
            Problem::NoDisk => t!("installer-disk-choose"),
            Problem::DiskTooSmall => {
                t!("installer-disk-too-small", size = texts::size(self.minimum))
            }
            Problem::NoFullName => t!("installer-account-no-name"),
            Problem::BadUser => t!("installer-account-bad-user"),
            Problem::ShortPassword => t!("installer-account-short"),
            Problem::PasswordsDiffer => t!("installer-account-differ"),
        }
    }

    fn languages(&self) -> Element<'_, Message> {
        let choice = |language: Language, label: &'static str| {
            choice(
                Icon::Person,
                label,
                None,
                self.choices.language == language,
                Message::Language(language),
            )
        };
        column![
            choice(Language::Fr, Tr("installer-language-fr").get()),
            choice(Language::En, Tr("installer-language-en").get())
        ]
        .spacing(ui::ROW_GAP)
        .into()
    }

    fn keyboards(&self) -> Element<'_, Message> {
        let mut list = column![].spacing(ui::ROW_GAP / 2.0);
        for keyboard in KEYBOARDS {
            let label = Tr(keyboard_key(keyboard.id)).get();
            let chosen = self.choices.keyboard == keyboard.id;
            list = list.push(choice(
                Icon::Keyboard,
                label,
                None,
                chosen,
                Message::Keyboard(keyboard.id),
            ));
        }
        let field = component::text_field(
            Tr("installer-keyboard-try").get(),
            &self.typed,
            Some(Message::Typed),
        )
        .width(Length::Fixed(ui::FIELD_WIDTH));
        column![iced::widget::scrollable(list).height(Length::Fill), field]
            .spacing(ui::ROW_GAP)
            .into()
    }

    fn disks(&self) -> Element<'_, Message> {
        if self.disks.is_empty() {
            return component::body(Tr("installer-disk-none").get()).into();
        }
        let mut list = column![].spacing(ui::ROW_GAP);
        for (index, disk) in self.disks.iter().enumerate() {
            let chosen = self
                .choices
                .disk
                .as_ref()
                .is_some_and(|d| d.path == disk.path);
            let detail = disk_detail(disk);
            let icon = if disk.removable {
                Icon::ExternalDrive
            } else {
                Icon::Drive
            };
            list = list.push(choice(
                icon,
                disk_name(disk),
                Some(detail),
                chosen,
                Message::Disk(index),
            ));
        }
        let mut page = column![list].spacing(ui::CONTENT_GAP);
        if let Some(disk) = &self.choices.disk {
            page = page.push(before_after(disk));
            page = page.push(component::description(
                Tr("installer-disk-beside-soon").get(),
            ));
        }
        page.into()
    }

    fn account(&self) -> Element<'_, Message> {
        let field = |label: &'static str, value: &str, on: fn(String) -> Message, secure: bool| {
            component::text_field(Tr(label).get(), value, Some(on))
                .secure(secure)
                .width(Length::Fixed(ui::FIELD_WIDTH))
        };
        column![
            field(
                "installer-account-full-name",
                &self.choices.full_name,
                Message::FullName,
                false
            ),
            field(
                "installer-account-user",
                &self.choices.user,
                Message::User,
                false
            ),
            field(
                "installer-account-password",
                &self.choices.password,
                Message::Password,
                true
            ),
            field(
                "installer-account-confirm",
                &self.choices.confirm,
                Message::Confirm,
                true
            ),
        ]
        .spacing(ui::ROW_GAP)
        .into()
    }

    fn summary(&self) -> Element<'_, Message> {
        let palette = color::palette();
        let disk = self.choices.disk.as_ref();
        let disk_line = disk.map(disk_name).unwrap_or_default();
        let erase = t!("installer-summary-erase", disk = disk_line.clone());
        let destructive = column![
            component::section_label(Tr("installer-summary-destructive").get()),
            row![
                component::icon(Icon::Trash, ui::CHOICE_ICON, palette.salmon_text),
                text(erase).color(palette.salmon_text),
            ]
            .spacing(ui::ROW_GAP)
            .align_y(Alignment::Center),
        ]
        .spacing(ui::TEXT_GAP);
        let language = Tr(match self.choices.language {
            Language::Fr => "installer-language-fr",
            Language::En => "installer-language-en",
        })
        .get();
        let keyboard = Tr(keyboard_key(&self.choices.keyboard)).get();
        let account = format!("{} ({})", self.choices.full_name.trim(), self.choices.user);
        let line = |label: &'static str, value: String| {
            row![
                text(Tr(label).get())
                    .color(palette.text_tertiary)
                    .width(Length::Fixed(ui::SUMMARY_LABEL_WIDTH)),
                text(value),
            ]
        };
        column![
            destructive,
            column![
                component::section_label(Tr("installer-summary-settings").get()),
                line("installer-summary-disk", disk_line),
                line("installer-summary-language", language.to_owned()),
                line("installer-summary-keyboard", keyboard.to_owned()),
                line("installer-summary-account", account),
            ]
            .spacing(ui::TEXT_GAP),
        ]
        .spacing(ui::CONTENT_GAP)
        .into()
    }

    fn installing(&self) -> Element<'_, Message> {
        let palette = color::palette();
        let step = self
            .progress
            .step
            .map(step_key)
            .map(|k| Tr(k).get())
            .unwrap_or_default();
        let mut page = column![
            component::progress_bar(self.progress.overall()),
            text(step).color(palette.text_secondary),
        ]
        .spacing(ui::ROW_GAP);
        if let Some(message) = &self.progress.failed {
            page = page.push(
                text(t!("installer-failed", message = message.clone())).color(palette.salmon_text),
            );
        }
        page.into()
    }

    fn buttons(&self) -> Element<'_, Message> {
        let back = self
            .page
            .back(self.online)
            .map(|_| component::secondary_button(Tr("installer-back").get(), Some(Message::Back)));
        let (label, message) = match self.page {
            Page::Summary => ("installer-install", Some(Message::Install)),
            Page::Installing => ("installer-continue", None),
            Page::Done => ("installer-restart", Some(Message::Restart)),
            Page::Network if !self.online => ("installer-skip", Some(Message::Next)),
            _ => ("installer-continue", Some(Message::Next)),
        };
        let forward = if self.page == Page::Summary {
            component::danger_button(Tr(label).get(), message)
        } else {
            component::primary_button(Tr(label).get(), message)
        };
        let left: Element<'_, Message> = match back {
            Some(back) => back.width(Length::Fixed(ui::BUTTON_WIDTH)).into(),
            None => Space::new().width(Length::Fixed(ui::BUTTON_WIDTH)).into(),
        };
        row![
            left,
            container(self.dots()).center_x(Length::Fill),
            forward.width(Length::Fixed(ui::BUTTON_WIDTH)),
        ]
        .align_y(Alignment::Center)
        .into()
    }

    fn dots(&self) -> Element<'_, Message> {
        let mut dots = row![].spacing(ui::DOT_GAP);
        for page in Page::ALL {
            let current = page == self.page;
            dots = dots.push(
                container(Space::new())
                    .width(ui::DOT)
                    .height(ui::DOT)
                    .style(move |_| {
                        let palette = color::palette();
                        let fill = if current {
                            palette.accent
                        } else {
                            palette.divider
                        };
                        container::Style {
                            background: Some(Background::Color(fill.into())),
                            border: Border::default().rounded(ui::DOT / 2.0),
                            ..container::Style::default()
                        }
                    }),
            );
        }
        dots.into()
    }
}

/// A card of a list of choices: green border and check once chosen.
fn choice<'a>(
    icon: Icon,
    label: impl text::IntoFragment<'a>,
    detail: Option<String>,
    chosen: bool,
    message: Message,
) -> Element<'a, Message> {
    let palette = color::palette();
    let mut texts = column![text(label)];
    if let Some(detail) = detail {
        texts = texts.push(
            text(detail)
                .size(typography::DESCRIPTION_SIZE)
                .color(palette.text_secondary),
        );
    }
    let mark: Element<'a, Message> = if chosen {
        component::icon(Icon::Check, ui::CHOICE_ICON, palette.accent).into()
    } else {
        Space::new().width(ui::CHOICE_ICON).into()
    };
    let content = row![
        component::icon(icon, ui::CHOICE_ICON, palette.blue_light),
        container(texts).width(Length::Fill),
        mark
    ]
    .spacing(ui::ROW_GAP)
    .align_y(Alignment::Center);
    button(content)
        .padding(ui::CHOICE_PADDING)
        .width(Length::Fill)
        .height(Length::Fixed(ui::CHOICE_HEIGHT))
        .on_press(message)
        .style(move |_, status| {
            let palette = color::palette();
            let fill = match (chosen, status) {
                (true, _) => palette.accent_soft,
                (false, button::Status::Hovered) => palette.hover,
                (false, button::Status::Pressed) => palette.pressed,
                _ => palette.card,
            };
            let edge = if chosen {
                palette.accent_border
            } else {
                palette.card_border
            };
            button::Style {
                background: Some(Background::Color(fill.into())),
                text_color: palette.text_primary.into(),
                border: Border::default()
                    .rounded(ui::CHOICE_RADIUS)
                    .width(1.0)
                    .color(edge),
                ..button::Style::default()
            }
        })
        .into()
}

/// The disk before and after: its partitions as they are, then EFI and SherlockOS alone.
fn before_after<'a>(disk: &Disk) -> Element<'a, Message> {
    let palette = color::palette();
    let segment = |share: f32, fill: color::Color, label: String| {
        let portion = (share * 1000.0).round().max(1.0) as u16;
        container(
            text(label)
                .size(ui::DISK_LABEL_SIZE)
                .color(palette.text_on_cream),
        )
        .center_y(Length::Fixed(ui::DISK_BAR_HEIGHT))
        .padding(Padding::default().left(ui::DISK_LABEL_PADDING))
        .width(Length::FillPortion(portion))
        .clip(true)
        .style(move |_| container::Style {
            background: Some(Background::Color(fill.into())),
            ..container::Style::default()
        })
    };
    let total = disk.bytes.max(1) as f32;
    let mut before = row![].spacing(ui::DISK_BAR_GAP);
    if disk.partitions.is_empty() {
        before = before.push(segment(
            1.0,
            palette.divider,
            Tr("installer-disk-blank").get().into(),
        ));
    }
    for part in &disk.partitions {
        let fill = match part.kind {
            Kind::Windows => palette.blue,
            Kind::Efi | Kind::WindowsSystem => palette.blue_dark,
            Kind::Linux => palette.amber,
            _ => palette.divider,
        };
        let name = part
            .label
            .clone()
            .or_else(|| part.fstype.clone())
            .unwrap_or_default();
        before = before.push(segment(part.bytes as f32 / total, fill, name));
    }
    let efi_share = (install_engine::steps::EFI_MIB * 1024 * 1024) as f32 / total;
    let after = row![
        segment(
            efi_share.max(0.02),
            palette.blue_dark,
            // Too narrow for its name.
            String::new()
        ),
        segment(1.0 - efi_share, palette.accent, "SherlockOS".into()),
    ]
    .spacing(ui::DISK_BAR_GAP);
    let bar = |label: &'static str, content: iced::widget::Row<'a, Message>| {
        column![
            component::section_label(Tr(label).get()),
            container(content).clip(true).style(|_| container::Style {
                border: Border::default().rounded(ui::DISK_BAR_RADIUS),
                ..container::Style::default()
            }),
        ]
        .spacing(ui::TEXT_GAP)
    };
    column![
        bar("installer-disk-before", before),
        bar("installer-disk-after", after)
    ]
    .spacing(ui::ROW_GAP)
    .into()
}

/// « SSD 1TB — 1 To », or the path for a disk without a model.
fn disk_name(disk: &Disk) -> String {
    let model = if disk.model.is_empty() {
        disk.path.display().to_string()
    } else {
        disk.model.clone()
    };
    format!("{model} · {}", texts::size(disk.bytes))
}

fn disk_detail(disk: &Disk) -> String {
    if disk.has_windows() {
        t!("installer-disk-windows")
    } else if disk.is_blank() {
        t!("installer-disk-blank")
    } else if disk.removable {
        t!("installer-disk-removable")
    } else {
        t!("installer-disk-partitions", count = disk.partitions.len())
    }
}

fn keyboard_key(id: &str) -> &'static str {
    match id {
        "us" => "installer-keyboard-us",
        "gb" => "installer-keyboard-gb",
        "de" => "installer-keyboard-de",
        "be" => "installer-keyboard-be",
        "ch-fr" => "installer-keyboard-ch-fr",
        "es" => "installer-keyboard-es",
        "it" => "installer-keyboard-it",
        _ => "installer-keyboard-fr",
    }
}

fn step_key(step: Step) -> &'static str {
    match step {
        Step::Check => "installer-step-check",
        Step::Partition => "installer-step-partition",
        Step::FormatEfi => "installer-step-format-efi",
        Step::WriteSystem => "installer-step-write-system",
        Step::Identity => "installer-step-identity",
        Step::Mount => "installer-step-mount",
        Step::Configure => "installer-step-configure",
        Step::Account => "installer-step-account",
        Step::Keyring => "installer-step-keyring",
        Step::Initramfs => "installer-step-initramfs",
        Step::Bootloader => "installer-step-bootloader",
        Step::Finish => "installer-step-finish",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_progress_grows_with_the_copy() {
        let mut progress = Progress {
            step: Some(Step::Check),
            index: 0,
            count: 12,
            ..Progress::default()
        };
        let start = progress.overall();
        progress.step = Some(Step::WriteSystem);
        progress.index = 3;
        progress.fraction = 0.5;
        let middle = progress.overall();
        progress.step = Some(Step::Finish);
        progress.index = 11;
        let end = progress.overall();
        assert!(
            start < middle && middle < end && end <= 1.0,
            "{start} {middle} {end}"
        );
    }
}
