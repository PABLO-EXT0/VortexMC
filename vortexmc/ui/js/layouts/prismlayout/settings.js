// Prism Layout's Settings window (SPEC.md 1.5): Prism's page list (General, Language, Appearance, Minecraft, Java,
// Accounts), then VortexMC's own sections under a "VortexMC" heading, each mounted from pages/settings/sections.js
// unchanged, and a Search page that reads the rows of every page. #/accounts opens it on Accounts.
// ?section= and ?focus= links keep working: VortexMC's section ids are unchanged, Prism's pages have their own.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { pulse } from '../../motion.js';
import { t } from '../../i18n.js';
import { MAIN, setWindowTitle } from './index.js';
import { accountsPage, appearancePage, generalPage, javaPage, languagePage, minecraftPage } from './gpages.js';

const norm = (s) => s.toLowerCase().normalize('NFKD');

export default async function mount(host, { query = {} } = {}, start = 'general') {
  const { FOCUS_SECTION, GROUPS, liveGroups } = await import('../../pages/settings/sections.js');
  const { clearHoverLook } = await import('../../pages/settings/preview.js');
  const live = liveGroups();
  const PRISM_NAMES = new Set([t('prismlayout.appearance'), t('prismlayout.tab_java'), t('routes.accounts'), t('prismlayout.language')]);
  // [id, label, icon, build, vortex]
  const defs = [
    ['general', t('prismlayout.tab_general'), 'settings', generalPage],
    ['language', t('prismlayout.language'), 'globe', languagePage],
    ['prism-appearance', t('prismlayout.appearance'), 'palette', appearancePage],
    ['minecraft', t('prismlayout.minecraft'), 'box', minecraftPage],
    ['prism-java', t('prismlayout.tab_java'), 'cpu', javaPage],
    ['accounts', t('routes.accounts'), 'user', accountsPage],
    // VortexMC's sections; one named like a Prism page above says whose it is.
    ...GROUPS().flatMap(([, items]) => items.map(([id, label, name, , make]) => [id, PRISM_NAMES.has(label) ? t('prismlayout.vortex_named', { name: label }) : label, name,
      () => h('div', { class: 'pl-stack pl-vortex-host' }, ...make(live).filter(Boolean)), true])),
    ['search', t('prismlayout.search_settings'), 'search', () => searchPage(), true],
  ];
  const built = new Map();
  let shown = null;
  const title = h('h2', { class: 'pl-page-title' });
  const panel = h('div', { class: 'pl-pane', id: 'pl-pane', role: 'tabpanel', tabindex: '-1' });
  const tabs = defs.map(([id, label, name, , vortex]) => h('button', { class: 'pl-side-item', type: 'button', role: 'tab', 'aria-selected': 'false', tabindex: '-1', id: `pl-set-${id}`,
    dataset: vortex ? { key: `settings-${id}`, section: id, vortex: '' } : { key: `settings-${id}`, section: id }, onclick: () => show(id) }, icon(name, 24), h('span', {}, label)));
  const firstVortex = defs.findIndex((d) => d[4]);
  const list = h('div', { class: 'pl-sidelist', role: 'tablist', 'aria-orientation': 'vertical', 'aria-label': t('settings.sections') },
    tabs.slice(0, firstVortex), h('div', { class: 'pl-side-sep', role: 'presentation' }, t('prismlayout.vortex_group')), tabs.slice(firstVortex));
  const build = (id) => {
    if (!built.has(id)) {
      const el = defs.find(([key]) => key === id)[3]();
      el.dataset.pane = id;
      el.hidden = true;
      built.set(id, el);
      panel.append(el);
    }
    return built.get(id);
  };
  function show(id, { focusRow = null } = {}) {
    const def = defs.find(([key]) => key === id) ?? defs[0];
    id = def[0];
    build(id);
    for (const [key, el] of built) el.hidden = key !== id;
    shown = id;
    tabs.forEach((tab, i) => { const on = defs[i][0] === id; tab.setAttribute('aria-selected', String(on)); tab.tabIndex = on ? 0 : -1; });
    title.textContent = def[1];
    panel.setAttribute('aria-labelledby', `pl-set-${id}`);
    panel.scrollTop = 0;
    history.replaceState(null, '', `#/settings?section=${id}`);
    if (focusRow) requestAnimationFrame(() => { focusRow.scrollIntoView({ block: 'center' }); pulse(focusRow, 'is-found'); });
  }
  list.addEventListener('keydown', (e) => {
    const at = defs.findIndex(([id]) => id === shown);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: defs.length - 1 }[e.key];   // i18n-ok: key names
    if (to == null || !defs[to]) return;
    e.preventDefault(); show(defs[to][0]); tabs[to].focus();
  });

  // VortexMC's settings search, as a page: it reads the real rows of every page, so it can never disagree with them.
  function searchPage() {
    const results = h('div', { class: 'pl-stack', role: 'status' });
    const box = h('input', { class: 'input pl-field', type: 'search', placeholder: t('settings.search'), 'aria-label': t('settings.search'), dataset: { key: 'settings-search-box' } });
    box.addEventListener('input', () => {
      const q = norm(box.value.trim());
      if (!q) { results.replaceChildren(); return; }
      const rows = defs.filter(([id]) => id !== 'search').flatMap(([id, label]) => [...build(id).querySelectorAll('.setting, .pl-groupbox legend, .pl-check, .pl-formrow, .card > .section-title')]
        .map((el) => ({ id, label, el, text: el.textContent ?? '' })));
      const hits = rows.filter((r) => norm(r.text).includes(q)).slice(0, 40);
      results.replaceChildren(...(hits.length ? hits.map((r) => h('button', { class: 'pl-hit', type: 'button', onclick: () => show(r.id, { focusRow: r.el.closest('.setting, .pl-groupbox, .pl-formrow, .card') ?? r.el }) },
        h('strong', {}, (r.el.querySelector('.setting-label') ?? r.el).textContent.trim().slice(0, 80)), h('span', { class: 'pl-note' }, ` ${t('settings.search_in', { section: r.label })}`)))
        : [h('p', { class: 'pl-note' }, t('settings.search_none', { text: box.value.trim() }))]));
    });
    requestAnimationFrame(() => box.focus());
    return h('div', { class: 'pl-stack' }, box, results);
  }

  setWindowTitle(t('common.settings'));
  host.classList.add('pl-window');
  host.append(list, h('div', { class: 'pl-window-main' }, title, panel,
    h('div', { class: 'pl-window-buttons' }, h('span', { class: 'pl-note' }, t('prismlayout.saved_as_you_go')), h('span', { class: 'pl-spacer' }),
      h('button', { class: 'pl-button pl-default', type: 'button', dataset: { key: 'settings-close' }, onclick: () => { location.hash = '#' + MAIN; } }, t('common.close')))));
  const wanted = FOCUS_SECTION[query.focus] ?? query.section ?? start;
  show(defs.some(([id]) => id === wanted) ? wanted : start);
  if (query.focus) {
    let tries = 0;
    const land = () => { const el = document.getElementById(query.focus); if (el?.offsetParent) el.scrollIntoView({ block: 'start' }); else if (++tries < 60) requestAnimationFrame(land); };
    requestAnimationFrame(land);
  }
  return () => { clearHoverLook(); live.stop(); };
}

export const accounts = (host, opts) => mount(host, opts, 'accounts');
