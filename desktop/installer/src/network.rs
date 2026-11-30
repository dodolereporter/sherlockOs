//! The network page: the link as NetworkManager says it, the Wi-Fi networks around with their
//! signal and a padlock when protected, the password of the one chosen (hidden, or shown),
//! a hidden network by its name, and what went wrong in plain words. Every call goes to
//! NetworkManager off the interface's thread (`system::network`, `system::join`).

use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Background, Border, Element, Length, Task};
use sherlock_ui::i18n::Tr;
use sherlock_ui::icon::{self, Icon, WifiMark};
use sherlock_ui::installer as ui;
use sherlock_ui::{color, component, typography};
use system_services::Problem;
use system_services::network::{MAX_SSID, Network, Outcome, Security, Wifi};

use crate::app::Message;
use crate::model::Link;
use crate::system::{self, NetState};

/// The shortest WPA password (IEEE 802.11i): a shorter one is refused before it is sent.
pub const WPA_MIN: usize = 8;
/// A new scan every this many reads.
const SCAN_EVERY: u32 = 5;

/// Why a network was not joined, as the page says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinProblem {
    WrongPassword,
    ShortPassword,
    /// WEP or 802.1X: Control Room joins them, not the installer.
    Enterprise,
    Refused,
    TimedOut,
    Failed,
}

impl JoinProblem {
    /// How a join ended, when it did not join.
    pub fn of(result: &Result<Outcome, Problem>) -> Option<JoinProblem> {
        match result {
            Ok(Outcome::Joined) => None,
            Ok(Outcome::WrongPassword) => Some(JoinProblem::WrongPassword),
            Ok(Outcome::TimedOut) => Some(JoinProblem::TimedOut),
            Ok(Outcome::Failed(_)) => Some(JoinProblem::Failed),
            Err(Problem::Refused(_)) => Some(JoinProblem::Refused),
            Err(_) => Some(JoinProblem::Failed),
        }
    }

