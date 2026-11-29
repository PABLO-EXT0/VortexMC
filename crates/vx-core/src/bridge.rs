//! The bridge contract every crate's handlers use (api_util.py): a registry of named handlers, the argument
//! validators with Python's messages, and the envelope. The shell owns dispatch (arity, defaults, panics).

use crate::error::{VxError, VxResult};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A handler gets the positional arguments (defaults already filled in by the shell) and returns data or an error.
pub type Handler = Arc<dyn Fn(&Args) -> VxResult<Value> + Send + Sync>;

#[derive(Default, Clone)]
pub struct Registry {
    map: BTreeMap<&'static str, Handler>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register `name` (the exact pywebview-visible method name). Registering twice is a bug.
    pub fn add(
        &mut self,
        name: &'static str,
        f: impl Fn(&Args) -> VxResult<Value> + Send + Sync + 'static,
    ) {
        assert!(
            self.map.insert(name, Arc::new(f)).is_none(),
            "bridge method {name} registered twice"
        );
    }

    pub fn get(&self, name: &str) -> Option<Handler> {
        self.map.get(name).cloned()
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.map.keys().copied().collect()
    }
}

/// Positional arguments as JS sent them (missing optional ones already set to their Python default).
#[derive(Debug, Clone, Default)]
pub struct Args(pub Vec<Value>);

static NULL: Value = Value::Null;

impl Args {
    pub fn new(v: Vec<Value>) -> Self {
        Self(v)
    }

    pub fn get(&self, i: usize) -> &Value {
        self.0.get(i).unwrap_or(&NULL)
    }

    /// `require_str(value, name, max_len=4096, allow_empty=False)`
    pub fn str(&self, i: usize, name: &str) -> VxResult<String> {
        require_str(self.get(i), name, 4096, false)
    }

    pub fn str_max(&self, i: usize, name: &str, max_len: usize) -> VxResult<String> {
        require_str(self.get(i), name, max_len, false)
    }

    pub fn int(&self, i: usize, name: &str, lo: i64, hi: i64) -> VxResult<i64> {
        require_int(self.get(i), name, lo, hi)
    }

    pub fn dict(&self, i: usize, name: &str) -> VxResult<Map<String, Value>> {
        require_dict(self.get(i), name)
    }

    /// Python truthiness (`if confirmed:`), used for flags like `confirmed`, `refresh`, `force`.
    pub fn truthy(&self, i: usize) -> bool {
        truthy(self.get(i))
    }
}

/// `bool(x)` in Python for a JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

pub fn require_str(
    value: &Value,
    name: &str,
    max_len: usize,
    allow_empty: bool,
) -> VxResult<String> {
    match value.as_str() {
        Some(s) if allow_empty || !s.is_empty() => Ok(s.chars().take(max_len).collect()),
        _ => Err(VxError::validation(format!(
            "{name} must be a non-empty string"
        ))),
    }
}

pub fn require_dict(value: &Value, name: &str) -> VxResult<Map<String, Value>> {
    value
        .as_object()
        .cloned()
        .ok_or_else(|| VxError::validation(format!("{name} must be an object")))
}

pub fn require_int(value: &Value, name: &str, lo: i64, hi: i64) -> VxResult<i64> {
    let whole = || VxError::validation(format!("{name} must be a whole number"));
    let n = match value {
        Value::Number(n) => n,
        _ => return Err(whole()),
    };
    let v: f64 = if let Some(i) = n.as_i64() {
        i as f64
    } else if let Some(u) = n.as_u64() {
        u as f64
    } else {
        let f = n.as_f64().ok_or_else(whole)?;
        if f.fract() != 0.0 || !f.is_finite() {
            return Err(whole());
        }
        f
    };
    if !(lo as f64 <= v && v <= hi as f64) {
        return Err(VxError::validation(format!(
            "{name} must be between {lo} and {hi}"
        )));
    }
    Ok(v as i64)
}
