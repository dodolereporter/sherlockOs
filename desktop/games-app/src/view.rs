//! What the Games interface draws, after the « Mode jeu » board: the header and its sections,
//! « Reprendre » with the last game played, the side panel « Pendant que tu joues », the grid of
//! covers; a game's page with its actions; the sheets over it (where to install, where to move,
//! which Proton, the confirmations); the screens without Steam or without an account.

use iced::widget::{Space, button, column, container, image, row, stack, text};
use iced::{Alignment, ContentFit, Element, Length};
use sherlock_ui::games::{self as look, text as t};
use sherlock_ui::typography;

use games::steam::{Game, Manifest, Status};

use crate::app::{App, Message, Screen, Section, Sheet, Target};

type Part<'a> = Element<'a, Message>;
/// A button's style chosen at run time.
type Style = Box<dyn Fn(&iced::Theme, button::Status) -> button::Style>;

fn label<'a>(words: impl text::IntoFragment<'a>, size: f32) -> text::Text<'a> {
    text(words).size(size)
}

fn title<'a>(words: impl text::IntoFragment<'a>, size: f32) -> text::Text<'a> {
    text(words).size(size).font(typography::TITLE)
}

impl App {
    pub fn view_window(&self, _id: iced::window::Id) -> Part<'_> {
        let page: Part<'_> = match self.screen {
            Screen::NoSteam => self.message_screen(t::NO_STEAM.get(), t::NO_STEAM_LINE.get(), None),
            Screen::SignIn => self.message_screen(
                t::SIGN_IN.get(),
                t::SIGN_IN_LINE.get(),
                Some((Target::SignIn, t::SIGN_IN_BUTTON.get())),
            ),
            Screen::Home(section) => self.home(section),
            Screen::Game(appid) => self.page(appid),
        };
        let body = column![self.header(), page, self.footer()]
            .spacing(look::GAP)
            .padding([look::GAP, look::MARGIN]);
        let screen = container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(look::screen);
        match (self.screen, self.sheet) {
            (Screen::Game(appid), Some(sheet)) => stack![
                screen,
                container(self.sheet(appid, sheet))
                    .center(Length::Fill)
                    .style(look::scrim)
            ]
            .into(),
            _ => screen.into(),
        }
    }

    fn header(&self) -> Part<'_> {
        let back = self.focusable(
            Target::Desktop,
            row![
                back_icon(),
                label(t::DESKTOP.get(), typography::SYSTEM_SIZE)
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            look::back(self.is_focused(&Target::Desktop)),
        );
        let mut left = row![back].spacing(20).align_y(Alignment::Center);
        if let Screen::Home(chosen) = self.screen {
            let tabs = Section::ALL.into_iter().map(|section| {
                let target = Target::Section(section);
                let focused = self.is_focused(&target);
                self.focusable(
                    target,
                    label(section.label().get(), typography::SYSTEM_SIZE).font(
                        if section == chosen {
                            typography::UI_SEMIBOLD
                        } else {
                            typography::UI
                        },
                    ),
                    look::tab(section == chosen, focused),
                )
            });
            left = left.push(row(tabs).spacing(4));
        }
        let pill = container(
            row![
                container(Space::new().width(look::DOT).height(look::DOT)).style(look::dot),
                label(t::ACTIVE.get(), typography::UI_SIZE).font(typography::UI_SEMIBOLD)
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([0.0, 14.0])
        .height(look::PILL_HEIGHT)
        .align_y(Alignment::Center)
        .style(look::pill);
        let clock = label(clock(), typography::SYSTEM_SIZE).font(typography::UI_SEMIBOLD);
        row![
            left,
            Space::new().width(Length::Fill),
            row![pill, clock].spacing(16).align_y(Alignment::Center)
        ]
        .height(look::HEADER_HEIGHT)
        .align_y(Alignment::Center)
        .into()
    }

    /// A part the controller can reach: a button whose style rings it when focused.
    fn focusable<'a>(
        &self,
        target: Target,
        content: impl Into<Part<'a>>,
        style: impl Fn(&iced::Theme, button::Status) -> button::Style + 'a,
    ) -> Part<'a> {
        button(
            container(content)
                .height(look::TAB_HEIGHT)
                .align_y(Alignment::Center),
        )
        .padding([0.0, look::TAB_PADDING])
        .on_press(Message::Activate(target))
        .style(style)
        .into()
    }

    fn home(&self, section: Section) -> Part<'_> {
        let mut parts = column![].spacing(look::GAP);
        if section != Section::Downloads {
            let hero = match self.hero() {
                Some(game) => self.hero_panel(game),
                None => self.empty_hero(),
            };
            parts = parts.push(
                row![hero, self.side_panel()]
                    .spacing(look::GAP)
                    .height(look::HERO_HEIGHT),
            );
        }
        let shown = self.shown(section);
        let heading = match section {
            Section::Downloads => t::DOWNLOADS,
            Section::Recent => t::RECENT,
            Section::Library => t::LIBRARY,
        };
        parts = parts.push(
            row![
                title(heading.get(), look::SECTION_TITLE_SIZE),
                Space::new().width(Length::Fill),
                label(t::LIBRARY_LINE.get(), typography::UI_SIZE)
            ]
            .align_y(Alignment::End),
        );
        if shown.is_empty() {
            let empty = if section == Section::Downloads {
                t::NO_DOWNLOAD
            } else {
                t::EMPTY
            };
            parts = parts.push(label(empty.get(), typography::SYSTEM_SIZE));
        } else {
            parts = parts.push(self.grid(&shown));
        }
        iced::widget::scrollable(parts).height(Length::Fill).into()
    }

    fn grid<'a>(&'a self, shown: &[&'a Game]) -> Part<'a> {
        let lines = shown.chunks(look::COLUMNS).map(|line| {
            let mut cells: Vec<Part<'a>> = line.iter().map(|game| self.cover(game)).collect();
            while cells.len() < look::COLUMNS {
                cells.push(Space::new().width(Length::Fill).into());
            }
            row(cells).spacing(look::GRID_GAP).into()
        });
        column(lines).spacing(look::GRID_GAP).into()
    }

    fn cover<'a>(&'a self, game: &'a Game) -> Part<'a> {
        let target = Target::Open(game.appid);
        let focused = self.is_focused(&target);
        let picture: Part<'a> = match self.covers.get(&game.appid) {
            Some(handle) => image(handle.clone())
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(look::COVER_HEIGHT)
                .border_radius(look::COVER_RADIUS)
                .into(),
            None => container(
                label(game.name.as_str(), typography::CARD_TITLE_SIZE).font(typography::TITLE),
            )
            .center(Length::Fill)
            .padding(12)
            .height(look::COVER_HEIGHT)
            .into(),
        };
        let tile = button(picture)
            .padding(0)
            .width(Length::Fill)
            .height(look::COVER_HEIGHT)
            .on_press(Message::Activate(target))
            .style(look::cover(focused));
        let state = self.state_line(game.appid);
        let mut under = column![
            row![
                sherlock_ui::component::ellipsis(game.name.as_str())
                    .font(typography::UI_SEMIBOLD)
                    .width(Length::Fill),
                label(state, typography::SMALL_SIZE)
            ]
            .spacing(6)
        ]
        .spacing(6);
        if let Some(fraction) = self.manifest(game.appid).and_then(fraction) {
            under = under.push(sherlock_ui::component::progress_bar(fraction));
        }
        column![tile, under].spacing(10).width(Length::Fill).into()
    }

    /// The short state under a cover: Proton or Natif when installed, else where it stands.
    fn state_line(&self, appid: u32) -> String {
        if self.queue.iter().any(|(id, _)| *id == appid) {
            return t::QUEUED.get().to_owned();
        }
        let Some(manifest) = self.manifest(appid) else {
            return t::NOT_INSTALLED.get().to_owned();
        };
        match manifest.status() {
            Status::Installed => self.runtime(manifest).get().to_owned(),
            Status::Downloading if self.paused => t::PAUSED.get().to_owned(),
            Status::Downloading => match fraction(manifest) {
                Some(f) => sherlock_ui::t!("games-percent", value = (f * 100.0).floor() as u32),
                None => t::QUEUED.get().to_owned(),
            },
            Status::Queued => t::QUEUED.get().to_owned(),
            Status::Paused => t::PAUSED.get().to_owned(),
            Status::Validating => t::VALIDATING.get().to_owned(),
            Status::Uninstalling => t::UNINSTALLING.get().to_owned(),
            Status::Damaged => t::DAMAGED.get().to_owned(),
        }
    }

    /// Proton or Natif: a game with a prefix runs on Proton.
    fn runtime(&self, manifest: &Manifest) -> sherlock_ui::i18n::Tr {
        let prefix = games::ops::prefix(&manifest.library, manifest.appid);
        if prefix.join("pfx").is_dir() {
            t::PROTON
        } else {
            t::NATIVE
        }
    }

    fn chips<'a>(&self, appid: u32) -> Part<'a> {
        let mut chips: Vec<&'static str> = Vec::new();
        if let Some(manifest) = self.manifest(appid) {
            chips.push(self.runtime(manifest).get());
        }
        if self.dedicated {
            chips.push(t::DEDICATED.get());
        }
        if self.controller {
            chips.push(t::CONTROLLER_READY.get());
        }
        row(chips.into_iter().map(|c| {
            container(label(c, look::CHIP_SIZE))
                .padding(look::CHIP_PADDING)
                .style(look::chip)
                .into()
        }))
        .spacing(8)
        .into()
    }

    fn backdrop<'a>(&self, appid: u32) -> Part<'a> {
        match self.heroes.get(&appid) {
            Some(handle) => image(handle.clone())
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill)
                .border_radius(look::PANEL_RADIUS)
                .into(),
            None => Space::new().width(Length::Fill).height(Length::Fill).into(),
        }
    }

    fn hero_panel<'a>(&'a self, game: &'a Game) -> Part<'a> {
        let play = Target::Play(game.appid);
        let options = Target::Open(game.appid);
        let buttons = row![
            button(label(t::PLAY.get(), look::PLAY_SIZE).font(typography::UI_SEMIBOLD))
                .height(look::PLAY_HEIGHT)
                .padding([14.0, 28.0])
                .on_press(Message::Activate(play.clone()))
                .style(look::play(self.is_focused(&play))),
            button(label(t::OPTIONS.get(), typography::SYSTEM_SIZE))
                .height(look::PLAY_HEIGHT)
                .padding([15.0, 22.0])
                .on_press(Message::Activate(options.clone()))
                .style(look::action(self.is_focused(&options))),
        ]
        .spacing(10);
        let words = column![
            label(t::RESUME.get(), typography::SECTION_LABEL_SIZE).font(typography::UI_SEMIBOLD),
            title(game.name.as_str(), look::HERO_TITLE_SIZE),
            self.chips(game.appid),
            buttons,
        ]
        .spacing(14)
        .max_width(480);
        let starting = self
            .starting
            .filter(|(id, _)| *id == game.appid)
            .map(|_| sherlock_ui::t!("games-starting", game = game.name.as_str()));
        let words = match starting {
            Some(line) => words.push(label(line, typography::UI_SIZE)),
            None => words,
        };
        container(stack![
            self.backdrop(game.appid),
            container(words)
                .padding(look::HERO_PADDING)
                .height(Length::Fill)
                .align_y(Alignment::End)
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(look::hero)
        .into()
    }

    fn empty_hero(&self) -> Part<'_> {
        container(
            column![
                label(t::START.get(), typography::SECTION_LABEL_SIZE).font(typography::UI_SEMIBOLD),
                title(t::LIBRARY.get(), look::HERO_TITLE_SIZE),
                label(t::LIBRARY_LINE.get(), typography::SYSTEM_SIZE),
            ]
            .spacing(14),
        )
        .padding(look::HERO_PADDING)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .style(look::hero)
        .into()
    }

    fn side_panel(&self) -> Part<'_> {
        let line = |name: &'static str, value: &'static str| {
            row![
                label(name, typography::SYSTEM_SIZE),
                Space::new().width(Length::Fill),
                label(value, typography::SYSTEM_SIZE).font(typography::UI_SEMIBOLD)
            ]
            .height(look::ROW_HEIGHT)
            .align_y(Alignment::Center)
        };
        let card = if self.dedicated {
            t::DEDICATED
        } else {
            t::INTEGRATED_ONLY
        };
        container(
            column![
                title(t::WHILE_PLAYING.get(), look::SECTION_TITLE_SIZE),
                line(t::NOTIFICATIONS.get(), t::MUTED.get()),
                line(t::CONTAINERS.get(), t::PAUSED_DURING.get()),
                line(t::GRAPHICS.get(), card.get()),
                Space::new().height(Length::Fill),
                container(label(t::SHERLOCK_HINT.get(), look::SHERLOCK_SIZE))
                    .padding([10.0, 14.0])
                    .style(look::sherlock),
            ]
            .spacing(4),
        )
        .padding(look::PANEL_PADDING)
        .width(look::SIDE_WIDTH)
        .height(Length::Fill)
        .style(look::panel)
        .into()
    }

    fn page(&self, appid: u32) -> Part<'_> {
        let Some(game) = self.game(appid) else {
            return Space::new().into();
        };
        let mut words = column![
            title(game.name.as_str(), look::HERO_TITLE_SIZE),
            self.chips(appid)
        ]
        .spacing(14)
        .max_width(look::PAGE_WIDTH);
        words = words.push(self.status_block(game));
        let targets = self.targets();
        for line in targets.iter().skip(1) {
            if line.is_empty() {
                continue;
            }
            words = words
                .push(row(line.iter().map(|target| self.action(game, target.clone()))).spacing(10));
        }
        if let Some(busy) = &self.busy {
            words = words.push(self.busy_line(busy));
        }
        if let Some(notice) = &self.notice {
            words = words.push(label(notice.as_str(), typography::SYSTEM_SIZE));
        }
        let back = Target::Back;
        let header = button(
            row![back_icon(), label(t::BACK.get(), typography::SYSTEM_SIZE)]
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .padding([12.0, 16.0])
        .on_press(Message::Activate(back.clone()))
        .style(look::back(self.is_focused(&back)));
        container(stack![
            self.backdrop(appid),
            container(column![header, Space::new().height(Length::Fill), words].spacing(14))
                .padding(look::HERO_PADDING)
                .height(Length::Fill)
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(look::hero)
        .into()
    }

    /// Where a game stands: its download with speed and time left, its size, the move under way.
    fn status_block<'a>(&self, game: &Game) -> Part<'a> {
        let mut block = column![label(self.state_line(game.appid), typography::SYSTEM_SIZE)]
            .spacing(8)
            .max_width(look::SHEET_WIDTH);
        if let Some(manifest) = self.manifest(game.appid) {
            if let Some((done, total)) = manifest.progress() {
                block = block.push(sherlock_ui::component::progress_bar(
                    done as f32 / total.max(1) as f32,
                ));
                let mut line = sherlock_ui::t!(
                    "games-progress",
                    done = look::bytes(done),
                    total = look::bytes(total)
                );
                if let Some((speed, Some(left))) = self.rate(game.appid)
                    && !self.paused
                {
                    line = format!(
                        "{line} · {}",
                        sherlock_ui::t!(
                            "games-speed",
                            speed = look::bytes(speed as u64),
                            left = look::duration(left)
                        )
                    );
                }
                block = block.push(label(line, typography::UI_SIZE));
                if self.paused {
                    block = block.push(label(t::PAUSE_ALL.get(), typography::UI_SIZE));
                }
            } else if manifest.size_on_disk > 0 {
                block = block.push(label(
                    look::bytes(manifest.size_on_disk),
                    typography::UI_SIZE,
                ));
            }
        } else if let Some(size) = game.size {
            block = block.push(label(
                sherlock_ui::t!("games-needs", size = look::bytes(size)),
                typography::UI_SIZE,
            ));
        }
        block.into()
    }

    fn busy_line<'a>(&self, busy: &crate::app::Busy) -> Part<'a> {
        let mut line = row![
            sherlock_ui::component::spinner(16.0),
            label(busy.label.clone(), typography::SYSTEM_SIZE)
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        if let Some((done, total)) = &busy.bytes {
            let done = done.load(std::sync::atomic::Ordering::Relaxed);
            line = line.push(label(
                sherlock_ui::t!(
                    "games-moving",
                    done = look::bytes(done),
                    total = look::bytes(*total)
                ),
                typography::UI_SIZE,
            ));
        }
        line.into()
    }

    fn action<'a>(&self, game: &Game, target: Target) -> Part<'a> {
        let focused = self.is_focused(&target);
        let (words, style): (String, Style) = match &target {
            Target::Play(_) => (t::PLAY.get().into(), Box::new(look::play(focused))),
            Target::Sheet(Sheet::Install) => {
                (t::INSTALL.get().into(), Box::new(look::play(focused)))
            }
            Target::Pause => (t::PAUSE.get().into(), Box::new(look::action(focused))),
            Target::Continue => (t::CONTINUE.get().into(), Box::new(look::play(focused))),
            Target::CancelDownload(_) => (t::CANCEL.get().into(), Box::new(look::danger(focused))),
            Target::Verify(_) => (t::VERIFY.get().into(), Box::new(look::action(focused))),
            Target::Sheet(Sheet::Move) => (t::MOVE.get().into(), Box::new(look::action(focused))),
            Target::Sheet(Sheet::Proton) => {
                (self.tool_name(game.appid), Box::new(look::action(focused)))
            }
            Target::Sheet(Sheet::Repair) => {
                (t::REPAIR.get().into(), Box::new(look::action(focused)))
            }
            Target::Sheet(Sheet::Uninstall) => {
                (t::UNINSTALL.get().into(), Box::new(look::danger(focused)))
            }
            _ => (String::new(), Box::new(look::action(focused))),
        };
        let busy = self.busy.is_some() && !matches!(target, Target::Play(_));
        button(label(words, typography::SYSTEM_SIZE).font(typography::UI_MEDIUM))
            .height(look::PLAY_HEIGHT)
            .padding([15.0, 22.0])
            .on_press_maybe((!busy).then_some(Message::Activate(target)))
            .style(style)
            .into()
    }

    /// « Proton : GE-Proton9-20 », the version chosen for the game, Steam's otherwise.
    fn tool_name(&self, appid: u32) -> String {
        let chosen = self
            .steam
            .as_ref()
            .and_then(|s| games::proton::chosen(&games::proton::config_file(s), appid));
        let shown = chosen
            .and_then(|name| {
                self.full
                    .tools
                    .iter()
                    .find(|t| t.name == name)
                    .map(|t| t.display.clone())
                    .or(Some(name))
            })
            .unwrap_or_else(|| t::PROTON_DEFAULT.get().to_owned());
        sherlock_ui::t!("games-proton-chosen", tool = shown)
    }

    fn sheet(&self, appid: u32, sheet: Sheet) -> Part<'_> {
        let name = self
            .game(appid)
            .map(|g| g.name.as_str())
            .unwrap_or_default();
        let (heading, line): (String, Option<String>) = match sheet {
            Sheet::Install => (
                sherlock_ui::t!("games-install-where", game = name),
                self.game(appid)
                    .and_then(|g| g.size)
                    .map(|size| sherlock_ui::t!("games-needs", size = look::bytes(size))),
            ),
            Sheet::Move => (sherlock_ui::t!("games-move-where", game = name), None),
            Sheet::Proton => (
                t::PROTON_CHOICE.get().to_owned(),
                Some(t::PROTON_LINE.get().to_owned()),
            ),
            Sheet::Repair => (
                t::REPAIR.get().to_owned(),
                Some(t::REPAIR_LINE.get().to_owned()),
            ),
            Sheet::Uninstall => (
                t::UNINSTALL.get().to_owned(),
                Some(t::UNINSTALL_LINE.get().to_owned()),
            ),
        };
        let mut parts = column![title(heading, look::SECTION_TITLE_SIZE)].spacing(12);
        if let Some(line) = line {
            parts = parts.push(label(line, typography::SYSTEM_SIZE));
        }
        let needed = match sheet {
            Sheet::Install => self.game(appid).and_then(|g| g.size),
            Sheet::Move => self.manifest(appid).map(|m| m.size_on_disk),
            _ => None,
        };
        for line in self.targets() {
            for target in line {
                parts = parts.push(self.sheet_choice(appid, target, needed));
            }
        }
        container(parts)
            .padding(look::SHEET_PADDING)
            .width(look::SHEET_WIDTH)
            .style(look::sheet)
            .into()
    }

    fn sheet_choice<'a>(&self, appid: u32, target: Target, needed: Option<u64>) -> Part<'a> {
        let focused = self.is_focused(&target);
        let content: Part<'a> = match &target {
            Target::Library(index) => {
                let Some(library) = self.full.libraries.get(*index) else {
                    return Space::new().into();
                };
                let path = library.path.display().to_string();
                let name = library.label.clone().unwrap_or(path.clone());
                let mut words =
                    column![label(name, typography::SYSTEM_SIZE).font(typography::UI_SEMIBOLD)];
                let mut room = true;
                if let Some(space) = library.space {
                    words = words.push(label(
                        sherlock_ui::t!(
                            "games-free",
                            free = look::bytes(space.free),
                            total = look::bytes(space.total)
                        ),
                        typography::UI_SIZE,
                    ));
                    if let Some(needed) = needed
                        && needed > space.free
                    {
                        room = false;
                        words = words.push(label(
                            sherlock_ui::t!(
                                "games-not-enough",
                                needed = look::bytes(needed),
                                free = look::bytes(space.free)
                            ),
                            typography::UI_SIZE,
                        ));
                    }
                    let used = 1.0 - space.free as f32 / space.total.max(1) as f32;
                    words = words.push(sherlock_ui::component::progress_bar(used));
                }
                let _ = appid;
                return button(words.spacing(6))
                    .padding(14)
                    .width(Length::Fill)
                    .on_press_maybe(room.then_some(Message::Activate(target.clone())))
                    .style(look::choice(false, focused))
                    .into();
            }
            Target::Tool(tool) => {
                let name = match tool {
                    None => t::PROTON_DEFAULT.get().to_owned(),
                    Some(name) => self
                        .full
                        .tools
                        .iter()
                        .find(|t| &t.name == name)
                        .map_or(name.clone(), |t| t.display.clone()),
                };
                label(name, typography::SYSTEM_SIZE).into()
            }
            Target::Confirm => label(
                match self.sheet {
                    Some(Sheet::Repair) => t::REPAIR_CONFIRM.get(),
                    _ => t::UNINSTALL_CONFIRM.get(),
                },
                typography::SYSTEM_SIZE,
            )
            .font(typography::UI_SEMIBOLD)
            .into(),
            Target::Back => label(t::CANCEL.get(), typography::SYSTEM_SIZE).into(),
            _ => Space::new().into(),
        };
        let style: Style = match target {
            Target::Confirm if self.sheet == Some(Sheet::Uninstall) => {
                Box::new(look::danger(focused))
            }
            Target::Confirm => Box::new(look::play(focused)),
            Target::Back => Box::new(look::action(focused)),
            _ => Box::new(look::choice(false, focused)),
        };
        button(content)
            .padding(14)
            .width(Length::Fill)
            .on_press(Message::Activate(target))
            .style(style)
            .into()
    }

    fn message_screen<'a>(
        &self,
        heading: &'a str,
        line: &'a str,
        action: Option<(Target, &'a str)>,
    ) -> Part<'a> {
        let mut parts = column![
            title(heading, typography::TITLE_SIZE),
            label(line, typography::SYSTEM_SIZE)
        ]
        .spacing(14)
        .max_width(look::SHEET_WIDTH)
        .align_x(Alignment::Center);
        if let Some((target, words)) = action {
            let focused = self.is_focused(&target);
            parts = parts.push(
                button(label(words, look::PLAY_SIZE).font(typography::UI_SEMIBOLD))
                    .height(look::PLAY_HEIGHT)
                    .padding([14.0, 28.0])
                    .on_press(Message::Activate(target))
                    .style(look::play(focused)),
            );
        }
        container(parts).center(Length::Fill).into()
    }

    /// What the controller's buttons do here.
    fn footer(&self) -> Part<'_> {
        let hint = |letter: &'static str, words: &'static str| {
            row![
                container(label(letter, typography::SMALL_SIZE).font(typography::UI_SEMIBOLD))
                    .center(look::BUTTON_GLYPH)
                    .style(look::glyph),
                label(words, look::HINT_SIZE)
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };
        let mut hints = row![
            hint(look::BUTTON_A, t::HINT_SELECT.get()),
            hint(look::BUTTON_B, t::HINT_BACK.get())
        ]
        .spacing(24);
        if let Screen::Home(_) = self.screen {
            hints = hints.push(hint(look::BUTTON_X, t::HINT_OPTIONS.get()));
        }
        let mut line = row![hints].align_y(Alignment::Center);
        if let (Screen::Home(_), Some(busy)) = (self.screen, &self.busy) {
            line = line.push(Space::new().width(Length::Fill));
            line = line.push(self.busy_line(busy));
        } else if let (Screen::Home(_), Some(notice)) = (self.screen, &self.notice) {
            line = line.push(Space::new().width(Length::Fill));
            line = line.push(label(notice.as_str(), typography::UI_SIZE));
        }
        line.into()
    }
}

fn back_icon<'a>() -> Part<'a> {
    sherlock_ui::component::icon(
        sherlock_ui::icon::Icon::Back,
        18.0,
        sherlock_ui::color::palette().text_primary,
    )
    .into()
}

/// The share of a download done.
fn fraction(manifest: &Manifest) -> Option<f32> {
    let (done, total) = manifest.progress()?;
    Some(done as f32 / total.max(1) as f32)
}

/// The time in the header, « 21:46 ».
fn clock() -> String {
    match appearance_config::local(appearance_config::epoch_now()) {
        Ok(tm) => format!("{:02}:{:02}", tm.tm_hour, tm.tm_min),
        Err(_) => String::new(),
    }
}