    fn key(self) -> &'static str {
        match self {
            JoinProblem::WrongPassword => "installer-network-wrong-password",
            JoinProblem::ShortPassword => "installer-network-short-password",
            JoinProblem::Enterprise => "installer-network-enterprise-refused",
            JoinProblem::Refused => "installer-network-refused",
            JoinProblem::TimedOut => "installer-network-timed-out",
            JoinProblem::Failed => "installer-network-failed",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Net {
    Read(Result<NetState, Problem>),
    Tick,
    Pick(Network),
    Hidden,
    HiddenName(String),
    Password(String),
    Reveal,
    Join,
    Cancel,
    /// A join ended: the network of the list it was for, none for a hidden one.
    Joined(Option<Network>, Result<Outcome, Problem>),
    WifiOn,
    WifiSwitched(Result<(), Problem>),
}

fn net(change: Net) -> Message {
    Message::Net(change)
}

/// What the page knows and asks.
#[derive(Debug, Default)]
pub struct NetPage {
    pub link: Link,
    /// `None` until read the first time; `Some(None)`: NetworkManager does not answer.
    pub wifi: Option<Option<Wifi>>,
    /// The network whose password is asked.
    pub picked: Option<Network>,
    /// The name of a hidden network, while its form is open.
    pub hidden: Option<String>,
    pub password: String,
    pub reveal: bool,
    /// The network being joined: the buttons wait.
    pub joining: Option<String>,
    pub problem: Option<JoinProblem>,
    pub(crate) reads: u32,
}

fn read(scan: bool) -> Task<Message> {
    Task::perform(system::network(scan), |r| net(Net::Read(r)))
}

impl NetPage {
    /// The page arrives: a new scan, then a read every `system::NETWORK_READ_EVERY`.
    pub fn open(&mut self) -> Task<Message> {
        self.reads = 0;
        read(true)
    }

    /// The first read, at the start, to know whether a cable is there.
    pub fn first_read() -> Task<Message> {
        read(false)
    }

    fn device(&self) -> Option<String> {
        self.wifi.as_ref()?.as_ref()?.device.clone()
    }

    fn joined(&mut self, ssid: String, task: Task<Message>) -> Task<Message> {
        self.joining = Some(ssid);
        self.problem = None;
        task
    }

    pub fn update(&mut self, change: Net) -> Task<Message> {
        match change {
            Net::Read(Ok(state)) => {
                self.link = state.link;
                self.wifi = Some(Some(state.wifi));
            }
            Net::Read(Err(problem)) => {
                tracing::warn!(%problem, "network not read");
                self.link = Link::Offline;
                self.wifi = Some(None);
            }
            Net::Tick if self.joining.is_none() => {
                self.reads += 1;
                return read(self.reads.is_multiple_of(SCAN_EVERY));
            }
            Net::Tick => {}
            Net::Pick(network) => {
                self.hidden = None;
                self.problem = None;
                if network.active || self.joining.is_some() {
                    return Task::none();
                }
                if network.security == Security::Other {
                    self.picked = None;
                    self.problem = Some(JoinProblem::Enterprise);
                    return Task::none();
                }
                let Some(device) = self.device() else {
                    return Task::none();
                };
                // Open, or saved: joined at once; else its password is asked.
                if network.security == Security::Open || network.saved {
                    self.picked = None;
                    let again = network.clone();
                    let ssid = network.ssid.clone();
                    let task = Task::perform(system::join(device, network, None), move |r| {
                        net(Net::Joined(Some(again.clone()), r))
                    });
                    return self.joined(ssid, task);
                }
                self.password.clear();
                self.picked = Some(network);
            }
            Net::Hidden => {
                self.picked = None;
                self.problem = None;
                self.password.clear();
                self.hidden = Some(String::new());
            }
            Net::HiddenName(name) => {
                if let Some(hidden) = self.hidden.as_mut()
                    && name.len() <= MAX_SSID
                {
                    *hidden = name;
                }
            }
            Net::Password(password) => self.password = password,
            Net::Reveal => self.reveal = !self.reveal,
            Net::Cancel => {
                self.picked = None;
                self.hidden = None;
                self.problem = None;
                self.password.clear();
            }
            Net::Join => return self.join(),
            Net::Joined(network, result) => {
                self.joining = None;
                self.problem = JoinProblem::of(&result);
                if self.problem.is_none() {
                    self.picked = None;
                    self.hidden = None;
                    self.password.clear();
                } else if self.problem == Some(JoinProblem::WrongPassword)
                    && let Some(network) = network
                {
                    // A saved network whose password changed: the new one is asked.
                    self.picked = Some(network);
                }
                return read(false);
            }
            Net::WifiOn => {
                return Task::perform(system::enable_wifi(), |r| net(Net::WifiSwitched(r)));
            }
            Net::WifiSwitched(result) => {
                if let Err(problem) = result {
                    tracing::warn!(%problem, "Wi-Fi not switched on");
                    self.problem = Some(JoinProblem::Refused);
                }
                return read(true);
            }
        }
        Task::none()
    }

    /// « Se connecter »: the password checked, then the network joined.
    fn join(&mut self) -> Task<Message> {
        let Some(device) = self.device() else {
            return Task::none();
        };
        if self.joining.is_some() {
            return Task::none();
        }
        let password = self.password.clone();
        let short = !password.is_empty() && password.chars().count() < WPA_MIN;
        if let Some(network) = self.picked.clone() {
            if password.is_empty() {
                return Task::none();
            }
            if short {
                self.problem = Some(JoinProblem::ShortPassword);
                return Task::none();
            }
            let ssid = network.ssid.clone();
            let again = network.clone();
            let task = Task::perform(system::join(device, network, Some(password)), move |r| {
                net(Net::Joined(Some(again.clone()), r))
            });
            return self.joined(ssid, task);
        }
        let Some(name) = self.hidden.clone().filter(|n| !n.trim().is_empty()) else {
            return Task::none();
        };
        if short {
            self.problem = Some(JoinProblem::ShortPassword);
            return Task::none();
        }
        let task = Task::perform(system::join_hidden(device, name.clone(), password), |r| {
            net(Net::Joined(None, r))
        });
        self.joined(name, task)
    }

    /// The page's text under its title.
    pub fn intro(&self, required: bool) -> &'static str {
        Tr(match (self.link, required) {
            (Link::Wired, _) => "installer-network-wired",
            (Link::Wireless, _) => "installer-network-wireless",
            (Link::Offline, true) => "installer-network-text-required",
            (Link::Offline, false) => "installer-network-text",
        })
        .get()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let palette = color::palette();
        let note = |key: &'static str| -> Element<'_, Message> {
            text(Tr(key).get()).color(palette.text_secondary).into()
        };
        let searching = || -> Element<'_, Message> {
            row![
                component::spinner(ui::CHOICE_ICON),
                text(Tr("installer-network-searching").get()).color(palette.text_secondary),
            ]
            .spacing(ui::ROW_GAP)
            .align_y(Alignment::Center)
            .into()
        };
        let mut page = column![].spacing(ui::ROW_GAP);
        let wifi = match &self.wifi {
            None => return searching(),
            Some(None) => return note("installer-network-unavailable"),
            Some(Some(wifi)) => wifi,
        };
        if wifi.device.is_none() {
            return note("installer-network-no-wifi");
        }
        if wifi.hardware_off {
            return note("installer-network-hardware-off");
        }
        if !wifi.enabled {
            return column![
                note("installer-network-wifi-off"),
                component::primary_button(
                    Tr("installer-network-wifi-on").get(),
                    Some(net(Net::WifiOn))
                ),
            ]
            .spacing(ui::ROW_GAP)
            .into();
        }
        if wifi.networks.is_empty() {
            page = page.push(searching());
        }
        let mut list = column![].spacing(ui::ROW_GAP / 2.0);
        for network in &wifi.networks {
            list = list.push(self.network_card(network));
            if self.picked.as_ref().is_some_and(|p| p.ssid == network.ssid) {
                list = list.push(self.password_row(None));
            }
        }
        // Room for the focus ring inside the scroller, and its id for the focus to scroll it.
        let ring = sherlock_ui::metrics::FOCUS_RING_GAP + sherlock_ui::metrics::FOCUS_RING_WIDTH;
        let list = sherlock_ui::scroll::scroll(container(list).padding(ring)).id(crate::keys::LIST);
        page = page.push(container(list).max_height(ui::LIST_MAX_HEIGHT));
        match &self.hidden {
            Some(name) => page = page.push(self.password_row(Some(name))),
            None => {
                let open = self.joining.is_none().then(|| net(Net::Hidden));
                page = page.push(component::secondary_button(
                    Tr("installer-network-hidden").get(),
                    open,
                ));
            }
        }
        // With a form open, its problem is said in it, under its field.
        let form_open = self.picked.is_some() || self.hidden.is_some();
        if let (Some(problem), false) = (self.problem, form_open) {
            page = page.push(text(Tr(problem.key()).get()).color(palette.salmon_text));
        }
        page.into()
    }

