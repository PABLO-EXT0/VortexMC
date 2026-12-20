//! The shared state the bridge handlers use: the servers folder, the downloader, and the Java manager.

use crate::lifecycle::Supervisor;
use crate::store::ServerStore;
use std::sync::Arc;
use vx_content::trash::Trash;
use vx_core::context::AppContext;
use vx_game::launch::java::JavaManager;
use vx_net::downloader::Downloader;

pub struct ServerServices {
    pub ctx: Arc<AppContext>,
    pub store: ServerStore,
    pub downloader: Arc<Downloader>,
    pub java: Arc<JavaManager>,
    pub supervisor: Supervisor,
    pub trash: Arc<Trash>,
}

impl ServerServices {
    pub fn new(
        ctx: Arc<AppContext>,
        downloader: Arc<Downloader>,
        java: Arc<JavaManager>,
        trash: Arc<Trash>,
    ) -> Arc<Self> {
        let store = ServerStore::new(ctx.paths.servers_dir());
        Arc::new(Self {
            ctx,
            store,
            downloader,
            java,
            supervisor: Supervisor::shared(),
            trash,
        })
    }
}
