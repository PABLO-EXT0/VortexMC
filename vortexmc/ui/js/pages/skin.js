// One profile's skin (and capes for Microsoft accounts). A picked or dropped file previews here and is applied with one
// button. Offline profiles keep their skin in VortexMC (Home, Accounts); Minecraft shows skins only for Microsoft accounts.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { noticeCard, emptyState } from '../components/states.js';
import { confirmDialog } from '../components/dialog.js';
import { skinPreview } from '../hero/skin_preview.js';
import { forgetSkin } from '../hero/stage.js';
import { drawDefaultSkin } from '../hero/skin_default.js';
import { loadImage } from '../components/skinhead.js';
import { toast } from '../components/toast.js';
import { t } from '../i18n.js';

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
    host.append(emptyState({ iconName: 'user', tone: 'danger', title: t('skin.skin_unavailable'), body: e.message, action: h('a', { class: 'btn btn-primary', href: '#/accounts' }, t('skin.all_accounts')) }));
    return;
  }
  document.getElementById('page-title').textContent = t('skin.name_s_skin', { name: profile.name });
  const local = Boolean(profile.local);
  const viewer = skinPreview();
  const accent = () => getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
  const side = h('div', { class: 'stack' });
  let picked = null;   // { data, img } waiting for Apply
  let variant = profile.variant;

  const show = async () => {
    const img = picked?.img ?? (profile.skin ? await loadImage(profile.skin) : null) ?? (local ? drawDefaultSkin(profile.name, accent()) : null);
    await viewer.show(img, variant);
  };
  const act = async (fn, button) => {
    if (button) button.disabled = true;
    try {
      profile = await fn();
      variant = profile.variant;
      picked = null;
      forgetSkin(id);
      await redraw();
      toast.success(local ? t('skin.saved_home_and_accounts_now_show') : t('skin.saved_it_can_take_a_minute'));
    } catch (e) { toast.error(e.message); }
    if (button) button.disabled = false;
  };
  const takeFile = async (file) => {
    if (!file) return;
    try {
      if (file.size > 256 * 1024) throw new Error('That image is too large for a skin (256 KB at most)');
      const data = await readBase64(file);
      const img = await loadImage(data);
      if (!img) throw new Error('A skin must be a PNG image');
      const size = [img.naturalWidth, img.naturalHeight];
      if (size[0] !== 64 || (size[1] !== 64 && size[1] !== 32)) throw new Error(`A skin must be 64x64 or 64x32 pixels; this one is ${size[0]}x${size[1]}`);
      picked = { data, img };
      await redraw();
    } catch (err) { toast.error(err.message); }
  };
  const choose = (e) => { const file = e.target.files?.[0]; e.target.value = ''; takeFile(file); };
  const setVariant = (value) => {
    variant = value;
    redraw();
  };
  const reset = async (e) => {
    const yes = await confirmDialog({ title: t('skin.use_the_default_skin'), body: local ? t('skin.vortexmc_forgets_the_custom_skin_of') : t('skin.the_current_skin_leaves_this_account'), confirm: t('skin.reset') });
    if (yes) act(() => api.reset_skin(id), e.target);
  };

  function redraw() {
    const file = h('input', { type: 'file', accept: 'image/png', hidden: true, onchange: choose });
    const changed = picked || (variant !== profile.variant && (!local || profile.skin));
    const apply = (e) => act(() => (picked ? api.upload_skin(id, picked.data, variant) : api.set_skin_variant(id, variant)), e.target);
    const radio = (value, label) => h('label', { class: 'row' },
      h('input', { type: 'radio', name: 'arms', value, checked: variant === value, onchange: () => setVariant(value) }), label);
    const capes = [{ id: null, alias: t('skin.no_cape'), active: !profile.capes.some((c) => c.active) }, ...profile.capes];
    const cards = [
      profile.stale ? noticeCard({ title: t('skin.showing_the_saved_skin'), body: profile.reason ?? t('skin.the_minecraft_services_could_not_be') }) : null,
      h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, t('common.skin')),
        h('fieldset', { class: 'row plain' }, h('legend', { class: 'dim' }, t('skin.arms')), radio('classic', t('skin.classic')), radio('slim', t('skin.slim'))),
        h('div', { class: 'row' }, file,
          h('button', { class: 'btn', type: 'button', disabled: profile.stale, onclick: () => file.click() }, t('skin.choose_png')),
          h('button', { class: 'btn btn-primary', type: 'button', disabled: !changed || profile.stale, onclick: apply }, t('skin.apply')),
          picked ? h('button', { class: 'btn btn-ghost', type: 'button', onclick: () => { picked = null; redraw(); } }, t('skin.discard')) : null,
          h('button', { class: 'btn btn-ghost', type: 'button', disabled: profile.stale || (local && !profile.skin), onclick: reset }, t('skin.reset'))),
        h('p', { class: 'dim' }, local
          ? `64x64 or 64x32 PNG. Choose one or drop it on the model. ${profile.skin ? t('skin.custom_skin') : t('skin.now_showing_the_default_skin')} Shown in VortexMC; Minecraft shows skins only for Microsoft accounts.`
          : '64x64 or 64x32 PNG. Choose one or drop it on the model.')),
      profile.capes.length ? h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, t('skin.cape')),
        capes.map((c) => h('label', { class: 'row' },
          h('input', { type: 'radio', name: 'cape', checked: c.active, disabled: profile.stale, onchange: () => act(() => api.set_cape(id, c.id ?? undefined)) }),
          c.id ? capeThumb(c.image) : null, c.alias))) : null,
    ].filter(Boolean);
    side.replaceChildren(...cards);
    return show();
  }

  const stageCard = h('section', { class: 'card skin-stage' }, viewer.el);
  stageCard.addEventListener('dragover', (e) => { e.preventDefault(); stageCard.classList.add('is-drop'); });
  stageCard.addEventListener('dragleave', () => stageCard.classList.remove('is-drop'));
  stageCard.addEventListener('drop', (e) => { e.preventDefault(); stageCard.classList.remove('is-drop'); takeFile(e.dataTransfer?.files?.[0]); });
  host.append(h('div', { class: 'skin-layout' }, stageCard, side));
  await redraw();
  return () => viewer.dispose();
}
