//! Bridge methods of api_accounts.py, api_skins.py (saved skins) and the cursor ones of api_home_media.py.

use super::AccountServices;
use serde_json::{json, Value};
use std::sync::Arc;
use vx_core::bridge::{require_str, Args, Registry};
use vx_core::{VxError, VxResult};

pub const METHODS: &[&str] = &[
    "list_accounts",
    "add_offline_account",
    "remove_account",
    "set_active_account",
    "sign_out_account",
    "start_microsoft_login",
    "sign_in_elyby",
    "open_microsoft_login",
    "get_account_skin",
    "get_skin_profile",
    "upload_skin",
    "set_skin_variant",
    "reset_skin",
    "set_cape",
    "list_saved_skins",
    "save_skin",
    "delete_saved_skin",
    "list_cape_favourites",
    "set_cape_favourite",
    "skin_catalog",
    "skin_capes",
    "skin_texture",
    "set_offline_cape",
    "get_cursor_support",
    "get_cursor_position",
];

fn id(a: &Args, i: usize) -> VxResult<String> {
    a.str_max(i, "account_id", 64)
}

fn opt_id(a: &Args, i: usize) -> VxResult<Option<String>> {
    if a.get(i).is_null() {
        Ok(None)
    } else {
        id(a, i).map(Some)
    }
}

pub fn register(reg: &mut Registry, s: &Arc<AccountServices>) {
    macro_rules! add {
        ($name:literal, |$s:ident, $a:ident| $body:expr) => {{
            let $s = s.clone();
            reg.add($name, move |$a: &Args| -> VxResult<Value> { $body });
        }};
    }
    add!("list_accounts", |s, _a| Ok(s.sessions.view()));
    add!("add_offline_account", |s, a| {
        s.accounts.add_offline(a.str_max(0, "name", 32)?.trim())?;
        Ok(s.sessions.publish())
    });
    add!("remove_account", |s, a| {
        let i = id(a, 0)?;
        let view = s.sessions.remove(&i)?;
        s.skins.forget(&i);
        Ok(view)
    });
    add!("set_active_account", |s, a| {
        s.accounts.set_active(&id(a, 0)?)?;
        Ok(s.sessions.publish())
    });
    add!("sign_out_account", |s, a| s.sessions.sign_out(&id(a, 0)?));
    add!("start_microsoft_login", |s, a| s
        .sessions
        .start_login(opt_id(a, 0)?.as_deref()));
    add!("sign_in_elyby", |s, a| {
        let user = require_str(a.get(0), "username", 254, false)?;
        let pw = require_str(a.get(1), "password", 1024, false)?;
        let code = if a.get(2).is_string() {
            a.get(2).clone()
        } else {
            Value::Null
        };
        s.sessions
            .ely
            .sign_in(&user, &pw, &code, opt_id(a, 3)?.as_deref())?;
        Ok(s.sessions.publish())
    });
    add!("open_microsoft_login", |s, _a| {
        let url = s.sessions.login_page()?;
        if !vx_net::hosts::sign_in_page(&url) {
            return Err(VxError::error(format!("Open {url} in your browser")));
        }
        vx_core::osutil::open_url(&url)?;
        Ok(json!(true))
    });
    add!("get_account_skin", |s, a| s.skins.head(&id(a, 0)?));
    add!("get_skin_profile", |s, a| s.skins.profile(&id(a, 0)?));
    add!("upload_skin", |s, a| {
        let i = id(a, 0)?;
        s.skins.upload(
            &i,
            &require_str(a.get(1), "data", 1 << 22, false)?,
            &require_str(a.get(2), "variant", 16, false)?,
        )
    });
    add!("set_skin_variant", |s, a| s.skins.set_variant(
        &id(a, 0)?,
        &require_str(a.get(1), "variant", 16, false)?
    ));
    add!("reset_skin", |s, a| s.skins.reset(&id(a, 0)?));
    add!("set_cape", |s, a| {
        let i = id(a, 0)?;
        let cape = if a.get(1).is_null() {
            None
        } else {
            Some(require_str(a.get(1), "cape_id", 64, false)?)
        };
        s.skins.set_cape(&i, cape.as_deref())
    });
    add!("list_saved_skins", |s, _a| Ok(s.saved.list()));
    add!("save_skin", |s, a| {
        s.saved.save(
            &require_str(a.get(0), "name", 80, false)?,
            &require_str(a.get(1), "data", 1 << 22, false)?,
            &require_str(a.get(2), "variant", 16, false)?,
            if a.get(3).is_null() {
                None
            } else {
                Some(require_str(a.get(3), "origin_id", 128, false)?)
            },
        )
    });
    add!("delete_saved_skin", |s, a| {
        s.saved
            .delete(&require_str(a.get(0), "skin_id", 32, false)?)?;
        Ok(json!(true))
    });
    add!("list_cape_favourites", |s, _a| Ok(s.capes.list()));
    add!("set_cape_favourite", |s, a| {
        let cape = require_str(a.get(0), "cape_id", 64, false)?;
        let Some(favourite) = a.get(1).as_bool() else {
            return Err(VxError::validation("favourite must be true or false"));
        };
        s.capes.set(&cape, favourite)
    });
    // cursor_pos.py: Windows GetCursorPos, X11 through libX11 loaded at run time; unsupported on Wayland and macOS, as in Python
    static CURSOR: std::sync::LazyLock<crate::cursor_pos::CursorPosition> =
        std::sync::LazyLock::new(Default::default);
    add!("get_cursor_support", |_s, _a| Ok(CURSOR.support()));
    add!("get_cursor_position", |_s, _a| Ok(CURSOR.read()));
}

