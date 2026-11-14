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
        )
    });
    add!("delete_saved_skin", |s, a| {
        s.saved
            .delete(&require_str(a.get(0), "skin_id", 32, false)?)?;
        Ok(json!(true))
    });
    // cursor_pos.py: Windows GetCursorPos / X11 via an optional python-xlib. Not ported yet: reported unsupported,
    // which is what Python reports on Wayland, macOS and X11 without python-xlib (the setting then stays hidden).
    add!("get_cursor_support", |_s, _a| Ok(
        json!({"supported": false})
    ));
    add!("get_cursor_position", |_s, _a| Ok(Value::Null));
}
