b2 (appearance back end, WIP 9dfa6e2b mostly complete):
- crates/vx-home/src/appearance.rs import_preset: `vx_core::config::merge(...).map_err(VxError::validation)?` -> `...)?` (merge already returns VxResult). Compile bug.
- add_wallpaper id: use format!("{:016x}", rand::random::<u64>()).
- appearance.rs 771 lines (cap 800): split if adding.
- Method shapes: list_wallpapers() -> {wallpapers:[{id,name,path,accent,builtin}],selected}; current_wallpaper() -> {id,path,accent,blurred_path|null}; next_wallpaper() -> {wallpaper,config:{appearance}}; add_wallpaper() picker -> row|null; remove_wallpaper(id) -> {removed}; reset_appearance() -> config; list_appearance_presets() -> {presets:[{name,file}]}; save_appearance_preset(name) -> {name,path}; apply_appearance_preset(name) -> appearance; delete_appearance_preset(name) -> {deleted}; import_appearance_preset() -> {name}|null; export_appearance_preset(name) -> {path}|null; open_appearance_presets_folder() -> {path}.
u7 (accounts/horizon):
1. horizon.slint uses root.loading, not declared: add `in property<bool> loading: false;`.
2. horizon.slint redefines GlassCard/ActionButton inline: import from horizon/glass_card.slint, horizon/action_button.slint.
3. accounts.slint: ListView without std-widgets import; redefines AccountRow/AccountLine/ProfileButton that exist in accounts/*.slint; rows lack y -> overlap.
4. accounts.slint writes to `in` props and binds <=> to them -> in-out; InputType.password; replace x: 70% with px.
5. vx-ui-horizon slint dep lacks image-default-formats -> Image::load_from_path fails, covers never load.
- Open: focus rings, Ely.by error/busy states.
u1 (panels): Rust still uses old task-based pause (use B1 live downloads/pause-all); Slint uses `has-focus` on TouchArea (doesn't exist).
u2 (home): background.slint duplicate width binding; invalid `card-area := self` ids; cross-scope id refs; picker overlay swallows header clicks; slint::Image built on worker thread in load_player (Send violation).
