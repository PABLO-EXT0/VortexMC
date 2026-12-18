//! authlib_injector.py: the Java agent that points the game at Ely.by, so its skins and servers work in game. It is not
//! bundled. The jar is fetched from the project's GitHub release the first time an Ely.by account launches a Java game,
//! and checked against a pinned SHA-256 every time. To move to a newer release, change the four constants together.
//! Licence: AGPL-3.0, as a separate program the game loads; see THIRD_PARTY_LICENSES/README.md.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Downloader, Item, RunOpts};

pub const VERSION: &str = "1.2.8";
pub const SHA256: &str = "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";
pub const SIZE: u64 = 349681;
/// Ely.by's documented value: the agent finds the API through the site's own header
pub const API_ROOT: &str = "ely.by";

pub fn url() -> String {
    format!("https://github.com/yushijinhun/authlib-injector/releases/download/v{VERSION}/authlib-injector-{VERSION}.jar")
}

pub struct AuthlibInjector {
    pub folder: PathBuf,
    pub dl: Arc<Downloader>,
    /// tests serve the jar from a local fake instead
    pub url: String,
    /// the pin the jar is checked against; only tests change it, together with `url`
    pub sha256: String,
    pub size: u64,
}

impl AuthlibInjector {
    pub fn new(folder: PathBuf, dl: Arc<Downloader>) -> Self {
        Self {
            folder,
            dl,
            url: url(),
            sha256: SHA256.into(),
            size: SIZE,
        }
    }

    pub fn ensure(&self, task: Option<&Task>, span: (f64, f64)) -> VxResult<PathBuf> {
        let jar = self.folder.join(format!("authlib-injector-{VERSION}.jar"));
        let mut item = Item::new(&self.url, &jar);
        item.size = Some(self.size);
        item.sha256 = Some(self.sha256.clone());
        self.dl.run_urgent(
            &[item],
            task,
            RunOpts {
                label: "Ely.by sign-in support",
                span,
                thorough: true,
                owner: "",
            },
        )?;
        Ok(jar)
    }

    /// The JVM option. The JVM splits it at the first '=', so a folder with one in its name cannot be used.
    pub fn agent_arg(jar: &Path, root: &str) -> VxResult<String> {
        if jar.to_string_lossy().contains('=') {
            return Err(VxError::validation("VortexMC's data folder has an '=' in its path, which Ely.by sign-in cannot use. Move the data folder in Settings."));
        }
        Ok(format!(
            "-javaagent:{}={root}",
            vx_core::longpath::native(jar)
        ))
    }
}
