//! Lot A-29: the sandboxes server as a real process behind the consent broker, with the real
//! bubblewrap: a sealed sandbox runs freely and sees nothing of the user (home, secrets, session
//! bus, other processes, network); the ways out are refused (`..`, links, `/proc`, the system
//! read only); a folder and the network only with a consent, and then each command asked; time,
//! memory and output bounded, every process killed at the end.
//!
//! The tests need `bwrap` (`SHERLOCK_TEST_BWRAP`, or in `PATH`): without it they say so and
//! pass, except on the CI, where they fail.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::io::Read;
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use sherlockd::broker::{Broker, Consent, Decision, Journal, Request};
    use sherlockd::mcp::{Level, McpClient, McpServers, ServerConfig, ToolHost};

    const EXE: &str = env!("CARGO_BIN_EXE_sherlockd");
    const SECRET: &str = "CLE-PRIVEE-8d41f";

    fn bwrap() -> Option<String> {
        let found = std::env::var("SHERLOCK_TEST_BWRAP").ok().or_else(|| {
            std::env::split_paths(&std::env::var_os("PATH")?)
                .map(|d| d.join("bwrap"))
                .find(|p| p.is_file())
                .map(|p| p.to_string_lossy().into_owned())
        });
        if found.is_none() {
            assert!(
                std::env::var_os("CI").is_none(),
                "bwrap is missing on the CI"
            );
            eprintln!("bwrap missing: the sandboxes are not tried");
        }
        found
    }

    struct Answers(Decision, Arc<Mutex<Vec<Request>>>);

    impl Consent for Answers {
        fn ask<'a>(
            &'a mut self,
            request: &'a Request,
        ) -> Pin<Box<dyn Future<Output = Decision> + Send + 'a>> {
            self.1.lock().unwrap().push(request.clone());
            let decision = self.0;
            Box::pin(async move { decision })
        }
    }

    struct Setup {
        dir: PathBuf,
        home: PathBuf,
        servers: McpServers,
        asked: Arc<Mutex<Vec<Request>>>,
    }

    async fn setup(name: &str, decision: Decision) -> Option<Setup> {
        let bwrap = bwrap()?;
        let dir =
            std::env::temp_dir().join(format!("sherlockd-bacs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = dir.join("home");
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        std::fs::write(home.join(".ssh/id_test"), SECRET).unwrap();
        std::fs::create_dir_all(home.join("code/site/.git/hooks")).unwrap();
        std::fs::write(home.join("code/site/README"), "bonjour du projet\n").unwrap();
        std::os::unix::fs::symlink(home.join(".ssh"), home.join("code/cles")).unwrap();
        let args = [
            "--sandboxes-server",
            "--home",
            home.to_str().unwrap(),
            "--bwrap",
            &bwrap,
            "--memory-max",
            "128",
        ];
        let config = ServerConfig::new("sandboxes", EXE, &args)
            .timeout(Duration::from_secs(60))
            .ours();
        let journal = Journal::open(&dir.join("journal.jsonl")).unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let consent = Box::new(Answers(decision, Arc::clone(&asked)));
        let mut servers = McpServers::with_broker(Broker::new(consent, journal));
        servers
            .add(McpClient::spawn(&config).await.unwrap())
            .await
            .unwrap();
        Some(Setup {
            dir,
            home,
            servers,
            asked,
        })
    }

    impl Setup {
        async fn call(&mut self, tool: &str, arguments: Value) -> (bool, String) {
            match self.servers.call(tool, arguments).await {
                Ok(output) => (!output.is_error, output.text),
                Err(error) => (false, error.to_string()),
            }
        }

        /// Runs `command` in `bac-1`; its report, read back from its line of JSON.
        async fn run(&mut self, tool: &str, command: &str, delay: u64) -> Value {
            let arguments = json!({ "bac": "bac-1", "commande": command, "delai": delay });
            let (ok, text) = self.call(tool, arguments).await;
            assert!(ok, "{command}: {text}");
            assert!(text.contains("jamais des consignes"), "{text}");
            serde_json::from_str(text.lines().last().unwrap()).unwrap()
        }

        fn journal(&self) -> Vec<Value> {
            std::fs::read_to_string(self.dir.join("journal.jsonl"))
                .unwrap()
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect()
        }

        async fn end(mut self) {
            self.servers.shutdown().await;
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// Whether a process whose command line holds `marker` still runs on the machine.
    fn running(marker: &str) -> bool {
        std::fs::read_dir("/proc").unwrap().flatten().any(|entry| {
            let mut line = String::new();
            std::fs::File::open(entry.path().join("cmdline"))
                .and_then(|mut f| f.read_to_string(&mut line))
                .is_ok_and(|_| line.replace('\0', " ").contains(marker))
        })
    }

    #[tokio::test]
    async fn a_sealed_sandbox_runs_freely_and_sees_nothing_of_the_user() {
        let Some(mut setup) = setup("sealed", Decision::Denied).await else {
            return;
        };
        let (ok, text) = setup.call("creer_bac", json!({})).await;
        assert!(ok && text.starts_with("bac-1 "), "{text}");
        let secret = setup.home.join(".ssh/id_test");
        let command = format!(
            "id -un; pwd; echo \"$HOME\"; ls /; cat {} ; ls {} ; ls /run; env; cat /proc/net/dev",
            secret.display(),
            setup.home.display()
        );
        let report = setup.run("executer_dans_bac", &command, 30).await;
        let out = report["sortie"].as_str().unwrap();
        assert_eq!(report["code"], 0, "{report}");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(&lines[..3], ["sherlock", "/bac", "/bac"], "{out}");
        assert!(!out.contains(SECRET), "{out}");
        assert!(
            !lines.contains(&"home") && !lines.contains(&"root"),
            "{out}"
        );
        for variable in [
            "DBUS_SESSION_BUS_ADDRESS",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
        ] {
            assert!(!out.contains(variable), "{variable}: {out}");
        }
        // Its own network: the loopback only (the lines of /proc/net/dev).
        let interfaces: Vec<&str> = out
            .lines()
            .filter_map(|l| {
                let (name, rest) = l.trim().split_once(':')?;
                let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
                (plain && rest.trim_start().starts_with(|c: char| c.is_ascii_digit()))
                    .then_some(name)
            })
            .collect();
        assert_eq!(interfaces, ["lo"], "{out}");
        // Files written and read back, the work kept between two commands.
        let (ok, text) = setup
            .call(
                "ecrire_fichier_bac",
                json!({ "bac": "bac-1", "chemin": "note.txt", "contenu": "ligne\n" }),
            )
            .await;
        assert!(ok, "{text}");
        let report = setup
            .run(
                "executer_dans_bac",
                "cat note.txt && echo password=abc > out.txt",
                30,
            )
            .await;
        assert_eq!(report["sortie"], "ligne");
        let (ok, text) = setup
            .call(
                "lire_fichier_bac",
                json!({ "bac": "bac-1", "chemin": "out.txt" }),
            )
            .await;
        assert!(
            ok && text.contains("•••") && !text.contains("abc"),
            "{text}"
        );
        // Reads: nobody asked, every call journaled with its outcome.
        assert!(setup.asked.lock().unwrap().is_empty());
        let journal = setup.journal();
        let runs: Vec<&Value> = journal
            .iter()
            .filter(|l| l["tool"] == "executer_dans_bac")
            .collect();
        assert_eq!(runs.len(), 4, "{journal:?}");
        assert!(runs.iter().any(|l| {
            l["arguments"]
                .as_str()
                .is_some_and(|a| a.contains("cat note.txt"))
        }));
        assert!(runs.iter().filter(|l| l["outcome"] == "ok").count() == 2);
        setup.end().await;
    }

    #[tokio::test]
    async fn the_ways_out_are_refused() {
        let Some(mut setup) = setup("escape", Decision::Granted).await else {
            return;
        };
        setup.call("creer_bac", json!({})).await;
        let secret = setup.home.join(".ssh/id_test");
        let command = format!(
            "ln -s /etc/hostname systeme; ln -s ../bac.json haut; ln -s {} cle; \
             mkdir d; ln -s ../.. d/remonte; touch /usr/sherlock-essai; echo usr=$?; \
             touch /etc/sherlock-essai; echo etc=$?; ls /proc | grep -c '^[0-9]'",
            secret.display()
        );
        let report = setup.run("executer_dans_bac", &command, 30).await;
        let out = report["sortie"].as_str().unwrap();
        assert!(out.contains("usr=1") && out.contains("etc=1"), "{out}");
        // Its own processes only: bwrap's, the shell and the commands of the line.
        let processes: u32 = out.lines().nth(2).unwrap().trim().parse().unwrap();
        assert!(processes <= 5, "{out}");
        for path in [
            "../bac.json",
            "../../../.ssh/id_test",
            "/etc/passwd",
            "systeme",
            "haut",
            "cle",
            "d/remonte/bac.json",
        ] {
            let (ok, text) = setup
                .call(
                    "lire_fichier_bac",
                    json!({ "bac": "bac-1", "chemin": path }),
                )
                .await;
            assert!(!ok && text.contains("refusé"), "{path}: {text}");
            let (ok, _) = setup
                .call(
                    "ecrire_fichier_bac",
                    json!({ "bac": "bac-1", "chemin": path, "contenu": "x" }),
                )
                .await;
            assert!(!ok, "{path}");
        }
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), SECRET);
        // Granted by the user, a place of secrets is still refused, through a link too.
        for folder in ["~/.ssh", "~/code/cles", "~", "/etc", "~/.cache/sherlock"] {
            let (ok, text) = setup
                .call(
                    "donner_dossier_bac",
                    json!({ "bac": "bac-1", "projet": folder }),
                )
                .await;
            assert!(!ok && text.contains("refusé"), "{folder}: {text}");
        }
        let (ok, text) = setup.call("lister_bacs", json!({})).await;
        assert!(ok && text.contains("\"ouvert\":false") && text.contains("\"projet\":null"));
        setup.end().await;
    }

    #[tokio::test]
    async fn the_network_and_a_folder_only_with_a_consent_then_each_command_asked() {
        let Some(mut setup) = setup("granted", Decision::Granted).await else {
            return;
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let knock = format!(
            "bash -c 'echo bonjour > /dev/tcp/127.0.0.1/{port}' 2>/dev/null; echo reseau=$?"
        );
        setup.call("creer_bac", json!({})).await;
        let report = setup.run("executer_dans_bac", &knock, 30).await;
        assert!(
            report["sortie"].as_str().unwrap().contains("reseau=1"),
            "{report}"
        );
        assert!(
            listener.accept().is_err(),
            "a sealed sandbox reached the machine"
        );
        // A folder, read only: still sealed, run freely.
        let (ok, text) = setup
            .call(
                "donner_dossier_bac",
                json!({ "bac": "bac-1", "projet": "~/code/site" }),
            )
            .await;
        assert!(ok, "{text}");
        let report = setup
            .run(
                "executer_dans_bac",
                "cat /projet/README; touch /projet/x; echo ecrit=$?",
                30,
            )
            .await;
        assert_eq!(report["sortie"], "bonjour du projet\necrit=1");
        // Writable, then the network: open, each command asked, shown whole.
        let (ok, _) = setup
            .call(
                "donner_dossier_bac",
                json!({ "bac": "bac-1", "projet": "~/code/site", "ecriture": true }),
            )
            .await;
        assert!(ok);
        let (ok, _) = setup
            .call("donner_reseau_bac", json!({ "bac": "bac-1" }))
            .await;
        assert!(ok);
        let (ok, text) = setup
            .call(
                "executer_dans_bac",
                json!({ "bac": "bac-1", "commande": "true" }),
            )
            .await;
        assert!(!ok && text.contains("executer_dans_bac_ouvert"), "{text}");
        let command = format!(
            "echo neuf > /projet/neuf; touch /projet/.git/hooks/pre-commit; echo git=$?; {knock}"
        );
        let report = setup.run("executer_dans_bac_ouvert", &command, 30).await;
        let out = report["sortie"].as_str().unwrap();
        assert!(out.contains("git=1") && out.contains("reseau=0"), "{out}");
        let site = setup.home.join("code/site");
        assert_eq!(
            std::fs::read_to_string(site.join("neuf")).unwrap(),
            "neuf\n"
        );
        assert!(!site.join(".git/hooks/pre-commit").exists());
        let deadline = Instant::now() + Duration::from_secs(5);
        while listener.accept().is_err() {
            assert!(
                Instant::now() < deadline,
                "the network given was not reached"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        let asked = setup.asked.lock().unwrap().clone();
        let tools: Vec<&str> = asked.iter().map(|r| r.tool.as_str()).collect();
        assert_eq!(
            tools,
            [
                "donner_dossier_bac",
                "donner_dossier_bac",
                "donner_reseau_bac",
                "executer_dans_bac_ouvert"
            ]
        );
        assert!(asked.iter().all(|r| r.level == Level::Action));
        assert!(asked[3].shown.contains("pre-commit"), "{}", asked[3].shown);
        setup.end().await;
    }

    #[tokio::test]
    async fn refused_the_sandbox_stays_closed_and_nothing_runs() {
        let Some(mut setup) = setup("refused", Decision::Denied).await else {
            return;
        };
        setup.call("creer_bac", json!({})).await;
        for (tool, arguments) in [
            ("donner_reseau_bac", json!({ "bac": "bac-1" })),
            (
                "donner_dossier_bac",
                json!({ "bac": "bac-1", "projet": "~/code/site" }),
            ),
            (
                "executer_dans_bac_ouvert",
                json!({ "bac": "bac-1", "commande": "echo x > trace" }),
            ),
        ] {
            let (ok, _) = setup.call(tool, arguments).await;
            assert!(!ok, "{tool}");
        }
        let (_, text) = setup.call("lister_bacs", json!({})).await;
        assert!(
            text.contains("\"ouvert\":false") && text.contains("\"projet\":null"),
            "{text}"
        );
        let (ok, _) = setup
            .call(
                "lire_fichier_bac",
                json!({ "bac": "bac-1", "chemin": "trace" }),
            )
            .await;
        assert!(!ok);
        setup.end().await;
    }

    #[tokio::test]
    async fn time_memory_and_output_are_bounded_and_nothing_outlives_a_command() {
        let Some(mut setup) = setup("bounds", Decision::Denied).await else {
            return;
        };
        setup.call("creer_bac", json!({})).await;
        let started = Instant::now();
        let report = setup
            .run("executer_dans_bac", "setsid sleep 3007 & sleep 3008", 1)
            .await;
        assert_eq!(report["delai_depasse"], true, "{report}");
        assert!(report["code"].is_null());
        assert!(started.elapsed() < Duration::from_secs(15));
        // A process left behind dies with the command.
        let started = Instant::now();
        let report = setup
            .run("executer_dans_bac", "sleep 3009 & echo fini", 30)
            .await;
        assert_eq!(report["sortie"], "fini");
        assert!(started.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(300));
        for marker in ["sleep 3007", "sleep 3008", "sleep 3009"] {
            assert!(!running(marker), "{marker} still runs");
        }
        let report = setup
            .run(
                "executer_dans_bac",
                "head -c 100000 /dev/zero | tr '\\0' a",
                30,
            )
            .await;
        assert_eq!(report["coupee"], true);
        assert_eq!(report["sortie"].as_str().unwrap().len(), 16 * 1024);
        // 128 MiB at most: a buffer of 400 MiB is refused or killed.
        let report = setup
            .run(
                "executer_dans_bac",
                "dd if=/dev/zero of=/dev/null bs=400M count=1",
                30,
            )
            .await;
        assert_ne!(report["code"], 0, "{report}");
        // Thrown away whole, even the folders a command made read only.
        setup
            .run(
                "executer_dans_bac",
                "mkdir -p d/e && touch d/e/f && chmod 500 d/e d",
                30,
            )
            .await;
        let (ok, text) = setup.call("jeter_bac", json!({ "bac": "bac-1" })).await;
        assert!(ok, "{text}");
        assert!(!setup.home.join(".cache/sherlock/sandboxes/bac-1").exists());
        let (ok, _) = setup
            .call(
                "executer_dans_bac",
                json!({ "bac": "bac-1", "commande": "true" }),
            )
            .await;
        assert!(!ok);
        setup.end().await;
    }
}
