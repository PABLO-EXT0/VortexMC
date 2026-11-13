// Crit layout's Skins page: the player's own card (3D preview, name, arms) beside the shared skin library (components/skinlib.js:
// LabyMod and Critical catalogs, My skins, capes). Any profile can use it; offline profiles need no sign-in.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { emptyState } from '../../components/states.js';
import { skinLibrary } from '../../components/skinlib.js';
import { skinPreview } from '../../hero/skin_preview.js';
import { forgetSkin } from '../../hero/stage.js';
import { drawDefaultSkin } from '../../hero/skin_default.js';
import { loadImage } from '../../components/skinhead.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { h, button } from './kit.js';

export default async function mount(host, { query }) {
  const id = query.id || store.get().accounts.active || '';
  let profile;
  try { profile = await api.get_skin_profile(id); } catch (e) {
    host.append(emptyState({ iconName: 'user', tone: id ? 'danger' : '', title: t(id ? 'skin.skin_unavailable' : 'skin.no_profile_title'), body: id ? e.message : t('skin.no_profile_body'), action: button({ label: t('skin.all_accounts'), kind: 'primary', onclick: () => { location.hash = '#/accounts'; } }) }));
    return;
  }
  const viewer = skinPreview();
  const name = h('div', { class: 'cr-skname' });
  const arms = h('span', { class: 'cr-chip-ver' });
  const accent = () => getComputedStyle(document.documentElement).getPropertyValue('--accent').trim();
  const show = async () => {
    name.textContent = profile.name;
    arms.textContent = t(profile.variant === 'slim' ? 'skinlib.slim_arms' : 'skinlib.classic_arms');
    const img = (profile.skin ? await loadImage(profile.skin) : null) ?? (profile.local ? drawDefaultSkin(profile.name, accent()) : null);
    await viewer.show(img, profile.variant);
  };
  const act = async (fn) => { profile = await fn(); forgetSkin(id); capes.owned = profile.local || profile.managed ? null : profile.capes; capes.current = profile.cape_id ?? null; lib.redraw(); await show(); toast.success(t('skin.saved_it_can_take_a_minute')); };
  const capes = { owned: profile.local || profile.managed ? null : profile.capes, current: profile.cape_id ?? null, equip: (capeId) => act(() => (profile.local ? api.set_offline_cape(id, capeId) : api.set_cape(id, capeId ?? undefined))) };
  const lib = skinLibrary({ apply: (data, variant) => act(() => api.upload_skin(id, data, variant)), capes });
  host.append(
    h('div', { class: 'cr-phead' }, h('div', {}, h('h2', { class: 'cr-title' }, t('skinlib.skins')), h('p', { class: 'cr-sub' }, t('critlayout.skins_sub'))), lib.provider),
    h('div', { class: 'cr-skins' }, h('section', { class: 'cr-skcard' }, h('div', { class: 'cr-skstage' }, viewer.el), name, arms), lib.el));
  await show();
  return () => viewer.dispose();
}
