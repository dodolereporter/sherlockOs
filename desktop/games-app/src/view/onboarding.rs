//! What the onboarding draws (lot J-34): over the desktop's discs, the steps' line, then the
//! welcome with Sherlock, « Tes comptes » and its cards, « Ta manette » and its buttons to try,
//! « Où installer tes jeux », « Prêt »; and the frame around a service's own sign-in window:
//! our title, what to do, the place the compositor centers the window on, our hints.

use iced::widget::{Space, button, column, container, pin, row, stack, text};
use iced::{Alignment, Element, Length, Padding};
use sherlock_ui::games::{self as look, text as t};
use sherlock_ui::icon::Icon;
use sherlock_ui::theme::palette;
use sherlock_ui::typography;

use super::{label, muted, title};
use crate::app::{App, Message, Target};
use crate::onboarding::{Choice, Onboarding, Presence, Service, Step};

type Part<'a> = Element<'a, Message>;

fn icon<'a>(glyph: Icon, size: f32, color: sherlock_ui::color::Color) -> Part<'a> {
    sherlock_ui::component::icon(glyph, size, color).into()
}

/// The generic icon of a service: never its maker's logo.
fn service_icon(service: Service) -> Icon {
    match service {
        Service::Steam => Icon::Gamepad,
        Service::Discord => Icon::Microphone,
        Service::Epic | Service::Ea => Icon::Package,
        Service::Gog => Icon::Optical,
        Service::BattleNet => Icon::Globe,
        Service::Ubisoft => Icon::Shield,
        Service::Minecraft => Icon::Cube,
    }
}

fn presence_words(presence: Presence) -> &'static str {
    match presence {
        Presence::Absent => t::ABSENT.get(),
        Presence::Installing => t::INSTALLING.get(),
        Presence::SignedOut => t::SIGNED_OUT.get(),
        Presence::Installed => t::INSTALLED_APP.get(),
        Presence::Open => t::OPEN.get(),
        Presence::SignedIn => t::SIGNED_IN.get(),
    }
}

impl App {
    /// The onboarding, or a service's frame, across the screen.
    pub(super) fn onboarding_view(&self) -> Part<'_> {
        let entered = self.motion.entered();
        let rise = (1.0 - entered) * look::SCREEN_RISE;
        let (top, page, hints): (Part<'_>, Part<'_>, Part<'_>) =
            match (&self.connecting, &self.onboarding) {
                (Some((service, _)), _) => (
                    self.connect_heading(*service),
                    self.connect_frame(*service),
                    self.connect_hints(*service),
                ),
                (None, Some(onboarding)) => (
                    self.steps_line(onboarding),
                    self.step_page(onboarding),
                    self.onboarding_hints(onboarding),
                ),
                (None, None) => return Space::new().into(),
            };
        let body = column![
            container(top)
                .center_x(Length::Fill)
                .height(look::HEADER_HEIGHT),
            container(page).center(Length::Fill),
            container(hints)
                .height(look::FOOTER_HEIGHT)
                .align_y(Alignment::Center),
        ]
        .spacing(look::GAP)
        .padding(Padding {
            top: look::TOP + rise,
            bottom: look::TOP,
            left: look::MARGIN,
            right: look::MARGIN,
        });
        let mut layers = stack![
            container(Space::new().width(Length::Fill).height(Length::Fill)).style(look::screen),
            self.discs(),
            body,
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        if entered < 1.0 {
            layers = layers.push(
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .style(look::veil(1.0 - entered)),
            );
        }
        layers.into()
    }

    /// The desktop's large discs, behind everything.
    fn discs(&self) -> Part<'_> {
        let size = self.logical();
        let mut layers = stack![].width(Length::Fill).height(Length::Fill);
        for (i, (share, x, y)) in look::DISCS.into_iter().enumerate() {
            let d = size.height * share;
            layers = layers.push(
                pin(container(Space::new().width(d).height(d)).style(look::disc(i, d)))
                    .x(size.width * x - d / 2.0)
                    .y(size.height * y - d / 2.0)
                    .width(Length::Fill)
                    .height(Length::Fill),
            );
        }
        container(layers).clip(true).into()
    }

