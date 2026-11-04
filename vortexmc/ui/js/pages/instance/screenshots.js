// Screenshots gallery: a lazy grid, then a full-size viewer. Pictures load through the local server under this window's token.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { button, iconButton } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { whenVisible } from '../../components/lazy.js';
import { emptyNote, openLightbox } from '../../components/lightbox.js';

const PAGE = 24;

export function screenshotsCard(instance) {
  let shots = null;
  let shown = PAGE;
  const grid = h('div', { class: 'shot-grid' });
  const more = h('div', { class: 'row', hidden: true });
  const body = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  const count = h('p', { class: 'dim' }, 'Taken with F2 in the game.');
  const card = h('section', { class: 'card stack shots-card' },
    h('div', { class: 'row between card-head' }, h('div', {}, h('h3', {}, 'Screenshots'), count),
      iconButton({ icon: 'folder', label: 'Open screenshots folder', onclick: () => api.open_screenshots_folder(instance.id).catch((e) => toast.error(e.message)) })),
    body);

  // No "Are you sure?": the picture goes to the trash at once and the toast offers Undo for a few seconds.
  async function remove(s) {
    let trashId;
    try { trashId = await api.delete_screenshot(instance.id, s.name); } catch (e) { toast.error(e.message); return false; }
    shots = shots.filter((x) => x.name !== s.name);
    draw();
    toast.info(`Deleted ${s.name}`, { label: 'Undo', onclick: async () => {
      try { await api.restore_trash(trashId, 'copy'); await load(); toast.info('Screenshot restored'); } catch (e) { toast.error(e.message); }
    } });
    return true;
  }
  const tile = (s, at) => h('button', { class: 'shot', type: 'button', 'aria-label': `Open ${s.name}`, onclick: () => openLightbox({ items: shots, index: at, onDelete: remove }) },
    h('img', { src: s.url, alt: '', loading: 'lazy', decoding: 'async' }));
  function draw() {
    count.textContent = shots.length ? `${shots.length} screenshot${shots.length === 1 ? '' : 's'}, newest first.` : 'Taken with F2 in the game.';
    if (!shots.length) { body.replaceChildren(emptyNote('image', 'No screenshots yet. Press F2 in the game to take one.')); return; }
    grid.replaceChildren(...shots.slice(0, shown).map(tile));
    more.hidden = shots.length <= shown;
    more.replaceChildren(button({ label: `Show ${Math.min(PAGE, shots.length - shown)} more`, icon: 'chevron-down', size: 'sm', onclick: () => { shown += PAGE; draw(); } }));
    body.replaceChildren(grid, more);
  }
  async function load() {
    try { shots = await api.list_screenshots(instance.id); shown = PAGE; draw(); } catch (e) {
      body.replaceChildren(h('p', { class: 'badge-bad' }, e.message), button({ label: 'Try again', icon: 'refresh-cw', size: 'sm', onclick: load }));
    }
  }
  whenVisible(card, load);
  return { el: card, reload: () => { if (shots) load(); }, stop: () => {} };
}
