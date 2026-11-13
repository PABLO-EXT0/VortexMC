"""Skin order: a skin-loading mod in the instance wins; with none on, the launcher's skin is used."""
import json
import zipfile

from vortexmc.services.skin_override import skin_mod_in


def jar(path, mod_id, name="Some Mod"):
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("fabric.mod.json", json.dumps({"schemaVersion": 1, "id": mod_id, "version": "1.0", "name": name}))


def test_enabled_skin_mod_is_found_by_id_not_by_file_name(tmp_path):
    jar(tmp_path / "mods" / "totally-unrelated-name.jar", "customskinloader", "CustomSkinLoader")
    assert skin_mod_in(tmp_path) == "CustomSkinLoader"


def test_disabled_skin_mod_does_not_count(tmp_path):
    jar(tmp_path / "mods" / "csl.jar.disabled", "customskinloader")
    assert skin_mod_in(tmp_path) is None


def test_no_skin_mod_means_launcher_skin(tmp_path):
    assert skin_mod_in(tmp_path) is None                      # no mods folder
    jar(tmp_path / "mods" / "customskinloader.jar", "sodium")  # named like the mod, but is not
    (tmp_path / "mods" / "broken.jar").write_bytes(b"not a jar")
    assert skin_mod_in(tmp_path) is None
