//! Sherlock daemon: conversation, model calls, tool chaining.
//!
//! - [`model`]: the model provider interface and where its key lives.
//! - [`scripted`]: a fake provider driven by a script.
//! - [`mcp`]: the MCP client over stdio and tool levels.
//! - [`agent`]: the agent loop and its safety rules.
//! - [`broker`]: the consent broker, its permits and its journal (A-11).
//! - [`proxy`]: `sherlockd` as an MCP server, in front of Sherlock's servers.
//! - [`claude_code`]: the provider that hands the conversation to Claude Code.
//! - [`process`]: started processes never outlive sherlockd.
//! - [`notifications_server`]: the MCP server of the desktop's notifications (A-27).
//! - [`packages_server`], [`pacman`]: the MCP server of the packages, on pacman (A-15, A-15p).
//! - [`games_server`], [`games`]: the MCP server of the games and their launchers (A-18).
//! - [`services_server`]: the MCP server of the systemd units and their journal (A-16).
//! - [`settings_server`]: the MCP server of the settings, by Control Room's functions (A-17).
//! - [`system_server`]: the MCP server of the machine's state and its programs (A-31b).
//! - [`test_server`]: a test MCP server, with no effect on the system.
//! - [`window`]: the compositor's consent window, which the broker asks (A-11c).
//! - [`clipboard_server`]: the MCP server of the clipboard history, with a consent (A-26).
//! - [`containers_server`], [`docker`]: the MCP server of the containers, on the Docker API (A-14).
//! - [`files_server`], [`folders`]: the MCP server of the files, in the allowed folders (A-13).
//! - [`memory`]: Sherlock's local memory and its MCP server (A-23).
//! - [`own_server`]: what Sherlock's own MCP servers share.
//! - [`sandboxes_server`]: the MCP server of the throwaway sandboxes, under bubblewrap (A-29).
//! - [`project`]: the project of a conversation, as `--ask` gets it (A-28g).
//! - [`windows_server`]: the MCP server of the session's windows (A-12).
//! - [`watch`]: the watchers and their alerts (A-22).
//!
//! Architecture and rules: `docs/sherlockd.md`.

pub mod agent;
pub mod attachments;
pub mod broker;
pub mod claude_code;
pub mod clipboard_server;
pub mod containers_server;
pub mod docker;
pub mod files_server;
pub mod folders;
pub mod games;
pub mod games_server;
pub mod mcp;
pub mod memory;
pub mod model;
pub mod notifications_server;
pub mod own_server;
pub mod packages_server;
pub mod pacman;
pub mod process;
pub mod project;
pub mod proxy;
pub mod sandboxes_server;
pub mod scripted;
pub mod services_server;
pub mod settings_server;
pub mod shell;
pub mod system_server;
pub mod test_server;
pub mod watch;
pub mod window;
pub mod windows_server;

/// Every tool of Sherlock's own servers has its sentence in the consent window, in each
/// language (lot A-21b): none is shown by its bare name.
#[cfg(test)]
mod consent_sentences {
    #[test]
    fn every_tool_of_our_servers_has_its_sentence() {
        use sherlock_ui::consent_steps::{Family, describe_in, template};
        use sherlock_ui::i18n::Language;
        let tools = [
            crate::files_server::tools(),
            crate::notifications_server::tools(),
            crate::games_server::tools(),
            crate::services_server::tools(),
            crate::settings_server::tools(),
            crate::containers_server::tools(),
            crate::windows_server::tools(),
            crate::packages_server::tools(),
            crate::memory::tools(true),
            crate::clipboard_server::tools(),
            crate::sandboxes_server::tools(),
            crate::system_server::tools(),
        ];
        let names: Vec<String> = tools
            .iter()
            .flatten()
            .filter_map(|t| t["name"].as_str().map(str::to_owned))
            .collect();
        assert!(names.len() > 60, "{names:?}");
        for name in names {
            assert!(template(&name).is_some(), "no sentence for {name}");
            for language in Language::ALL {
                let said = describe_in(language, &name, "{}");
                assert_ne!(said.family, Family::Other, "{name}");
                assert!(!said.plain().contains("consent-"), "{name} in {language:?}");
            }
        }
    }
}
