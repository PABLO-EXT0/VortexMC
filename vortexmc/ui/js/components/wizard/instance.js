import { api } from '../../api.js';
import { h } from '../dom.js';
import { icon } from '../icons.js';
import { formField } from '../controls.js';
import { banner, skeletonLines } from '../ui.js';
import { t } from '../../i18n.js';

const TYPES = [
  ['vanilla', 'box', t('wizard_instance.vanilla'), t('wizard_instance.plain_minecraft_latest_release')],
  ['modded', 'puzzle', t('wizard_instance.modded'), t('wizard_instance.fabric_ready_for_mods_from_discover')],
  ['fast', 'cpu', t('wizard_instance.fast'), t('wizard_instance.fabric_with_performance_mods_and_tuned')],
  ['horizon', 'zap', t('common.horizon'), t('wizard_instance.the_native_rust_version_of_minecraft')],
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
  root.append(h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, t('wizard_instance.make_your_first_instance')),
    h('p', { class: 'dim' }, t('wizard_instance.an_instance_is_one_copy_of'))));
  const body = h('div', { class: 'stack-lg' }, skeletonLines(3));
  root.append(body);
  ctx.footer({ primary: null });

  api.list_instances().then(({ instances }) => {
    if (ctx.shared.instance || instances.length) { drawDone(ctx.shared.instance ?? instances[0], instances.length); return; }
    drawForm();
  }, (e) => {
    body.replaceChildren(banner({ kind: 'danger', title: t('wizard_instance.could_not_read_your_instances'), body: e.message,
      actions: [h('button', { class: 'btn btn-sm', type: 'button', onclick: () => ctx.next() }, t('wizard_instance.skip_for_now'))] }));
    ctx.footer({ primary: { label: t('wizard_instance.skip_for_now'), onclick: ctx.next } });
  });

  function drawDone(instance, count) {
    body.replaceChildren(h('div', { class: 'card row' }, h('span', { class: 'folder-icon', 'aria-hidden': 'true' }, icon('box')),
      h('div', {}, h('strong', {}, instance.name), h('p', { class: 'dim' }, count > 1 ? t('wizard.more_instances', { count: count - 1 }) : t('wizard_instance.ready_on_the_instances_page')))));
    ctx.footer({ primary: { label: t('common.continue'), onclick: ctx.next } });
  }

  function drawForm() {
    let type = 'vanilla';
    let busy = false;
    let note = null;
    const name = h('input', { class: 'input', type: 'text', maxlength: 64, placeholder: t('wizard_instance.uses_the_version_if_left_empty'), 'aria-label': t('common.instance_name') });
    const cards = h('div', { class: 'choice-grid', role: 'radiogroup', 'aria-label': t('wizard_instance.instance_type') }, TYPES.map(([id, iconName, title, text]) =>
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
        note = banner({ kind: 'danger', title: t('wizard_instance.could_not_create_the_instance'), body: e.message });
        sync();
      }
    };
    function sync() {
      status.replaceChildren(...(note ? [note] : []));
      ctx.footer({
        primary: { label: busy ? t('wizard_instance.creating') : t('wizard_instance.create_instance'), busy, disabled: busy, onclick: create },
        extra: h('button', { class: 'btn btn-ghost', type: 'button', disabled: busy || null, onclick: ctx.next }, t('wizard_instance.skip_for_now')),
      });
    }
    body.replaceChildren(cards, formField({ label: t('wizard_instance.name_optional'), id: 'first-name', control: name }), status);
    sync();
  }
}
