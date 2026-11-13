// Prism's Version and Screenshots pages. Version lists what the instance is made of (VortexMC knows two parts: the game and
// the loader) with Prism's component actions; Screenshots is Prism's icon grid with its actions, plus VortexMC's Save as,
// Export and Use as background.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { confirmDialog } from '../../components/dialog.js';
import { loaderName } from '../../components/loaderpicker.js';
import { gameState, isActive } from '../../components/play.js';
import { toast } from '../../components/toast.js';
import { adopt } from '../../theme.js';
import { t } from '../../i18n.js';
import { actionBar, actionPage, size, table, track, when } from './kit.js';

const fail = (e) => toast.error(e.message);

export function versionPage(ctx) {
  const { instance } = ctx;
  const running = () => isActive(gameState(instance));
  const parts = () => (instance.type === 'horizon'
    ? [{ id: 'horizon', name: t('common.horizon'), version: instance.horizon_build || instance.mc_version }]
    : [{ id: 'minecraft', name: t('prismlayout.minecraft'), version: instance.mc_version },
      ...(instance.loader ? [{ id: 'loader', name: loaderName(instance.loader), version: instance.loader_version }] : [])]);
  const list = table({ key: (p) => p.id, label: t('prismlayout.version'), multi: false, onSelect: (sel) => bar.update(sel),
    columns: [{ label: t('common.name'), cell: (p) => p.name }, { label: t('prismlayout.version'), cell: (p) => p.version ?? '' }] });
  const info = h('div', { class: 'pl-infoframe', role: 'status' });
  const draw = () => {
    list.set(parts());
    info.textContent = instance.type === 'horizon' ? '' : instance.loader ? t('prismlayout.version_info_loader', { loader: loaderName(instance.loader) }) : t('prismlayout.version_info_vanilla');
  };
  const changed = (saved) => { Object.assign(instance, saved); draw(); ctx.refresh(); };
  const picker = () => import('../../pages/instance/loader.js').then((m) => m.openLoaderPicker(instance, changed));
  const isLoader = (sel) => sel[0]?.id === 'loader';
  const java = instance.type !== 'horizon';
  const bar = actionBar([
    { key: 'change-version', label: t('prismlayout.change_version'), icon: 'layers', run: picker, when: (sel) => java && isLoader(sel) && !running(), tip: t('prismlayout.change_version_tip') },
    { key: 'move-up', label: t('prismlayout.move_up'), icon: 'chevron-up', na: true },
    { key: 'move-down', label: t('prismlayout.move_down'), icon: 'chevron-down', na: true },
    { key: 'remove', label: t('prismlayout.remove'), icon: 'trash-2', when: (sel) => isLoader(sel) && !running(), run: async () => {
      if (!await confirmDialog({ title: t('prismlayout.remove_loader_title', { loader: loaderName(instance.loader) }), body: t('prismlayout.remove_loader_body'), confirm: t('prismlayout.remove'), danger: true })) return;
      try { await track(() => api.set_instance_loader(instance.id, '', '')); changed(await api.get_instance(instance.id)); } catch (e) { fail(e); }
    } },
    { separator: true },
    { key: 'customize', label: t('prismlayout.customize'), icon: 'pencil', na: true },
    { key: 'edit', label: t('prismlayout.edit'), icon: 'pencil', na: true },
    { key: 'revert', label: t('prismlayout.revert'), icon: 'rotate-ccw', na: true },
    { separator: true },
    { key: 'install-loader', label: t('prismlayout.install_loader'), icon: 'download', run: picker, when: () => java && !running() },
    { key: 'add-jar', label: t('prismlayout.add_to_jar'), icon: 'plus', na: true },
    { key: 'replace-jar', label: t('prismlayout.replace_jar'), icon: 'plus', na: true },
    { key: 'add-agents', label: t('prismlayout.add_agents'), icon: 'plus', na: true },
    { key: 'add-empty', label: t('prismlayout.add_empty'), icon: 'plus', na: true },
    { key: 'import-components', label: t('prismlayout.import_components'), icon: 'upload', na: true },
    { separator: true },
    { key: 'minecraft-folder', label: t('prismlayout.open_minecraft'), icon: 'folder', run: () => api.open_instance_folder(instance.id).catch(fail) },
    { key: 'libraries-folder', label: t('prismlayout.open_libraries'), icon: 'folder', na: true },
    { key: 'reload', label: t('prismlayout.reload'), icon: 'refresh-cw', run: async () => { try { Object.assign(instance, await api.get_instance(instance.id)); draw(); } catch (e) { fail(e); } } },
    { key: 'download-all', label: t('prismlayout.download_all'), icon: 'download', na: true },
  ]);
  const offGame = store.select((s) => s.games[instance.id]?.state, () => bar.update(list.selected()));
  draw();
  return { el: actionPage([list.el, info], bar, 'version'), refresh: draw, stop: offGame };
}

