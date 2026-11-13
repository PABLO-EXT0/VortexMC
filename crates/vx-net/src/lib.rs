//! VortexMC networking (phase 3). See `Net` for the services one app holds.

pub mod apicache;
pub mod bridge;
pub mod center;
pub mod downloader;
pub mod hosts;
pub mod icon_cache;
pub mod net;
pub mod prefetch;
pub mod queue;
pub mod sqlite;
pub mod webapi;

use std::sync::Arc;
use vx_core::audit::AuditLog;
use vx_core::context::AppContext;

/// The network services of one app (Python's GameServices pieces: queue, downloader, downloads, prefetch, caches).
pub struct Net {
    pub audit: Arc<AuditLog>,
    pub queue: Arc<queue::DownloadQueue>,
    pub downloader: Arc<downloader::Downloader>,
    pub downloads: Arc<center::DownloadCenter>,
    pub api_cache: Arc<apicache::ApiCache>,
    pub icons: Arc<icon_cache::IconCache>,
    pub prefetch: Arc<prefetch::Prefetcher>,
}

impl Net {
    pub fn new(ctx: &Arc<AppContext>, audit: Arc<AuditLog>) -> Arc<Self> {
        let p = &ctx.paths;
        let queue = Arc::new(queue::DownloadQueue::new(
            p.downloads_db(),
            p.root.clone(),
            Some(audit.clone()),
            None,
        ));
        let c = ctx.clone();
        let parallel = Arc::new(move || {
            c.config.section("downloads")["max_parallel"]
                .as_u64()
                .unwrap_or(8) as usize
        });
        let downloader = Arc::new(downloader::Downloader::new(
            parallel,
            Some(queue.clone()),
            Some(p.staging_dir()),
        ));
        let c = ctx.clone();
        let downloads = center::DownloadCenter::new(
            queue.clone(),
            downloader.clone(),
            ctx.tasks.clone(),
            ctx.bus.clone(),
            Arc::new(move || c.config.section("downloads")),
            Some(audit.clone()),
        );
        let c = ctx.clone();
        let prefetch = prefetch::Prefetcher::new(Arc::new(move || {
            let mut l = c.config.section("launcher");
            l["lite"] = c.config.section("ui")["lite"].clone();
            l
        }));
        Arc::new(Self {
            audit,
            queue,
            downloader,
            downloads,
            api_cache: Arc::new(apicache::ApiCache::new(p.db_file())),
            icons: Arc::new(icon_cache::IconCache::new(p.cache_dir().join("icons"))),
            prefetch,
        })
    }
}
