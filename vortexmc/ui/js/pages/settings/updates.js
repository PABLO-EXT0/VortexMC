// Settings > Updates: check, read what changed, install. Installing always waits for a click and a confirmation.
import { api, on } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { field, toggle } from '../../components/controls.js';
import { confirmDialog } from '../../components/dialog.js';
import { formatBytes, formatWhen } from '../../components/format.js';
import { banner, button, progressBar, setProgress } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t as tr } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));

export function updatesSection() {
  const body = h('div', { class: 'settings-body' });
  const section = h('section', { class: 'card', id: 'updates' }, h('h2', { class: 'section-title' }, tr('settings_updates.updates')), body);
  let status = null;
  let busy = false;
  let outcome = null;       // what the last install did, shown until the page is left
  let progress = null;

  const apply = (s) => { status = s; draw(); };
  const check = async () => {
    busy = true; draw();
    try { apply(await api.check_for_updates()); } catch (e) { fail(e); } finally { busy = false; draw(); }
  };

  async function install() {
    const ok = await confirmDialog({ title: tr('settings_updates.install_vortexmc_latest', { latest: status.latest }), confirm: tr('settings_updates.download_and_install'),
      body: tr('settings_updates.vortexmc_downloads_the_update_checks_that') });
    if (!ok) return;
    busy = true; progress = progressBar(null); draw();
    const off = store.subscribe((s) => { const t = Object.values(s.tasks).find((x) => x.name === 'Updating VortexMC' && !x.finished); if (t && progress) setProgress(progress, t.progress); });
    try {
      const task = await api.install_update();
      const { state, error } = await waitTask(task.id);
      if (state === 'error') toast.error(error || tr('settings_updates.the_update_failed'));
    } catch (e) { fail(e); } finally { off(); busy = false; progress = null; draw(); }
  }

  function result() {
    if (!outcome) return null;
    const folder = button({ label: tr('settings_updates.show_the_file'), size: 'sm', onclick: () => api.open_folder('updates').catch(fail) });
    const quit = button({ label: tr('settings_updates.quit_now'), size: 'sm', variant: 'primary', onclick: () => api.quit_app().catch(fail) });
    if (outcome.result === 'installer_started') return banner({ kind: 'success', title: tr('settings_updates.installing_the_update'), body: tr('settings_updates.vortexmc_will_close_and_reopen_when') });
    if (outcome.result === 'replaced') return banner({ kind: 'success', title: tr('settings_updates.updated_to_version', { version: outcome.version }), body: tr('settings_updates.quit_and_start_vortexmc_again_to'), actions: [quit] });
    return banner({ kind: 'info', title: tr('settings_updates.downloaded_and_verified'), body: tr('settings_updates.this_copy_cannot_replace_itself_the'), actions: [folder] });
  }

  function state() {
    if (!status) return h('div', { class: 'skeleton dialog-sk' });
    if (status.state === 'unconfigured') return banner({ kind: 'info', title: tr('settings_updates.updates_are_not_set_up'), body: tr('settings_updates.this_copy_was_built_without_a') });
    if (status.state === 'error') return banner({ kind: 'danger', title: tr('settings_updates.could_not_check_for_updates'), body: status.message });
    if (status.state === 'available') {
      const a = status.asset;
      return h('div', { class: 'stack' },
        banner({ kind: 'success', title: tr('common.vortexmc_latest_is_available', { latest: status.latest }), body: [tr('settings_updates.you_have_current', { current: status.current }), a ? tr('settings_updates.download_bytes', { bytes: formatBytes(a.size) }) : '', status.message].filter(Boolean).join(' '),
          actions: a ? [button({ label: a.kind === 'installer' ? tr('settings_updates.install_and_restart') : tr('common.install'), variant: 'primary', size: 'sm', icon: 'download', busy, disabled: busy, onclick: install })] : [] }),
        status.notes ? h('div', { class: 'update-notes', tabindex: '0', role: 'region', 'aria-label': tr('settings_updates.what_changed') }, status.notes) : null,
        progress);
    }
    return h('p', { class: 'dim' }, [status.state === 'current' ? tr('settings_updates.you_are_up_to_date_current', { current: status.current }) : tr('settings_updates.version_current_not_checked_yet', { current: status.current }),
      status.checked_at ? tr('settings_updates.last_checked_when', { when: formatWhen(status.checked_at, { lower: true }) }) : ''].filter(Boolean).join(' '));
  }

  function draw() {
    const key = document.activeElement?.dataset?.key;
    const l = store.get().config.launcher;
    body.replaceChildren(...[
      state(), result(),
      status?.state === 'unconfigured' ? null : h('div', { class: 'row' }, button({ label: tr('settings_updates.check_now'), icon: 'refresh-cw', busy: busy && !progress, disabled: busy, onclick: check })),
      field(tr('settings_updates.check_automatically'), toggle({ name: 'check_updates', label: tr('settings_updates.check_for_updates_automatically'), checked: l.check_updates, onChange: (v) => api.set_config({ launcher: { check_updates: v } }).then(adopt, fail) }),
        tr('settings_updates.about_every_6_hours_vortexmc_asks'))].filter(Boolean));
    if (key) body.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus();
  }

  on('update', (s) => { if (section.isConnected) apply(s); });
  on('update_result', (r) => { outcome = r; if (section.isConnected) draw(); });
  draw();
  api.get_integrations().then((i) => apply(i.update), fail);
  return section;
}
