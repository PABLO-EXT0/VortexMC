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

const fail = (e) => toast.error(e.message || String(e));

export function updatesSection() {
  const body = h('div', { class: 'settings-body' });
  const section = h('section', { class: 'card', id: 'updates' }, h('h2', { class: 'section-title' }, 'Updates'), body);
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
    const ok = await confirmDialog({ title: `Install VortexMC ${status.latest}?`, confirm: 'Download and install',
      body: 'VortexMC downloads the update, checks that it is signed by the maintainer and matches its published checksum, then replaces itself. Close the game first.' });
    if (!ok) return;
    busy = true; progress = progressBar(null); draw();
    const off = store.subscribe((s) => { const t = Object.values(s.tasks).find((x) => x.name === 'Updating VortexMC' && !x.finished); if (t && progress) setProgress(progress, t.progress); });
    try {
      const task = await api.install_update();
      const { state, error } = await waitTask(task.id);
      if (state === 'error') toast.error(error || 'The update failed');
    } catch (e) { fail(e); } finally { off(); busy = false; progress = null; draw(); }
  }

  function result() {
    if (!outcome) return null;
    const folder = button({ label: 'Show the file', size: 'sm', onclick: () => api.open_folder('updates').catch(fail) });
    const quit = button({ label: 'Quit now', size: 'sm', variant: 'primary', onclick: () => api.quit_app().catch(fail) });
    if (outcome.result === 'installer_started') return banner({ kind: 'success', title: 'Installing the update', body: 'VortexMC will close and reopen when it is done.' });
    if (outcome.result === 'replaced') return banner({ kind: 'success', title: `Updated to ${outcome.version}`, body: 'Quit and start VortexMC again to use the new version.', actions: [quit] });
    return banner({ kind: 'info', title: 'Downloaded and verified', body: 'This copy cannot replace itself. The verified file is in the updates folder.', actions: [folder] });
  }

  function state() {
    if (!status) return h('div', { class: 'skeleton dialog-sk' });
    if (status.state === 'unconfigured') return banner({ kind: 'info', title: 'Updates are not set up', body: 'This copy was built without a release source, so it never looks for updates.' });
    if (status.state === 'error') return banner({ kind: 'danger', title: 'Could not check for updates', body: status.message });
    if (status.state === 'available') {
      const a = status.asset;
      return h('div', { class: 'stack' },
        banner({ kind: 'success', title: `VortexMC ${status.latest} is available`, body: `You have ${status.current}.${a ? ` Download: ${formatBytes(a.size)}.` : ''} ${status.message}`.trim(),
          actions: a ? [button({ label: a.kind === 'installer' ? 'Install and restart' : 'Install', variant: 'primary', size: 'sm', icon: 'download', busy, disabled: busy, onclick: install })] : [] }),
        status.notes ? h('div', { class: 'update-notes', tabindex: '0', role: 'region', 'aria-label': 'What changed' }, status.notes) : null,
        progress);
    }
    return h('p', { class: 'dim' }, status.state === 'current' ? `You are up to date (${status.current}).` : `Version ${status.current}. Not checked yet.`,
      status.checked_at ? ` Last checked ${formatWhen(status.checked_at, { lower: true })}.` : '');
  }

  function draw() {
    const key = document.activeElement?.dataset?.key;
    const l = store.get().config.launcher;
    body.replaceChildren(...[
      state(), result(),
      status?.state === 'unconfigured' ? null : h('div', { class: 'row' }, button({ label: 'Check now', icon: 'refresh-cw', busy: busy && !progress, disabled: busy, onclick: check })),
      field('Check automatically', toggle({ name: 'check_updates', label: 'Check for updates automatically', checked: l.check_updates, onChange: (v) => api.set_config({ launcher: { check_updates: v } }).then(adopt, fail) }),
        'About every 6 hours VortexMC asks its GitHub release page if a newer version exists. Nothing about you is sent.')].filter(Boolean));
    if (key) body.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus();
  }

  on('update', (s) => { if (section.isConnected) apply(s); });
  on('update_result', (r) => { outcome = r; if (section.isConnected) draw(); });
  draw();
  api.get_integrations().then((i) => apply(i.update), fail);
  return section;
}
