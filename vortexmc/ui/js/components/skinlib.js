// The skin and cape library, one module for every layout: LabyMod's and the Critical catalog, the player's saved skins, and
// capes. A skin is applied through the page's own `apply` (upload_skin: any account type, offline needs no sign-in); nothing
// here talks to a site itself, the bridge does (skin_catalog, skin_texture, list_saved_skins).
import { api } from '../api.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { loadImage } from './skinhead.js';
import { flatFigure } from '../hero/skin_flat.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

const PAGE = 20;
const ORDERS = { most_used: () => t('skinlib.order_most_used'), latest: () => t('skinlib.order_latest'), trending_24h: () => t('skinlib.order_trending_24h'), trending_7d: () => t('skinlib.order_trending_7d'), trending_30d: () => t('skinlib.order_trending_30d') };
const pictures = new Map();   // catalog address -> Promise<base64>, so a picture is fetched once per session

const picture = (url, kind = 'skin') => {
  if (!pictures.has(url)) pictures.set(url, api.skin_texture(url, kind).catch((e) => { pictures.delete(url); throw e; }));
  return pictures.get(url);
};

// Slim arms leave the last arm column empty (pixel 54, row 20 of a 64 x 64 skin); 64 x 32 skins are always classic.
function guessVariant(img) {
  if (img.naturalHeight < 64) return 'classic';
  const c = document.createElement('canvas'); c.width = c.height = 64;
  const g = c.getContext('2d'); g.drawImage(img, 0, 0);
  return g.getImageData(54, 20, 1, 1).data[3] === 0 ? 'slim' : 'classic';
}

const figure = (img, variant) => { const c = flatFigure(img, variant); c.classList.replace('scene-flat', 'skl-fig'); return c; };
function capeFace(img) {
  const c = h('canvas', { class: 'skl-fig skl-cape', width: 10, height: 16, 'aria-hidden': 'true' });
  const s = img.naturalWidth / 64;   // some capes are high resolution
  const g = c.getContext('2d'); g.imageSmoothingEnabled = false; g.drawImage(img, s, s, 10 * s, 16 * s, 0, 0, 10, 16);
  return c;
}

/** props: apply(data, variant) -> Promise, called with a skin's base64 PNG; capes: { owned: [{id, alias, image, active}] | null,
 *  current: catalog id | null, equip(id | null) -> Promise }. owned is a signed-in account's own capes; without it the catalog
 *  is offered (offline profiles wear a catalog cape in every game) and `current` marks the worn one.
 *  Returns { el, provider } (provider is the LabyMod / Critical switch, which a page may place in its header). */
