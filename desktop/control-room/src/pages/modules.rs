//! The « Modules » page (lot S-30e, ADR 0060): each module with what it brings, whether it is
//! installed and what it weighs; « Ajouter… » or « Retirer… » shows what would change first (the
//! packages added or removed, the system's update made with it, the services, the data that
//! stays), then the confirmation asks the administrator's password; the run's progress, its end
//! and its failure said on the module's line (`modules.rs`).

use iced::widget::{Row, column, container, space};
use iced::{Element, Length};
use sherlock_ui::component as ui;
use sherlock_ui::control_room::{self as cr, texts as t};
use sherlock_ui::texts::size;
use sherlock_ui::{color, metrics, typography};

use super::updates::listed;
use crate::app::{App, Message};
use crate::modules::{Failure, Module, Msg, Outcome, Plan, PlanError, Run, Size, Step, Verb};
use crate::search::Setting;
use crate::view::busy_line;

/// What a step of an addition is called.
fn step_name(step: Step) -> &'static str {
    match step {
        Step::Check => t::MODULE_STEP_CHECK.get(),
        Step::Download => t::MODULE_STEP_DOWNLOAD.get(),
        Step::Install | Step::Remove => t::MODULE_STEP_INSTALL.get(),
        Step::Flatpak => t::MODULE_STEP_FLATHUB.get(),
    }
}

/// A run under way: what it says, and the share done. An option's addition first adds its module
/// when it is missing (`parent_absent`).
pub(crate) fn progress(run: &Run, parent_absent: bool) -> (String, u8) {
    let Outcome::Running(step) = run.outcome else {
        return (String::new(), 100);
    };
    if run.verb == Verb::Remove {
        return (t::MODULE_REMOVING.get().to_owned(), 50);
    }
    let steps: &[Step] = match (run.module.parent().is_some(), parent_absent) {
        (false, _) => &[Step::Check, Step::Download, Step::Install],
        (true, true) => &[Step::Check, Step::Download, Step::Install, Step::Flatpak],
        (true, false) => &[Step::Flatpak],
    };
    let step = step.unwrap_or(steps[0]);
    let number = steps.iter().position(|s| *s == step).map_or(1, |at| at + 1);
    let share = u8::try_from(number * 100 / (steps.len() + 1)).unwrap_or(100);
    (
        t::module_adding(number, steps.len(), step_name(step)),
        share,
    )
}

/// How a run ended, in a sentence.
pub(crate) fn ended(run: &Run) -> String {
    match run.outcome {
        Outcome::Running(_) => String::new(),
        Outcome::Done => match run.verb {
            Verb::Remove => t::MODULE_REMOVED.get().to_owned(),
            Verb::Add if run.restart => t::MODULE_RESTART.get().to_owned(),
            Verb::Add if run.module == Module::Development => t::MODULE_RELOGIN.get().to_owned(),
            Verb::Add => t::MODULE_ADDED.get().to_owned(),
        },
        Outcome::Failed(failure) => failed(failure, run.verb, run.module),
    }
}

fn failed(failure: Failure, verb: Verb, module: Module) -> String {
    match failure {
        Failure::Held => t::MODULE_FAILED_HELD.get().to_owned(),
        Failure::NoRelease => t::MODULE_FAILED_NO_RELEASE.get().to_owned(),
        Failure::Download => t::MODULE_FAILED_DOWNLOAD.get().to_owned(),
        Failure::Snapshot => t::MODULE_FAILED_SNAPSHOT.get().to_owned(),
        Failure::Pacman(Some(number)) => t::module_failed_pacman(number),
        Failure::Flathub => t::MODULE_FAILED_FLATHUB.get().to_owned(),
        Failure::Pacman(None) | Failure::Other => {
            t::module_failed(&crate::modules::unit(verb, module))
        }
    }
}

