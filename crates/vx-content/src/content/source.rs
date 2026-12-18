//! The contract between the resolver and the sites. Modrinth and CurseForge implement it; tests use a fake. Every
//! method answers in the normalized shapes of `types` and never returns a URL the UI supplied.

use serde_json::Value;
use std::collections::HashMap;
use vx_core::VxResult;

pub trait Source: Send + Sync {
    /// The web client behind it (prefetch asks it for its host and whether the site said to slow down).
    fn http(&self) -> Option<&vx_net::webapi::WebApi> {
        None
    }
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
    /// `{sha1: {project_id, version_id, name, url, size, sha512}}` for the files this site has with exactly those
    /// sha1s. Only Modrinth answers; the others know none.
    fn files_by_hashes(&self, _sha1s: &[String]) -> VxResult<HashMap<String, Value>> {
        Ok(HashMap::new())
    }
}
