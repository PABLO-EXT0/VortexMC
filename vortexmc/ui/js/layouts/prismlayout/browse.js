// Prism's resource browser (ResourcePage) and its "Download mods" dialog. One search pane per site: search, the result
// list with each project's picture, the description beside it behind a splitter, sort, the version to install. Modpacks pick
// one project for New Instance; mods and packs are collected with "Select for download" and installed after a review.
// Installing goes through Discover's own flow (plan, problems, dependencies, task), so nothing is installed differently.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { projectIcon, projectMeta } from '../../components/contentcard.js';
import { inlineError } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { splitter } from './chrome.js';

const SEARCH_MS = 300;
const SOURCES = [['modrinth', 'prismlayout.modrinth'], ['curseforge', 'prismlayout.curseforge']];
const SELECT_LABEL = { mod: 'prismlayout.select_mod', resourcepack: 'prismlayout.select_resourcepack', shader: 'prismlayout.select_shader', datapack: 'prismlayout.select_datapack' };

// One site's search. picks: a Map shared by every site of one dialog (project key -> { hit, versionId, version }).
export function browsePane({ source, kind, mc = '', loader = '', picks = null, onChange = () => {} }) {
  let hits = [], current = null, versionId = '', token = 0, timer = 0, started = false, page = 0, more = false;
  const keyOf = (hit) => `${hit.source}:${hit.id}`;
  const list = h('div', { class: 'pl-packlist', role: 'listbox', tabindex: '0', 'aria-label': t('prismlayout.results') });
  const about = h('div', { class: 'pl-packabout', 'aria-live': 'polite' });
  const version = h('select', { class: 'input pl-field', 'aria-label': t('prismlayout.version_selected'), disabled: true, dataset: { key: 'pack-version' },
    onchange: (e) => { versionId = e.target.value; onChange(); } });
  const sort = h('select', { class: 'input pl-field', 'aria-label': t('prismlayout.sort'), dataset: { key: 'pack-sort' }, onchange: () => search() },
    ...[['relevance', 'prismlayout.sort_relevance'], ['downloads', 'prismlayout.sort_downloads'], ['updated', 'prismlayout.sort_updated'], ['newest', 'prismlayout.sort_newest']]
      .map(([v, k]) => h('option', { value: v }, t(k))));
  const box = h('input', { class: 'input pl-field pl-grow', type: 'search', placeholder: t('prismlayout.search_and_filter'), 'aria-label': t('prismlayout.search_and_filter'), dataset: { key: 'pack-search' },
    oninput: () => { clearTimeout(timer); timer = setTimeout(search, SEARCH_MS); } });
  const compatible = h('input', { type: 'checkbox', checked: Boolean(mc), dataset: { key: 'pack-compatible' }, onchange: () => search() });
  const selectBtn = picks ? h('button', { class: 'pl-button', type: 'button', disabled: true, dataset: { key: 'pack-select' }, onclick: () => toggle() }) : null;

  const markRow = (row) => {
    const hit = hits.find((x) => keyOf(x) === row.dataset.key);
    row.setAttribute('aria-selected', String(hit === current));
    row.classList.toggle('is-picked', Boolean(picks?.has(row.dataset.key)));
  };
  const drawSelect = () => {
    if (!selectBtn) return;
    const on = current && picks.has(keyOf(current));
    selectBtn.textContent = on ? t('prismlayout.deselect', { title: current.title }) : t(SELECT_LABEL[kind] ?? 'prismlayout.select_mod');
    selectBtn.disabled = !current || (!on && !versionId);
  };
  function toggle() {
    const k = keyOf(current);
    if (picks.has(k)) picks.delete(k); else picks.set(k, { hit: current, versionId, version: version.selectedOptions[0]?.textContent ?? '' });
    for (const row of list.querySelectorAll('.pl-pack')) markRow(row);
    drawSelect(); onChange();
  }
  async function pick(hit) {
    current = hit; versionId = '';
    for (const row of list.querySelectorAll('.pl-pack')) markRow(row);
    about.replaceChildren(h('div', { class: 'pl-about-head' }, projectIcon(hit, 'pl-about-img'), h('div', {}, h('strong', {}, hit.title), h('p', { class: 'pl-note' }, projectMeta(hit)))),
      h('p', {}, hit.summary ?? ''),
      ...(hit.categories?.length ? [h('p', { class: 'pl-note' }, t('prismlayout.categories', { list: hit.categories.join(', ') }))] : []));
    version.replaceChildren(h('option', {}, t('prismlayout.loading_versions'))); version.disabled = true;
    drawSelect(); onChange();
    try {
      const all = await api.list_content_versions(hit.source, hit.id, kind, compatible.checked ? mc : '', compatible.checked ? loader : '', !compatible.checked);
      if (current !== hit) return;
      const rows = all.filter((v) => v.downloadable !== false);
      version.replaceChildren(...rows.map((v) => h('option', { value: v.id }, [v.number || v.name || v.id, v.channel && v.channel !== 'release' ? ` (${v.channel})` : ''].join(''))));
      if (!rows.length) version.replaceChildren(h('option', { value: '' }, t('prismlayout.no_versions')));
      version.disabled = !rows.length;
      versionId = rows[0]?.id ?? '';
      const chosen = picks?.get(keyOf(hit));
      if (chosen && rows.some((v) => v.id === chosen.versionId)) { version.value = chosen.versionId; versionId = chosen.versionId; }
    } catch (e) { if (current === hit) { version.replaceChildren(); toast.error(e.message); } }
    drawSelect(); onChange();
  }
  const row = (hit) => h('div', { class: 'pl-pack', role: 'option', 'aria-selected': 'false', dataset: { key: keyOf(hit) }, onclick: () => pick(hit), ondblclick: () => { if (selectBtn && !selectBtn.disabled) toggle(); } },
    projectIcon(hit, 'pl-pack-img'), h('span', { class: 'pl-pack-text' }, h('span', { class: 'pl-pack-title' }, hit.title), h('span', { class: 'pl-pack-sum' }, hit.summary ?? '')));
  async function search(next = false) {
    const mine = ++token;
    page = next ? page + 1 : 0;
    try {
      const res = await api.search_content({ query: box.value.trim(), kind, sources: [source], mc_version: compatible.checked ? mc : '', loader: compatible.checked ? loader : '',
        category: '', sort: sort.value, page, show_incompatible: !compatible.checked });
      if (mine !== token) return;
      const fresh = res.hits;
      hits = next ? [...hits, ...fresh] : fresh;
      more = Boolean(res.has_more);
      if (!next) { current = null; about.replaceChildren(); version.replaceChildren(); version.disabled = true; list.replaceChildren(); list.scrollTop = 0; }
      list.querySelector('.pl-more-row')?.remove();
      list.append(...fresh.map(row));
      if (!hits.length) list.replaceChildren(h('p', { class: 'pl-note pl-pad' }, t('prismlayout.no_results')));
      for (const r of list.querySelectorAll('.pl-pack')) markRow(r);
      drawSelect(); onChange();
    } catch (e) { if (mine === token) list.replaceChildren(inlineError(e, () => search())); }
  }
  // Prism loads the next page when the list is scrolled to its end.
  list.addEventListener('scroll', () => { if (more && list.scrollTop + list.clientHeight >= list.scrollHeight - 40) { more = false; search(true); } });
  list.addEventListener('keydown', (e) => {
    const at = hits.indexOf(current);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1 }[e.key];   // i18n-ok: key names
    if (to != null && hits[to]) { e.preventDefault(); pick(hits[to]); list.querySelector(`[data-key="${CSS.escape(keyOf(hits[to]))}"]`)?.scrollIntoView({ block: 'nearest' }); }
    else if (e.key === 'Enter' && selectBtn && !selectBtn.disabled) { e.preventDefault(); toggle(); }   // i18n-ok: key name
  });
  const filters = h('label', { class: 'pl-check', title: t('prismlayout.compatible_tip') }, compatible, h('span', {}, t('prismlayout.compatible_only')));
  const el = h('div', { class: 'pl-browse' },
    h('div', { class: 'pl-row-fields' }, mc ? filters : null, box),
    splitter(list, about, { key: `browse-${kind}`, start: 0.5 }),
    h('div', { class: 'pl-row-fields' }, sort, h('span', { class: 'pl-spacer' }), h('label', {}, t('prismlayout.version_selected')), version, selectBtn));
  return {
    el,
    onShow: () => { if (!started) { started = true; search(); } box.focus(); },
    current: () => (current && versionId ? { hit: current, versionId } : null),
  };
}

