//! Controller for the header panels: Downloads, Notifications, Choose instance, Account, Settings
//! and Refresh. Bridge calls run on worker threads; callers hop to the UI thread with `on_ui`
//! before they change Slint properties.

pub mod fixtures;
pub mod page;
pub mod views;

pub use fixtures::{screenshot_fixture, screenshot_panel, screenshot_states, Fixture};
pub use views::*;

use serde_json::{json, Value};
use vx_ui_bridge::{ApiError, Bridge};

/// Side of an account head in the Account menu, in pixels (2x its 28 px slot, sharp on HiDPI).
pub const ACCOUNT_HEAD_PX: u32 = 112;

#[derive(Clone)]
pub struct PanelController {
    bridge: Bridge,
}

impl PanelController {
    pub fn new(bridge: Bridge) -> Self {
        Self { bridge }
    }

    pub fn load_notifications(
        &self,
        done: impl FnOnce(Result<NotificationsView, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("list_notifications", vec![], move |result| {
                done(result.map(|v| notifications_view(&v)));
            });
    }

    /// Live transfers (`list_live_downloads`) plus stopped queue groups (`list_downloads`),
    /// read on one worker so the panel never shows the two lists from different moments.
    pub fn load_downloads(
        &self,
        done: impl FnOnce(Result<DownloadsView, ApiError>) + Send + 'static,
    ) {
        let bridge = self.bridge.clone();
        self.bridge
            .spawn("list_live_downloads", vec![], move |live| {
                let result = live.and_then(|live| {
                    let stopped = bridge.call("list_downloads", vec![])?;
                    Ok(downloads_view(&live, &stopped))
                });
                done(result);
            });
    }

    /// Pauses every running download task. Resolves to how many tasks were paused.
    pub fn pause_all_downloads(&self, done: impl FnOnce(Result<usize, ApiError>) + Send + 'static) {
        self.bridge
            .spawn("pause_all_downloads", vec![], move |result| {
                done(result.map(|v| v["paused"].as_u64().unwrap_or(0) as usize));
            });
    }

    /// Finishes every interrupted, paused or failed download group as one task.
    pub fn resume_all_downloads(
        &self,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("resume_all_downloads", vec![], done);
    }

    pub fn resume_download_group(
        &self,
        group: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("resume_downloads", vec![json!(group)], done);
    }

    pub fn dismiss_download_group(
        &self,
        group: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("dismiss_downloads", vec![json!(group)], done);
    }

    /// Re-runs the failed files of one group, or of every group when `group` is `None`.
    pub fn retry_failed(
        &self,
        group: Option<&str>,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        retry_failed(&self.bridge, group, done);
    }

    pub fn load_accounts(
        &self,
        done: impl FnOnce(Result<AccountsView, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("list_accounts", vec![], move |result| {
            done(result.map(|v| accounts_view(&v)));
        });
    }

    /// The account's head (its skin's front face, 112 px like the header's), or None when it has no skin or the
    /// skin does not decode. The Account menu shows it beside each name.
    pub fn load_account_head(
        &self,
        id: &str,
        done: impl FnOnce(Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>) + Send + 'static,
    ) {
        self.bridge
            .spawn("get_account_skin", vec![json!(id)], move |result| {
                let head = result
                    .ok()
                    .and_then(|value| value.get("data").and_then(Value::as_str).map(str::to_owned))
                    .and_then(|data| {
                        let texture = vx_ui_skin::decode_png_b64(data.trim())?;
                        vx_ui_skin::head::head_pixels(&texture, ACCOUNT_HEAD_PX)
                    });
                done(head);
            });
    }

    pub fn load_instances(
        &self,
        done: impl FnOnce(Result<Vec<InstanceRow>, ApiError>) + Send + 'static,
    ) {
        self.bridge.spawn("list_instances", vec![], move |result| {
            done(result.map(|v| instances_view(&v)));
        });
    }

    pub fn mark_all_read(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge
            .spawn("mark_all_notifications_read", vec![], done);
    }

    /// Removes the notifications that are already read; the unread ones stay.
    pub fn clear_read(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("clear_read_notifications", vec![], done);
    }

    pub fn mark_read(&self, id: &str, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge
            .spawn("mark_notification_read", vec![json!(id)], done);
    }

    pub fn dismiss_notification(
        &self,
        id: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("dismiss_notification", vec![json!(id)], done);
    }

    pub fn activate_account(
        &self,
        id: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("set_active_account", vec![json!(id)], done);
    }

    /// Removes the older copies of every duplicate mod in one instance (`keep_newest_mods`). Resolves to the
    /// bridge result: `message`, `removed`, `kept` and `change_ids`.
    pub fn keep_newest_mods(
        &self,
        instance_id: &str,
        done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
    ) {
        self.bridge
            .spawn("keep_newest_mods", vec![json!(instance_id)], done);
    }

    pub fn check_for_updates(&self, done: impl FnOnce(Result<Value, ApiError>) + Send + 'static) {
        self.bridge.spawn("check_for_updates", vec![], done);
    }
}

/// `retry_failed_downloads` runs the failed files again as one task. It resolves to that task, or to null
/// when nothing had failed. A group argument of `None` sends null, which means every group.
pub fn retry_failed(
    bridge: &Bridge,
    group: Option<&str>,
    done: impl FnOnce(Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn("retry_failed_downloads", retry_failed_args(group), done);
}

fn retry_failed_args(group: Option<&str>) -> Vec<Value> {
    vec![group.map_or(Value::Null, |g| json!(g))]
}

/// Move worker results back to Slint before mutating component properties.
pub fn on_ui<T: slint::ComponentHandle + 'static>(
    weak: slint::Weak<T>,
    f: impl FnOnce(T) + Send + 'static,
) {
    vx_ui_core::upgrade_in_event_loop(weak, f);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_sends_the_group_or_null_for_every_group() {
        assert_eq!(retry_failed_args(None), vec![Value::Null]);
        assert_eq!(retry_failed_args(Some("packs")), vec![json!("packs")]);
    }
}
