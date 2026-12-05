//! The command line, as terminals take it: `-e`, `-x` or `--` then a program and its arguments
//! (all that follows is its own), `--working-directory`, `-d` or `--dir` then a folder. A
//! `.desktop` launcher passes `-e`, `xdg-terminal-exec` passes the program after `--`.

use std::path::PathBuf;

use crate::pane::Launch;

pub const USAGE: &str = "sherlockos-terminal [--working-directory <folder>] [--sandbox <name>] \
     [-e <program> [arguments…]]";

/// What is wrong with the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrong(pub String);

impl std::fmt::Display for Wrong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for Wrong {}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Launch, Wrong> {
    let mut launch = Launch::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-e" | "-x" | "--" | "--command" => {
                launch.command = args.by_ref().collect();
                if launch.command.is_empty() {
                    return Err(Wrong(format!("{arg} needs a program")));
                }
            }
            "--working-directory" | "-d" | "--dir" => {
                let folder = args
                    .next()
                    .ok_or_else(|| Wrong(format!("{arg} needs a folder")))?;
                launch.directory = Some(PathBuf::from(folder));
            }
            // The Lab opens a sandbox's shell this way: the tab says so (lot T-02).
            "--sandbox" => {
                let name = args
                    .next()
                    .ok_or_else(|| Wrong(format!("{arg} needs a name")))?;
                launch.inside = Some(crate::pane::Inside::Sandbox(name));
            }
            other => {
                if let Some(folder) = other.strip_prefix("--working-directory=") {
                    launch.directory = Some(PathBuf::from(folder));
                } else {
                    return Err(Wrong(format!("unknown option {other}")));
                }
            }
        }
    }
    Ok(launch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Launch, Wrong> {
        parse(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn a_program_after_e_keeps_all_its_arguments() {
        let launch = parsed(&["--working-directory", "/tmp", "-e", "vim", "-e", "x"]).unwrap();
        assert_eq!(launch.command, ["vim", "-e", "x"]);
        assert_eq!(launch.directory, Some(PathBuf::from("/tmp")));
        assert_eq!(parsed(&["--", "htop"]).unwrap().command, ["htop"]);
        assert_eq!(parsed(&[]).unwrap(), Launch::default());
        assert!(parsed(&["-e"]).is_err());
        assert!(parsed(&["--nope"]).is_err());
        let sandbox = parsed(&["--sandbox", "essai", "-e", "sh"]).unwrap();
        assert_eq!(
            sandbox.inside,
            Some(crate::pane::Inside::Sandbox("essai".into()))
        );
    }
}
