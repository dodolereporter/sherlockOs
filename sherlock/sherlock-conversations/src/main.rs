//! `sherlock-conversations --serve`: the conversations' service of the session (ADR 0058),
//! started by the session beside the watchers. A second one finds the first and stops.

use std::process::ExitCode;

use sherlock_conversations::service::{self, Service};
use sherlock_conversations::{Store, default_root};
use tracing_subscriber::EnvFilter;

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    if std::env::args().nth(1).as_deref() != Some("--serve") || std::env::args().count() != 2 {
        tracing::error!("usage: sherlock-conversations --serve");
        return ExitCode::FAILURE;
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute());
    let (Some(runtime), Some(root)) = (runtime, default_root()) else {
        tracing::error!("no XDG_RUNTIME_DIR or no home: no place for the service");
        return ExitCode::FAILURE;
    };
    let store = match Store::open(&root) {
        Ok(store) => store,
        Err(error) => {
            tracing::error!(%error, "the conversations cannot be opened");
            return ExitCode::FAILURE;
        }
    };
    let projects = match sherlock_conversations::projects::Projects::open(&root) {
        Ok(projects) => projects,
        Err(error) => {
            tracing::error!(%error, "the projects cannot be opened");
            return ExitCode::FAILURE;
        }
    };
    match service::listen(&runtime) {
        Ok(Some(listening)) => {
            tracing::info!("conversations' service listening");
            Service::new(store, service::sherlockd())
                .with_projects(projects)
                .serve(&listening.listener);
            ExitCode::FAILURE
        }
        Ok(None) => {
            tracing::info!("the conversations' service already runs");
            ExitCode::SUCCESS
        }
        Err(error) => {
            tracing::error!(%error, "cannot listen as the conversations' service");
            ExitCode::FAILURE
        }
    }
}
