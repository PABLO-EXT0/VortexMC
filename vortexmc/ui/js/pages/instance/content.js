// Content tab: the mod list is the page; what it depends on (loader, packs, modpack) stands beside it.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { loaderCard, openLoaderPicker } from './loader.js';
import { modsCard } from './mods.js';
import { modpackCard } from './modpack.js';
import { horizonMods } from './horizon_mods.js';
import { t } from '../../i18n.js';

export function contentView(ctx) {
  const { instance } = ctx;
  if (ctx.isHorizon) { const mods = horizonMods(instance); return { el: mods.el, stop: mods.stop }; }
  const onLoader = (saved) => { Object.assign(instance, saved); ctx.redraw(); sync(); };
  const mainHost = h('div', { class: 'inst-main' });
  let mods = null;
  let loader = loaderCard(instance, onLoader);
  const pack = modpackCard(instance);
  const packs = h('section', { class: 'card inst-packs' }, h('div', {}, h('h3', {}, t('packs.packs')), h('p', { class: 'dim' }, t('instance_content.packs_text'))),
    h('a', { class: 'btn btn-sm', href: `#/packs?id=${encodeURIComponent(instance.id)}`, dataset: { key: 'open-packs' } }, icon('image'), t('instance_content.open_packs')));
  const aside = h('div', { class: 'inst-aside' }, loader, packs, pack.el);
  function sync() {
    const want = Boolean(instance.loader);
    if (want && !mods) { mods = modsCard(instance, { onChanged: () => ctx.issues.reload() }); mainHost.replaceChildren(mods.el); }
    else if (!want) {
      mods?.stop(); mods = null;
      mainHost.replaceChildren(emptyState({ iconName: 'puzzle', title: t('instance_content.no_loader_title'), body: t('instance_content.no_loader_body'),
        action: button({ label: t('instance_content.choose_a_loader'), variant: 'primary', onclick: () => openLoaderPicker(instance, onLoader) }) }));
    } else mods.reload();
  }
  sync();
  const refresh = () => { const next = loaderCard(instance, onLoader); loader.replaceWith(next); loader = next; sync(); };
  return { el: h('div', { class: 'inst-split' }, mainHost, aside), refresh, onShow: () => mods?.show(), stop: () => { mods?.stop(); pack.stop(); } };
}
