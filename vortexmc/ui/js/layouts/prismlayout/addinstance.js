// Prism Layout's "New Instance" dialog (SPEC.md 1.3): icon, Name and Group on top, the source list on the left (Custom,
// Import, CurseForge, Modrinth, then VortexMC's own), the source's page on the right, OK and Cancel below.
// Creating and importing use the same bridge calls and review steps as VortexMC's own dialogs.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { checkbox } from '../../components/controls.js';
import { loaderName } from '../../components/loaderpicker.js';
import { inlineError } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { importFromFile, importInstanceZip, importWizard, newInstanceDialog } from '../../pages/instances/lazy.js';
import { intlLocale, t } from '../../i18n.js';
import { MAIN } from './index.js';
import { prismState, saveState } from './state.js';

const MEMORY_MB = 4096;      // VortexMC's default in its own dialog
const SEARCH_MS = 300;
const NAME_BAD = /[<>{}]|:\/\/|url\(/i;
const KINDS = [['release', 'prismlayout.filter_releases'], ['snapshot', 'prismlayout.filter_snapshots'], ['old_beta', 'prismlayout.filter_betas'], ['old_alpha', 'prismlayout.filter_alphas']];
const LOADERS = ['', 'neoforge', 'forge', 'fabric', 'quilt'];   // Prism's order; LiteLoader is shown disabled
const day = (iso) => { const d = new Date(iso); return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString(intlLocale(), { year: '2-digit', month: 'numeric', day: 'numeric' }); };

// A Prism table: click or arrow keys pick one row. rows: [{ id, cells }]. Returns { el, set(rows, pick), value() }.
function table(columns, { label, key, onPick }) {
  const body = h('tbody');
  let rows = [], picked = null;
  const mark = () => { for (const tr of body.children) tr.setAttribute('aria-selected', String(tr.dataset.id === picked)); };
  const pick = (id, tell = true) => { picked = id; mark(); body.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' }); if (tell) onPick(id); };
  const el = h('div', { class: 'pl-tablebox', tabindex: '0', role: 'listbox', 'aria-label': label, dataset: { key } },
    h('table', { class: 'pl-table' }, h('thead', {}, h('tr', {}, columns.map((c) => h('th', {}, c)))), body));
  body.addEventListener('click', (e) => { const tr = e.target.closest('tr'); if (tr) pick(tr.dataset.id); });
  el.addEventListener('keydown', (e) => {
    const at = rows.findIndex((r) => r.id === picked);
    const to = e.key === 'ArrowDown' ? at + 1 : e.key === 'ArrowUp' ? at - 1 : -1;   // i18n-ok: key names
    if (to < 0 || to >= rows.length || !e.key.startsWith('Arrow')) return;   // i18n-ok: key names
    e.preventDefault();
    pick(rows[to].id);
  });
  return { el, value: () => picked,
    set(next, want) {
      rows = next;
      body.replaceChildren(...rows.map((r) => h('tr', { role: 'option', dataset: { id: r.id } }, r.cells.map((c) => h('td', {}, c)))));
      pick(rows.some((r) => r.id === want) ? want : rows[0]?.id ?? null);
    } };
}

function customPage(sync) {
  let versions = null, games = null, loader = '', query = '', seq = 0;
  const kinds = new Set(['release']);
  const status = h('p', { class: 'pl-note', role: 'status' });
  const builds = table([t('prismlayout.version'), t('prismlayout.col_note')], { label: t('prismlayout.loader_version'), key: 'loader-table', onPick: () => sync() });
  const list = table([t('prismlayout.version'), t('prismlayout.col_released'), t('prismlayout.col_type')], { label: t('common.minecraft_version'), key: 'version-table', onPick: () => loadBuilds() });
  const draw = () => {
    if (!versions) return;
    const rows = versions.versions.filter((v) => kinds.has(v.type) && (!loader || games?.has(v.id)) && v.id.toLowerCase().includes(query))
      .map((v) => ({ id: v.id, cells: [v.id, day(v.released), v.type.replace('old_', '')] }));
    list.set(rows, list.value() ?? versions.latest?.release);
  };
  async function loadBuilds() {
    const mine = ++seq;
    const mc = list.value();
    builds.set([], null);
    builds.el.hidden = !loader;
    if (!loader || !mc) { sync(); return; }
    try {
      const res = await api.list_loader_versions(loader, mc, false);
      if (mine !== seq) return;
      builds.set(res.versions.map((b) => ({ id: b.version, cells: [b.version, b.recommended ? t('loaderpicker.recommended') : b.stable ? '' : t('loaderpicker.unstable')] })),
        res.versions.find((b) => b.recommended)?.version);
      status.textContent = res.versions.length ? '' : t('loaderpicker.loadername_has_no_build_for_minecraft', { loaderName: loaderName(loader), mc });
    } catch (e) { if (mine === seq) status.textContent = e.message; }
    sync();
  }
  async function load(refresh = false) {
    status.textContent = '';
    try {
      versions = await api.list_versions(refresh);
      if (versions.stale) status.textContent = t('instances_new.could_not_reach_mojang_showing_the');
      draw();
    } catch (e) { list.el.replaceChildren(inlineError(e, () => load())); }
  }
  async function setLoader(next) {
    loader = next; games = null; seq += 1;
    if (!next) { draw(); return; }
    try {
      const res = await api.list_loader_games(next, false);
      if (loader !== next) return;
      games = new Set(res.versions);
      draw();
    } catch (e) { if (loader === next) status.textContent = e.message; }
  }
  const search = h('input', { class: 'input pl-field', type: 'search', placeholder: t('prismlayout.search'), 'aria-label': t('prismlayout.search'), dataset: { key: 'version-search' },
    oninput: (e) => { query = e.target.value.trim().toLowerCase(); draw(); } });
  const filters = h('div', { class: 'pl-side-col' }, h('div', { class: 'pl-col-title' }, t('prismlayout.filter')),
    KINDS.map(([id, label]) => checkbox({ name: `filter-${id}`, label: t(label), checked: kinds.has(id), onChange: (on) => { if (on) kinds.add(id); else kinds.delete(id); draw(); } })),
    checkbox({ name: 'filter-experiment', label: t('prismlayout.filter_experiments'), checked: false, disabled: true, onChange: () => {} }),
    h('button', { class: 'pl-button', type: 'button', dataset: { key: 'versions-refresh' }, onclick: () => load(true) }, t('prismlayout.refresh')));
  const radio = (id, label, disabled = false) => h('label', { class: 'pl-radio', title: disabled ? t('prismlayout.not_available') : null },
    h('input', { type: 'radio', name: 'pl-loader', value: id, checked: id === loader, disabled, dataset: { key: `loader-${id || 'none'}` }, onchange: () => setLoader(id) }), h('span', {}, label));
  const loaders = h('div', { class: 'pl-side-col', role: 'radiogroup', 'aria-label': t('common.mod_loader') }, h('div', { class: 'pl-col-title' }, t('common.mod_loader')),
    LOADERS.map((id) => radio(id, id ? loaderName(id) : t('loaderpicker.none'))), radio('liteloader', t('prismlayout.liteloader'), true));
  builds.el.hidden = true;
  const el = h('div', { class: 'pl-custom' },
    h('div', { class: 'pl-custom-main' }, list.el, search), filters,
    h('div', { class: 'pl-custom-main' }, builds.el, status), loaders);
  load();
  return { el, ready: () => Boolean(list.value()) && (!loader || Boolean(builds.value())),
    spec: () => ({ mc_version: list.value(), loader, loader_version: loader ? builds.value() : '' }) };
}

function importPage(close) {
  const run = (flow) => () => { close(); flow(); };
  return { el: h('div', { class: 'pl-stack' },
    h('p', {}, t('prismlayout.import_label')),
    h('div', { class: 'pl-row-fields' },
      h('button', { class: 'pl-button', type: 'button', dataset: { key: 'import-modpack' }, onclick: run(importFromFile) }, t('prismlayout.import_modpack')),
      h('button', { class: 'pl-button', type: 'button', dataset: { key: 'import-zip' }, onclick: run(importInstanceZip) }, t('prismlayout.import_zip'))),
    h('div', { class: 'pl-centered' }, h('p', {}, t('prismlayout.import_types')), h('p', {}, t('prismlayout.import_type_cf')), h('p', {}, t('prismlayout.import_type_mr')), h('p', {}, t('prismlayout.import_type_zip'))),
    h('p', { class: 'pl-note' }, t('prismlayout.import_no_url'))), ready: () => false };
}

// CurseForge and Modrinth: search, pick a pack, pick its version. OK hands over to VortexMC's download and review.
function packPage(source, sync) {
  let hits = [], picked = null, versionId = '', token = 0, timer = 0;
  const results = h('div', { class: 'pl-packlist', role: 'listbox', tabindex: '0', 'aria-label': t('prismlayout.packs') });
  const about = h('div', { class: 'pl-packabout' });
  const version = h('select', { class: 'input pl-field', 'aria-label': t('prismlayout.version_selected'), disabled: true, dataset: { key: 'pack-version' }, onchange: (e) => { versionId = e.target.value; } });
  const sort = h('select', { class: 'input pl-field', 'aria-label': t('prismlayout.sort'), dataset: { key: 'pack-sort' }, onchange: () => search() },
    h('option', { value: 'relevance' }, t('prismlayout.sort_relevance')), h('option', { value: 'downloads' }, t('prismlayout.sort_downloads')));
  const box = h('input', { class: 'input pl-field', type: 'search', placeholder: t('prismlayout.search_and_filter'), 'aria-label': t('prismlayout.search_and_filter'), dataset: { key: 'pack-search' },
    oninput: () => { clearTimeout(timer); timer = setTimeout(search, SEARCH_MS); } });
  async function pick(hit) {
    picked = hit; versionId = '';
    for (const row of results.children) row.setAttribute('aria-selected', String(row.dataset.id === hit.id));
    about.replaceChildren(h('strong', {}, hit.title), h('p', { class: 'pl-note' }, hit.author ? t('prismlayout.by_author', { author: hit.author }) : ''), h('p', {}, hit.summary ?? ''));
    version.replaceChildren(); version.disabled = true;
    sync();
    const mine = hit.id;
    try {
      const versions = (await api.list_content_versions(hit.source, hit.id, 'modpack', '', '', true)).filter((v) => v.downloadable !== false);
      if (picked?.id !== mine) return;
      version.replaceChildren(...versions.map((v) => h('option', { value: v.id }, v.name || v.number || v.id)));
      version.disabled = !versions.length;
      versionId = versions[0]?.id ?? '';
      sync();
    } catch (e) { toast.error(e.message); }
  }
  async function search() {
    const mine = ++token;
    try {
      const res = await api.search_content({ query: box.value.trim(), kind: 'modpack', sources: [source], mc_version: '', loader: '', category: '', sort: sort.value, page: 0, show_incompatible: true });
      if (mine !== token) return;
      hits = res.hits; picked = null;
      results.replaceChildren(...(hits.length ? hits.map((hit) => h('div', { class: 'pl-pack', role: 'option', 'aria-selected': 'false', dataset: { id: hit.id }, onclick: () => pick(hit) },
        h('span', { class: 'pl-pack-icon', 'aria-hidden': 'true' }, icon('package', 24)), h('span', { class: 'pl-pack-text' }, h('span', { class: 'pl-pack-title' }, hit.title), h('span', { class: 'pl-pack-sum' }, hit.summary ?? ''))))
        : [h('p', { class: 'pl-note' }, t('prismlayout.no_packs'))]));
      about.replaceChildren(); sync();
    } catch (e) { if (mine === token) results.replaceChildren(inlineError(e, search)); }
  }
  results.addEventListener('keydown', (e) => {
    const at = hits.findIndex((x) => x.id === picked?.id);
    const to = e.key === 'ArrowDown' ? at + 1 : e.key === 'ArrowUp' ? at - 1 : -1;   // i18n-ok: key names
    if (to < 0 || to >= hits.length || !e.key.startsWith('Arrow')) return;   // i18n-ok: key names
    e.preventDefault(); pick(hits[to]);
  });
  let started = false;
  return { el: h('div', { class: 'pl-stack pl-packs-page' }, box, h('div', { class: 'pl-packsplit' }, results, about),
    h('div', { class: 'pl-row-fields' }, sort, h('span', { class: 'pl-spacer' }), h('label', {}, t('prismlayout.version_selected')), version)),
    onShow: () => { if (!started) { started = true; search(); } }, ready: () => Boolean(picked && versionId), pack: () => ({ hit: picked, versionId }) };
}

function morePage(close) {
  const item = (key, label, text, run) => h('div', { class: 'pl-more' }, h('div', {}, h('strong', {}, label), h('p', { class: 'pl-note' }, text)),
    h('button', { class: 'pl-button', type: 'button', dataset: { key }, onclick: () => { close(); run(); } }, t('prismlayout.open')));
  return { el: h('div', { class: 'pl-stack' },
    item('more-new', t('prismlayout.more_new'), t('prismlayout.more_new_text'), () => newInstanceDialog()),
    item('more-launchers', t('instances.import_from_launcher'), t('prismlayout.more_launchers_text'), async () => { const made = await importWizard(); if (made) location.hash = `#${MAIN}?select=${encodeURIComponent(made.id)}`; })),
  ready: () => false };
}

export function addInstanceDialog({ group = '' } = {}) {
  const st = prismState();
  const name = h('input', { class: 'input pl-field', maxlength: 64, 'aria-label': t('common.name'), dataset: { key: 'new-name' } });
  const groupBox = h('input', { class: 'input pl-field', maxlength: 60, value: group ?? '', list: 'pl-new-groups', placeholder: t('prismlayout.no_group'), 'aria-label': t('prismlayout.group'), dataset: { key: 'new-group' } });
  const ok = h('button', { class: 'pl-button pl-default', type: 'button', disabled: true, dataset: { key: 'new-ok' } }, t('prismlayout.ok'));
  const title = h('h3', { class: 'pl-page-title' });
  const panel = h('div', { class: 'pl-pane', role: 'tabpanel' });
  let shown = null;
  const sync = () => { ok.disabled = !pages[shown]?.view.ready(); };
  const close = () => dlg.close();
  // [id, label, icon, build, vortex]
  const defs = [
    ['custom', t('prismlayout.custom'), 'box', () => customPage(sync)],
    ['import', t('instances.import'), 'folder-open', () => importPage(close)],
    ['curseforge', t('prismlayout.curseforge'), 'package', () => packPage('curseforge', sync)],
    ['modrinth', t('prismlayout.modrinth'), 'package', () => packPage('modrinth', sync)],
    ['more', t('prismlayout.more'), 'layers', () => morePage(close), true],
  ];
  const pages = {};
  const tabs = defs.map(([id, label, iconName, , vortex]) => h('button', { class: 'pl-side-item', type: 'button', role: 'tab', 'aria-selected': 'false', title: vortex ? t('prismlayout.vortex_page_tip') : null,
    dataset: vortex ? { key: `new-${id}`, vortex: '' } : { key: `new-${id}` }, onclick: () => show(id) }, icon(iconName, 24), h('span', {}, label)));
  function show(id) {
    const def = defs.find(([key]) => key === id);
    if (!pages[id]) { pages[id] = { view: def[3]() }; pages[id].view.el.dataset.pane = id; panel.append(pages[id].view.el); }
    for (const [key, p] of Object.entries(pages)) p.view.el.hidden = key !== id;
    shown = id;
    tabs.forEach((tab, i) => tab.setAttribute('aria-selected', String(defs[i][0] === id)));
    title.textContent = def[1];
    pages[id].view.onShow?.();
    sync();
  }
  ok.addEventListener('click', async () => {
    const view = pages[shown].view;
    const groupName = groupBox.value.trim();
    if (NAME_BAD.test(groupName)) { toast.error(t('appearance.name_plain')); return; }
    if (view.pack) {   // a modpack: VortexMC downloads it, shows its review, then installs
      const { hit, versionId } = view.pack();
      close();
      import('../../pages/modpacks/flow.js').then((m) => m.installFromSite(hit, versionId));
      return;
    }
    ok.disabled = true;
    try {
      const made = await api.create_instance({ name: name.value.trim(), memory_mb: MEMORY_MB, ...view.spec() });
      if (groupName) { const s = prismState(); saveState({ groups: { ...s.groups, [groupName]: [...(s.groups[groupName] ?? []), made.id] } }); }
      close();
      location.hash = `#${MAIN}?select=${encodeURIComponent(made.id)}`;   // Prism goes back to the list with the new instance selected
    } catch (e) { toast.error(e.message); sync(); }
  });
  const dlg = openDialog({ title: t('prismlayout.new_instance'), shape: 'wide',
    body: h('div', { class: 'pl-newinst' },
      h('div', { class: 'pl-newinst-head' },
        h('button', { class: 'pl-iconbutton', type: 'button', disabled: true, title: t('prismlayout.not_available'), 'aria-label': t('prismlayout.change_icon') }, icon('box', 24)),
        h('label', { for: 'pl-new-name' }, t('prismlayout.name_label')), name, h('label', { for: 'pl-new-group' }, t('prismlayout.group_label')), groupBox,
        h('datalist', { id: 'pl-new-groups' }, Object.keys(st.groups).sort((a, b) => a.localeCompare(b)).map((g) => h('option', { value: g })))),
      h('div', { class: 'pl-newinst-body' },
        h('div', { class: 'pl-sidelist', role: 'tablist', 'aria-orientation': 'vertical', 'aria-label': t('prismlayout.sources') }, tabs.slice(0, 4), h('div', { class: 'pl-side-sep', role: 'presentation' }, t('prismlayout.vortex_group')), tabs.slice(4)),
        h('div', { class: 'pl-window-main' }, title, panel))),
    actions: [ok, h('button', { class: 'pl-button', type: 'button', dataset: { key: 'new-cancel' }, onclick: close }, t('common.cancel'))] });
  name.id = 'pl-new-name'; groupBox.id = 'pl-new-group';
  dlg.el.classList.add('pl-dialog');
  show('custom');
  return dlg;
}