    /// « Comptes — Manette — Emplacement — Prêt », the current step in cream.
    fn steps_line(&self, onboarding: &Onboarding) -> Part<'_> {
        if onboarding.step == Step::Welcome {
            return Space::new().into();
        }
        let names = [
            (Step::Accounts, t::STEP_ACCOUNTS),
            (Step::Controller, t::STEP_CONTROLLER),
            (Step::Library, t::STEP_LIBRARY),
            (Step::Ready, t::STEP_READY),
        ];
        let now = onboarding.step.index();
        let mut line = row![].spacing(look::TIGHT + 2.0).align_y(Alignment::Center);
        for (n, (step, name)) in names.into_iter().enumerate() {
            let (done, current) = (step.index() < now, step.index() == now);
            if n > 0 {
                line = line.push(
                    container(Space::new().width(look::STEP_LINE).height(2.0))
                        .style(look::step_line(step.index() <= now)),
                );
            }
            let mark: Part<'_> = if done {
                icon(
                    Icon::Check,
                    look::QUICK_ICON - 4.0,
                    palette_now().text_on_accent,
                )
            } else {
                label((n + 1).to_string(), typography::SMALL_SIZE)
                    .font(typography::UI_SEMIBOLD)
                    .into()
            };
            let words = label(name.get(), look::META_SIZE).font(if current {
                typography::UI_SEMIBOLD
            } else {
                typography::UI
            });
            line = line.push(
                row![
                    container(mark)
                        .center(look::STEP_MARK)
                        .style(look::step_mark(done, current)),
                    if current {
                        words
                    } else {
                        words.style(|theme| text::Style {
                            color: Some(palette(theme).text_secondary.into()),
                        })
                    }
                ]
                .spacing(look::TIGHT)
                .align_y(Alignment::Center),
            );
        }
        line.into()
    }

    fn step_page(&self, onboarding: &Onboarding) -> Part<'_> {
        let content: Part<'_> = match onboarding.step {
            Step::Welcome => return self.welcome(),
            Step::Accounts => self.accounts_page(onboarding),
            Step::Controller => self.controller_page(onboarding),
            Step::Library => self.library_page(onboarding),
            Step::Ready => self.ready_page(),
        };
        container(
            column![content, self.choices(onboarding)]
                .spacing(look::GAP)
                .width(look::ONBOARD_WIDTH),
        )
        .center_y(Length::Fill)
        .into()
    }

    /// A step's title and its line.
    fn heading<'a>(&self, words: String, line: &'a str) -> Part<'a> {
        column![
            title(words, typography::TITLE_SIZE),
            muted(line, look::BODY_SIZE)
        ]
        .spacing(look::TIGHT)
        .into()
    }

    /// Sherlock, his sentence, « Commencer » and « Plus tard ».
    fn welcome(&self) -> Part<'_> {
        let tile = sherlock_ui::app_icon::AppIcon::Sherlock.at(look::SHERLOCK_TILE, 2.0);
        let sherlock = iced::widget::svg(iced::widget::svg::Handle::from_memory(tile.as_bytes()))
            .width(look::SHERLOCK_TILE)
            .height(look::SHERLOCK_TILE);
        let bubble =
            container(label(t::WELCOME_LINE.get(), look::PLAY_SIZE).align_x(Alignment::Center))
                .padding([look::SMALL_GAP, look::PANEL_PADDING + 4.0])
                .max_width(look::ONBOARD_WIDTH)
                .style(look::sherlock);
        let start = Target::Onboard(Choice::Next);
        let later = Target::Onboard(Choice::Later);
        let buttons = row![
            self.big(start.clone(), t::WELCOME_START.get(), true),
            self.big(later, t::LATER.get(), false),
        ]
        .spacing(look::SMALL_GAP);
        container(
            column![
                sherlock,
                title(t::WELCOME_TITLE.get(), look::WELCOME_TITLE_SIZE),
                bubble,
                Space::new().height(look::TIGHT),
                buttons,
            ]
            .spacing(look::GAP - 4.0)
            .align_x(Alignment::Center),
        )
        .center(Length::Fill)
        .into()
    }

    /// A big button: the green one, or the dark one.
    fn big<'a>(&self, target: Target, words: &'a str, main: bool) -> Part<'a> {
        let focused = self.is_focused(&target);
        let button = button(label(words, look::PLAY_SIZE).font(typography::UI_SEMIBOLD))
            .height(look::PLAY_HEIGHT)
            .padding(look::PLAY_PADDING)
            .on_press(Message::Activate(target));
        if main {
            button.style(look::play(focused)).into()
        } else {
            button.style(look::action(focused)).into()
        }
    }

    /// « Continuer » and « Plus tard », or « Aller à la bibliothèque » on the last step.
    fn choices(&self, onboarding: &Onboarding) -> Part<'_> {
        let next = Target::Onboard(Choice::Next);
        let mut line = row![].spacing(look::SMALL_GAP);
        if onboarding.step == Step::Ready {
            line = line.push(self.big(next, t::TO_LIBRARY.get(), true));
        } else {
            line = line
                .push(self.big(next, t::NEXT.get(), true))
                .push(self.big(Target::Onboard(Choice::Later), t::LATER.get(), false));
        }
        line.into()
    }

    /// « Tes comptes »: Steam's and Discord's cards, then the services to come.
    fn accounts_page(&self, onboarding: &Onboarding) -> Part<'_> {
        let heading = if onboarding.again {
            t::ACCOUNTS_AGAIN
        } else {
            t::ACCOUNTS
        };
        let cards =
            row(Service::NOW.into_iter().map(|s| self.service_card(s))).spacing(look::SMALL_GAP);
        let soon = Service::SOON.chunks(look::SOON_COLUMNS).map(|line| {
            row(line.iter().map(|s| {
                container(
                    row![
                        icon(
                            service_icon(*s),
                            look::QUICK_ICON,
                            palette_now().text_tertiary
                        ),
                        muted(s.name(), look::BODY_SIZE),
                    ]
                    .spacing(look::TIGHT + 2.0)
                    .align_y(Alignment::Center),
                )
                .padding([0.0, look::PANEL_PADDING])
                .height(look::SOON_HEIGHT)
                .width(Length::Fill)
                .align_y(Alignment::Center)
                .style(look::soon)
                .into()
            }))
            .spacing(look::SMALL_GAP)
            .into()
        });
        column![
            self.heading(heading.get().to_owned(), t::ACCOUNTS_LINE.get()),
            cards,
            column![
                row![
                    super::overline(t::SOON.get()),
                    Space::new().width(Length::Fill),
                    muted(t::SOON_LINE.get(), look::META_SIZE)
                ]
                .align_y(Alignment::Center),
                column(soon).spacing(look::SMALL_GAP)
            ]
            .spacing(look::TIGHT + 4.0),
        ]
        .spacing(look::GAP)
        .into()
    }

    /// A service's card: its icon, its name, its state, its action.
    fn service_card(&self, service: Service) -> Part<'_> {
        let presence = self.presence(service).unwrap_or(Presence::SignedOut);
        let p = palette_now();
        let state = row![
            container(Space::new().width(look::DOT).height(look::DOT))
                .style(look::presence(presence.fine())),
            muted(presence_words(presence), look::META_SIZE),
        ]
        .spacing(look::TIGHT)
        .align_y(Alignment::Center);
        let words = column![
            label(service.name(), look::PLAY_SIZE).font(typography::UI_SEMIBOLD),
            state
        ]
        .spacing(4)
        .width(Length::Fill);
        let action: Part<'_> = if crate::app::steps::actionable(service, presence) {
            let target = Target::Connect(service);
            let focused = self.is_focused(&target);
            let words = match presence {
                Presence::Absent => t::INSTALL.get(),
                Presence::Open => t::SHOW.get(),
                _ => t::SIGN_IN_BUTTON.get(),
            };
            let content: Part<'_> = if presence == Presence::Installing {
                sherlock_ui::component::spinner(look::QUICK_ICON)
            } else {
                label(words, look::BODY_SIZE)
                    .font(typography::UI_SEMIBOLD)
                    .into()
            };
            let main = matches!(presence, Presence::SignedOut | Presence::Installed);
            let button = button(content)
                .padding(look::ACTION_PADDING)
                .on_press(Message::Activate(target));
            if main {
                button.style(look::play(focused)).into()
            } else {
                button.style(look::action(focused)).into()
            }
        } else {
            icon(Icon::Check, look::SERVICE_ICON, p.accent)
        };
        container(
            row![
                container(icon(
                    service_icon(service),
                    look::SERVICE_ICON,
                    p.text_primary
                ))
                .center(look::SERVICE_BADGE)
                .style(look::service_badge),
                words,
                action,
            ]
            .spacing(look::SMALL_GAP + 2.0)
            .align_y(Alignment::Center),
        )
        .padding([0.0, look::PANEL_PADDING])
        .height(look::SERVICE_HEIGHT)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .style(look::service(self.glow(service)))
        .into()
    }

    /// « Ta manette »: the controller found, its vibration, its buttons lit as they are tried.
    fn controller_page(&self, onboarding: &Onboarding) -> Part<'_> {
        let p = palette_now();
        let heading = self.heading(
            t::CONTROLLER_TITLE.get().to_owned(),
            if self.controllers.is_empty() {
                t::CONTROLLER_MISSING.get()
            } else {
                t::CONTROLLER_LINE.get()
            },
        );
        let Some(pad) = self.controllers.first() else {
            return column![
                heading,
                container(icon(Icon::Gamepad, look::EMPTY_ICON * 1.5, p.text_tertiary))
                    .center_x(Length::Fill)
                    .padding(look::GAP)
            ]
            .spacing(look::GAP)
            .into();
        };
        let kind = match pad.kind {
            crate::pad::Kind::Xbox => t::KIND_XBOX,
            crate::pad::Kind::PlayStation => t::KIND_PLAYSTATION,
            crate::pad::Kind::Nintendo => t::KIND_NINTENDO,
        };
        let mut about = column![
            label(pad.name.clone(), look::BODY_SIZE).font(typography::UI_SEMIBOLD),
            muted(kind.get(), look::META_SIZE)
        ]
        .spacing(4)
        .width(Length::Fill);
        if let Some(percent) = pad.battery {
            about = about.push(muted(
                sherlock_ui::t!("games-battery", percent = percent),
                look::META_SIZE,
            ));
        }
        let mut card = row![
            icon(Icon::Gamepad, look::CONTROLLER_ICON, p.text_primary),
            about
        ]
        .spacing(look::PANEL_PADDING)
        .align_y(Alignment::Center);
        if pad.rumble {
            let target = Target::Rumble(pad.device.clone());
            let focused = self.is_focused(&target);
            card = card.push(
                button(label(t::RUMBLE_TEST.get(), look::BODY_SIZE).font(typography::UI_MEDIUM))
                    .padding(look::ACTION_PADDING)
                    .on_press(Message::Activate(target))
                    .style(look::action(focused)),
            );
        }
        use look::Button::*;
        let tried = row([South, East, West, North, Shoulders, Start].map(|b| {
            let lit = onboarding.tried.contains(&b);
            self.try_mark(b, lit)
        }))
        .spacing(look::SMALL_GAP + 4.0)
        .align_y(Alignment::Center);
        column![
            heading,
            container(card)
                .padding(look::PANEL_PADDING)
                .width(Length::Fill)
                .style(look::panel),
            container(tried)
                .center_x(Length::Fill)
                .padding([look::SMALL_GAP, 0.0]),
        ]
        .spacing(look::GAP)
        .into()
    }

    /// A button of the controller used last, large, lit once tried.
    fn try_mark<'a>(&self, button: look::Button, lit: bool) -> Part<'a> {
        let face = look::face(super::family(self.kind), button);
        let p = palette_now();
        let ink = if lit {
            p.text_on_accent
        } else {
            p.text_primary
        };
        let inner: Part<'a> = match (face, look::shape_svg(face)) {
            (_, Some(drawing)) => {
                iced::widget::svg(iced::widget::svg::Handle::from_memory(drawing.as_bytes()))
                    .width(look::TRY_GLYPH / 2.0)
                    .height(look::TRY_GLYPH / 2.0)
                    .style(move |_, _| iced::widget::svg::Style {
                        color: Some(ink.into()),
                    })
                    .into()
            }
            (look::Face::Letters(letters), None) => label(letters, look::PLAY_SIZE)
                .font(typography::UI_SEMIBOLD)
                .into(),
            _ => Space::new().into(),
        };
        container(inner)
            .center_y(look::TRY_GLYPH)
            .center_x(Length::Shrink)
            .padding([0.0, look::SMALL_GAP + 6.0])
            .style(look::tried(lit))
            .into()
    }

    /// « Où installer tes jeux »: Steam's libraries, their free space, the one chosen.
    fn library_page(&self, onboarding: &Onboarding) -> Part<'_> {
        let heading = self.heading(
            t::LIBRARY_TITLE.get().to_owned(),
            if self.full.libraries.is_empty() {
                t::LIBRARY_NONE.get()
            } else {
                t::LIBRARY_LINE_ONBOARD.get()
            },
        );
        let chosen = onboarding
            .library
            .as_ref()
            .or(self.full.libraries.first().map(|l| &l.path));
        let places = self.full.libraries.iter().enumerate().map(|(i, library)| {
            let target = Target::Place(i);
            let focused = self.is_focused(&target);
            let path = library.path.display().to_string();
            let mut name = row![
                icon(Icon::Drive, look::QUICK_ICON, palette_now().text_primary),
                label(library.label.clone().unwrap_or(path), look::BODY_SIZE)
                    .font(typography::UI_SEMIBOLD),
                Space::new().width(Length::Fill),
            ]
            .spacing(look::TIGHT + 2.0)
            .align_y(Alignment::Center);
            let is_chosen = chosen == Some(&library.path);
            if is_chosen {
                name = name.push(
                    container(
                        label(t::DEFAULT.get(), look::CHIP_SIZE).font(typography::UI_SEMIBOLD),
                    )
                    .padding(look::CHIP_PADDING)
                    .style(look::pill),
                );
            }
            let mut words = column![name].spacing(6);
            if let Some(space) = library.space {
                words = words
                    .push(muted(
                        sherlock_ui::t!(
                            "games-free",
                            free = look::bytes(space.free),
                            total = look::bytes(space.total)
                        ),
                        look::META_SIZE,
                    ))
                    .push(sherlock_ui::component::progress_bar(
                        1.0 - space.free as f32 / space.total.max(1) as f32,
                    ));
            }
            button(words)
                .padding(look::PANEL_PADDING)
                .width(Length::Fill)
                .on_press(Message::Activate(target))
                .style(look::place(is_chosen, focused))
                .into()
        });
        column![heading, column(places).spacing(look::TIGHT)]
            .spacing(look::GAP)
            .into()
    }

    /// « Prêt à jouer »: what was checked, each with its mark.
    fn ready_page(&self) -> Part<'_> {
        let steam = self.presence(Service::Steam) == Some(Presence::SignedIn);
        let mut checks: Vec<(bool, String)> = vec![
            (
                steam,
                if steam {
                    t::CHECK_STEAM
                } else {
                    t::CHECK_NO_STEAM
                }
                .get()
                .to_owned(),
            ),
            (
                !self.controllers.is_empty(),
                if self.controllers.is_empty() {
                    t::CHECK_NO_CONTROLLER
                } else {
                    t::CHECK_CONTROLLER
                }
                .get()
                .to_owned(),
            ),
        ];
        checks.push(match (self.cards.1, self.dedicated) {
            (Some(card), true) => (true, sherlock_ui::t!("games-check-card", card = card)),
            (Some(_), false) => (false, t::CHECK_DRIVER.get().to_owned()),
            (None, _) => (true, t::CHECK_INTEGRATED.get().to_owned()),
        });
        let chosen = self
            .saved
            .library
            .as_ref()
            .and_then(|c| self.full.libraries.iter().find(|l| &l.path == c))
            .or(self.full.libraries.first());
        checks.push(match chosen.and_then(|l| l.space) {
            Some(space) => (
                space.free >= look::LOW_SPACE,
                sherlock_ui::t!("games-check-space", free = look::bytes(space.free)),
            ),
            None => (false, t::CHECK_NO_LIBRARY.get().to_owned()),
        });
        let p = palette_now();
        let lines = checks.into_iter().enumerate().map(|(i, (fine, words))| {
            let mark = if fine {
                icon(Icon::Check, look::QUICK_ICON, p.accent)
            } else {
                icon(Icon::Warning, look::QUICK_ICON, p.amber)
            };
            let line = container(
                row![mark, label(words, look::BODY_SIZE)]
                    .spacing(look::SMALL_GAP)
                    .align_y(Alignment::Center),
            )
            .height(look::ROW_HEIGHT)
            .align_y(Alignment::Center);
            if i == 0 {
                line.into()
            } else {
                column![
                    container(Space::new().width(Length::Fill).height(1.0)).style(look::divider),
                    line
                ]
                .into()
            }
        });
        column![
            self.heading(t::READY.get().to_owned(), t::READY_LINE.get()),
            container(column(lines))
                .padding([look::TIGHT, look::PANEL_PADDING])
                .width(Length::Fill)
                .style(look::panel),
        ]
        .spacing(look::GAP)
        .into()
    }

    /// The hints of the onboarding: A chooses, B goes back; « Ta manette » says its buttons light.
    fn onboarding_hints(&self, onboarding: &Onboarding) -> Part<'_> {
        let back = if onboarding.step == Step::Welcome
            || (onboarding.again && onboarding.step == Step::Accounts)
        {
            t::HINT_LATER
        } else {
            t::HINT_BACK
        };
        let mut hints = row![
            self.hint(look::Button::South, t::HINT_SELECT.get()),
            self.hint(look::Button::East, back.get()),
        ]
        .spacing(look::GAP);
        hints = hints.align_y(Alignment::Center);
        if let Some(notice) = &self.notice {
            hints = hints
                .push(Space::new().width(Length::Fill))
                .push(muted(notice.as_str(), look::META_SIZE));
        }
        hints.into()
    }

    fn hint<'a>(&self, button: look::Button, words: &'a str) -> Part<'a> {
        row![self.mark(button), muted(words, look::HINT_SIZE)]
            .spacing(look::TIGHT)
            .align_y(Alignment::Center)
            .into()
    }

    /// Our title over a service's own window, and what to do in it.
    fn connect_heading(&self, service: Service) -> Part<'_> {
        let line = match service {
            Service::Discord => t::CONNECT_DISCORD_LINE,
            _ => t::CONNECT_STEAM_LINE,
        };
        column![
            title(
                sherlock_ui::t!("games-connect-title", service = service.name()),
                look::SECTION_TITLE_SIZE + 4.0
            ),
            muted(line.get(), look::BODY_SIZE),
        ]
        .spacing(4)
        .align_x(Alignment::Center)
        .into()
    }

    /// The place the compositor centers the service's window on: until it maps, a spinner;
    /// under it, that the password stays with the service.
    fn connect_frame(&self, service: Service) -> Part<'_> {
        let (w, h) = look::CONNECT_SLOT;
        let waiting = column![
            sherlock_ui::component::spinner(look::EMPTY_ICON / 1.5),
            muted(
                sherlock_ui::t!("games-connect-waiting", service = service.name()),
                look::BODY_SIZE
            ),
        ]
        .spacing(look::SMALL_GAP)
        .align_x(Alignment::Center);
        let private = row![
            icon(
                Icon::Lock,
                look::QUICK_ICON - 2.0,
                palette_now().text_secondary
            ),
            muted(
                sherlock_ui::t!("games-connect-private", service = service.name()),
                look::META_SIZE
            ),
        ]
        .spacing(look::TIGHT)
        .align_y(Alignment::Center);
        column![
            container(waiting).center_x(w).center_y(h).style(look::slot),
            private,
        ]
        .spacing(look::SMALL_GAP)
        .align_x(Alignment::Center)
        .into()
    }

    /// B cancels Steam's sign-in; Discord's window stays the user's, A or B end the frame.
    fn connect_hints(&self, service: Service) -> Part<'_> {
        let focused = self.focused();
        let (target, words) = match service {
            Service::Steam => (Target::Back, t::CANCEL.get()),
            _ => (Target::ConnectDone, t::CONNECT_DONE.get()),
        };
        let end = button(label(words, look::BODY_SIZE).font(typography::UI_SEMIBOLD))
            .padding([4.0, look::TAB_PADDING])
            .on_press(Message::Activate(target.clone()))
            .style(look::action(focused.as_ref() == Some(&target)));
        row![
            self.hint(look::Button::East, words),
            Space::new().width(Length::Fill),
            end,
        ]
        .spacing(look::GAP)
        .align_y(Alignment::Center)
        .into()
    }
}

/// The palette of the theme shown.
fn palette_now() -> &'static sherlock_ui::color::Palette {
    sherlock_ui::color::palette()
}
