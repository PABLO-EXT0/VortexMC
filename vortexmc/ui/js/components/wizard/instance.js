import { api } from '../../api.js';
import { h } from '../dom.js';
import { icon } from '../icons.js';
import { formField } from '../controls.js';
import { banner, skeletonLines } from '../ui.js';

const TYPES = [
  ['vanilla', 'box', 'Vanilla', 'Plain Minecraft, latest release.'],
  ['modded', 'puzzle', 'Modded', 'Fabric, ready for mods from Discover.'],
  ['fast', 'cpu', 'Fast', 'Fabric with performance mods and tuned memory.'],
  ['horizon', 'zap', 'Horizon', 'The native Rust version of Minecraft. Needs a one-time setup.'],
];

// Versions come from the same lists as New instance: the latest release, or for Fabric the newest release it supports.
async function pickVersion(type) {
  const versions = await api.list_versions(false);
  const releases = versions.versions.filter((v) => v.type === 'release');
  if (type === 'vanilla') return versions.latest.release;
  const games = new Set((await api.list_loader_games('fabric', false)).versions);
  const found = releases.find((v) => games.has(v.id));
  if (!found) throw new Error('Fabric does not list a Minecraft release yet.');
  return found.id;
}

export function instanceStep(root, ctx) {
  root.append(h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, 'Make your first instance'),
    h('p', { class: 'dim' }, 'An instance is one copy of the game with its own version, mods and worlds. Game files download the first time you press Play.')));
  const body = h('div', { class: 'stack-lg' }, skeletonLines(3));
  root.append(body);
  ctx.footer({ primary: null });

  api.list_instances().then(({ instances }) => {
    if (ctx.shared.instance || instances.length) { drawDone(ctx.shared.instance ?? instances[0], instances.length); return; }
    drawForm();
  }, (e) => {
    body.replaceChildren(banner({ kind: 'danger', title: 'Could not read your instances', body: e.message,
      actions: [h('button', { class: 'btn btn-sm', type: 'button', onclick: () => ctx.next() }, 'Skip for now')] }));
    ctx.footer({ primary: { label: 'Skip for now', onclick: ctx.next } });
  });

  function drawDone(instance, count) {
    body.replaceChildren(h('div', { class: 'card row' }, h('span', { class: 'folder-icon', 'aria-hidden': 'true' }, icon('box')),
      h('div', {}, h('strong', {}, instance.name), h('p', { class: 'dim' }, count > 1 ? `and ${count - 1} more instance${count > 2 ? 's' : ''}` : 'Ready on the Instances page'))));
    ctx.footer({ primary: { label: 'Continue', onclick: ctx.next } });
  }

  function drawForm() {
    let type = 'vanilla';
    let busy = false;
    let note = null;
    const name = h('input', { class: 'input', type: 'text', maxlength: 64, placeholder: 'Uses the version if left empty', 'aria-label': 'Instance name' });
    const cards = h('div', { class: 'choice-grid', role: 'radiogroup', 'aria-label': 'Instance type' }, TYPES.map(([id, iconName, title, text]) =>
      h('label', { class: 'choice' },
        h('input', { type: 'radio', name: 'first-type', value: id, checked: id === type, onchange: () => { type = id; note = null; sync(); } }),
        h('span', { class: 'choice-card' }, icon(iconName), h('strong', {}, title), h('span', { class: 'dim' }, text)))));
    const status = h('div', { role: 'status' });
    const create = async () => {
      busy = true; note = null; sync();
      try {
        let made;
        if (type === 'horizon') made = await api.create_instance({ type: 'horizon', name: name.value.trim() });
        else {
          const mc = await pickVersion(type);
          if (type === 'fast') made = (await api.create_fast_instance({ name: name.value.trim(), mc_version: mc })).instance;
          else made = await api.create_instance({ name: name.value.trim(), mc_version: mc, loader: type === 'modded' ? 'fabric' : '', loader_version: '' });
        }
        ctx.shared.instance = made;
        ctx.next();
      } catch (e) {
        busy = false;
        note = banner({ kind: 'danger', title: 'Could not create the instance', body: e.message });
        sync();
      }
    };
    function sync() {
      status.replaceChildren(...(note ? [note] : []));
      ctx.footer({
        primary: { label: busy ? 'Creating' : 'Create instance', busy, disabled: busy, onclick: create },
        extra: h('button', { class: 'btn btn-ghost', type: 'button', disabled: busy || null, onclick: ctx.next }, 'Skip for now'),
      });
    }
    body.replaceChildren(cards, formField({ label: 'Name (optional)', id: 'first-name', control: name }), status);
    sync();
  }
}
