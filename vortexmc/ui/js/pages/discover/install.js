// Install flow: plan (dependencies, problems) -> confirm if needed -> background install -> result.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { selectBox } from '../../components/controls.js';
import { openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';

// A modal that resolves true (confirm), false (cancel); `confirm: null` shows a single Close button.
function ask({ title, body, confirm, danger = false, extra = [] }) {
  return new Promise((resolve) => {
    let answer = false;
    const dlg = openDialog({ title, body, actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, confirm ? 'Cancel' : 'Close'),
      ...extra.map((b) => b(() => dlg.close())),
      ...(confirm ? [h('button', { class: `btn ${danger ? 'btn-danger' : 'btn-primary'}`, type: 'button', onclick: () => { answer = true; dlg.close(); } }, confirm)] : []),
    ] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}

const problemList = (problems) => h('ul', { class: 'problem-list' }, problems.map((p) => h('li', { class: p.level === 'blocking' ? 'badge-bad' : 'badge-warn' }, p.message)));

function itemList(items) {
  const todo = items.filter((i) => i.action !== 'skip');
  return h('ul', { class: 'problem-list' }, todo.map((i) => h('li', {}, `${i.title} ${i.version}`, i.role === 'dependency' ? h('span', { class: 'dim' }, ' (required by it)') : null,
    i.action === 'replace' ? h('span', { class: 'dim' }, ' (replaces the installed version)') : null)));
}

export async function pickWorld(instance) {
  const worlds = await api.list_instance_worlds(instance.id);
  if (!worlds.length) {
    await ask({ title: 'No worlds yet', body: h('p', { class: 'dim' }, 'Data packs belong to a world. Start the game once and create a world, then come back.') });
    return null;
  }
  const sel = h('select', { class: 'select', 'aria-label': 'World' }, worlds.map((w) => h('option', { value: w }, w)));
  const yes = await ask({ title: 'Which world?', body: h('div', { class: 'stack' }, h('p', { class: 'dim' }, 'The data pack is added to this world.'), selectBox(sel)), confirm: 'Continue' });
  return yes ? sel.value : null;
}

// Returns true when something was installed.
export async function installFlow({ instance, hit, versionId = '' }) {
  try {
    let world = '';
    if (hit.kind === 'datapack') {
      world = await pickWorld(instance);
      if (world == null) return false;
    }
    const args = [instance.id, hit.source, hit.id, hit.kind];
    const plan = await api.plan_content_install(...args, versionId, world);
    const page = hit.page ? [(close) => h('button', { class: 'btn', type: 'button', onclick: () => { api.open_content_page(hit.page).catch((e) => toast.error(e.message)); close(); } }, 'Open the page')] : [];
    if (!plan.ok) {
      await ask({ title: `Cannot add ${hit.title}`, body: problemList(plan.problems), extra: plan.problems.some((p) => p.code === 'manual_download') ? page : [] });
      return false;
    }
    const todo = plan.items.filter((i) => i.action !== 'skip');
    if (!todo.length) { toast.info(`${hit.title} is already installed`); return true; }
    const warned = plan.problems.length > 0;
    if (warned) {
      const yes = await ask({ title: `Install ${hit.title}?`, confirm: 'Install anyway', danger: true,
        body: h('div', { class: 'stack' }, problemList(plan.problems), itemList(plan.items)) });
      if (!yes) return false;
    }
    const task = await api.install_content(...args, versionId, world, warned);
    toast.info(todo.length > 1 ? `Adding ${hit.title} and ${todo.length - 1} required ${todo.length === 2 ? 'project' : 'projects'}` : `Adding ${hit.title}`);
    const { state, error } = await waitTask(task.id);
    if (state === 'done') { toast.success(`${hit.title} installed`); return true; }
    if (state === 'error') toast.error(error || 'The install failed');
    return false;
  } catch (e) {
    toast.error(e.message);
    return false;
  }
}
