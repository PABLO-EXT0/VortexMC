// Settings > Launcher: window behavior and Discord. Every switch saves at once.
import { api, on } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { field, segmented, toggle } from '../../components/controls.js';
import { badge } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const DISCORD = {
  off: [t('common.off'), ''], idle: [t('settings_launcher.ready_shows_while_you_play'), 'info'], connected: [t('settings_launcher.showing_now'), 'ok'],
  unavailable: [t('settings_launcher.discord_is_not_running'), 'warn'], not_configured: [t('settings_launcher.needs_an_application_id'), 'warn'],
};

export function launcherSection() {
  const body = h('div', { class: 'settings-body' });
  const section = h('section', { class: 'card' }, h('h2', { class: 'section-title' }, t('settings_launcher.launcher')), body);
  let integrations = null;

  const save = (patch) => api.set_config({ launcher: patch }).then((c) => { adopt(c); return refresh(); }, fail);

  function draw() {
    const l = store.get().config.launcher;
    const key = document.activeElement?.dataset?.key;
    if (!integrations) { body.replaceChildren(h('div', { class: 'skeleton dialog-sk' })); return; }   // never flash a wrong hint
    const tray = integrations.tray;
    const d = integrations.discord;
    const [label, kind] = DISCORD[d.state] ?? DISCORD.off;
    body.replaceChildren(
      field(t('settings_launcher.start_on'), segmented({ name: 'start_on', label: t('settings_launcher.start_on'), value: l.start_on, onChange: (v) => save({ start_on: v }),
        options: [['last', t('settings_launcher.last_page')], ['home', t('settings_launcher.home')]] }), t('settings_launcher.last_page_also_brings_back_the')),
      field(t('settings_launcher.prefetch'), toggle({ name: 'prefetch', label: t('settings_launcher.prefetch_on_hover'), checked: l.prefetch, disabled: store.get().config.ui.lite, onChange: (v) => save({ prefetch: v }) }),
        store.get().config.ui.lite ? t('settings_launcher.off_while_lite_mode_is_on') : t('settings_launcher.loads_version_and_update_information_when')),
      field(t('settings_launcher.minimize_while_playing'), toggle({ name: 'minimize_on_launch', label: t('settings_launcher.minimize_while_playing'), checked: l.minimize_on_launch, onChange: (v) => save({ minimize_on_launch: v }) }),
        t('settings_launcher.hides_the_launcher_when_the_game')),
      field(t('settings_launcher.tray_icon'), toggle({ name: 'tray', label: t('settings_launcher.tray_icon'), checked: l.tray, disabled: !tray.supported, onChange: (v) => save({ tray: v }) }),
        tray.supported ? t('settings_launcher.adds_an_icon_to_the_notification') : t('settings_launcher.available_on_windows')),
      field(t('settings_launcher.keep_running_in_the_tray_when'), toggle({ name: 'close_to_tray', label: t('settings_launcher.keep_running_in_the_tray_when'), checked: l.close_to_tray, disabled: !tray.supported || !l.tray, onChange: (v) => save({ close_to_tray: v }) }),
        t('settings_launcher.the_close_button_hides_the_window')),
      field(t('settings_launcher.discord_rich_presence'), h('div', { class: 'integration-state' }, badge(label, kind, { dot: true }),
        toggle({ name: 'discord_rpc', label: t('settings_launcher.discord_rich_presence'), checked: l.discord_rpc, disabled: !d.configured, onChange: (v) => save({ discord_rpc: v }) })),
        d.configured ? t('settings_launcher.shows_on_your_discord_profile_while')
          : t('settings_launcher.discord_id_hint')),
      field(t('settings_launcher.what_it_shows'), segmented({ name: 'discord_detail', label: t('settings_launcher.what_discord_shows'), value: l.discord_detail, onChange: (v) => save({ discord_detail: v }),
        options: [['minimal', t('settings_launcher.playing_minecraft')], ['full', t('settings_launcher.instance_and_version')]] }),
        t('settings_launcher.never_sent_your_account_name_server')));
    if (key) body.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus();
  }

  async function refresh() {
    try { integrations = await api.get_integrations(); } catch (e) {
      fail(e);
      integrations ??= { tray: { supported: false, active: false }, discord: { configured: false, state: 'off', message: '' } };
    }
    draw();
  }

  on('presence', (d) => { if (integrations && section.isConnected) { integrations = { ...integrations, discord: d }; draw(); } });
  draw();
  refresh();
  return section;
}
