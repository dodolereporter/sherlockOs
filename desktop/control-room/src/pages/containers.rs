//! The « Conteneurs » page (lot D-26s): Docker's service and its version, the containers with
//! their image, Compose project and state, « Démarrer » and « Arrêter » for each, the room
//! Docker takes on the disk, and its documentation. Docker missing is a state of its own, said
//! with what brings it: the Development module (ADR 0060).

use iced::widget::{column, container, row};
use iced::{Alignment, Element, Length};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::texts as t;
use sherlock_ui::theme::Tone;
use sherlock_ui::{color, ellipsis::ellipsis, metrics, typography};

use crate::app::{App, Message};
use crate::containers::{Container, Engine, Msg, State};
use crate::search::Setting;
use crate::view::{busy_line, error_line};

fn docker(message: Msg) -> Message {
    Message::Containers(message)
}

impl App {
    pub(crate) fn containers_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let state = &self.containers;
        let Some(engine) = &state.read else {
            let note =
                container(ui::description(t::DOCKER_LOADING)).padding([metrics::GAP_ICON, 0.0]);
            return vec![self.card(None, vec![note.into()])];
        };
        let (label, tone, help) = match engine {
            Engine::Running { version, .. } => (
                t::DOCKER_STATE_RUNNING,
                Tone::Success,
                t::docker_running(version),
            ),
            Engine::Absent => (
                t::DOCKER_STATE_ABSENT,
                Tone::Neutral,
                t::DOCKER_ABSENT.get().to_owned(),
            ),
            Engine::Stopped => (
                t::DOCKER_STATE_STOPPED,
                Tone::Warning,
                t::DOCKER_STOPPED.get().to_owned(),
            ),
            Engine::Denied => (
                t::DOCKER_STATE_DENIED,
                Tone::Warning,
                t::DOCKER_DENIED.get().to_owned(),
            ),
        };
        let mut control = row![ui::badge(label.get(), tone, false)]
            .spacing(metrics::GAP_ICON)
            .align_y(Alignment::Center);
        if *engine == Engine::Stopped {
            control = control.push(match state.starting {
                true => busy_line(t::WORKING),
                false => {
                    ui::secondary_button(t::START.get(), Some(docker(Msg::StartService))).into()
                }
            });
        }
        let mut service = self.row(Setting::DockerService, width, help, control.into(), false);
        if state.start_refused && *engine == Engine::Stopped {
            service = column![service, error_line(t::DOCKER_START_REFUSED)].into();
        }
        let docs = ui::secondary_button(
            t::OPEN.get(),
            self.browser_on(crate::containers::DOCS)
                .map(|_| Message::OpenDockerDocs),
        );
        let docs = self.row(
            Setting::DockerDocs,
            width,
            t::DOCKER_DOCS_HELP.get(),
            docs.into(),
            false,
        );
        let Engine::Running { containers, .. } = engine else {
            return vec![self.card(None, vec![service, docs])];
        };

        let count = ui::body(containers.len().to_string());
        let mut lines = vec![self.row(
            Setting::Containers,
            width,
            t::CONTAINER_LIST_HELP.get(),
            count.into(),
            false,
        )];
        if containers.is_empty() {
            lines.push(ui::description(t::NO_CONTAINER).into());
        }
        lines.extend(containers.iter().map(|c| self.container_line(c)));

        let (help, total) = match state.disk {
            Some(disk) => {
                let size = sherlock_ui::texts::size;
                let help = t::docker_disk_help(
                    &size(disk.images),
                    &size(disk.containers),
                    &size(disk.volumes),
                    &size(disk.cache),
                );
                let total = disk.images + disk.containers + disk.volumes + disk.cache;
                (help, size(total))
            }
            None => (t::DOCKER_DISK_LOADING.get().to_owned(), String::new()),
        };
        let disk = self.row(
            Setting::DockerDisk,
            width,
            help,
            ui::body(total).into(),
            false,
        );
        vec![
            self.card(None, vec![service]),
            self.card(None, lines),
            self.card(None, vec![disk, docs]),
        ]
    }

    /// A container: its name, its image, project and state under it (or Docker's refusal),
    /// « Arrêter » or « Démarrer ».
    fn container_line<'a>(&'a self, c: &'a Container) -> Element<'a, Message> {
        let state = &self.containers;
        let p = color::palette();
        let what = match c.state {
            State::Running => t::CONTAINER_RUNNING,
            State::Paused => t::CONTAINER_PAUSED,
            State::Restarting => t::CONTAINER_RESTARTING,
            State::Exited => t::CONTAINER_EXITED,
            State::Created => t::CONTAINER_CREATED,
            State::Other => t::CONTAINER_OTHER,
        };
        let failed = state.failed.as_deref() == Some(c.id.as_str());
        let mut parts = vec![c.image.as_str()];
        parts.extend(c.project.as_deref());
        parts.push(match failed {
            true => t::CONTAINER_FAILED.get(),
            false => what.get(),
        });
        let line = ellipsis(parts.join(" · "))
            .size(typography::SMALL_SIZE)
            .color(if failed { p.salmon } else { p.text_secondary });
        let texts = column![ellipsis(c.name.as_str()).font(typography::UI_MEDIUM), line];
        let action = match c.state.running() {
            true => t::STOP,
            false => t::START,
        };
        let press = state
            .busy
            .is_none()
            .then(|| docker(Msg::Toggle(c.id.clone())));
        let control: Element<'_, Message> = if state.busy.as_deref() == Some(c.id.as_str()) {
            busy_line(t::WORKING)
        } else {
            ui::secondary_button(action.get(), press).into()
        };
        row![container(texts).width(Length::Fill), control]
            .spacing(metrics::GAP_ROW)
            .align_y(Alignment::Center)
            .padding([metrics::GAP_ICON, 0.0])
            .into()
    }
}
