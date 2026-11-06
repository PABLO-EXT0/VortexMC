// What the Home page shows about the launcher itself. Local text only: nothing here is fetched.
// Keep CHANGELOG short (newest first) and write TIPS only about things that exist.
import { t } from './i18n.js';
export const CHANGELOG = [
  { version: '1.0.1', date: '2026-11-06', items: [
    'Maintenance release that also checks the in-app updater end to end.',
  ] },
  { version: '1.0.0', date: '2026-11-06', items: [
    'First stable release of VortexMC.',
    'Fixed very long file paths on Windows.',
    'Signed in-app updates: check and install from Settings.',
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

export const changelogFor = (version) => CHANGELOG.find((c) => version.startsWith(c.version)) ?? CHANGELOG[0];

// The same tip all day, a new one tomorrow.
export const tipOfTheDay = (date = new Date()) => TIPS[Math.floor(date.getTime() / 86400000) % TIPS.length];
