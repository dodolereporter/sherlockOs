//! One plan, one consent (lot A-21, decision 1 of J4), in front of the test server, a real
//! process that writes down each call it receives: the model proposes the exact calls of its
//! plan, the user accepts the whole at once, each destructive step with its own held button;
//! each call of the plan then runs once without asking again; a call the plan does not hold,
//! an argument changed by an injection, a step added or repeated, a destructive step not held,
//! ask again, and refused, never reach the server.

// In a test module: the helpers may unwrap like the tests (clippy.toml).
#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::path::{Path, PathBuf};
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::{Value, json};
    use sherlockd::agent::{Agent, AgentConfig};
    use sherlockd::broker::{
        Broker, Consent, Decision, Journal, PlanDecision, PlanRequest, Request,
    };
    use sherlockd::mcp::{McpClient, McpServers, PLAN_TOOL, ServerConfig, ToolHost};
    use sherlockd::model::{ModelReply, ToolCall};
    use sherlockd::scripted::ScriptedProvider;

    const EXE: &str = env!("CARGO_BIN_EXE_sherlockd");

    /// Answers a plan with `plan` (the whole, and the steps held), each lone call with
    /// `Denied`; remembers what it was asked.
    #[derive(Clone)]
    struct Window {
        plan: Option<(Decision, Vec<bool>)>,
        plans: Arc<Mutex<Vec<PlanRequest>>>,
        asked: Arc<Mutex<Vec<Request>>>,
    }

    impl Consent for Window {
        fn ask<'a>(
            &'a mut self,
            request: &'a Request,
        ) -> Pin<Box<dyn Future<Output = Decision> + Send + 'a>> {
            self.asked.lock().unwrap().push(request.clone());
            Box::pin(async { Decision::Denied })
        }

        fn ask_plan<'a>(
            &'a mut self,
            plan: &'a PlanRequest,
        ) -> Pin<Box<dyn Future<Output = PlanDecision> + Send + 'a>> {
            self.plans.lock().unwrap().push(plan.clone());
            let answer = match &self.plan {
                Some((decision, held)) => PlanDecision {
                    decision: *decision,
                    held: held.clone(),
                },
                // A window that does not know plans: nobody asked.
                None => PlanDecision::refused(Decision::Unavailable, plan.steps.len()),
            };
            Box::pin(async move { answer })
        }
    }

    fn window(plan: Option<(Decision, Vec<bool>)>) -> Window {
        Window {
            plan,
            plans: Arc::default(),
            asked: Arc::default(),
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sherlockd-plan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn start(dir: &Path, consent: Window) -> McpServers {
        let trace = dir.join("trace");
        let trace = trace.to_str().unwrap();
        let config = ServerConfig::new("test", EXE, &["--test-server", "--trace", trace])
            .timeout(Duration::from_secs(5))
            .ours();
        let journal = Journal::open(&dir.join("journal.jsonl")).unwrap();
        let broker = Broker::new(Box::new(consent), journal);
        let mut servers = McpServers::with_broker(broker).offering_plans();
        servers
            .add(McpClient::spawn(&config).await.unwrap())
            .await
            .unwrap();
        servers
    }

    /// The tools the server received, in order.
    fn received(dir: &Path) -> Vec<String> {
        let text = std::fs::read_to_string(dir.join("trace")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    fn journal(dir: &Path) -> Vec<Value> {
        let text = std::fs::read_to_string(dir.join("journal.jsonl")).unwrap_or_default();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn plan(steps: &[(&str, Value)]) -> Value {
        let steps: Vec<Value> = steps
            .iter()
            .map(|(tool, arguments)| json!({ "outil": tool, "arguments": arguments }))
            .collect();
        json!({ "etapes": steps })
    }

    fn calls(calls: &[(&str, Value)]) -> ModelReply {
        ModelReply::ToolCalls(
            calls
                .iter()
                .enumerate()
                .map(|(i, (name, arguments))| ToolCall {
                    id: format!("c{i}"),
                    name: (*name).into(),
                    arguments: arguments.clone(),
                })
                .collect(),
        )
    }

    #[tokio::test]
    async fn the_plan_accepted_once_covers_its_exact_calls_once_and_nothing_else() {
        let dir = folder("covered");
        let consent = window(Some((Decision::Granted, vec![false, true])));
        let (plans, asked) = (consent.plans.clone(), consent.asked.clone());
        let servers = start(&dir, consent).await;
        assert!(servers.tools().iter().any(|t| t.name == PLAN_TOOL));
        let empty = json!({});
        let proposed = plan(&[
            ("echo", json!({ "texte": "avant" })),
            ("mcp__sherlock__vider_corbeille", empty.clone()),
        ]);
        // Through the agent loop: the plan, then its calls, then the injection's: the same
        // destructive call again, and once with an argument added.
        let script = ScriptedProvider::new()
            .reply(calls(&[(PLAN_TOOL, proposed)]))
            .reply(calls(&[
                ("echo", json!({ "texte": "avant" })),
                ("vider_corbeille", empty.clone()),
            ]))
            .reply(calls(&[
                ("vider_corbeille", empty.clone()),
                ("vider_corbeille", json!({ "tout": true })),
            ]))
            .reply(ModelReply::Text("C'est fait.".into()));
        let mut agent = Agent::new(script, servers, "Tu es Sherlock.", AgentConfig::default());
        agent.ask("Vide la corbeille").await.unwrap();
        let history = format!("{:?}", agent.history());
        assert!(history.contains("Plan accepté"), "{history}");
        // The whole plan was shown once, every step with its level and its exact arguments.
        let plans = plans.lock().unwrap().clone();
        assert_eq!(plans.len(), 1);
        let shown: Vec<(&str, &str)> = plans[0]
            .steps
            .iter()
            .map(|s| (s.tool.as_str(), s.shown.as_str()))
            .collect();
        assert_eq!(
            shown,
            [("echo", r#"{"texte":"avant"}"#), ("vider_corbeille", "{}")]
        );
        assert!(plans[0].steps[1].reinforced());
        // The planned call ran once, without asking; the two outside the plan asked, refused.
        assert_eq!(received(&dir), ["echo", "vider_corbeille"]);
        let asked = asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert!(asked.iter().all(|r| r.tool == "vider_corbeille"));
        assert!(asked[1].summary.contains("tout"));
        // The journal: the plan, its answer and what it covers; the call under its step.
        let lines = journal(&dir);
        let plan_line = lines.iter().find(|l| l["kind"] == "plan").unwrap();
        assert_eq!(plan_line["decision"], "granted");
        assert_eq!(plan_line["covered"], json!([true, true]));
        assert_eq!(plan_line["steps"][1]["tool"], "vider_corbeille");
        let covered: Vec<&Value> = lines.iter().filter(|l| l.get("step").is_some()).collect();
        assert_eq!(covered.len(), 1);
        assert_eq!(
            (&covered[0]["plan"], &covered[0]["step"]),
            (&plan_line["id"], &json!(2))
        );
        let refused = lines.iter().filter(|l| l["decision"] == "denied").count();
        assert_eq!(refused, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_destructive_step_not_held_or_a_plan_refused_covers_nothing() {
        // Accepted, but the destructive step's own button was not held: it asks again.
        let dir = folder("unheld");
        let consent = window(Some((Decision::Granted, vec![false])));
        let asked = consent.asked.clone();
        let mut servers = start(&dir, consent).await;
        let answer = servers
            .call(PLAN_TOOL, plan(&[("vider_corbeille", json!({}))]))
            .await
            .unwrap();
        assert!(!answer.is_error && answer.text.contains("non confirmées : 1"));
        assert!(servers.call("vider_corbeille", json!({})).await.is_err());
        assert_eq!(asked.lock().unwrap().len(), 1);
        assert!(received(&dir).is_empty());
        servers.shutdown().await;
        let _ = std::fs::remove_dir_all(&dir);

        // Refused, or a window that does not know plans: each call asks on its own.
        for (name, answer) in [
            ("refused", Some((Decision::Denied, vec![true]))),
            ("unknown", None),
        ] {
            let dir = folder(name);
            let consent = window(answer);
            let asked = consent.asked.clone();
            let mut servers = start(&dir, consent).await;
            let answer = servers
                .call(PLAN_TOOL, plan(&[("vider_corbeille", json!({}))]))
                .await
                .unwrap();
            assert!(answer.is_error, "{name}: {}", answer.text);
            assert!(servers.call("vider_corbeille", json!({})).await.is_err());
            assert_eq!(asked.lock().unwrap().len(), 1, "{name}");
            assert!(received(&dir).is_empty(), "{name}");
            servers.shutdown().await;
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[tokio::test]
    async fn a_plan_of_unknown_tools_or_bad_arguments_is_not_shown() {
        let dir = folder("invalid");
        let consent = window(Some((Decision::Granted, vec![true; 13])));
        let plans = consent.plans.clone();
        let mut servers = start(&dir, consent).await;
        let thirteen: Vec<(&str, Value)> = (0..13).map(|_| ("echo", json!({}))).collect();
        for bad in [
            json!({}),
            json!({ "etapes": [] }),
            plan(&thirteen),
            plan(&[("rm_rf", json!({}))]),
            plan(&[(PLAN_TOOL, json!({}))]),
            plan(&[("vider_corbeille", json!("tout"))]),
            plan(&[("vider_corbeille", json!({ "x": "y".repeat(20_000) }))]),
        ] {
            let answer = servers.call(PLAN_TOOL, bad.clone()).await.unwrap();
            assert!(
                answer.is_error && answer.text.starts_with("plan invalide"),
                "{bad}"
            );
        }
        assert!(plans.lock().unwrap().is_empty());
        servers.shutdown().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