/// The catalog methods of api_skins.py: they need the shared API cache, so the shell registers them with it.
pub fn register_catalog(
    reg: &mut Registry,
    s: &Arc<AccountServices>,
    catalog: &Arc<super::skin_catalog::SkinCatalog>,
) {
    let c = catalog.clone();
    reg.add("skin_catalog", move |a: &Args| -> VxResult<Value> {
        let source = a.str_max(0, "source", 64).ok();
        if !matches!(source.as_deref(), Some("laby" | "critical")) || !a.get(0).is_string() {
            return Err(VxError::validation("source must be laby or critical"));
        }
        let search = require_str(a.get(2), "search", 80, true)?;
        let offset = a
            .get(1)
            .as_i64()
            .filter(|_| !a.get(1).is_boolean())
            .unwrap_or(0);
        if source.as_deref() == Some("critical") {
            return c.critical(offset, &search, 20);
        }
        let order = if a.get(3).is_null() {
            "most_used".to_string()
        } else {
            require_str(a.get(3), "order", 24, false)?
        };
        let model = if a.get(4).is_null() {
            "all".to_string()
        } else {
            require_str(a.get(4), "model", 8, false)?
        };
        c.laby(offset, &order, &search, &model, 10)
    });
    let c = catalog.clone();
    reg.add("skin_capes", move |_a: &Args| -> VxResult<Value> {
        Ok(c.capes())
    });
    let c = catalog.clone();
    reg.add("skin_texture", move |a: &Args| -> VxResult<Value> {
        let url = require_str(a.get(0), "url", 500, false)?;
        let kind = if a.get(1).is_null() {
            "skin".to_string()
        } else {
            require_str(a.get(1), "kind", 8, false)?
        };
        Ok(json!(c.texture(&url, &kind)?))
    });
    let (c, s) = (catalog.clone(), s.clone());
    reg.add("set_offline_cape", move |a: &Args| -> VxResult<Value> {
        let i = id(a, 0)?;
        let png = if a.get(1).is_null() {
            None
        } else {
            Some(c.cape_png(&require_str(a.get(1), "cape_id", 64, false)?)?)
        };
        let cape = if a.get(1).is_null() {
            None
        } else {
            Some(require_str(a.get(1), "cape_id", 64, false)?)
        };
        s.skins
            .local
            .set_cape_png(&i, cape.as_deref(), png.as_deref())?;
        s.skins.profile(&i)
    });
}
