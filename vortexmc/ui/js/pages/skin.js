// One Microsoft account's skin and capes. A picked file previews here and is applied with one button.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { noticeCard, emptyState } from '../components/states.js';
import { confirmDialog } from '../components/dialog.js';
import { skinViewer } from '../components/skinviewer.js';
import { loadImage } from '../components/skinhead.js';
import { toast } from '../components/toast.js';

const readBase64 = (file) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onerror = () => reject(new Error('That file could not be read'));
  reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '');
  reader.readAsDataURL(file);
});

function capeThumb(base64) {
  const c = h('canvas', { class: 'cape-thumb', width: 10, height: 16, 'aria-hidden': 'true' });
  if (base64) {
    loadImage(base64).then((img) => {
      if (!img) return;
      const scale = img.naturalWidth / 64;  // some capes are high resolution
      c.getContext('2d').drawImage(img, scale, scale, 10 * scale, 16 * scale, 0, 0, 10, 16);
    });
  }
  return c;
}

export default async function mount(host, { query }) {
  const id = query.id ?? '';
  let profile;
  try {
    profile = await api.get_skin_profile(id);
  } catch (e) {
    host.append(emptyState({ iconName: 'user', tone: 'danger', title: 'Skin unavailable', body: e.message, action: h('a', { class: 'btn btn-primary', href: '#/accounts' }, 'All accounts') }));
    return;
  }
  document.getElementById('page-title').textContent = `${profile.name}'s skin`;
  const viewer = skinViewer();
  const side = h('div', { class: 'stack' });
  let picked = null;   // { data, img } waiting for Apply
  let variant = profile.variant;

  const show = async () => {
    const img = picked?.img ?? (profile.skin ? await loadImage(profile.skin) : null);
    viewer.show(img, variant);
  };
  const act = async (fn, button) => {
    if (button) button.disabled = true;
    try {
      profile = await fn();
      variant = profile.variant;
      picked = null;
      await redraw();
      toast.success('Saved. It can take a minute to show in game.');
    } catch (e) { toast.error(e.message); }
    if (button) button.disabled = false;
  };
  const choose = async (e) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      const data = await readBase64(file);
      const img = await loadImage(data);
      if (!img) throw new Error('A skin must be a PNG image');
      picked = { data, img };
      await redraw();
    } catch (err) { toast.error(err.message); }
  };
  const setVariant = (value) => {
    variant = value;
    redraw();
  };
  const reset = async (e) => {
    const yes = await confirmDialog({ title: 'Use the default skin?', body: 'The current skin leaves this account. Keep a copy if you want it back.', confirm: 'Reset' });
    if (yes) act(() => api.reset_skin(id), e.target);
  };

  function redraw() {
    const file = h('input', { type: 'file', accept: 'image/png', hidden: true, onchange: choose });
    const changed = picked || variant !== profile.variant;
    const apply = (e) => act(() => (picked ? api.upload_skin(id, picked.data, variant) : api.set_skin_variant(id, variant)), e.target);
    const radio = (value, label) => h('label', { class: 'row' },
      h('input', { type: 'radio', name: 'arms', value, checked: variant === value, onchange: () => setVariant(value) }), label);
    const capes = [{ id: null, alias: 'No cape', active: !profile.capes.some((c) => c.active) }, ...profile.capes];
    const cards = [
      profile.stale ? noticeCard({ title: 'Showing the saved skin', body: profile.reason ?? 'The Minecraft services could not be reached.' }) : null,
      h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, 'Skin'),
        h('fieldset', { class: 'row plain' }, h('legend', { class: 'dim' }, 'Arms'), radio('classic', 'Classic'), radio('slim', 'Slim')),
        h('div', { class: 'row' }, file,
          h('button', { class: 'btn', type: 'button', disabled: profile.stale, onclick: () => file.click() }, 'Choose PNG'),
          h('button', { class: 'btn btn-primary', type: 'button', disabled: !changed || profile.stale, onclick: apply }, 'Apply'),
          picked ? h('button', { class: 'btn btn-ghost', type: 'button', onclick: () => { picked = null; redraw(); } }, 'Discard') : null,
          h('button', { class: 'btn btn-ghost', type: 'button', disabled: profile.stale, onclick: reset }, 'Reset')),
        h('p', { class: 'dim' }, '64x64 or 64x32 PNG.')),
      profile.capes.length ? h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, 'Cape'),
        capes.map((c) => h('label', { class: 'row' },
          h('input', { type: 'radio', name: 'cape', checked: c.active, disabled: profile.stale, onchange: () => act(() => api.set_cape(id, c.id ?? undefined)) }),
          c.id ? capeThumb(c.image) : null, c.alias))) : null,
    ].filter(Boolean);
    side.replaceChildren(...cards);
    return show();
  }

  host.append(h('div', { class: 'skin-layout' }, h('section', { class: 'card' }, viewer.el), side));
  await redraw();
}
