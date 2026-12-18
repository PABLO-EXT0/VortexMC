# InstanceState global (owner: instance-a)

Declared in crates/vx-ui-slint/ui/host/instance.slint, filled by crates/vx-shell/src/pages/instance.rs.

## Properties (in-out)
Overview and content: instance-name, subtitle, content-tab, detail-mode, page-status, error-message, playtime,
sessions, worlds, screenshots, minecraft-version, loader, instance-type, base-build, build-profile, last-played,
health-title, health-detail, health-tone, mod-name, mod-version, mod-file, mod-game-version, mod-build, mod-enabled,
mod-state, is-horizon, profile-menu-open, item-names, item-details, item-files, item-ids, item-enabled,
item-thumbnails ([image]), cover (image).
Added for settings, servers and health:
- save-error: string. Message from the last action (launch, toggle, save, join). Empty when there is none.
- java-options: string. The instance's jvm_args, from get_instance.
- appearance-preset: string. The instance's appearance_preset id; "" = global.
- appearance-preset-ids / appearance-preset-names: [string]. From list_appearance_presets (data.presets).
- health-finding-id: string. First health finding id, for open-finding-content.

## Callbacks (InstanceState.<name>(...), Rust fills them in pages/instance.rs)
- launch()
- retry()
- toggle-item(path, enabled)
- open-folder(), export-content(), check-updates()
- select-profile(profile)
- join-server(address)            -> launch_instance(id, false, null, address). Servers row action.
- launch-safe-mode()              -> launch_safe_mode(id)
- open-finding-content(finding)   -> open_finding_content(id, finding)
- set-appearance-preset(preset)   -> update_instance(id, {appearance_preset}, false)
- save-java-options(text)         -> update_instance(id, {jvm_args}, confirmed when text is not empty)

Instance-b: bind the worlds/screenshots/servers/backups/diagnostics/settings tabs to these, or to InstanceMoreState
(unchanged). Do not rename the properties above.

## Status (w2)
- Informational. The InstanceState properties and callbacks are unchanged.
