// "New instance" dialog.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { segmented, select, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';

const KINDS = [['release', 'Releases'], ['snapshot', 'Snapshots'], ['old', 'Old']];
const inKind = (v, kind) => (kind === 'old' ? v.type.startsWith('old') : v.type === kind);

export function newInstanceDialog() {
  let versions = null;
  let kind = 'release';
  let memory = 4096;
  const name = h('input', { class: 'input', type: 'text', maxlength: 64, placeholder: 'Uses the version if left empty', 'aria-label': 'Instance name' });
  const kindHost = h('div', {});
  const versionHost = h('div', { class: 'skeleton dialog-sk' });
  const status = h('p', { class: 'dim' });
  const create = h('button', { class: 'btn btn-primary', type: 'button', disabled: true }, 'Create');
  let picked = null;
  let type = 'vanilla';

  const drawVersions = () => {
    const rows = versions.versions.filter((v) => inKind(v, kind));
    picked = rows[0]?.id ?? null;
    create.disabled = type === 'vanilla' && !picked;
    versionHost.className = '';
    versionHost.replaceChildren(rows.length
      ? select({ name: 'version', label: 'Minecraft version', options: rows.map((v) => [v.id, v.id]), value: picked, onChange: (v) => { picked = v; } })
      : h('p', { class: 'dim' }, 'No versions of this kind.'));
  };
  const drawKinds = () => kindHost.replaceChildren(segmented({ name: 'kind', label: 'Version kind', options: KINDS, value: kind,
    onChange: (k) => { kind = k; if (versions) drawVersions(); } }));

  const load = async () => {
    status.textContent = '';
    try {
      versions = await api.list_versions(false);
      if (versions.stale) status.textContent = 'Could not reach Mojang, showing the saved version list.';
      drawVersions();
    } catch (e) {
      versionHost.className = '';
      versionHost.replaceChildren(h('p', { class: 'badge-bad' }, e.message), h('button', { class: 'btn btn-sm', type: 'button', onclick: load }, 'Try again'));
    }
  };

  const vanillaFields = h('div', { class: 'stack' },
    h('div', { class: 'field' }, h('label', {}, 'Version'), kindHost, versionHost),
    h('div', { class: 'field' }, h('label', {}, 'Memory'), slider({ name: 'memory', label: 'Memory', min: 1, max: 16, step: 0.5, value: memory / 1024, unit: ' GB', onCommit: (v) => { memory = v * 1024; } })),
    status,
    h('p', { class: 'dim' }, 'Game files come straight from Mojang. Playing requires owning Minecraft and accepting its EULA.'));
  const horizonFields = h('p', { class: 'dim', hidden: true }, 'A native Rust version of Minecraft 26.3. It needs Horizon set up once on the Horizon page, using your own copy of Minecraft. Java mods do not run on it.');
  const setType = (t) => {
    type = t;
    vanillaFields.hidden = t !== 'vanilla';
    horizonFields.hidden = t === 'vanilla';
    name.placeholder = t === 'vanilla' ? 'Uses the version if left empty' : 'Horizon';
    create.disabled = t === 'vanilla' && !picked;
  };
  const dlg = openDialog({
    title: 'New instance',
    body: [
      h('div', { class: 'field' }, h('label', {}, 'Name'), name),
      h('div', { class: 'field' }, h('label', {}, 'Type'), segmented({ name: 'type', label: 'Instance type', options: [['vanilla', 'Minecraft'], ['horizon', 'Horizon']], value: type, onChange: setType })),
      vanillaFields, horizonFields,
    ],
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'), create],
  });
  create.addEventListener('click', async () => {
    create.disabled = true;
    try {
      const made = await api.create_instance(type === 'horizon' ? { type, name: name.value.trim() } : { name: name.value.trim(), mc_version: picked, memory_mb: memory });
      dlg.close();
      location.hash = `#/instance?id=${encodeURIComponent(made.id)}`;
    } catch (e) {
      toast.error(e.message);
      create.disabled = false;
    }
  });
  drawKinds();
  load();
}
