//! The shell integration: the snippets that make bash, zsh and fish mark their prompts and
//! commands (OSC 133, OSC 7), written to disk and wired into the shell's launch.

use std::io::Write;
use std::path::{Path, PathBuf};

const BASH: &str = include_str!("../shell/inquiry.bash");
const ZSH: &str = include_str!("../shell/inquiry.zsh");
const ZSHENV: &str = include_str!("../shell/zdotdir/.zshenv");
const FISH: &str = include_str!("../shell/inquiry.fish");

/// The rcfile bash is started with: the user's own, then ours (it must come last, see
/// `inquiry.bash`).
const BASHRC: &str = "\
# Written by Inquiry: the user's ~/.bashrc, then the shell integration.
if [ -r \"$HOME/.bashrc\" ]; then . \"$HOME/.bashrc\"; fi
__inquiry_user_debug=$(trap -p DEBUG)
. \"$INQUIRY_SHELL_DIR/inquiry.bash\"
";

/// Fallback for `XDG_DATA_DIRS`, as the XDG specification defines it.
const DEFAULT_DATA_DIRS: &str = "/usr/local/share:/usr/share";

/// The shells the integration knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// GNU bash.
    Bash,
    /// The Z shell.
    Zsh,
    /// The friendly interactive shell.
    Fish,
    /// Any other program: started as it is, without marks.
    Other,
}

impl Shell {
    /// The shell a program is, by its file name (a leading `-` marks a login shell).
    pub fn of(program: &str) -> Self {
        let name = Path::new(program)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        match name.trim_start_matches('-') {
            "bash" => Self::Bash,
            "zsh" => Self::Zsh,
            "fish" => Self::Fish,
            _ => Self::Other,
        }
    }

    /// The kind of history file the shell keeps, if it is one we read.
    pub fn history(self) -> Option<crate::history::Kind> {
        use crate::history::Kind;
        match self {
            Self::Bash => Some(Kind::Bash),
            Self::Zsh => Some(Kind::Zsh),
            Self::Fish => Some(Kind::Fish),
            Self::Other => None,
        }
    }
}

/// How to start a shell with the integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The shell program.
    pub program: String,
    /// The arguments to start it with.
    pub args: Vec<String>,
    /// The environment variables to set for it.
    pub env: Vec<(String, String)>,
}

/// The user's shell: `$SHELL`, else the one `/etc/passwd` lists for them, else bash.
pub fn user_shell() -> String {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    if let Some(shell) = var("SHELL") {
        return shell;
    }
    var("USER")
        .or_else(|| var("LOGNAME"))
        .and_then(|user| {
            let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
            shell_from_passwd(&passwd, &user)
        })
        .unwrap_or_else(|| "/bin/bash".to_owned())
}

/// The seventh field of the `/etc/passwd` line of `user`.
fn shell_from_passwd(passwd: &str, user: &str) -> Option<String> {
    passwd
        .lines()
        .map(|line| line.split(':').collect::<Vec<_>>())
        .find(|fields| fields.first() == Some(&user))
        .and_then(|fields| fields.get(6).map(|shell| shell.trim().to_owned()))
        .filter(|shell| !shell.is_empty())
}

/// Whether the integration is on: `INQUIRY_SHELL_INTEGRATION=0` turns it off.
pub fn enabled() -> bool {
    std::env::var("INQUIRY_SHELL_INTEGRATION")
        .map(|v| v != "0")
        .unwrap_or(true)
}

/// The folder the snippets are written to: per user, and in the runtime directory when there is
/// one so that it disappears with the session.
pub fn runtime_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir).join("inquiry");
    }
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_default();
    let user: String = user
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let user = if user.is_empty() {
        "user".to_owned()
    } else {
        user
    };
    std::env::temp_dir().join(format!("inquiry-{user}"))
}

