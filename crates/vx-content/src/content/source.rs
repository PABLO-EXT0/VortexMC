//! The contract between the resolver and the sites. Modrinth and CurseForge implement it; tests use a fake. Every
//! method answers in the normalized shapes of `types` and never returns a URL the UI supplied.

use serde_json::Value;
use std::collections::HashMap;
use vx_core::VxResult;

pub trait Source: Send + Sync {
    /// (hits, total, stale)
    #[allow(clippy::too_many_arguments)]
    fn search(
        &self,
        query: &str,
        kind: &str,
        mc: &str,
        loaders: &[String],
        category: &str,
        sort: &str,
        offset: i64,
        limit: i64,
    ) -> VxResult<(Vec<Value>, i64, bool)>;
    fn versions(&self, project_id: &str, mc: &str, loaders: &[String]) -> VxResult<Vec<Value>>;
    /// `project_id` may be empty when only the version id is known
    fn version(&self, project_id: &str, version_id: &str) -> VxResult<Value>;
    fn titles(&self, ids: &[String]) -> VxResult<HashMap<String, String>>;
    fn categories(&self, kind: &str) -> VxResult<Vec<Value>>;
}
