//! Versions, Java and launching (phase 4b).

pub mod authlib;
pub mod bridge;
pub mod command;
pub mod gameproc;
pub mod instances;
pub mod java;
pub mod launcher;
pub mod logparse;
pub mod mojang;
pub mod rules;
pub mod skinserver;

use std::sync::Arc;

/// (instance id, {kind, folder, index, id}) -> {kind, singleplayer | multiplayer}; set by vx-content (quickplay.py)
pub type QuickResolver = Box<
    dyn Fn(
            &str,
            &serde_json::Map<String, serde_json::Value>,
        ) -> vx_core::VxResult<serde_json::Map<String, serde_json::Value>>
        + Send
        + Sync,
>;

pub struct LaunchServices {
    pub quickplay: std::sync::OnceLock<QuickResolver>,
    pub mojang: Arc<mojang::Mojang>,
    pub java: Arc<java::JavaManager>,
    pub instances: Arc<instances::Instances>,
    pub launcher: Arc<launcher::Launcher>,
    pub loaders: Arc<crate::loaders::Loaders>,
}

impl LaunchServices {
    pub fn new(
        ctx: &Arc<vx_core::context::AppContext>,
        net: &vx_net::Net,
        accounts: &crate::accounts::AccountServices,
    ) -> Arc<Self> {
        let mojang = Arc::new(mojang::Mojang::new(
            ctx.paths.clone(),
            net.downloader.clone(),
            None,
        ));
        let java = Arc::new(java::JavaManager::new(
            ctx.paths.clone(),
            net.downloader.clone(),
        ));
        let instances = Arc::new(instances::Instances::new(ctx.paths.instances_dir()));
        let launcher = launcher::Launcher::new(
            ctx.bus.clone(),
            ctx.tasks.clone(),
            instances.clone(),
            accounts.accounts.clone(),
            mojang.clone(),
            java.clone(),
            accounts.sessions.clone(),
            Some(net.audit.clone()),
        );
        let loaders = Arc::new(crate::loaders::Loaders::new(
            &ctx.paths,
            net.downloader.clone(),
            mojang.clone(),
        ));
        let _ = launcher.loaders.set(loaders.clone());
        Arc::new(Self {
            quickplay: Default::default(),
            mojang,
            java,
            instances,
            launcher,
            loaders,
        })
    }
}