/// What a plan changes, one sentence per line; the packages listed under their count.
pub(crate) fn plan_lines(module: Module, verb: Verb, plan: &Plan) -> Vec<String> {
    if plan.nothing {
        return vec![t::MODULE_PLAN_NOTHING.get().to_owned()];
    }
    let mut lines = Vec::new();
    let names = |packages: &[crate::modules::Package]| {
        let names: Vec<String> = packages.iter().map(|p| p.name.clone()).collect();
        names
    };
    match verb {
        Verb::Add => {
            if let Some(parent) = module.parent().filter(|_| !plan.added.is_empty()) {
                lines.push(t::module_plan_parent(parent.name().get()));
            }
            if !plan.added.is_empty() {
                let weight: u64 = plan.added.iter().map(|p| p.size).sum();
                let summary = t::module_plan_add(plan.added.len(), &size(weight));
                let listed = listed(summary, names(&plan.added).into_iter());
                lines.push(listed);
            }
            if !plan.updated.is_empty() {
                lines.push(t::module_plan_updates(plan.updated.len()));
            }
            lines.extend(plan.flatpak.iter().map(|app| t::module_plan_flathub(app)));
            if !plan.started.is_empty() {
                lines.push(t::module_plan_start(&plan.started.join(", ")));
            }
        }
        Verb::Remove => {
            if !plan.stopped.is_empty() {
                lines.push(t::module_plan_stop(&plan.stopped.join(", ")));
            }
            lines.extend(plan.flatpak.iter().map(|app| t::module_plan_flathub(app)));
            if !plan.removed.is_empty() {
                let summary = t::module_plan_remove(plan.removed.len(), &size(plan.freed()));
                lines.push(listed(summary, names(&plan.removed).into_iter()));
            }
            if !plan.kept.is_empty() {
                lines.push(t::module_plan_kept(&plan.kept.join(", ")));
            }
        }
    }
    lines.push(t::MODULE_PLAN_PASSWORD.get().to_owned());
    lines
}

