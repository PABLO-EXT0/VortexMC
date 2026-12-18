//! Accounts and sign-in (phase 4a). `AccountServices` is what Python's GameServices holds for them.

pub mod bridge;
pub mod cape_favourites;
pub mod ely_skins;
pub mod elyby;
pub mod msa;
pub mod sessions;
pub mod skin_catalog;
pub mod skins;
pub mod store;
pub mod vault;

use std::sync::{Arc, Mutex};
use vx_core::audit::AuditLog;
use vx_core::context::AppContext;

pub struct AccountServices {
    pub accounts: Arc<store::Accounts>,
    pub sessions: Arc<sessions::AccountSessions>,
    pub skins: Arc<skins::SkinRouter>,
    pub saved: Arc<skins::SavedSkins>,
    pub capes: Arc<cape_favourites::CapeFavourites>,
}

/// Where the sign-in services live (tests point them at the Python fakes).
pub struct Wiring {
    pub endpoints: msa::Endpoints,
    pub ely_base: String,
    pub texture_hosts: Vec<String>,
    /// Ely.by's skin system (tests point it at the fake)
    pub skin_system: String,
    /// None: the system keychain (or memory when VORTEXMC_TOKEN_STORE=memory)
    pub ring: Option<Box<dyn vault::Ring>>,
    pub microsoft: bool,
    /// shortest device-code poll interval and the cancellation tick (tests shorten both)
    pub min_interval: f64,
    pub tick: std::time::Duration,
}

impl Default for Wiring {
    fn default() -> Self {
        Self {
            endpoints: msa::Endpoints::default(),
            ely_base: elyby::API.into(),
            texture_hosts: vec![skins::TEXTURE_HOST.into()],
            skin_system: ely_skins::SKIN_SYSTEM.into(),
            ring: None,
            microsoft: vx_core::config::microsoft_login_enabled(),
            min_interval: 1.0,
            tick: std::time::Duration::from_millis(200),
        }
    }
}

impl AccountServices {
    pub fn new(ctx: &Arc<AppContext>, audit: Arc<AuditLog>, w: Wiring) -> Arc<Self> {
        let root = &ctx.paths.root;
        let accounts = Arc::new(store::Accounts::new(root.join("accounts.json")));
        let make_vault = |ring: Option<Box<dyn vault::Ring>>| match ring {
            Some(r) => vault::TokenVault::new(Some(r), vault::CHUNK),
            None => vault::TokenVault::system(),
        };
        let mut ring = w.ring;
        let (ms, ms_vault) = if w.microsoft {
            let v = Arc::new(make_vault(ring.take()));
            v.adopt_file(&root.join("tokens.json"));
            let c = ctx.clone();
            let mut auth =
                msa::MicrosoftAuth::new(Arc::new(move || c.secrets.microsoft()), w.endpoints);
            auth.min_interval = w.min_interval;
            auth.tick = w.tick;
            let auth = Arc::new(auth);
            (
                Some(sessions::Sessions::new(
                    accounts.clone(),
                    auth,
                    v.clone(),
                    ctx.tasks.clone(),
                    ctx.bus.clone(),
                    Some(audit.clone()),
                )),
                Some(v),
            )
        } else {
            (None, None)
        };
        // Ely.by shares Microsoft's vault; without Microsoft it builds its own on first use (no keychain before then).
        let lazy: Arc<Mutex<Option<Arc<vault::TokenVault>>>> = Arc::new(Mutex::new(None));
        let ring_cell = Arc::new(Mutex::new(ring));
        let vault_fn: elyby::VaultFn = Arc::new(move || {
            if let Some(v) = &ms_vault {
                return v.clone();
            }
            let mut slot = lazy.lock().unwrap();
            slot.get_or_insert_with(|| Arc::new(make_vault(ring_cell.lock().unwrap().take())))
                .clone()
        });
        let ely = Arc::new(elyby::ElySessions::new(
            accounts.clone(),
            elyby::ElyAuth { base: w.ely_base },
            vault_fn,
            Some(audit),
            None,
        ));
        let sessions =
            sessions::AccountSessions::new(accounts.clone(), ms.clone(), ely, ctx.bus.clone());
        let s = sessions.clone();
        let local = Arc::new(skins::LocalSkins {
            folder: root.join("skins_local"),
            accounts: accounts.clone(),
            publish: Arc::new(move || {
                s.publish();
            }),
        });
        let remote = ms.map(|m| {
            Arc::new(skins::Skins {
                sessions: m,
                folder: root.join("skins"),
                hosts: w.texture_hosts,
            })
        });
        let s = sessions.clone();
        let mut ely_skins = ely_skins::ElySkins::new(
            root.join("skins_ely"),
            accounts.clone(),
            Arc::new(move || {
                s.publish();
            }),
        );
        ely_skins.skin_system = w.skin_system.clone();
        let skins = Arc::new(skins::SkinRouter {
            accounts: accounts.clone(),
            local,
            remote,
            ely: Some(Arc::new(ely_skins)),
        });
        let saved = Arc::new(skins::SavedSkins {
            folder: root.join("skins_saved"),
        });
        let capes = Arc::new(cape_favourites::CapeFavourites::new(
            root.join("cape_favourites.json"),
        ));
        Arc::new(Self {
            accounts,
            sessions,
            skins,
            saved,
            capes,
        })
    }
}
