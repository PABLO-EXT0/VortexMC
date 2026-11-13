//! The pywebview compatibility shim: an init script that gives the unchanged UI `window.pywebview.api.<name>()`
//! (each returns a Promise of the `{ok,data}` envelope) and fires `pywebviewready` once every method is attached.
//! Calls travel as `{id, method, args}` over the webview's IPC channel; replies come back through
//! `window.__vx_bridge_reply(id, envelope)`. Backend events reach `window.__vx_emit(name, data)` as before.

use serde_json::{json, Value};
use vx_core::pyjson::{dumps, Style};

/// The init script for a page, defining exactly `methods`.
pub fn init_script(methods: &[&str]) -> String {
    let names = dumps(&json!(methods), Style::Compact);
    format!(
        r#"(function () {{
  if (window.pywebview && window.pywebview.__vx) return;
  var post = function (msg) {{ window.ipc.postMessage(JSON.stringify(msg)); }};
  var pending = new Map(), seq = 0, api = {{}};
  {names}.forEach(function (name) {{
    api[name] = function () {{
      var args = Array.prototype.slice.call(arguments);
      return new Promise(function (resolve) {{
        var id = ++seq;
        pending.set(id, resolve);
        post({{ id: id, method: name, args: args }});
      }});
    }};
  }});
  Object.defineProperty(window, '__vx_bridge_reply', {{ value: function (id, res) {{
    var done = pending.get(id);
    if (done) {{ pending.delete(id); done(res); }}
  }} }});
  window.pywebview = {{ api: api, __vx: true }};
  // Only `.pywebview-drag-region` moves a frameless window, never the whole page (pywebview easy_drag=False).
  window.addEventListener('mousedown', function (e) {{
    if (e.button !== 0 || e.detail > 1) return;
    var t = e.target;
    if (!(t instanceof Element) || !t.closest('.pywebview-drag-region')) return;
    if (t.closest('button, a, input, select, textarea, [contenteditable], [role="button"]')) return;
    post({{ drag: true }});
  }}, true);
  var ready = function () {{ window.dispatchEvent(new CustomEvent('pywebviewready')); }};
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', ready); else ready();
}})();"#
    )
}

/// JS that delivers one bridge reply.
pub fn reply_script(id: u64, envelope: &Value) -> String {
    format!(
        "window.__vx_bridge_reply&&window.__vx_bridge_reply({id},{})",
        dumps(envelope, Style::Default)
    )
}

/// Python -> JS event (`push_event` in main.py): ASCII-only JSON, so it is always a safe script literal.
pub fn event_script(name: &str, data: &Value) -> String {
    format!(
        "window.__vx_emit&&window.__vx_emit({},{})",
        dumps(&json!(name), Style::Default),
        dumps(data, Style::Default)
    )
}

/// One message from the page.
#[derive(Debug, PartialEq)]
pub enum Message {
    Call {
        id: u64,
        method: String,
        args: Vec<Value>,
    },
    Drag,
}

/// Parse an IPC message. Anything malformed is dropped (the page is ours, but never trust a message shape).
pub fn parse_message(text: &str) -> Option<Message> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v.get("drag") == Some(&Value::Bool(true)) {
        return Some(Message::Drag);
    }
    let id = v.get("id")?.as_u64()?;
    let method = v.get("method")?.as_str()?.to_string();
    if method.len() > 64
        || !method
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    {
        return None;
    }
    let args = v
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Some(Message::Call { id, method, args })
}

/// The HTTP flavour of the shim for `DevBridge` (a plain browser): same `window.pywebview.api`, calls over fetch,
/// events over server-sent events. Loaded only when the server runs with the dev bridge.
pub fn http_init_script(methods: &[&str], token: &str) -> String {
    let names = dumps(&json!(methods), Style::Compact);
    let tok = dumps(&json!(token), Style::Compact);
    format!(
        r#"(function () {{
  var tok = {tok}, api = {{}}, seq = 0;
  {names}.forEach(function (name) {{
    api[name] = function () {{
      var args = Array.prototype.slice.call(arguments).map(function (a) {{ return a === undefined ? null : a; }});
      return fetch('/__vx_bridge', {{ method: 'POST', headers: {{ 'X-VX-Token': tok }},
        body: JSON.stringify({{ id: ++seq, method: name, args: args }}) }}).then(function (r) {{ return r.json(); }});
    }};
  }});
  window.pywebview = {{ api: api, __vx: true }};
  var es = new EventSource('/__vx_events?t=' + encodeURIComponent(tok));
  es.onmessage = function (m) {{ try {{ var e = JSON.parse(m.data); window.__vx_emit && window.__vx_emit(e[0], e[1]); }} catch (x) {{}} }};
  var ready = function () {{ window.dispatchEvent(new CustomEvent('pywebviewready')); }};
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', ready); else ready();
}})();"#
    )
}