export function skinLibrary({ apply, capes }) {
  const st = { tab: 'skins', view: 'catalog', source: 'laby', order: 'most_used', search: '', items: [], more: false, next: 0, busy: false, error: '', seq: 0 };
  const radio = (label, value, cur, on, ic) => h('button', { class: 'skl-opt', type: 'button', role: 'radio', 'aria-checked': String(value === cur), title: ic ? label : null, 'aria-label': ic ? label : null, onclick: () => on(value) },
    ic ? icon(ic, 16) : null, ic ? null : h('span', {}, label));
  const body = h('div', { class: 'skl-body' });
  const controls = h('div', { class: 'skl-controls' });
  const tabs = h('div', { class: 'skl-tabs', role: 'radiogroup', 'aria-label': t('skinlib.tabs') });
  const provider = h('div', { class: 'skl-provider', role: 'radiogroup', 'aria-label': t('skinlib.source') });
  const el = h('div', { class: 'skl' }, tabs, controls, body);
  let search = null;

  const fail = (e) => toast.error(e.message);
  const give = async (data, variant) => { try { await apply(data, variant); } catch (e) { fail(e); } };

  async function load(reset) {
    if (st.busy && !reset) return;
    const mine = ++st.seq;
    if (reset) { st.items = []; st.next = 0; st.more = false; }
    st.busy = true; st.error = '';
    draw();
    try {
      if (st.view === 'mine') {
        const q = st.search.toLowerCase();
        st.items = (await api.list_saved_skins()).filter((s) => !q || s.name.toLowerCase().includes(q)).map((s) => ({ ...s, saved: true }));
      } else {
        const r = await api.skin_catalog(st.source, st.next, st.search, st.order, 'all');
        if (mine !== st.seq) return;
        st.items = [...st.items, ...r.skins]; st.more = r.has_more; st.next = r.next_offset;
      }
    } catch (e) { if (mine === st.seq) st.error = e.message; }
    if (mine !== st.seq) return;
    st.busy = false;
    draw();
  }

  function skinCard(s) {
    const thumb = h('div', { class: 'skl-thumb' });
    const done = (async () => {
      const data = s.saved ? s.data : await picture(s.url);
      const img = await loadImage(data);
      if (img) thumb.replaceChildren(figure(img, s.variant ?? (s.slim ? 'slim' : 'classic')));
      return { data, img };
    })();
    done.catch(() => thumb.append(h('span', { class: 'skl-miss' }, icon('image', 20))));
    const variant = s.variant ?? (s.slim ? 'slim' : 'classic');
    const meta = [s.uses ? t('skinlib.uses', { count: s.uses.toLocaleString() }) : '', variant === 'slim' ? t('skinlib.slim_arms') : t('skinlib.classic_arms')].filter(Boolean).join(' · ');
    const use = h('button', { class: 'skl-use', type: 'button', onclick: async (e) => { const b = e.currentTarget; b.disabled = true; try { await give((await done).data, variant); } catch (err) { fail(err); } b.disabled = false; } }, icon('check', 14), h('span', {}, t('skinlib.apply')));
    const side = s.saved
      ? h('button', { class: 'skl-side', type: 'button', 'aria-label': t('skinlib.delete_skin', { name: s.name }), title: t('skinlib.delete_skin', { name: s.name }), onclick: async () => { try { await api.delete_saved_skin(s.id); await load(true); } catch (e) { fail(e); } } }, icon('trash-2', 16))
      : h('button', { class: 'skl-side skl-star', type: 'button', 'aria-label': t('skinlib.save_skin', { name: s.name }), title: t('skinlib.save_skin', { name: s.name }),
        onclick: async (e) => { const b = e.currentTarget; try { await api.save_skin(s.name, (await done).data, variant); b.classList.add('is-on'); toast.success(t('skinlib.saved')); } catch (err) { fail(err); } } }, icon('star', 16));
    return h('div', { class: 'skl-card' }, thumb, h('div', { class: 'skl-name', title: s.name }, s.name), h('div', { class: 'skl-meta' }, meta), h('div', { class: 'skl-acts' }, use, side));
  }

  function newSkin() {
    const file = h('input', { type: 'file', accept: 'image/png', hidden: true, onchange: async (e) => {
      const f = e.target.files?.[0]; e.target.value = '';
      if (!f) return;
      try {
        const data = await new Promise((ok, no) => { const r = new FileReader(); r.onerror = () => no(new Error(t('skin.file_unreadable'))); r.onload = () => ok(String(r.result).split(',')[1] ?? ''); r.readAsDataURL(f); });
        const img = await loadImage(data);
        if (!img) throw new Error(t('skin.png_only'));
        await api.save_skin(f.name.replace(/\.png$/i, '') || t('skinlib.new_skin'), data, guessVariant(img));
        await load(true);
      } catch (err) { fail(err); }
    } });
    return h('button', { class: 'skl-card skl-new', type: 'button', onclick: () => file.click() }, file, h('span', { class: 'skl-plus' }, icon('plus', 24)), h('span', { class: 'skl-name' }, t('skinlib.new_skin')));
  }

  function capeCard(c, { active, owned }) {
    const thumb = h('div', { class: 'skl-thumb' });
    if (c === null) thumb.append(h('span', { class: 'skl-none' }, icon('x', 24)));
    else (owned ? Promise.resolve(c.image) : picture(c.url, 'cape')).then(loadImage).then((img) => img && thumb.replaceChildren(capeFace(img)), () => {});
    const label = c === null ? t('skin.no_cape') : (c.alias ?? c.name);
    const act = owned || capes.equip
      ? h('button', { class: 'skl-use', type: 'button', disabled: active || null, onclick: async (e) => { const b = e.currentTarget; b.disabled = true; try { await capes.equip(c?.id ?? null); } catch (err) { fail(err); b.disabled = active || null; } } }, icon('check', 14), h('span', {}, c === null ? label : active ? t('skinlib.worn') : t('skinlib.equip')))
      : null;
    return h('div', { class: `skl-card skl-capecard${active ? ' is-active' : ''}` }, thumb, h('div', { class: 'skl-name', title: label }, label), act ? h('div', { class: 'skl-acts' }, act) : null);
  }

  function drawCapes() {
    if (capes.owned) {
      const worn = capes.owned.some((c) => c.active);
      return h('div', { class: 'skl-grid' }, capeCard(null, { active: !worn, owned: true }), ...capes.owned.map((c) => capeCard(c, { active: c.active, owned: true })));
    }
    if (!st.capes) { api.skin_capes().then((l) => { st.capes = l; if (st.tab === 'capes') draw(); }, (e) => { st.capes = []; fail(e); }); return h('p', { class: 'skl-note' }, t('skinlib.loading')); }
    const now = capes.current ?? null;
    return h('div', { class: 'skl-grid' }, capeCard(null, { active: now === null }), ...st.capes.map((c) => capeCard(c, { active: c.id === now })));
  }

  function drawSkins() {
    const out = [];
    if (st.error) out.push(h('div', { class: 'skl-error' }, h('p', {}, st.error), h('button', { class: 'skl-use', type: 'button', onclick: () => load(true) }, icon('refresh-cw', 14), h('span', {}, t('common.try_again')))));
    const cards = st.items.map(skinCard);
    if (st.view === 'mine') cards.push(newSkin());
    if (cards.length) out.push(h('div', { class: 'skl-grid' }, ...cards));
    if (st.busy) out.push(h('p', { class: 'skl-note' }, t('skinlib.loading')));
    else if (!st.error && !st.items.length && st.view === 'catalog') out.push(h('p', { class: 'skl-note' }, t('skinlib.no_results')));
    if (st.more && !st.busy) out.push(h('div', { class: 'skl-more' }, h('button', { class: 'skl-use', type: 'button', onclick: () => load(false) }, h('span', {}, t('skinlib.show_more')))));
    return h('div', {}, ...out);
  }

  function draw() {
    tabs.replaceChildren(radio(t('skinlib.skins'), 'skins', st.tab, (v) => { st.tab = v; draw(); }, null), radio(t('skinlib.capes'), 'capes', st.tab, (v) => { st.tab = v; draw(); }, null));
    tabs.children[0].prepend(icon('shirt', 16)); tabs.children[1].prepend(icon('flag', 16));
    provider.replaceChildren(radio('LabyMod', 'laby', st.source, (v) => { st.source = v; load(true); }), radio(t('skinlib.critical'), 'critical', st.source, (v) => { st.source = v; load(true); }));
    provider.hidden = st.tab !== 'skins' || st.view !== 'catalog';
    controls.hidden = st.tab !== 'skins';
    const keep = search && document.activeElement === search;
    if (!search) {
      search = h('input', { class: 'skl-search', type: 'search', 'aria-label': t('skinlib.search'), oninput: (e) => { st.search = e.target.value.trim(); clearTimeout(search.timer); search.timer = setTimeout(() => load(true), 350); } });
    }
    search.placeholder = st.view === 'mine' ? t('skinlib.search_mine') : t('skinlib.search_tags');
    const sort = h('select', { class: 'skl-sort', 'aria-label': t('skinlib.sort'), hidden: st.view !== 'catalog' || st.source !== 'laby', onchange: (e) => { st.order = e.target.value; load(true); } },
      Object.entries(ORDERS).map(([o, label]) => h('option', { value: o, selected: o === st.order || null }, label())));
    controls.replaceChildren(h('div', { class: 'skl-view', role: 'radiogroup', 'aria-label': t('skinlib.view') },
      radio(t('skinlib.my_skins'), 'mine', st.view, (v) => { st.view = v; st.search = ''; search.value = ''; load(true); }, 'shirt'),
      radio(t('skinlib.catalog'), 'catalog', st.view, (v) => { st.view = v; st.search = ''; search.value = ''; load(true); }, 'layout-grid')),
      h('label', { class: 'skl-find' }, icon('search', 16), search), sort);
    body.replaceChildren(st.tab === 'capes' ? drawCapes() : drawSkins());
    if (keep) search.focus();
  }

  load(true);
  return { el, provider, redraw: draw };
}
