//! Controller and view model for the instance detail page.
mod model;
mod screenshot;
mod thumbnails;
mod versions;

pub use model::{display_label, ContentItem, InstanceViewModel, PageStatus, ViewError};
pub use screenshot::{load_fixture, screenshot_states, Fixture};
pub use thumbnails::{bundled_image, decode_source, source_image, Pictures, BUNDLED_PREFIX};
pub use versions::{
    can_change_version, confirm_problems, fit_note, list_versions_call, switch_version_call,
    version_rows, VersionRow, NEEDS_CONFIRMATION, VERSION_CAP,
};

use serde_json::{json, Value};
use slint::{ComponentHandle, Weak};
use vx_ui_bridge::Bridge;
use vx_ui_core::upgrade_in_event_loop;

/// Load real instance data away from the UI thread, then hand the result back
/// to the component's event loop. Missing optional back-end methods stay empty.
#[derive(Clone)]
pub struct InstanceController {
    bridge: Bridge,
}

impl InstanceController {
    pub fn new(bridge: Bridge) -> Self {
        Self { bridge }
    }

    /// `done` gets the view model and its pictures, both built on the worker. Call sites must only
    /// wrap the pictures on the UI thread (`Pictures::image`).
    pub fn load<T: ComponentHandle + 'static>(
        &self,
        weak: Weak<T>,
        instance_id: String,
        done: impl FnOnce(T, Result<InstanceViewModel, ViewError>, Pictures) + Send + 'static,
    ) {
        let bridge = self.bridge.clone();
        let reader = bridge.clone();
        bridge.spawn("get_instance", vec![json!(instance_id)], move |instance| {
            let result = instance
                .map_err(|e| ViewError::Backend(e.message))
                .and_then(|instance| {
                    let mods = if instance["type"] == "horizon" {
                        Value::Null
                    } else {
                        call_required(&reader, "list_mods", &instance_id)?
                    };
                    let packs = call_required(&reader, "packs_view", &instance_id)?;
                    let horizon = if instance["type"] == "horizon" {
                        call_required(&reader, "horizon_native_view", &instance_id)?
                    } else {
                        Value::Null
                    };
                    let health = call_optional(&reader, "check_health", &instance_id);
                    InstanceViewModel::from_backend(&instance, &mods, &packs, &horizon, &health)
                });
            let pictures = result.as_ref().map(Pictures::decode).unwrap_or_default();
            upgrade_in_event_loop(weak, move |ui| done(ui, result, pictures));
        });
    }

    /// Intent names are fixed here so UI events cannot invoke arbitrary APIs.
    pub fn perform<T: ComponentHandle + 'static>(
        &self,
        weak: Weak<T>,
        intent: InstanceIntent,
        done: impl FnOnce(T, Result<Value, ViewError>) + Send + 'static,
    ) {
        let (method, args) = intent.call();
        self.bridge.spawn(method, args, move |result| {
            let result = result.map_err(|e| ViewError::Backend(e.message));
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        });
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum InstanceIntent {
    Launch {
        instance_id: String,
        confirmed: bool,
    },
    ToggleMod {
        instance_id: String,
        path: String,
        enabled: bool,
    },
    ToggleHorizonMod {
        instance_id: String,
        file: String,
        enabled: bool,
    },
    TogglePack {
        instance_id: String,
        pack: String,
        enabled: bool,
    },
    SelectShader {
        instance_id: String,
        pack: String,
    },
    SetBuildProfile {
        instance_id: String,
        profile: String,
    },
    CheckUpdates {
        instance_id: String,
        horizon: bool,
    },
    UpdateMods {
        instance_id: String,
        horizon: bool,
    },
    RemoveMod {
        instance_id: String,
        path: String,
    },
    RemoveHorizonMod {
        instance_id: String,
        file: String,
    },
    RevealMod {
        instance_id: String,
        path: String,
    },
    ExportContent {
        instance_id: String,
    },
    OpenInstanceFolder {
        instance_id: String,
    },
    CheckBase {
        instance_id: String,
    },
    ReviewBuild {
        instance_id: String,
    },
    AddHorizonMod {
        instance_id: String,
    },
    AddPack {
        instance_id: String,
        kind: String,
    },
    PrepareBuild {
        build_id: String,
    },
}

impl InstanceIntent {
    fn call(&self) -> (&'static str, Vec<Value>) {
        match self {
            Self::Launch {
                instance_id,
                confirmed,
            } => (
                "launch_instance",
                vec![json!(instance_id), json!(confirmed)],
            ),
            Self::ToggleMod {
                instance_id,
                path,
                enabled,
            } => (
                "set_mod_enabled",
                vec![json!(instance_id), json!(path), json!(enabled)],
            ),
            Self::ToggleHorizonMod {
                instance_id,
                file,
                enabled,
            } => (
                "horizon_native_toggle",
                vec![json!(instance_id), json!(file), json!(enabled)],
            ),
            Self::TogglePack {
                instance_id,
                pack,
                enabled,
            } => (
                "set_pack_enabled",
                vec![json!(instance_id), json!(pack), json!(enabled)],
            ),
            Self::SelectShader { instance_id, pack } => {
                ("set_active_shader", vec![json!(instance_id), json!(pack)])
            }
            Self::SetBuildProfile {
                instance_id,
                profile,
            } => (
                "horizon_native_set_profile",
                vec![json!(instance_id), json!(profile)],
            ),
            Self::CheckUpdates {
                instance_id,
                horizon,
            } => (
                if *horizon {
                    "horizon_check_updates"
                } else {
                    "check_mod_updates"
                },
                vec![json!(instance_id)],
            ),
            Self::UpdateMods {
                instance_id,
                horizon,
            } => (
                if *horizon {
                    "horizon_update_mods"
                } else {
                    "update_mods"
                },
                vec![json!(instance_id), Value::Null],
            ),
            Self::RemoveMod { instance_id, path } => {
                ("remove_mod", vec![json!(instance_id), json!(path)])
            }
            Self::RemoveHorizonMod { instance_id, file } => (
                "horizon_native_remove",
                vec![json!(instance_id), json!(file)],
            ),
            Self::RevealMod { instance_id, path } => {
                ("horizon_reveal_mod", vec![json!(instance_id), json!(path)])
            }
            Self::ExportContent { instance_id } => {
                ("export_modpack", vec![json!(instance_id), Value::Null])
            }
            Self::OpenInstanceFolder { instance_id } => {
                ("open_instance_folder", vec![json!(instance_id)])
            }
            Self::CheckBase { instance_id } => {
                ("horizon_native_base_status", vec![json!(instance_id)])
            }
            Self::ReviewBuild { instance_id } => (
                "horizon_native_review",
                vec![json!(instance_id), Value::Null],
            ),
            Self::AddHorizonMod { instance_id } => {
                ("horizon_native_add_file", vec![json!(instance_id)])
            }
            Self::AddPack { instance_id, kind } => {
                ("add_pack_file", vec![json!(instance_id), json!(kind)])
            }
            Self::PrepareBuild { build_id } => ("horizon_prepare", vec![json!(build_id)]),
        }
    }
}

fn call_optional(bridge: &Bridge, method: &str, instance_id: &str) -> Value {
    bridge
        .call(method, vec![json!(instance_id)])
        .unwrap_or(Value::Null)
}

fn call_required(bridge: &Bridge, method: &str, instance_id: &str) -> Result<Value, ViewError> {
    bridge
        .call(method, vec![json!(instance_id)])
        .map_err(|e| ViewError::Backend(e.message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intent_names_and_arguments_match_the_bridge_contract() {
        let intent = InstanceIntent::ToggleMod {
            instance_id: "northstar".into(),
            path: "mods/map.jar".into(),
            enabled: false,
        };
        assert_eq!(
            intent.call(),
            (
                "set_mod_enabled",
                vec![json!("northstar"), json!("mods/map.jar"), json!(false)]
            )
        );
    }

    #[test]
    fn export_and_prepare_intents_match_the_ledger_arguments() {
        assert_eq!(
            InstanceIntent::ExportContent {
                instance_id: "northstar".into()
            }
            .call(),
            ("export_modpack", vec![json!("northstar"), Value::Null])
        );
        assert_eq!(
            InstanceIntent::PrepareBuild {
                build_id: "nightly-184".into()
            }
            .call(),
            ("horizon_prepare", vec![json!("nightly-184")])
        );
    }
}