impl App {
    pub(crate) fn modules_page(&self, width: f32) -> Vec<Element<'_, Message>> {
        let view = &self.modules;
        let note = |text: &'static str| -> Vec<Element<'_, Message>> {
            let note = container(ui::description(text)).padding([metrics::GAP_ICON, 0.0]);
            vec![self.card(None, vec![note.into()])]
        };
        let Some(survey) = &view.survey else {
            return note(t::MODULES_LOADING.get());
        };
        let Some(modules) = &survey.modules else {
            return note(t::MODULES_UNAVAILABLE.get());
        };
        let intro = container(ui::description(t::MODULES_INTRO.get()))
            .padding([metrics::GAP_ICON, 0.0])
            .into();
        let mut rows = Vec::new();
        for &(module, installed) in modules {
            let weight = survey.sizes.get(&module).copied().unwrap_or(Size::Unknown);
            rows.push(self.module_row(width, module, installed, weight));
        }
        vec![self.card(None, vec![intro]), self.card(None, rows)]
    }

    /// A module: its name, what it brings and its state on the left, « Ajouter… » or
    /// « Retirer… » on the right; under it, the plan asked or the run under way.
    fn module_row(
        &self,
        width: f32,
        module: Module,
        installed: bool,
        weight: Size,
    ) -> Element<'_, Message> {
        let view = &self.modules;
        let run = view.run.as_ref().filter(|r| r.module == module);
        let running = run.filter(|r| r.running());
        let asked = view.asked.as_ref().filter(|a| a.module == module);
        let state = if let Some(run) = running {
            progress(run, view.installed(Module::Office) == Some(false)).0
        } else if view.started.as_ref().is_some_and(|s| s.module == module) {
            t::MODULE_PLANNING.get().to_owned()
        } else if view.refused == Some(module) {
            t::MODULE_REFUSED.get().to_owned()
        } else if let Some((verb, _)) = view.lost.filter(|(_, m)| *m == module) {
            failed(Failure::Other, verb, module)
        } else if let Some(run) = run.filter(|_| view.followed == Some(module)) {
            ended(run)
        } else {
            match (installed, weight) {
                _ if module.parent().is_some() && !installed => String::new(),
                (true, Size::OnDisk(bytes)) => t::module_on_disk(&size(bytes)),
                (true, _) => t::MODULE_INSTALLED.get().to_owned(),
                (false, Size::Download(bytes)) => t::module_download(&size(bytes)),
                (false, _) => t::MODULE_SIZE_UNKNOWN.get().to_owned(),
            }
        };
        let help: Vec<&str> = [module.about().get(), state.as_str()]
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect();
        let help = help.join("\n");
        let free = !view.busy();
        let restart = run.is_some_and(|r| r.restart && r.outcome == Outcome::Done)
            && view.followed == Some(module);
        let control: Element<'_, Message> = match (asked.is_some(), installed) {
            _ if restart => {
                ui::primary_button(t::RESTART_NOW.get(), Some(Message::Modules(Msg::Restart)))
                    .into()
            }
            (true, _) => space().into(),
            (false, true) => ui::secondary_button(
                t::MODULE_REMOVE.get(),
                free.then_some(Message::Modules(Msg::Ask(Verb::Remove, module))),
            )
            .into(),
            // Green is for the confirmation, under the plan.
            (false, false) => ui::secondary_button(
                t::MODULE_ADD.get(),
                free.then_some(Message::Modules(Msg::Ask(Verb::Add, module))),
            )
            .into(),
        };
        // Their texts make tall rows: a little air above and below each, as the updates' lists.
        let row = self.row(Setting::Module(module), width, help, control, false);
        let mut line = column![container(row).padding([cr::LIST_ROW_PADDING, 0.0])];
        if let Some(run) = running {
            let share = progress(run, view.installed(Module::Office) == Some(false)).1;
            let bar = ui::progress_bar(f32::from(share) / 100.0);
            line = line.push(container(bar).padding([metrics::GAP_ICON, 0.0]));
        }
        if let Some(asked) = asked {
            line = line.push(self.module_plan(width, asked.verb, module, asked.plan.as_ref()));
        }
        line.into()
    }

    /// What adding or removing `module` changes, with « Annuler » and the confirmation; why it
    /// cannot be done when it cannot.
    fn module_plan(
        &self,
        width: f32,
        verb: Verb,
        module: Module,
        plan: Option<&Result<Plan, PlanError>>,
    ) -> Element<'_, Message> {
        let p = color::palette();
        let (lines, confirm) = match plan {
            None => (vec![t::MODULE_PLANNING.get().to_owned()], false),
            Some(Ok(plan)) => (plan_lines(module, verb, plan), !plan.nothing),
            Some(Err(PlanError::NoCheck)) => (vec![t::MODULE_NO_CHECK.get().to_owned()], false),
            Some(Err(PlanError::Required { package, by })) => {
                (vec![t::module_required(package, by)], false)
            }
            Some(Err(PlanError::Databases)) => {
                (vec![t::module_plan_stale(module.name().get())], false)
            }
            Some(Err(PlanError::Failed)) => {
                (vec![t::module_plan_failed(module.name().get())], false)
            }
        };
        let refused = matches!(plan, Some(Err(PlanError::Required { .. })));
        let text: Element<'_, Message> = match plan {
            None => busy_line(t::MODULE_PLANNING),
            _ => ui::body(lines.join("\n"))
                .size(typography::SMALL_SIZE)
                .color(match refused {
                    true => p.salmon,
                    false => p.text_secondary,
                })
                .into(),
        };
        let mut buttons: Row<'_, Message> = Row::new().spacing(metrics::GAP_INLINE);
        buttons = buttons.push(ui::secondary_button(
            t::CANCEL.get(),
            Some(Message::Modules(Msg::Cancel)),
        ));
        if confirm {
            let press = Some(Message::Modules(Msg::Confirm));
            buttons = buttons.push(match verb {
                Verb::Add => ui::primary_button(t::MODULE_CONFIRM_ADD.get(), press),
                Verb::Remove => ui::danger_button(t::MODULE_CONFIRM_REMOVE.get(), press),
            });
        }
        let block = column![text, buttons]
            .spacing(metrics::GAP_ICON)
            .width(Length::Fill);
        // Under the module's name, a little in from the card's edge when there is room.
        let indent = match width < cr::STACK_WIDTH {
            true => 0.0,
            false => metrics::GAP_ROW,
        };
        container(block)
            .padding(iced::Padding {
                top: cr::LIST_ROW_PADDING,
                bottom: metrics::GAP_ICON,
                left: indent,
                right: 0.0,
            })
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::{Package, parse_run};

    #[test]
    fn a_run_says_its_step_and_its_end() {
        let run = |text: &str| parse_run(text).expect("a run");
        let adding = run("changed=a\naction=add\nid=gaming\nresult=running\nstep=download\n");
        let (said, share) = progress(&adding, false);
        assert_eq!(said, t::module_adding(2, 3, t::MODULE_STEP_DOWNLOAD.get()));
        assert_eq!(share, 50);
        let wps = run("changed=a\naction=add\nid=office-wps\nresult=running\nstep=flatpak\n");
        assert_eq!(
            progress(&wps, true).0,
            t::module_adding(4, 4, t::MODULE_STEP_FLATHUB.get())
        );
        assert_eq!(
            progress(&wps, false).0,
            t::module_adding(1, 1, t::MODULE_STEP_FLATHUB.get())
        );
        let development = run("changed=b\naction=add\nid=development\nresult=done\n");
        assert_eq!(ended(&development), t::MODULE_RELOGIN.get());
        let restart = run("changed=b\naction=add\nid=gaming\nresult=done\nrestart=yes\n");
        assert_eq!(ended(&restart), t::MODULE_RESTART.get());
        let removed = run("changed=b\naction=remove\nid=gaming\nresult=done\n");
        assert_eq!(ended(&removed), t::MODULE_REMOVED.get());
        let stopped = run("changed=c\naction=remove\nid=creation\nresult=failed\nreason=stopped\n");
        assert_eq!(
            ended(&stopped),
            t::module_failed("sherlockos-module@remove-creation.service")
        );
    }

    #[test]
    fn a_plan_that_cannot_be_made_says_what_to_do() {
        let stale = t::module_plan_stale(Module::Gaming.name().get());
        assert!(stale.contains(Module::Gaming.name().get()));
        assert!(stale.contains("la liste des paquets n'est pas à jour"));
        assert!(stale.contains("Vérifie ta connexion"));
        assert!(t::module_plan_failed("Jeux").contains("Jeux"));
    }

    #[test]
    fn a_plan_says_what_comes_what_goes_and_what_stays() {
        let package = |name: &str, size: u64| Package {
            name: name.to_owned(),
            version: String::from("1.0-1"),
            size,
        };
        let plan = Plan {
            added: vec![package("docker", 2_000_000), package("git", 1_000_000)],
            updated: vec![package("linux", 150_000_000)],
            started: vec![String::from("docker.service")],
            ..Plan::default()
        };
        let lines = plan_lines(Module::Development, Verb::Add, &plan);
        assert_eq!(
            lines,
            [
                format!("{}\ndocker\ngit", t::module_plan_add(2, &size(3_000_000))),
                t::module_plan_updates(1),
                t::module_plan_start("docker.service"),
                t::MODULE_PLAN_PASSWORD.get().to_owned(),
            ]
        );
        let wps = Plan {
            added: vec![package("libreoffice-fresh", 1)],
            flatpak: vec![String::from("com.wps.Office")],
            ..Plan::default()
        };
        let lines = plan_lines(Module::OfficeWps, Verb::Add, &wps);
        assert_eq!(lines[0], t::module_plan_parent(Module::Office.name().get()));
        let removal = Plan {
            removed: vec![package("steam", 5_000_000)],
            kept: vec![String::from("~/.local/share/Steam")],
            ..Plan::default()
        };
        let lines = plan_lines(Module::Gaming, Verb::Remove, &removal);
        assert_eq!(lines[1], t::module_plan_kept("~/.local/share/Steam"));
        let nothing = Plan {
            nothing: true,
            ..Plan::default()
        };
        assert_eq!(
            plan_lines(Module::Gaming, Verb::Add, &nothing),
            [t::MODULE_PLAN_NOTHING.get()]
        );
    }
}
