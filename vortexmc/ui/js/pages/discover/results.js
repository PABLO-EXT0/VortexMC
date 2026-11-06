// The action on a result card. It lives in place: while an install runs the button fills with the task's progress, and when
// it ends the slot swaps to Installed, so a search result never redraws under the pointer.
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { contentCard } from '../../components/contentcard.js';
import { iconButton, button, setButtonState } from '../../components/ui.js';
import { menuButton } from '../../components/menu.js';
import { openPage } from '../../components/external.js';
import { instanceLabel } from '../../components/play.js';
import { swapContent } from '../../motion.js';
import { t } from '../../i18n.js';

const keyOf = (hit) => `${hit.source}:${hit.id}`;

// ctx: { current(), installed: Map, canInstall(hit), install(hit, versionId), openVersions(hit, from), pickTarget() }
export function resultStore(ctx) {
  const busy = new Map();   // key -> task id, or null until the task exists
  const live = new Map();   // key -> card

  const reason = (hit) => {
    const inst = ctx.current();
    if (!inst) return '';
    if (hit.kind === 'mod' && !inst.loader) return t('discover.this_instance_has_no_mod_loader');
    if (hit.compatible === false) return t('discover.not_listed_for_name_instancelabel_open', { name: inst.name, instanceLabel: instanceLabel(inst) });
    return '';
  };

  function more(hit) {
    const trigger = iconButton({ icon: 'ellipsis', label: t('discover.more_for', { title: hit.title }), size: 'sm' });
    menuButton(trigger, () => [
      { label: t('discover.versions'), icon: 'layers', onSelect: () => ctx.openVersions(hit, trigger) },
      ...(hit.page ? [{ label: t('discover.view_online'), icon: 'external-link', onSelect: () => openPage(hit.page) }] : []),
    ], { label: t('discover.more_for', { title: hit.title }), align: 'end', search: false });
    return trigger;
  }

  function main(hit) {
    const key = keyOf(hit);
    if (hit.manual) return button({ label: t('discover.open_on_curseforge'), icon: 'external-link', size: 'sm', onclick: () => openPage(hit.page) });
    if (busy.has(key)) {
      const b = button({ label: t('discover.installing'), size: 'sm', busy: true, class: 'btn btn-sm content-install' });
      const task = store.get().tasks[busy.get(key)];
      if (task?.progress != null) setButtonState(b, { progress: task.progress });
      return b;
    }
    if (ctx.installed.has(key)) return h('span', { class: 'content-installed' }, icon('check'), t('common.installed'));
    const why = reason(hit);
    const b = button({ label: t('common.install'), size: 'sm', disabled: Boolean(why), class: 'btn btn-sm content-install',
      'aria-label': t('discover.install_title', { title: hit.title }), onclick: () => (hit.kind !== 'modpack' && !ctx.current() ? ctx.pickTarget() : ctx.install(hit, '')) });
    return why ? h('span', { title: why }, b) : b;   // a disabled button shows no tooltip in some engines
  }

  const actions = (hit) => [main(hit), hit.manual ? null : more(hit)].filter(Boolean);

  function card(hit) {
    const el = contentCard(hit, { actions: actions(hit), onOpen: (e) => ctx.openVersions(hit, e.currentTarget),
      prefetch: { kind: 'discover', ref: { source: hit.source, project_id: hit.id, kind: hit.kind, mc_version: ctx.ui.mc, loader: ctx.ui.loader } } });
    live.set(keyOf(hit), { el, hit, slot: el.querySelector('.content-actions') });
    return el;
  }

  const draw = (key, animated = false) => {
    const c = live.get(key);
    if (!c) return;
    if (animated) swapContent(c.slot, ...actions(c.hit)); else c.slot.replaceChildren(...actions(c.hit));
  };

  const offTasks = store.select((s) => s.tasks, (tasks) => {
    for (const [key, id] of busy) {
      const p = tasks[id]?.progress;
      const b = id != null && p != null ? live.get(key)?.slot.querySelector('.content-install') : null;
      if (b) setButtonState(b, { progress: p });
    }
  });

  return {
    card, redraw: () => { for (const key of live.keys()) draw(key); }, clear: () => live.clear(), stop: offTasks,
    begin: (hit) => { busy.set(keyOf(hit), null); draw(keyOf(hit)); },
    tracking: (hit) => (id) => { busy.set(keyOf(hit), id); },
    end: (hit, ok) => { busy.delete(keyOf(hit)); draw(keyOf(hit), ok); },
  };
}
