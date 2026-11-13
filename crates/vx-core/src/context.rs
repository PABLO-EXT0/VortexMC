//! AppContext (core/context.py): the one object services and the bridge share.

use crate::config::{set_flag_dirs, ConfigStore};
use crate::error::VxResult;
use crate::events::EventBus;
use crate::logging::{setup_logging, RingBuffer};
use crate::paths::{default_data_dir, Paths};
use crate::secrets::Secrets;
use crate::tasks::TaskManager;
use std::path::PathBuf;
use std::sync::Arc;

pub struct AppContext {
    pub paths: Paths,
    pub config: ConfigStore,
    pub secrets: Secrets,
    pub bus: EventBus,
    pub tasks: TaskManager,
    pub logs: RingBuffer,
    /// Where a user would drop .env / config.local.json: next to the executable.
    pub project_root: PathBuf,
}

/// The folder next to the running executable (a shipped build's `.env` / `config.local.json` live there).
pub fn project_root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_default()
}

impl AppContext {
    pub fn create(home: Option<PathBuf>) -> VxResult<Arc<Self>> {
        let paths = Paths::new(home.unwrap_or_else(default_data_dir));
        paths.ensure()?;
        let logs = setup_logging(&paths.logs_dir());
        let root = project_root();
        set_flag_dirs(&[root.clone(), paths.root.clone()]);
        let config = ConfigStore::new(paths.config_file());
        config.load();
        let bus = EventBus::new();
        let secrets = Secrets::new(vec![root.clone(), paths.root.clone()]);
        if let Some(k) = secrets.get("curseforge_api_key") {
            crate::security::register_secret(&k);
        }
        Ok(Arc::new(Self {
            tasks: TaskManager::new(bus.clone()),
            paths,
            config,
            secrets,
            bus,
            logs,
            project_root: root,
        }))
    }
}
