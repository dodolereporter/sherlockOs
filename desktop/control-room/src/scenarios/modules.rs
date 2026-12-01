//! « Modules » (lot S-30e, ADR 0060) with fake `sherlockos-update`, `pacman` and `systemctl`
//! that log: the modules listed with their sizes; the plan of an addition, the system's update
//! told apart; the confirmation starting `sherlockos-module@add-gaming.service`, its progress and
//! its end read from the state; a removal pacman refuses (a package required by another); a
//! refusal of polkit. Captures: `modules-<size>-<theme>`, `modules-en-wide-light`,
//! `modules-plan-wide-dark`, `modules-progress-wide-dark`, `modules-required-wide-dark`.

use super::*;
use crate::modules::{self, Module, Msg, Outcome, PlanError, Size, Verb};

/// An executable script of the test.
fn script(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text).expect("script");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("executable");
}

/// The fakes in `bin`: `sherlockos-update module …` answers from `<bin>/answers/<args>` (its exit
/// status from `<args>.code`, its error from `<args>.err`); `pacman -Qq` lists `<bin>/installed`;
/// `systemctl` logs, answers `is-active` from `<bin>/active` and exits with `<bin>/systemctl.code`.
fn fakes(bin: &Path) -> modules::Paths {
    fs::create_dir_all(bin.join("answers")).expect("answers");
    let b = bin.display();
    script(
        &bin.join("sherlockos-update"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{b}/update.log'\nf='{b}/answers/'\"$(echo \"$*\" | tr ' ' '_')\"\n\
             [ -f \"$f.err\" ] && cat \"$f.err\" >&2\ncat \"$f\" 2>/dev/null\nexit \"$(cat \"$f.code\" 2>/dev/null || echo 0)\"\n"
        ),
    );
    script(
        &bin.join("pacman"),
        &format!("#!/bin/sh\ncat '{b}/installed'\n"),
    );
    script(
        &bin.join("systemctl"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >>'{b}/systemctl.log'\n\
             [ \"$1\" = is-active ] && {{ cat '{b}/active' 2>/dev/null || echo inactive; exit 0; }}\n\
             exit \"$(cat '{b}/systemctl.code' 2>/dev/null || echo 0)\"\n"
        ),
    );
    modules::Paths {
        update: bin.join("sherlockos-update").into_os_string(),
        state: bin.join("module"),
        pacman: bin.join("pacman").into_os_string(),
        systemctl: bin.join("systemctl").into_os_string(),
    }
}

fn answer(bin: &Path, args: &str, text: &str) {
    fs::write(bin.join("answers").join(args.replace(' ', "_")), text).expect("answer");
}

const MEGA: u64 = 1_000_000;

#[test]
fn the_modules_page_plans_adds_and_follows_a_module() {
    let (tmp, mut app) = bench("modules", Vec::new());
    let bin = tmp.0.join("bin");
    let paths = fakes(&bin);
    fs::write(
        bin.join("installed"),
        "linux\nmesa\nsherlockos-module-office\n",
    )
    .expect("installed");
    answer(
        &bin,
        "module list",
        "creation absent\ndevelopment absent\ngaming absent\noffice installed\n\
         office-wps absent option-of=office\n",
    );
    answer(
        &bin,
        "module plan remove office",
        &format!(
            "module=office\naction=remove\nremove sherlockos-module-office 1-1 {}\n\
             remove libreoffice-fresh 26.2.0-1 {}\nremove libreoffice-fresh-fr 26.2.0-1 {}\n",
            MEGA / 100,
            424 * MEGA,
            37 * MEGA
        ),
    );
    let gaming = format!(
        "module=gaming\naction=add\ninstall sherlockos-module-gaming 1-1 {}\n\
         install steam 1.0.0.85-1 {}\ninstall lib32-mesa 1:25.3.1-1 {}\n\
         install lib32-llvm-libs 1:21.1.6-1 {}\ninstall mesa 1:25.3.1-1 {}\n\
         keep ~/.local/share/Steam\n",
        MEGA / 100,
        5 * MEGA,
        14 * MEGA,
        41 * MEGA,
        12 * MEGA
    );
    answer(&bin, "module plan add gaming", &gaming);
    answer(
        &bin,
        "module plan add development",
        &format!(
            "module=development\naction=add\ninstall docker 1:29.1.0-1 {}\ninstall git 2.52.0-1 {}\n\
             start sherlockos-docker-group.service\nstart docker.service\n\
             keep /var/lib/docker\nkeep /var/lib/containerd\n",
            31 * MEGA,
            9 * MEGA
        ),
    );
    answer(
        &bin,
        "module plan add creation",
        &format!(
            "module=creation\naction=add\ninstall gimp 3.2.8-1 {}\ninstall krita 6.0.5-1 {}\n",
            151 * MEGA,
            198 * MEGA
        ),
    );
    app.modules.paths = paths;

    let task = app.update(Message::Go(Page::Modules));
    super::users::drain(&mut app, task);
    let survey = app.modules.survey.clone().expect("read");
    assert_eq!(app.modules.installed(Module::Office), Some(true));
    assert_eq!(
        survey.sizes.get(&Module::Office),
        Some(&Size::OnDisk(MEGA / 100 + 461 * MEGA))
    );
    // Only the module's own packages count: mesa is the system's update.
    assert_eq!(
        survey.sizes.get(&Module::Gaming),
        Some(&Size::Download(MEGA / 100 + 60 * MEGA))
    );
    assert_eq!(survey.sizes.get(&Module::OfficeWps), Some(&Size::Unknown));
    assert_eq!(
        crate::search::search("steam")[0].setting,
        Setting::Module(Module::Gaming)
    );
    assert_eq!(Setting::Module(Module::Gaming).page(), Page::Modules);

    for (which, theme_name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let _theme = in_theme(which);
        app.settle();
        for &(size, size_name) in &SIZES {
            capture(&app, &format!("modules-{size_name}-{theme_name}"), size);
        }
    }
    {
        use sherlock_ui::i18n::{Language, set_thread_language};
        let _theme = in_theme(Theme::Light);
        set_thread_language(Some(Language::English));
        capture(&app, "modules-en-wide-light", SIZES[0].0);
        set_thread_language(None);
    }

    // « Ajouter… » first shows the plan: the module's packages, the system's update, what stays.
    let task = app.update(Message::Modules(Msg::Ask(Verb::Add, Module::Gaming)));
    super::users::drain(&mut app, task);
    let plan = match app.modules.asked.as_ref().and_then(|a| a.plan.clone()) {
        Some(Ok(plan)) => plan,
        other => panic!("a plan: {other:?}"),
    };
    assert_eq!((plan.added.len(), plan.updated.len()), (4, 1));
    let messages: Vec<Message> = {
        let mut ui = simulator(&app, SIZES[0].0);
        ui.click(t::MODULE_CONFIRM_ADD.get()).expect("Ajouter");
        ui.into_messages().collect()
    };
    assert!(matches!(
        messages.as_slice(),
        [Message::Modules(Msg::Confirm)]
    ));
    {
        let _theme = in_theme(Theme::Dark);
        app.settle();
        capture(&app, "modules-plan-wide-dark", SIZES[0].0);
    }

    // Confirmed: the unit is started, the password asked by polkit; the run followed.
    let task = app.update(Message::Modules(Msg::Confirm));
    super::users::drain(&mut app, task);
    let asked = fs::read_to_string(bin.join("systemctl.log")).expect("systemctl ran");
    assert!(asked.contains("start --no-block sherlockos-module@add-gaming.service\n"));
    assert!(app.modules.busy());
    fs::write(
        bin.join("module"),
        "changed=2026-12-01T10:00:00Z\naction=add\nid=gaming\nresult=running\nstep=download\n",
    )
    .expect("state");
    fs::write(bin.join("active"), "activating\n").expect("active");
    let task = app.update(Message::Modules(Msg::Tick));
    super::users::drain(&mut app, task);
    let run = app.modules.run.clone().expect("a run");
    assert_eq!(run.outcome, Outcome::Running(Some(modules::Step::Download)));
    {
        let _theme = in_theme(Theme::Dark);
        app.settle();
        capture(&app, "modules-progress-wide-dark", SIZES[0].0);
    }
    // Over: the modules read again, the end said on its line.
    fs::write(
        bin.join("module"),
        "changed=2026-12-01T10:04:00Z\naction=add\nid=gaming\nresult=done\nrestart=no\nsnapshot=43\n",
    )
    .expect("state");
    fs::write(bin.join("active"), "inactive\n").expect("active");
    answer(
        &bin,
        "module list",
        "gaming installed\noffice installed\noffice-wps absent option-of=office\n",
    );
    let task = app.update(Message::Modules(Msg::Tick));
    super::users::drain(&mut app, task);
    assert!(!app.modules.busy());
    assert_eq!(app.modules.installed(Module::Gaming), Some(true));
    assert_eq!(app.modules.followed, Some(Module::Gaming));

    // A removal pacman refuses: the reason said, nothing to confirm.
    let args = "module plan remove office";
    answer(&bin, args, "");
    fs::write(
        bin.join("answers")
            .join(format!("{}.code", args.replace(' ', "_"))),
        "1",
    )
    .expect("code");
    fs::write(
        bin.join("answers").join(format!("{}.err", args.replace(' ', "_"))),
        "error: failed to prepare transaction (could not satisfy dependencies)\n\
         :: removing sherlockos-module-office breaks dependency 'sherlockos-module-office' required by sherlockos-desktop\n",
    )
    .expect("error");
    let task = app.update(Message::Modules(Msg::Ask(Verb::Remove, Module::Office)));
    super::users::drain(&mut app, task);
    let refused = app.modules.asked.as_ref().and_then(|a| a.plan.clone());
    assert!(matches!(refused, Some(Err(PlanError::Required { .. }))));
    {
        let mut ui = simulator(&app, SIZES[0].0);
        assert!(
            ui.find(t::MODULE_CONFIRM_REMOVE.get()).is_err(),
            "no confirmation"
        );
    }
    {
        let _theme = in_theme(Theme::Dark);
        app.settle();
        capture(&app, "modules-required-wide-dark", SIZES[0].0);
    }

    // polkit refuses the password: nothing under way, the refusal said on its line.
    let _ = app.update(Message::Modules(Msg::Cancel));
    answer(
        &bin,
        "module plan add development",
        &format!("install docker 1 {MEGA}\n"),
    );
    let task = app.update(Message::Modules(Msg::Ask(Verb::Add, Module::Development)));
    super::users::drain(&mut app, task);
    fs::write(bin.join("systemctl.code"), "1").expect("code");
    let task = app.update(Message::Modules(Msg::Confirm));
    super::users::drain(&mut app, task);
    assert!(!app.modules.busy());
    assert_eq!(app.modules.refused, Some(Module::Development));
}
