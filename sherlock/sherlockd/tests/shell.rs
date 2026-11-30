//! `sherlockd --ask` (lot A-19), the conversation for the shell, run for real against a fake
//! `claude` found in `PATH`: never the real Claude Code.

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use serde_json::Value;

    const ECHO: &str = "tests/transcripts/echo.jsonl";

    /// A private folder for one test: the fake `claude`, the runtime and the state folders.
    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sherlockd-shell-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["bin", "runtime", "state/sherlock"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        dir
    }

    /// The fake `claude`: logged in; reads the request; writes the init and the tool call, then
    /// the broker's decision in the journal as the proxy would, with the session given to the
    /// proxy (A-20e), after a line of another session, then the rest of the transcript.
    fn fake_claude(dir: &Path) {
        fake_claude_with(dir, ECHO, 2);
    }

    /// The same with `transcript`, the decision written after its first `head` lines.
    fn fake_claude_with(dir: &Path, transcript: &str, head: usize) {
        let transcript = Path::new(env!("CARGO_MANIFEST_DIR")).join(transcript);
        let journal = dir.join("state/sherlock/journal.jsonl");
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = auth ] && exit 0\ncat > /dev/null\nhead -n {head} '{t}'\n\
             s=$(printf '%s' \"$*\" | sed -n 's/.*\"--session\",\"\\([A-Za-z0-9-]*\\)\".*/\\1/p')\n\
             printf '%s\\n' '{{\"id\":1,\"tool\":\"echo\",\"decision\":\"denied\",\"session\":\"another\"}}' >> '{j}'\n\
             printf '%s\\n' \"{{\\\"id\\\":1,\\\"tool\\\":\\\"echo\\\",\\\"level\\\":\\\"lecture\\\",\\\"decision\\\":\\\"granted\\\",\\\"session\\\":\\\"$s\\\"}}\" >> '{j}'\n\
             sleep 1\ntail -n +{next} '{t}'\n",
            next = head + 1,
            t = transcript.display(),
            j = journal.display(),
        );
        let path = dir.join("bin/claude");
        std::fs::write(&path, script).unwrap();
        let status = Command::new("chmod").arg("+x").arg(&path).status().unwrap();
        assert!(status.success());
    }

    /// Runs `sherlockd --ask` with `input` on standard input; its events.
    fn ask(dir: &Path, path: &str, input: &str) -> Vec<Value> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sherlockd"))
            .arg("--ask")
            .env_clear()
            .env("PATH", path)
            .env("HOME", dir)
            .env("XDG_RUNTIME_DIR", dir.join("runtime"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    #[test]
    fn the_conversation_streams_its_steps_their_states_and_the_answer() {
        let dir = folder("echo");
        fake_claude(&dir);
        let path = format!("{}:/usr/bin:/bin", dir.join("bin").display());
        let input = r#"{"request":"Dis bonjour","history":[["Avant","Réponse"]]}"#;
        let events = ask(&dir, &path, input);
        let kinds: Vec<&str> = events.iter().filter_map(|e| e["event"].as_str()).collect();
        assert_eq!(
            kinds,
            ["started", "step", "state", "state", "text", "answer"],
            "{events:#?}"
        );
        assert_eq!(events[1]["tool"], "echo");
        assert_eq!(events[1]["state"], "waiting");
        // The broker's decision, from the journal, then the result.
        assert_eq!(events[2]["state"], "granted");
        assert_eq!(events[2]["level"], "lecture");
        assert_eq!(events[3]["state"], "done");
        assert!(events[5]["text"].as_str().unwrap().contains("Bonjour"));
        // Sherlock's state, for its presences (A-24): answered.
        let state = dir.join("runtime/sherlock/state");
        assert_eq!(sherlock_state::read(&state), sherlock_state::State::Success);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn without_claude_code_the_reason_is_given() {
        let dir = folder("missing");
        let events = ask(&dir, "/nonexistent", "Bonjour");
        let last = events.last().unwrap();
        assert_eq!(last["event"], "failed");
        assert_eq!(last["reason"], "not-installed");
        let state = dir.join("runtime/sherlock/state");
        assert_eq!(sherlock_state::read(&state), sherlock_state::State::Failure);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_request_is_never_taken_from_the_arguments() {
        let output = Command::new(env!("CARGO_BIN_EXE_sherlockd"))
            .args(["--ask", "secret request"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(!output.status.success());
    }

    /// Lot A-19e: the plan announced first goes out as a `plan` event, and the call that takes
    /// its step says which.
    #[test]
    fn the_plan_comes_first_and_the_steps_take_it() {
        let dir = folder("plan");
        fake_claude_with(&dir, "tests/transcripts/plan.jsonl", 3);
        let path = format!("{}:/usr/bin:/bin", dir.join("bin").display());
        let events = ask(&dir, &path, "Dis bonjour");
        let kinds: Vec<&str> = events.iter().filter_map(|e| e["event"].as_str()).collect();
        assert_eq!(
            kinds,
            [
                "started", "plan", "step", "state", "state", "text", "answer"
            ],
            "{events:#?}"
        );
        assert_eq!(events[1]["steps"][0]["tool"], "echo");
        assert_eq!(events[2]["plan"], 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Lot A-28c: `--ask` asks for the partial messages, and the words come as `delta` events
    /// before the text they make up.
    #[test]
    fn the_words_come_as_they_are_written() {
        let dir = folder("partial");
        fake_claude_with(&dir, "tests/transcripts/partial.jsonl", 1);
        // The fake writes its arguments: the flag is asked for.
        let args = dir.join("args");
        let script = std::fs::read_to_string(dir.join("bin/claude")).unwrap();
        let script = script.replacen(
            "cat > /dev/null",
            &format!("printf '%s' \"$*\" > '{}'\ncat > /dev/null", args.display()),
            1,
        );
        std::fs::write(dir.join("bin/claude"), script).unwrap();
        let path = format!("{}:/usr/bin:/bin", dir.join("bin").display());
        let events = ask(&dir, &path, "La capitale ?");
        let kinds: Vec<&str> = events.iter().filter_map(|e| e["event"].as_str()).collect();
        assert_eq!(
            kinds,
            ["started", "delta", "delta", "text", "answer"],
            "{events:#?}"
        );
        assert_eq!(events[1]["text"], "Paris, ");
        assert_eq!(events[3]["text"], "Paris, bien sûr.");
        let args = std::fs::read_to_string(&args).unwrap();
        assert!(args.contains("--include-partial-messages"), "{args}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Lot A-28f: a file the user attached is read by sherlockd before the request, as data,
    /// its secrets masked, and noted in the journal under the conversation's session; a file
    /// in a place of secrets is not read, and noted refused.
    #[test]
    fn an_attached_file_is_read_as_data_and_noted() {
        let dir = folder("attached");
        fake_claude_with(&dir, "tests/transcripts/partial.jsonl", 1);
        let prompt = dir.join("prompt");
        let script = std::fs::read_to_string(dir.join("bin/claude")).unwrap();
        let script = script.replacen(
            "cat > /dev/null",
            &format!("cat > '{}'", prompt.display()),
            1,
        );
        std::fs::write(dir.join("bin/claude"), script).unwrap();
        std::fs::create_dir_all(dir.join("Documents")).unwrap();
        std::fs::create_dir_all(dir.join(".ssh")).unwrap();
        let notes = dir.join("Documents/notes.txt");
        std::fs::write(&notes, "Le port est 8080.\nTOKEN=s3cr3t\n").unwrap();
        let key = dir.join(".ssh/id_ed25519");
        std::fs::write(&key, "PRIVATE KEY").unwrap();
        let input = serde_json::json!({
            "request": "Que dit ce fichier ?",
            "session": "conversation-1",
            "attachments": [notes.display().to_string(), key.display().to_string(), "relatif.txt"],
        });
        let path = format!("{}:/usr/bin:/bin", dir.join("bin").display());
        let events = ask(&dir, &path, &input.to_string());
        assert_eq!(events.last().unwrap()["event"], "answer", "{events:#?}");
        let prompt = std::fs::read_to_string(&prompt).unwrap();
        assert!(
            prompt.contains("Fichiers que l'utilisateur a joints"),
            "{prompt}"
        );
        assert!(prompt.contains("Le port est 8080."));
        assert!(!prompt.contains("s3cr3t") && !prompt.contains("PRIVATE KEY"));
        assert!(prompt.ends_with("Que dit ce fichier ?"));
        let journal =
            std::fs::read_to_string(dir.join("state/sherlock/journal.jsonl")).unwrap_or_default();
        let attached: Vec<Value> = journal
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|l| l["tool"] == "fichier_joint")
            .collect();
        assert_eq!(
            attached.len(),
            2,
            "the relative path is not taken: {journal}"
        );
        assert_eq!(
            (
                attached[0]["decision"].as_str(),
                attached[0]["session"].as_str()
            ),
            (Some("granted"), Some("conversation-1"))
        );
        assert_eq!(attached[1]["decision"], "denied");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Lot A-28g: a project's conversation gives Claude Code the project's instructions in the
    /// system instructions, its folder and memory to the proxy, and the project's facts as
    /// data before the request; a memory outside Sherlock's projects is never handed.
    #[test]
    fn a_project_s_instructions_folder_and_memory_are_handed() {
        let dir = folder("project");
        fake_claude_with(&dir, "tests/transcripts/partial.jsonl", 1);
        let (args, prompt) = (dir.join("args"), dir.join("prompt"));
        let script = std::fs::read_to_string(dir.join("bin/claude")).unwrap();
        let script = script.replacen(
            "cat > /dev/null",
            &format!(
                "printf '%s' \"$*\" > '{}'\ncat > '{}'",
                args.display(),
                prompt.display()
            ),
            1,
        );
        std::fs::write(dir.join("bin/claude"), script).unwrap();
        let memory = dir.join(".local/share/sherlock/projects/0123456789abcdef0123456789abcdef");
        std::fs::create_dir_all(&memory).unwrap();
        let memory = memory.join("memoire.md");
        std::fs::write(&memory, "# Mémoire\n- Le site se construit avec pnpm.\n").unwrap();
        let code = dir.join("Code/site");
        std::fs::create_dir_all(&code).unwrap();
        let path = format!("{}:/usr/bin:/bin", dir.join("bin").display());
        let input = |memory: &Path| {
            serde_json::json!({
                "request": "Construis le site.",
                "project": {
                    "name": "Site",
                    "folder": code.display().to_string(),
                    "instructions": "Cite les fichiers que tu lis.",
                    "memory": memory.display().to_string(),
                },
            })
            .to_string()
        };
        let events = ask(&dir, &path, &input(&memory));
        assert_eq!(events.last().unwrap()["event"], "answer", "{events:#?}");
        let said = std::fs::read_to_string(&args).unwrap();
        assert!(
            said.contains("Consignes que l'utilisateur a écrites pour ce projet"),
            "{said}"
        );
        assert!(said.contains("Cite les fichiers que tu lis."));
        assert!(said.contains(&format!("\"--project-folder\",\"{}\"", code.display())));
        assert!(said.contains(&format!("\"--project-memory\",\"{}\"", memory.display())));
        let asked = std::fs::read_to_string(&prompt).unwrap();
        assert!(asked.contains("Mémoire du projet"), "{asked}");
        assert!(asked.contains("pnpm") && asked.ends_with("Construis le site."));
        // A memory that is not one of Sherlock's projects is never handed to the server.
        let forged = dir.join(".bashrc");
        ask(&dir, &path, &input(&forged));
        let said = std::fs::read_to_string(&args).unwrap();
        assert!(!said.contains("--project-memory"), "{said}");
        assert!(said.contains("--project-folder"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