// "Download mods" (or packs) for one instance: a site list on the left, the chosen site's search on the right, then
// "Review and confirm" lists what was selected; OK installs each through Discover's flow. Resolves true if anything was added.
export function downloadDialog(instance, kind) {
  return new Promise((resolve) => {
    const picks = new Map();
    let installed = false;
    const panes = {};
    const panel = h('div', { class: 'pl-pane' });
    const ok = h('button', { class: 'pl-button pl-default', type: 'button', disabled: true, dataset: { key: 'download-review' } }, t('prismlayout.review_and_confirm'));
    const count = h('span', { class: 'pl-note', role: 'status' });
    const onChange = () => { ok.disabled = !picks.size; count.textContent = picks.size ? t('prismlayout.selected_count', { count: picks.size }) : ''; };
    const tabs = SOURCES.map(([id, label]) => h('button', { class: 'pl-side-item', type: 'button', role: 'tab', 'aria-selected': 'false', dataset: { key: `download-${id}` }, onclick: () => show(id) },
      icon('package', 24), h('span', {}, t(label))));
    function show(id) {
      if (!panes[id]) { panes[id] = browsePane({ source: id, kind, mc: instance.mc_version, loader: kind === 'mod' ? instance.loader ?? '' : '', picks, onChange }); panel.append(panes[id].el); }
      for (const [key, p] of Object.entries(panes)) p.el.hidden = key !== id;
      tabs.forEach((tab, i) => tab.setAttribute('aria-selected', String(SOURCES[i][0] === id)));
      panes[id].onShow();
    }
    const title = { mod: 'prismlayout.download_mods', resourcepack: 'prismlayout.download_resourcepacks', shader: 'prismlayout.download_shaders', datapack: 'prismlayout.download_datapacks' }[kind];
    const dlg = openDialog({ title: t(title), shape: 'wide', label: t(title),
      body: h('div', { class: 'pl-download' }, h('div', { class: 'pl-sidelist', role: 'tablist', 'aria-orientation': 'vertical' }, tabs), panel),
      actions: [count, h('span', { class: 'pl-spacer' }), ok, h('button', { class: 'pl-button', type: 'button', dataset: { key: 'download-cancel' }, onclick: () => dlg.close() }, t('common.cancel'))] });
    dlg.el.dataset.plSize = `download-${kind}`;
    ok.addEventListener('click', async () => {
      const chosen = [...picks.values()];
      if (!await review(chosen)) return;
      ok.dataset.done = '1';   // the promise now waits for the installs, not for the close
      dlg.close();
      const { installFlow } = await import('../../pages/discover/install.js');
      for (const p of chosen) installed = (await installFlow({ instance, hit: { ...p.hit, kind }, versionId: p.versionId })) || installed;
      resolve(installed);
    });
    dlg.el.addEventListener('close', () => { if (!ok.dataset.done) resolve(installed); }, { once: true });
    show('modrinth');
  });
}

// Prism's ReviewMessageBox: what will be downloaded, one line each.
function review(chosen) {
  return new Promise((resolve) => {
    let yes = false;
    const dlg = openDialog({ title: t('prismlayout.confirm_download'), label: t('prismlayout.confirm_download'),
      body: h('div', { class: 'pl-stack' }, h('p', {}, t('prismlayout.confirm_download_text')),
        h('ul', { class: 'pl-review' }, chosen.map((p) => h('li', {}, projectIcon(p.hit, 'pl-review-img'), h('span', {}, h('strong', {}, p.hit.title), h('span', { class: 'pl-note' }, ` ${p.version}`)))))),
      actions: [h('button', { class: 'pl-button pl-default', type: 'button', dataset: { key: 'review-ok' }, onclick: () => { yes = true; dlg.close(); } }, t('prismlayout.ok')),
        h('button', { class: 'pl-button', type: 'button', onclick: () => dlg.close() }, t('common.cancel'))] });
    dlg.el.addEventListener('close', () => resolve(yes), { once: true });
  });
}