    /// A network: its signal, its name and what it asks, a padlock when protected, the check
    /// once joined.
    fn network_card<'a>(&'a self, network: &'a Network) -> Element<'a, Message> {
        let palette = color::palette();
        let joining = self.joining.as_deref() == Some(network.ssid.as_str());
        let detail = Tr(match (network.active, joining, network.security) {
            (true, _, _) => "installer-network-connected",
            (_, true, _) => "installer-network-joining",
            (_, _, Security::Open) => "installer-network-open",
            (_, _, Security::Other) => "installer-network-enterprise",
            _ => "installer-network-protected",
        })
        .get();
        let signal = icon::wifi_svg(icon::wifi_level(network.strength), WifiMark::None);
        let mut line = row![
            component::live_icon_sized(vec![signal], ui::CHOICE_ICON, palette.blue_light),
            column![
                component::ellipsis(&network.ssid)
                    .size(ui::CHOICE_TITLE_SIZE)
                    .width(Length::Fill),
                text(detail)
                    .size(typography::DESCRIPTION_SIZE)
                    .color(palette.text_secondary),
            ]
            .width(Length::Fill),
        ]
        .spacing(ui::ROW_GAP)
        .align_y(Alignment::Center);
        if network.security != Security::Open {
            line = line.push(component::icon(
                Icon::Lock,
                ui::CHOICE_ICON,
                palette.text_secondary,
            ));
        }
        line = line.push(match (network.active, joining) {
            (true, _) => Element::from(component::icon(
                Icon::Check,
                ui::CHOICE_ICON,
                palette.accent,
            )),
            (_, true) => component::spinner(ui::CHOICE_ICON),
            _ => Space::new().width(ui::CHOICE_ICON).into(),
        });
        let chosen = network.active;
        let pick =
            (self.joining.is_none() && !network.active).then(|| net(Net::Pick(network.clone())));
        let card = button(container(line).center_y(Length::Fill))
            .padding(ui::CHOICE_PADDING)
            .width(Length::Fill)
            .height(Length::Fixed(ui::CHOICE_HEIGHT))
            .on_press_maybe(pick.clone())
            .style(move |_, status| crate::app::choice_style(chosen, status));
        // Tab reaches it, Enter or Space picks it, as the other choices.
        sherlock_ui::focus::Focusable::new(card, pick, ui::CHOICE_RADIUS).into()
    }

