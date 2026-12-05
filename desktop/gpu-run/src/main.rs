//! `sherlockos-gpu-run <program> [arguments]`: starts a program on the machine's dedicated
//! graphics card, like Arch's `prime-run` (ADR 0062, `docs/hardware.md`). The card and its
//! environment come from `sherlock_ui::gpu`, read from `/sys/class/drm`. Without a dedicated
//! card the program starts unchanged. The program replaces this one (`exec`).

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode};

/// What the shell's renderer choice sets (ADR 0018) and a program on the dedicated card must
/// not inherit: the Vulkan loader would see only the driver of the chip that drives the screen.
const SHELL_ONLY: [&str; 6] = [
    "VK_DRIVER_FILES",
    "VK_ICD_FILENAMES",
    "WGPU_BACKEND",
    "WGPU_POWER_PREF",
    "ICED_BACKEND",
    "vk_wsi_force_bgra8_unorm_first",
];

/// The command to run: `args` is the program and its arguments. With a dedicated card,
/// `offload` is set and the shell's restrictions are removed.
fn command(
    args: &[OsString],
    offload: Option<Vec<(&'static str, &'static str)>>,
) -> Option<Command> {
    let (program, rest) = args.split_first()?;
    let mut command = Command::new(program);
    command.args(rest);
    if let Some(offload) = offload {
        for name in SHELL_ONLY {
            command.env_remove(name);
        }
        command.envs(offload);
    }
    Some(command)
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(mut command) = command(&args, sherlock_ui::gpu::dedicated()) else {
        // A usage error: the program to start is missing.
        let _ = std::io::Write::write_all(
            &mut std::io::stderr(),
            b"usage: sherlockos-gpu-run <program> [arguments]\n",
        );
        return ExitCode::from(2);
    };
    // `exec` only returns when the program cannot be started.
    let error = command.exec();
    let message = format!("sherlockos-gpu-run: cannot start {:?}: {error}\n", args[0]);
    let _ = std::io::Write::write_all(&mut std::io::stderr(), message.as_bytes());
    ExitCode::from(if error.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn no_program_is_a_usage_error() {
        assert!(command(&[], Some(vec![("DRI_PRIME", "1")])).is_none());
        assert!(command(&[], None).is_none());
    }

    #[test]
    fn the_program_and_its_arguments_are_kept() {
        let command = command(&args(&["glxgears", "-info"]), None).map(|c| {
            (
                c.get_program().to_owned(),
                c.get_args().map(OsStr::to_owned).collect::<Vec<_>>(),
            )
        });
        assert_eq!(
            command,
            Some((OsString::from("glxgears"), vec![OsString::from("-info")]))
        );
    }

    #[test]
    fn without_a_dedicated_card_the_environment_is_unchanged() {
        let command = command(&args(&["true"]), None);
        assert_eq!(command.map(|c| c.get_envs().count()), Some(0));
    }

    #[test]
    fn with_a_dedicated_card_the_offload_is_set_and_the_restrictions_go() {
        let offload = vec![("DRI_PRIME", "1")];
        let command = command(&args(&["true"]), Some(offload));
        let envs: Vec<(OsString, Option<OsString>)> = command
            .iter()
            .flat_map(|c| c.get_envs())
            .map(|(k, v)| (k.to_owned(), v.map(OsStr::to_owned)))
            .collect();
        assert!(envs.contains(&("DRI_PRIME".into(), Some("1".into()))));
        assert!(envs.contains(&("VK_DRIVER_FILES".into(), None)));
        assert!(envs.contains(&("WGPU_BACKEND".into(), None)));
    }
}
