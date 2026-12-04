//! Sherlock under a failed block. His first word comes from here, at once and without leaving
//! the machine: the error read against a few known causes (a missing command, a refused
//! access, a taken port…), or a plain offer to look. Nothing is sent to him before a click:
//! « Expliquer » asks him to explain, « Corriger » asks for one command, which shows in the block
//! and runs only when the user clicks « Lancer »: the user's own action, in his own shell.

use sherlock_ui::terminal::{self as look, text as t};

/// What Sherlock shows under a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Help {
    /// His first word, and the command he would run when it is known here.
    Said(String),
    /// He was asked for a fix: the answer comes.
    Asking,
    /// His fix: a sentence, the command, and whether it may erase data or change the system.
    Proposed { command: String, destructive: bool },
    /// He found no safe command.
    NoFix,
    /// The user put the proposal away.
    Dismissed,
}

/// Codes that say the user stopped the command (Ctrl + C, a closed pipe): nothing to help with.
const STOPPED: [i32; 3] = [130, 141, 143];

/// Sherlock's first word under a command that ended with `code`, its output `output`.
pub fn first_word(command: &str, output: &str, code: i32) -> Option<Help> {
    if code == 0 || STOPPED.contains(&code) {
        return None;
    }
    let lower = output.to_lowercase();
    let has = |needle: &str| lower.contains(needle);
    let line = if code == 127 || has("command not found") || has("commande introuvable") {
        let program = command.split_whitespace().next().unwrap_or(command);
        look::sherlock_not_found(program)
    } else if has("libseat") && (has("denied") || has("refusé")) {
        t::SHERLOCK_SEAT.get().to_owned()
    } else if has("permission denied") || has("accès refusé") || has("operation not permitted") {
        t::SHERLOCK_DENIED.get().to_owned()
    } else if has("cannot connect to the docker daemon") || has("docker.sock") {
        t::SHERLOCK_DOCKER.get().to_owned()
    } else if has("address already in use") {
        t::SHERLOCK_PORT.get().to_owned()
    } else if has("not a git repository") {
        t::SHERLOCK_NOT_GIT.get().to_owned()
    } else if has("could not resolve host") || has("network is unreachable") {
        t::SHERLOCK_NETWORK.get().to_owned()
    } else if has("test result: failed") || has("tests failed") || has("failures:") {
        t::SHERLOCK_TESTS.get().to_owned()
    } else if has("error: could not compile") || has("compilation failed") || has("error[e") {
        t::SHERLOCK_BUILD.get().to_owned()
    } else if has("no such file or directory") {
        t::SHERLOCK_NO_FILE.get().to_owned()
    } else {
        look::sherlock_generic(code)
    };
    Some(Help::Said(line))
}

/// The command of Sherlock's answer: the first fenced shell block, one line or several joined
/// by the shell's own line breaks. `None` when he gave none.
pub fn proposed(answer: &str) -> Option<String> {
    let mut inside = false;
    let mut lines: Vec<&str> = Vec::new();
    for line in answer.lines() {
        let trimmed = line.trim();
        if let Some(info) = trimmed.strip_prefix("```") {
            if inside {
                break;
            }
            let info = info.trim();
            inside = info.is_empty() || ["sh", "bash", "shell", "zsh", "console"].contains(&info);
            continue;
        }
        if inside {
            let line = line.trim_end();
            let line = line.strip_prefix("$ ").unwrap_or(line);
            if !line.trim().is_empty() {
                lines.push(line);
            }
        }
    }
    let command = lines.join("\n");
    (!command.trim().is_empty()).then_some(command)
}

/// Whether `command` may erase data or change the system: the user reads a warning, as the
/// consent broker's destructive level asks for more than a click.
pub fn destructive(command: &str) -> bool {
    let words: Vec<String> = command
        .split(|c: char| c.is_whitespace() || c == ';' || c == '&' || c == '|')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let has = |w: &str| words.iter().any(|x| x == w);
    let any_prefix = |p: &str| words.iter().any(|x| x.starts_with(p));
    has("sudo")
        || has("rm")
        || has("rmdir")
        || has("dd")
        || has("shred")
        || has("chmod")
        || has("chown")
        || has("usermod")
        || has("userdel")
        || has("pacman")
        || has("systemctl")
        || has("kill")
        || has("pkill")
        || has("killall")
        || any_prefix("mkfs")
        || command.contains("--force")
        || command.contains("reset --hard")
        || command.contains("clean -f")
        || command.contains("prune")
        || (has("docker") && (has("rm") || has("rmi") || has("down")))
        || command.contains("> /")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_word_for_known_errors_and_none_for_a_stop() {
        assert_eq!(first_word("ls", "", 0), None);
        assert_eq!(first_word("sleep 9", "^C", 130), None);
        let seat = first_word(
            "cargo run",
            "Erreur : impossible d'ouvrir la session graphique (libseat) : accès refusé",
            1,
        );
        assert_eq!(seat, Some(Help::Said(t::SHERLOCK_SEAT.get().to_owned())));
        let Some(Help::Said(missing)) =
            first_word("cargoo build", "bash: cargoo: command not found", 127)
        else {
            panic!()
        };
        assert!(missing.contains("cargoo"));
        let Some(Help::Said(other)) = first_word("false", "", 1) else {
            panic!()
        };
        assert!(other.contains('1'));
    }

    #[test]
    fn the_command_of_an_answer() {
        let answer = "Ajoute-toi au groupe :\n\n```sh\n$ sudo usermod -aG seat lea\n```\nPuis rouvre la session.";
        assert_eq!(
            proposed(answer).as_deref(),
            Some("sudo usermod -aG seat lea")
        );
        assert_eq!(proposed("Rien à faire."), None);
        assert_eq!(proposed("```rust\nfn main() {}\n```"), None);
        assert_eq!(
            proposed("```\ncd api\ncargo build\n```").as_deref(),
            Some("cd api\ncargo build")
        );
    }

    #[test]
    fn what_needs_a_second_look() {
        assert!(destructive("sudo usermod -aG seat lea"));
        assert!(destructive("rm -rf target"));
        assert!(destructive("git reset --hard origin/main"));
        assert!(destructive("docker compose down -v"));
        assert!(!destructive("cargo build"));
        assert!(!destructive("git status"));
    }
}
