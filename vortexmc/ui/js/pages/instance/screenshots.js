// Screenshots gallery for any instance: search, date filter, sort, a windowed grid grouped by day, a viewer, multi-select.
// The UI holds ids only. New pictures appear while the game runs: the folder's signature is polled while the gallery is open.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, iconButton } from '../../components/ui.js';
import { segmented, select, checkbox } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { whenVisible } from '../../components/lazy.js';
import { virtualList } from '../../components/vlist.js';
import { emptyState, errorState } from '../../components/states.js';
import { openLightbox } from '../../components/lightbox.js';
import { formatDate } from '../../components/format.js';
import { t } from '../../i18n.js';
import { columnsFor, filterShots, layoutRows } from './shots_data.js';
import { pngBlob, queueThumb } from './shots_thumbs.js';

const POLL_MS = 2000;
const SEARCH_MS = 150;
const SORT_LABEL = { newest: 'shots.sort_newest', oldest: 'shots.sort_oldest', name: 'shots.sort_name', largest: 'shots.sort_largest' };

function gallery(instance) {
  const st = { shots: null, shown: [], query: '', range: 'all', sort: 'newest', picked: new Set(), columns: 3, signature: '', timer: 0 };
  const count = h('p', { class: 'dim', role: 'status' });
  const grid = virtualList({ className: 'shot-rows', label: t('shots.list'), estimate: 160, key: (r) => r.key, render: (r) => (r.type === 'day' ? dayRow(r) : tileRow(r)) });
  const body = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  const bar = h('div', { class: 'shot-select row between', hidden: true });
  const fail = (e) => toast.error(e.message);

  const restore = (ids) => async () => {
    try { for (const id of ids) await api.restore_trash(id, 'copy'); await load(); toast.info(t('instance_screenshots.screenshot_restored')); } catch (e) { fail(e); }
  };
  async function removeOne(s) {
    let ids;
    try { ids = await api.delete_screenshot(instance.id, s.id); } catch (e) { fail(e); return false; }
    st.shots = st.shots.filter((x) => x.id !== s.id);
    st.picked.delete(s.id);
    draw();
    toast.info(t('instance_screenshots.deleted_name', { name: s.name }), { label: t('common.undo'), onclick: restore(ids) });
    return true;
  }
  async function removePicked() {
    const list = [...st.picked];
    try {
      const ids = await api.delete_screenshots(instance.id, list);
      st.shots = st.shots.filter((x) => !st.picked.has(x.id));
      st.picked.clear();
      draw();
      toast.info(t('shots.deleted_many', { count: list.length }), { label: t('common.undo'), onclick: restore(ids) });
    } catch (e) { fail(e); }
  }
  async function exportPicked() {
    try {
      const done = await api.export_screenshots(instance.id, [...st.picked]);
      if (done) toast.success(t('shots.exported', { count: done }));
    } catch (e) { fail(e); }
  }
  const actions = {
    onDelete: removeOne,
    onFolder: () => api.open_screenshots_folder(instance.id).catch(fail),
    onSaveAs: (s) => api.save_screenshot_as(instance.id, s.id).then((ok) => { if (ok) toast.success(t('shots.saved')); }, fail),
    onWallpaper: (s) => api.set_screenshot_wallpaper(instance.id, s.id).then(() => toast.success(t('shots.wallpaper_set'), { label: t('common.undo'), onclick: () => api.set_screenshot_wallpaper(instance.id, '').catch(fail) }), fail),
    onCopy: async (s) => {
      try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': await pngBlob(s.url) })]); toast.success(t('shots.copied')); } catch { toast.error(t('shots.copy_failed')); }
    },
  };

  function tile(s) {
    const img = h('img', { src: s.thumb_url || s.url, alt: '', loading: 'lazy', decoding: 'async' });
    if (!s.thumb_url) queueThumb(instance.id, s, () => img.isConnected, (url) => { s.thumb_url = url; });
    const pick = checkbox({ name: `shot-${s.id}`, label: t('shots.select_name', { name: s.name }), checked: st.picked.has(s.id), onChange: (on) => { on ? st.picked.add(s.id) : st.picked.delete(s.id); drawBar(); } });
    return h('div', { class: `shot-tile${st.picked.has(s.id) ? ' is-picked' : ''}` },
      h('button', { class: 'shot', type: 'button', 'aria-label': t('common.open_name', { name: s.name }), onclick: () => openLightbox({ items: st.shown, index: st.shown.indexOf(s), ...actions }) }, img),
      h('div', { class: 'shot-check' }, pick));
  }
  const tileRow = (r) => { const row = h('div', { class: 'shot-row' }, r.items.map(tile)); row.style.setProperty('--shot-columns', String(st.columns)); return row; };
  const dayRow = (r) => h('h4', { class: 'shot-day' }, formatDate(new Date(r.taken * 1000)));

  function drawBar() {
    const n = st.picked.size;
    bar.hidden = !n;
    bar.replaceChildren(h('span', {}, t('shots.selected', { count: n })),
      h('div', { class: 'row tight' },
        button({ label: t('shots.export_zip'), icon: 'download', size: 'sm', onclick: exportPicked }),
        button({ label: t('common.delete'), icon: 'trash-2', size: 'sm', variant: 'danger', onclick: removePicked }),
        button({ label: t('shots.clear_selection'), size: 'sm', variant: 'ghost', onclick: () => { st.picked.clear(); draw(); } })));
  }
  function draw() {
    if (st.shots === null) return;
    st.shown = filterShots(st.shots, st);
    count.textContent = t('shots.count', { count: st.shots.length });
    drawBar();
    if (!st.shots.length) { body.replaceChildren(emptyState({ flat: true, iconName: 'image', title: t('shots.empty_title'), body: t('shots.empty_body'), action: button({ label: t('instance_screenshots.open_screenshots_folder'), icon: 'folder', onclick: actions.onFolder }) })); return; }
    if (!st.shown.length) { body.replaceChildren(emptyState({ flat: true, iconName: 'search', title: t('shots.no_match_title'), body: t('shots.no_match_body') })); return; }
    if (!grid.el.isConnected) { body.replaceChildren(grid.el); grid.attach(); }
    grid.setItems(layoutRows(st.shown, st.columns, st.sort));
  }
  async function load() {
    try {
      const [rows, signature] = await Promise.all([api.list_screenshots(instance.id), api.screenshots_signature(instance.id)]);
      const known = new Set(rows.map((s) => s.id));
      st.shots = rows; st.signature = signature;
      for (const id of st.picked) if (!known.has(id)) st.picked.delete(id);
      draw();
    } catch (e) { body.replaceChildren(errorState(e, load)); }
  }
  async function poll() {
    if (!el.isConnected || document.hidden) return;
    try { if (await api.screenshots_signature(instance.id) !== st.signature) await load(); } catch { /* the next tick tries again */ }
  }

  let searchTimer = 0;
  const search = h('input', { class: 'input', type: 'search', placeholder: t('shots.search'), 'aria-label': t('shots.search'),
    oninput: (e) => { st.query = e.target.value; clearTimeout(searchTimer); searchTimer = setTimeout(draw, SEARCH_MS); } });
  const tools = h('div', { class: 'shot-tools' }, search,
    segmented({ name: `shots-range-${instance.id}`, label: t('shots.when'), value: 'all', options: [['all', t('shots.range_all')], ['today', t('shots.range_today')], ['week', t('shots.range_week')], ['month', t('shots.range_month')]], onChange: (v) => { st.range = v; draw(); } }),
    select({ name: 'shots-sort', label: t('shots.sort'), value: 'newest', options: Object.entries(SORT_LABEL).map(([k, v]) => [k, t(v)]), onChange: (v) => { st.sort = v; draw(); } }));
  const el = h('div', { class: 'stack shot-gallery' }, count, tools, bar, body);
  const resize = new ResizeObserver(([entry]) => {
    const columns = columnsFor(entry.contentRect.width);
    if (columns !== st.columns) { st.columns = columns; draw(); }
  });
  resize.observe(el);
  const start = () => { if (!st.timer) { st.timer = setInterval(poll, POLL_MS); load(); } };
  const stop = () => { clearInterval(st.timer); st.timer = 0; resize.disconnect(); clearTimeout(searchTimer); grid.stop(); };
  return { el, start, stop, reload: load };
}

// The Overview card of a Java Edition instance.
export function screenshotsCard(instance) {
  const view = gallery(instance);
  const card = h('section', { class: 'card stack shots-card' },
    h('div', { class: 'row between card-head' }, h('h3', {}, t('instance_screenshots.screenshots')),
      iconButton({ icon: 'folder', label: t('instance_screenshots.open_screenshots_folder'), onclick: () => api.open_screenshots_folder(instance.id).catch((e) => toast.error(e.message)) })),
    view.el);
  whenVisible(card, view.start);
  return { el: card, reload: () => view.reload(), stop: view.stop };
}

// The Screenshots tab of a Horizon instance.
export function screenshotsTab(instance) {
  const view = gallery(instance);
  const el = h('section', { class: 'card stack shots-card' },
    h('div', { class: 'row between card-head' }, h('h2', { class: 'section-title' }, t('instance_screenshots.screenshots')),
      h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.open_screenshots_folder(instance.id).catch((e) => toast.error(e.message)) }, icon('folder'), t('instance_screenshots.open_screenshots_folder'))),
    view.el);
  return { el, start: view.start, stop: view.stop };
}
