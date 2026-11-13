# Skin override by skin-loading mods: plan (approved; implemented)

Implemented as `services/skin_override.py` (ids: customskinloader, skinport, offlineskins) plus 4 lines in `launch.py` `_start_horizon`. No bridge method added: the UI shows it as a launch-log note. Questions below were settled by the owner ("make it work").

## How a skin is applied today
Skins belong to the **account**, not the instance. `SkinRouter` (`services/local_skins.py`) picks the store by account type:

| Account | Where the chosen skin lives | How it reaches the game |
|---|---|---|
| Microsoft | Mojang's skin service (`services/skins.py`, `upload`) | The game's own session; the launcher writes nothing into the game folder |
| Ely.by | `skins_ely/` copy + Ely.by | authlib-injector agent (`launch.py` ~255, `_start_minecraft`) |
| Offline | `skins_local/<id>.png` (`LocalSkins`) | **Vanilla/loader launches: not passed to the game at all** (launcher-only preview). **Horizon: yes**, `launch.py:284` `self.look(...)` -> `horizon.plan(..., look)` -> `offline_skin_env()` (`horizon.py:67-71`, used at `horizon.py:346`) sets `HORIZON_OFFLINE_SKIN` and `HORIZON_OFFLINE_SKIN_MODEL` |

So the only place the launcher hands a skin file to a game is the Horizon launch for offline and Ely.by accounts.
Microsoft skins are server-side and can't be per-instance; vanilla launches never carry the launcher skin.

## Detection (by mod id, never by filename)
- Reuse `ModIndex.read(folder, tracked)` (`services/health_scan.py`): it returns each mod with its on/off state (`x.jar` on, `x.jar.disabled` off) and its metadata from `modmeta.read_mod` (`fabric.mod.json`, `quilt.mod.json`, `META-INF/mods.toml`, `neoforge.mods.toml`).
- A mod counts when it is **enabled** and one of its `ids` is in a small allow-list: `customskinloader`, `skinport`, `skinlayers3d` is NOT included (it only renders layers). Initial list, to be confirmed by you: `customskinloader`, `skinport`, `fabricskinsloader`.
- No mods folder, unreadable jar, or no match: not detected (safe default = launcher skin as before).

## Where the decision happens
One pure function `skin_overridden_by(instance_folder) -> str | None` (new, in `services/skin_override.py`) returns the mod's display name or `None`.
- `launch.py:284`: `look = self.look(account, refresh=True) if self.look else {}` becomes `look = {} if skin_overridden_by(game_dir) else <same>`, and a session note says which mod won. This is the one-line backend edit (plus the new small module and import).
- Vanilla/loader launches and Microsoft accounts need no change (the launcher never writes a skin there).
- Ely.by on non-Horizon launches: the injector stays; I'd leave it and say so in the UI note, because dropping it would break Ely.by sign-in.

## Disabled or removed
The check runs at every launch against the folder as it is then. Disable or delete the mod and the very next launch uses the launcher's skin again. Nothing is stored, so nothing can go stale.

## UI
- Skins page (and the instance Overview for Horizon): a small note, "Overridden by CustomSkinLoader in this instance", shown only when an instance is selected and the mod is on. Needs a new read-only bridge method; **that is an addition to the frozen bridge**, so it needs your OK. Alternative with no bridge change: show the note only in the launch session log.
- New i18n string in every locale file.

## Tests
`tests/test_skin_override.py`: mod present and enabled -> name returned and `look` empty; mod present as `.jar.disabled` -> `None`; no mod / renamed jar with the same id still detected / unreadable jar -> as stated.

## Questions for you
1. Allow-list ids: OK as above, or give me your list?
2. Bridge addition for the UI note, or log-only?
3. Edit scope: `launch.py` (1 line) + new `services/skin_override.py`, OK under the "ask before backend" rule?