/// Writes the snippets of `program`'s shell under `dir` and says how to start it with them;
/// `None` for a shell the integration does not know.
pub fn prepare(program: &str, dir: &Path) -> std::io::Result<Option<Launch>> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let shell_dir = ("INQUIRY_SHELL_DIR".to_owned(), path(dir));
    let launch = |args: Vec<String>, mut env: Vec<(String, String)>| {
        env.push(shell_dir.clone());
        Launch {
            program: program.to_owned(),
            args,
            env,
        }
    };
    Ok(Some(match Shell::of(program) {
        Shell::Other => return Ok(None),
        Shell::Bash => {
            write_file(&dir.join("inquiry.bash"), BASH)?;
            let rcfile = dir.join("bashrc");
            write_file(&rcfile, BASHRC)?;
            launch(vec!["--rcfile".to_owned(), path(&rcfile)], Vec::new())
        }
        Shell::Zsh => {
            write_file(&dir.join("inquiry.zsh"), ZSH)?;
            let zdotdir = dir.join("zdotdir");
            write_file(&zdotdir.join(".zshenv"), ZSHENV)?;
            let env = vec![
                ("ZDOTDIR".to_owned(), path(&zdotdir)),
                (
                    "INQUIRY_ZDOTDIR".to_owned(),
                    var("ZDOTDIR").unwrap_or_default(),
                ),
            ];
            launch(Vec::new(), env)
        }
        Shell::Fish => {
            let data = dir.join("data");
            write_file(&data.join("fish/vendor_conf.d/inquiry.fish"), FISH)?;
            let previous = var("XDG_DATA_DIRS").unwrap_or_else(|| DEFAULT_DATA_DIRS.to_owned());
            let dirs = format!("{}:{previous}", path(&data));
            launch(Vec::new(), vec![("XDG_DATA_DIRS".to_owned(), dirs)])
        }
    }))
}