export function screenshotsPage({ instance }) {
  let shots = [], picked = new Set(), loaded = false;
  const grid = h('div', { class: 'pl-shots', role: 'listbox', tabindex: '0', 'aria-multiselectable': 'true', 'aria-label': t('instance_screenshots.screenshots') });
  const status = h('span', { class: 'pl-note', role: 'status' });
  const sel = () => shots.filter((s) => picked.has(s.id));
  function mark() {
    for (const el of grid.children) el.setAttribute('aria-selected', String(picked.has(el.dataset.id)));
    bar.update(sel());
  }
  let anchor = null;
  function choose(id, e = {}) {
    if (e.shiftKey && anchor) {
      const a = shots.findIndex((s) => s.id === anchor), b = shots.findIndex((s) => s.id === id);
      picked = new Set(shots.slice(Math.min(a, b), Math.max(a, b) + 1).map((s) => s.id));
    } else if (e.ctrlKey || e.metaKey) { if (picked.has(id)) picked.delete(id); else picked.add(id); anchor = id; }
    else { picked = new Set([id]); anchor = id; }
    mark();
  }
  const tile = (s) => {
    const img = h('img', { src: s.thumb_url || s.url, alt: '', loading: 'lazy', decoding: 'async' });
    if (!s.thumb_url) import('../../pages/instance/shots_thumbs.js').then((m) => m.queueThumb(instance.id, s, () => img.isConnected, (url) => { s.thumb_url = url; })).catch(() => {});
    return h('div', { class: 'pl-shot', role: 'option', 'aria-selected': 'false', title: `${s.name}\n${when(s.taken)} · ${size(s.size)}`, dataset: { id: s.id },
      onclick: (e) => choose(s.id, e), ondblclick: () => view(s) }, img, h('span', { class: 'pl-shot-name' }, s.name));
  };
  async function load() {
    try { shots = await api.list_screenshots(instance.id, 0); } catch (e) { fail(e); shots = []; }
    loaded = true;
    picked = new Set([...picked].filter((id) => shots.some((s) => s.id === id)));
    grid.replaceChildren(...(shots.length ? shots.map(tile) : [h('p', { class: 'pl-note pl-pad' }, t('prismlayout.no_screenshots'))]));
    status.textContent = t('prismlayout.screenshot_count', { count: shots.length });
    mark();
  }
  const restore = (ids) => async () => { try { for (const id of ids) await api.restore_trash(id, 'copy'); await load(); } catch (e) { fail(e); } };
  async function remove(list) {
    try {
      const ids = list.length === 1 ? await api.delete_screenshot(instance.id, list[0].id) : await api.delete_screenshots(instance.id, list.map((s) => s.id));
      toast.info(list.length === 1 ? t('instance_screenshots.deleted_name', { name: list[0].name }) : t('shots.deleted_many', { count: list.length }), { label: t('common.undo'), onclick: restore(ids) });
    } catch (e) { fail(e); }
    load();
  }
  async function copyImage([s]) {
    try {
      const { pngBlob } = await import('../../pages/instance/shots_thumbs.js');
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': await pngBlob(s.url) })]);
      toast.success(t('shots.copied'));
    } catch { toast.error(t('shots.copy_failed')); }
  }
  async function wallpaper(s) {
    try {
      const { encode } = await import('../../hero/picture_io.js');
      const img = await new Promise((resolve, reject) => { const i = new Image(); i.onload = () => resolve(i); i.onerror = () => reject(new Error(t('shots.background_failed'))); i.src = s.url; });
      adopt(await api.set_background(encode(img, { side: 2560, type: 'image/jpeg', quality: 0.88 })));
      toast.success(t('shots.wallpaper_set'));
    } catch (e) { fail(e); }
  }
  const saveAs = (s) => api.save_screenshot_as(instance.id, s.id).then((ok) => { if (ok) toast.success(t('shots.saved')); }, fail);
  const view = (s) => import('../../components/lightbox.js').then((m) => m.openLightbox({ items: shots, index: shots.indexOf(s),
    onDelete: async (x) => { await remove([x]); return true; }, onFolder: () => api.open_screenshots_folder(instance.id).catch(fail), onSaveAs: saveAs, onWallpaper: wallpaper, onCopy: (x) => copyImage([x]) }));
  const bar = actionBar([
    { key: 'upload', label: t('prismlayout.upload'), icon: 'upload', na: true },
    { key: 'delete', label: t('common.delete'), icon: 'trash-2', run: remove, when: (l) => l.length > 0 },
    { key: 'rename', label: t('prismlayout.rename'), icon: 'pencil', na: true },
    { key: 'folder', label: t('prismlayout.view_folder'), icon: 'folder', run: () => api.open_screenshots_folder(instance.id).catch(fail) },
    { key: 'copy-image', label: t('prismlayout.copy_image'), icon: 'copy', run: copyImage, when: (l) => l.length === 1 },
    { key: 'copy-files', label: t('prismlayout.copy_files'), icon: 'copy', na: true },
    { group: t('prismlayout.vortex_group') },
    { key: 'view', label: t('prismlayout.view_shot'), icon: 'image', run: ([s]) => view(s), when: (l) => l.length === 1 },
    { key: 'save-as', label: t('prismlayout.save_as'), icon: 'download', run: ([s]) => saveAs(s), when: (l) => l.length === 1 },
    { key: 'export', label: t('common.export'), icon: 'upload', when: (l) => l.length > 0,
      run: async (l) => { try { const done = await api.export_screenshots(instance.id, l.map((s) => s.id)); if (done) toast.success(t('shots.exported', { count: done })); } catch (e) { fail(e); } } },
    { key: 'wallpaper', label: t('prismlayout.use_as_background'), icon: 'image', run: ([s]) => wallpaper(s), when: (l) => l.length === 1 },
  ]);
  grid.addEventListener('keydown', (e) => {
    if (e.key === 'Delete' && picked.size) { e.preventDefault(); remove(sel()); }   // i18n-ok: key name
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') { e.preventDefault(); picked = new Set(shots.map((s) => s.id)); mark(); }
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'c' && picked.size === 1) { e.preventDefault(); copyImage(sel()); }
    else if (e.key === 'Enter' && picked.size === 1) { e.preventDefault(); view(sel()[0]); }   // i18n-ok: key name
  });
  return { el: actionPage([grid, h('div', { class: 'pl-row-fields' }, status)], bar, 'screenshots'), onShow: () => { if (!loaded) load(); }, refresh: load };
}
