"""packaging/release_notes.py: the CI release reads the current version's CHANGELOG section, and refuses a bump without one."""
import importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location("release_notes", Path(__file__).parent.parent / "packaging" / "release_notes.py")
rn = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rn)

LOG = """# Changelog

## [Unreleased]

## [1.0.10] - 2026-12-01
### Fixed
- Ten.

## [1.0.1] - 2026-11-06
### Changed
- One.

## [1.0.0] - 2026-11-06
"""


def test_the_exact_version_section_only():
    assert rn.section(LOG, "1.0.1") == "### Changed\n- One."
    assert rn.section(LOG, "1.0.10") == "### Fixed\n- Ten."


def test_missing_or_empty_sections_are_empty():
    assert rn.section(LOG, "1.0.2") == "" and rn.section(LOG, "1.0.0") == "" and rn.section(LOG, "1.0") == ""


def test_the_repository_changelog_has_the_current_version():
    from vortexmc import __version__
    assert rn.section((Path(__file__).parent.parent / "CHANGELOG.md").read_text(encoding="utf-8"), __version__)
