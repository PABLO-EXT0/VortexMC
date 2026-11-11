// What the Home page shows about the launcher itself. This is the bundled copy: the card shows it at once and offline, and replaces it with the
// notes GitHub holds for the running release when "check for updates" is on (services/release_notes.py). TIPS are always local text.
// Keep CHANGELOG short (newest first) and write TIPS only about things that exist.
// Every release adds its entry here: tests/test_whatsnew_in_step.py fails when the newest entry is not the running version.
import { t } from './i18n.js';
export const CHANGELOG = [
  { version: '1.0.8', date: '2026-11-11', items: [
    t('whatsnew.v108_more_layouts'),
    t('whatsnew.v108_tabs_and_home'),
    t('whatsnew.v108_glass_and_icon'),
  ] },
  { version: '1.0.7', date: '2026-11-08', items: [
    t('whatsnew.v107_disk_usage'),
    t('whatsnew.v107_home_fixes'),
  ] },
  { version: '1.0.6', date: '2026-11-08', items: [
    t('whatsnew.v106_ely_accounts'),
    t('whatsnew.v106_horizon_skins_profiles'),
    t('whatsnew.v106_import_health'),
  ] },
  { version: '1.0.5', date: '2026-11-07', items: [
    t('whatsnew.v105_glass_layouts'),
    t('whatsnew.v105_more_importers'),
  ] },
  { version: '1.0.4', date: '2026-11-07', items: [
    t('whatsnew.v104_linux_folder_crash'),
    t('whatsnew.v104_unofficial_mods'),
  ] },
  { version: '1.0.3', date: '2026-11-07', items: [
    t('whatsnew.v103_world_transfer'),
    t('whatsnew.v103_smaller_linux'),
  ] },
  { version: '1.0.1', date: '2026-11-06', items: [
    t('whatsnew.v101_maintenance'),
  ] },
  { version: '1.0.0', date: '2026-11-06', items: [
    t('whatsnew.v100_first_release'),
    t('whatsnew.v100_long_paths'),
    t('whatsnew.v100_signed_updates'),
  ] },
  { version: '0.1.0', date: '', items: [
    t('whatsnew.a_home_page_with_your_last'),
    t('whatsnew.a_first_run_setup_and_a'),
    t('whatsnew.a_checker_that_looks_for_broken'),
  ] },
];

export const TIPS = [
  t('whatsnew.press_ctrl_k_to_jump_to'),
  t('whatsnew.press_ctrl_to_open_settings_from'),
  t('whatsnew.a_colored_dot_on_a_play'),
  'New instance > Fast adds performance mods and a memory setting that fits your computer.',
  t('whatsnew.back_up_a_world_from_the'),
  'Turn on Rich Presence in Settings > Launcher to show what you play on Discord.',
  t('whatsnew.dropping_a_mod_in_by_hand'),
];

// Exact version match ('1.0.10' must never match the 1.0.1 entry); a build with no entry of its own (a dev or mock
// version) gets the newest entry that is not newer than it, never an arbitrary one.
const parts = (v) => String(v).split(/[-+]/)[0].split('.').map((n) => parseInt(n, 10) || 0);
const cmp = (a, b) => { const x = parts(a), y = parts(b); for (let i = 0; i < 3; i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) - (y[i] || 0); } return 0; };
export const changelogFor = (version) =>
  CHANGELOG.find((c) => cmp(c.version, version) === 0) ?? CHANGELOG.find((c) => cmp(c.version, version) < 0) ?? CHANGELOG[0];

// The same tip all day, a new one tomorrow.
export const tipOfTheDay = (date = new Date()) => TIPS[Math.floor(date.getTime() / 86400000) % TIPS.length];