    /// The password of the network picked, or the name and password of a hidden one; its eye,
    /// « Annuler » and « Se connecter ».
    fn password_row<'a>(&'a self, hidden: Option<&'a String>) -> Element<'a, Message> {
        let busy = self.joining.is_some();
        let mut lines = column![].spacing(ui::ROW_GAP);
        if let Some(name) = hidden {
            lines = lines.push(
                component::text_field(
                    Tr("installer-network-hidden-name").get(),
                    name,
                    (!busy).then_some(|n| net(Net::HiddenName(n))),
                )
                .width(Length::Fixed(ui::FIELD_WIDTH)),
            );
        }
        let placeholder = Tr(match hidden {
            Some(_) => "installer-network-hidden-password",
            None => "installer-network-password",
        })
        .get();
        let field = component::text_field(
            placeholder,
            &self.password,
            (!busy).then_some(|p| net(Net::Password(p))),
        )
        .secure(!self.reveal)
        .on_submit(net(Net::Join))
        .width(Length::Fixed(ui::FIELD_WIDTH));
        let (eye, label) = match self.reveal {
            true => (Icon::EyeOff, "installer-network-hide"),
            false => (Icon::Eye, "installer-network-show"),
        };
        let ready = match hidden {
            Some(name) => !name.trim().is_empty(),
            None => !self.password.is_empty(),
        };
        lines = lines
            .push(
                row![
                    field,
                    component::icon_button(eye, Tr(label).get(), Some(net(Net::Reveal)))
                ]
                .spacing(ui::ROW_GAP / 2.0)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    component::secondary_button(
                        Tr("installer-network-cancel").get(),
                        (!busy).then(|| net(Net::Cancel))
                    ),
                    component::primary_button(
                        Tr("installer-network-join").get(),
                        (ready && !busy).then(|| net(Net::Join))
                    ),
                ]
                .spacing(ui::BUTTON_GAP),
            );
        if let Some(problem) = self.problem {
            let said = text(Tr(problem.key()).get()).color(color::palette().salmon_text);
            lines = lines.push(said);
        }
        container(lines)
            .width(Length::Fill)
            .padding(ui::CHOICE_PADDING)
            .style(|_| container::Style {
                background: Some(Background::Color(color::palette().card.into())),
                border: Border::default().rounded(ui::CHOICE_RADIUS),
                ..container::Style::default()
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_join_says_why_it_failed() {
        assert_eq!(JoinProblem::of(&Ok(Outcome::Joined)), None);
        assert_eq!(
            JoinProblem::of(&Ok(Outcome::WrongPassword)),
            Some(JoinProblem::WrongPassword)
        );
        assert_eq!(
            JoinProblem::of(&Ok(Outcome::TimedOut)),
            Some(JoinProblem::TimedOut)
        );
        assert_eq!(
            JoinProblem::of(&Err(Problem::Refused("polkit".into()))),
            Some(JoinProblem::Refused)
        );
        assert_eq!(
            JoinProblem::of(&Err(Problem::Absent("nm".into()))),
            Some(JoinProblem::Failed)
        );
    }
}
