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
        Self::new_with(ctx, net, accounts, |_| {})
    }

    /// `new`, with a hook that may change the Mojang client before it is shared (tests point it at a fake or at a closed
    /// port, so no test ever reaches the real sites).
    #[doc(hidden)]
    pub fn new_with(
        ctx: &Arc<vx_core::context::AppContext>,
        net: &vx_net::Net,
        accounts: &crate::accounts::AccountServices,
        tune_mojang: impl FnOnce(&mut mojang::Mojang),
    ) -> Arc<Self> {
        let mut m = mojang::Mojang::new(ctx.paths.clone(), net.downloader.clone(), None);
        tune_mojang(&mut m);
        let mojang = Arc::new(m);
        let java = Arc::new(java::JavaManager::new(
            ctx.paths.clone(),
            net.downloader.clone(),
        ));
        // Leftovers of an install or removal that did not finish: cleared in the background at start-up.
        let sweep = java.clone();
        std::thread::spawn(move || sweep.sweep_scratch());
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