/// Writes a file under a temporary name then renames it, so a shell starting at the same moment
/// (another tab) never reads half a file.
fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "no file name",
        ));
    };
    std::fs::create_dir_all(parent)?;
    let mut temp_name = name.to_os_string();
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp = parent.join(temp_name);
    let written = std::fs::File::create(&temp).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o644))
    });
    match written.and_then(|()| std::fs::rename(&temp, path)) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(&temp);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A scratch folder removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir()
                .join(format!("inquiry-integration-{}-{n}", std::process::id()));
            std::fs::create_dir_all(root.join("home")).unwrap();
            Self(root)
        }

        fn dir(&self) -> PathBuf {
            self.0.join("shell")
        }

        fn home(&self) -> PathBuf {
            self.0.join("home")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn env_of<'a>(launch: &'a Launch, name: &str) -> Option<&'a str> {
        launch
            .env
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Starts the shell with the integration, feeds it `input` and returns what it printed.
    fn run_shell(program: &str, scratch: &Scratch, args: &[&str], input: &str) -> String {
        let launch = prepare(program, &scratch.dir()).unwrap().unwrap();
        let mut command = Command::new(program);
        command
            .args(&launch.args)
            .args(args)
            .env("HOME", scratch.home())
            .env_remove("PROMPT_COMMAND")
            .env_remove("INQUIRY_KEEP_PROMPT")
            .env_remove("ZDOTDIR")
            .env_remove("HISTFILE")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.envs(launch.env.iter().map(|(k, v)| (k, v)));
        let mut child = command.spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        let mut bytes = output.stdout;
        bytes.extend(output.stderr);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn assert_marks(output: &str) {
        for mark in [
            "\x1b]133;A\x07",
            "\x1b]133;B\x07",
            "\x1b]133;C;cmdline_url=echo%20hi\x07",
            "\x1b]133;D;0\x07",
            "\x1b]133;D;1\x07",
            "\x1b]7;file://",
        ] {
            assert!(output.contains(mark), "missing {mark:?} in {output:?}");
        }
    }

    #[test]
    fn shell_of_a_program() {
        assert_eq!(Shell::of("/usr/bin/bash"), Shell::Bash);
        assert_eq!(Shell::of("zsh"), Shell::Zsh);
        assert_eq!(Shell::of("/usr/bin/fish"), Shell::Fish);
        assert_eq!(Shell::of("-bash"), Shell::Bash);
        assert_eq!(Shell::of("/bin/sh"), Shell::Other);
        assert_eq!(Shell::of(""), Shell::Other);
        assert!(Shell::Other.history().is_none());
        assert!(Shell::Fish.history().is_some());
    }

    #[test]
    fn passwd_line_gives_the_shell() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nlea:x:1000:1000:Lea:/home/lea:/usr/bin/zsh\n\
                      nobody:x:65534:65534::/:\n";
        assert_eq!(
            shell_from_passwd(passwd, "lea").as_deref(),
            Some("/usr/bin/zsh")
        );
        assert_eq!(shell_from_passwd(passwd, "nobody"), None);
        assert_eq!(shell_from_passwd(passwd, "ghost"), None);
    }

    #[test]
    fn prepare_writes_the_bash_files() {
        let scratch = Scratch::new();
        let launch = prepare("/bin/bash", &scratch.dir()).unwrap().unwrap();
        let rcfile = scratch.dir().join("bashrc");
        assert_eq!(
            launch.args,
            ["--rcfile".to_owned(), rcfile.to_string_lossy().into_owned()]
        );
        assert_eq!(env_of(&launch, "INQUIRY_SHELL_DIR"), scratch.dir().to_str());
        assert_eq!(
            std::fs::read_to_string(scratch.dir().join("inquiry.bash")).unwrap(),
            BASH
        );
        assert!(
            std::fs::read_to_string(rcfile)
                .unwrap()
                .contains("inquiry.bash")
        );
        // Prepared twice, as two tabs do.
        assert!(prepare("/bin/bash", &scratch.dir()).unwrap().is_some());
    }

    #[test]
    fn prepare_writes_the_zsh_and_fish_files() {
        let scratch = Scratch::new();
        let zsh = prepare("zsh", &scratch.dir()).unwrap().unwrap();
        let zdotdir = scratch.dir().join("zdotdir");
        assert_eq!(env_of(&zsh, "ZDOTDIR"), zdotdir.to_str());
        assert!(env_of(&zsh, "INQUIRY_ZDOTDIR").is_some());
        assert!(zsh.args.is_empty());
        assert_eq!(
            std::fs::read_to_string(zdotdir.join(".zshenv")).unwrap(),
            ZSHENV
        );
        assert_eq!(
            std::fs::read_to_string(scratch.dir().join("inquiry.zsh")).unwrap(),
            ZSH
        );

        let fish = prepare("/usr/bin/fish", &scratch.dir()).unwrap().unwrap();
        let data = scratch.dir().join("data");
        let dirs = env_of(&fish, "XDG_DATA_DIRS").unwrap();
        assert!(dirs.starts_with(&format!("{}:", data.to_string_lossy())));
        let file = data.join("fish/vendor_conf.d/inquiry.fish");
        assert_eq!(std::fs::read_to_string(file).unwrap(), FISH);

        assert_eq!(prepare("/bin/sh", &scratch.dir()).unwrap(), None);
    }

    #[test]
    fn written_files_are_not_writable_by_others() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new();
        prepare("bash", &scratch.dir()).unwrap();
        let mode = std::fs::metadata(scratch.dir().join("bashrc"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o644);
    }

    #[test]
    fn bash_emits_the_marks() {
        let Some(bash) = ["/bin/bash", "/usr/bin/bash"]
            .into_iter()
            .find(|p| Path::new(p).exists())
        else {
            return;
        };
        let scratch = Scratch::new();
        let output = run_shell(bash, &scratch, &["-i"], "echo hi\nfalse\nexit\n");
        assert_marks(&output);
        assert!(output.contains("hi\n"));
    }

    #[test]
    fn zsh_emits_the_marks() {
        let Some(zsh) = ["/bin/zsh", "/usr/bin/zsh"]
            .into_iter()
            .find(|p| Path::new(p).exists())
        else {
            return;
        };
        let scratch = Scratch::new();
        // An empty .zshrc keeps zsh's first-run questionnaire away.
        std::fs::write(scratch.home().join(".zshrc"), "").unwrap();
        let output = run_shell(zsh, &scratch, &["-i"], "echo hi\nfalse\nexit\n");
        assert_marks(&output);
    }

    #[test]
    fn fish_forgets_the_directory_that_carried_the_snippet() {
        let Some(fish) = ["/bin/fish", "/usr/bin/fish"]
            .into_iter()
            .find(|p| Path::new(p).exists())
        else {
            return;
        };
        let scratch = Scratch::new();
        let output = run_shell(
            fish,
            &scratch,
            &["-i", "-c", "echo DIRS=$XDG_DATA_DIRS"],
            "",
        );
        let dirs = output
            .lines()
            .find(|l| l.starts_with("DIRS="))
            .unwrap_or_default();
        assert!(
            !dirs.contains(&*scratch.dir().to_string_lossy()),
            "{output:?}"
        );
    }
}
