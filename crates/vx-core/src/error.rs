//! Typed errors (core/errors.py) and the bridge envelope (api_util.bridge).
//!
//! Every handler returns `Result<Value, VxError>`; [`envelope`] turns it into `{ok:true,data}` or
//! `{ok:false,error:{code,message,details}}`, exactly the shapes the UI reads.

use serde_json::{json, Map, Value};

/// A failure the UI may show. `code` is one of the Python error classes' codes.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{message}")]
pub struct VxError {
    pub code: &'static str,
    pub message: String,
    pub details: Map<String, Value>,
}

macro_rules! kinds {
    ($($fn:ident => $code:literal),* $(,)?) => {
        impl VxError {
            $(pub fn $fn(message: impl Into<String>) -> Self { Self::new($code, message) })*
        }
        /// Every error code the Python side can produce.
        pub const ERROR_CODES: &[&str] = &[$($code),*];
    };
}

kinds! {
    error => "error",
    validation => "validation",
    not_found => "not_found",
    network => "network",
    rate_limited => "rate_limited",
    fs => "fs",
    not_configured => "not_configured",
    cancelled => "cancelled",
    confirm_required => "confirm_required",
    internal => "internal",
}

impl VxError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: Map::new(),
        }
    }

    /// Attach `details` (must be a JSON object; anything else is ignored, as Python's `details or {}`).
    pub fn with_details(mut self, details: Value) -> Self {
        if let Value::Object(m) = details {
            self.details = m;
        }
        self
    }

    /// RateLimited is a NetworkError in Python (`except NetworkError` catches both).
    pub fn is_network(&self) -> bool {
        matches!(self.code, "network" | "rate_limited")
    }

    pub fn to_value(&self) -> Value {
        json!({"code": self.code, "message": self.message, "details": Value::Object(self.details.clone())})
    }
}

pub type VxResult<T> = Result<T, VxError>;

/// The bridge envelope for a handler's outcome.
pub fn envelope(result: VxResult<Value>) -> Value {
    match result {
        Ok(data) => json!({"ok": true, "data": data}),
        Err(e) => {
            tracing::warn!(target: "vortexmc.api", "failed: {}", e.message);
            json!({"ok": false, "error": e.to_value()})
        }
    }
}

/// What a handler that crashed (panicked or hit an unexpected error) returns, redacted like Python's
/// `Unexpected error in {name}: {e}`.
pub fn internal_envelope(method: &str, what: &str) -> Value {
    let message =
        crate::security::redact_text(&format!("Unexpected error in {method}: {what}"), &[]);
    json!({"ok": false, "error": {"code": "internal", "message": message, "details": {}}})
}

impl From<std::io::Error> for VxError {
    fn from(e: std::io::Error) -> Self {
        VxError::fs(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_shapes() {
        assert_eq!(envelope(Ok(json!(1))), json!({"ok": true, "data": 1}));
        let e = VxError::validation("bad").with_details(json!({"a": 1}));
        assert_eq!(
            envelope(Err(e)),
            json!({"ok": false, "error": {"code": "validation", "message": "bad", "details": {"a": 1}}})
        );
        let v = internal_envelope("m", "access_token=abcdefghijkl");
        assert_eq!(v["error"]["code"], "internal");
        assert!(!v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("abcdefghijkl"));
    }
}
