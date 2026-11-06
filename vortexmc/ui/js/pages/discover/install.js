// Install flow: plan (dependencies, problems) -> confirm if needed -> background install -> result.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { select } from '../../components/controls.js';
import { banner } from '../../components/ui.js';
import { projectIcon } from '../../components/contentcard.js';
import { openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { openPage } from '../../components/external.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';

// One-click stays one click: a dialog appears only when there is something to decide. It resolves true (confirm) or false (cancel); `confirm: null` shows a single Close button.
function ask({ title, body, confirm, danger = false, extra = [] }) {
  return new Promise((resolve) => {
    let answer = false;
    const dlg = openDialog({ title, body, actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, confirm ? t('common.cancel') : t('common.close')),
      ...extra.map((b) => b(() => dlg.close())),
      ...(confirm ? [h('button', { class: `btn ${danger ? 'btn-danger' : 'btn-primary'}`, type: 'button', onclick: () => { answer = true; dlg.close(); } }, confirm)] : []),
    ] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}

const problemList = (problems) => h('div', { class: 'stack' }, problems.map((p) => banner({ kind: p.level === 'blocking' ? 'danger' : 'warning', body: p.message })));

function itemList(items) {
  return h('ul', { class: 'list plan-list', 'aria-label': t('discover_install.what_will_be_added') }, items.filter((i) => i.action !== 'skip').map((i) => h('li', { class: 'list-row' },
    projectIcon({ source: i.source, id: i.project_id, title: i.title }, 'plan-icon'),
    h('div', { class: 'list-main' }, h('span', {}, i.title), h('span', { class: 'dim mod-sub' }, i.version)),
    i.role === 'dependency' ? h('span', { class: 'dim' }, t('discover_install.required_by_it')) : null,
    i.action === 'replace' ? h('span', { class: 'dim' }, t('discover_install.replaces_the_installed_version')) : null)));
}

export async function pickWorld(instance) {
  const worlds = await api.list_instance_worlds(instance.id);
  if (!worlds.length) {
    await ask({ title: t('discover_install.no_worlds_yet'), body: h('p', { class: 'dim' }, t('discover_install.data_packs_belong_to_a_world')) });
    return null;
  }
  let world = worlds[0];
  const picker = select({ name: 'pick-world', label: t('common.world'), value: world, options: worlds.map((w) => [w, w]), onChange: (v) => { world = v; } });
  const yes = await ask({ title: t('discover_install.which_world'), body: h('div', { class: 'stack' }, h('p', { class: 'dim' }, t('discover_install.the_data_pack_is_added_to')), picker), confirm: t('common.continue') });
  return yes ? world : null;
}

// Returns true when something was installed.
export async function installFlow({ instance, hit, versionId = '', onTask }) {
  try {
    let world = '';
    if (hit.kind === 'datapack') {
      world = await pickWorld(instance);
      if (world == null) return false;
    }
    const args = [instance.id, hit.source, hit.id, hit.kind];
    const plan = await api.plan_content_install(...args, versionId, world);
    const page = hit.page ? [(close) => h('button', { class: 'btn', type: 'button', onclick: () => { openPage(hit.page); close(); } }, t('discover_install.open_the_page'))] : [];
    if (!plan.ok) {
      await ask({ title: t('discover_install.cannot_add_title', { title: hit.title }), body: problemList(plan.problems), extra: plan.problems.some((p) => p.code === 'manual_download') ? page : [] });
      return false;
    }
    const todo = plan.items.filter((i) => i.action !== 'skip');
    if (!todo.length) { toast.info(t('discover_install.title_is_already_installed', { title: hit.title })); return true; }
    const warned = plan.problems.length > 0;
    if (warned) {
      const yes = await ask({ title: t('discover_install.install_title', { title: hit.title }), confirm: t('discover_install.install_anyway'), danger: true,
        body: h('div', { class: 'stack' }, problemList(plan.problems), itemList(plan.items)) });
      if (!yes) return false;
    }
    const task = await api.install_content(...args, versionId, world, warned);
    onTask?.(task.id);
    if (todo.length > 1) toast.info(t('discover.adding_with_deps', { title: hit.title, count: todo.length - 1 }));
    const { state, error } = await waitTask(task.id);
    if (state === 'done') { toast.success(t('discover_install.title_installed', { title: hit.title })); return true; }
    if (state === 'error') toast.error(error || t('discover_install.the_install_failed'));
    return false;
  } catch (e) {
    toast.error(e.message);
    return false;
  }
}
