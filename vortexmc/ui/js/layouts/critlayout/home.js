// Crit layout's Home. VortexMC's Home builds the pieces and entry.js arranges them; this adds what an arrangement cannot say:
// the Launch control leaves the player's column for the fixed bar at the bottom, the instance's name and version sit under
// LAUNCH, and the pieces Crit has no slot for become tabs on the Changelog card, so none is lost.
import vortexHome from '../../pages/home.js';
import { api } from '../../api.js';
import { tabs } from '../../components/controls.js';
import { t } from '../../i18n.js';
import { h, icon, instanceFace } from './kit.js';
import { currentOf, setPick } from './current.js';

// The bar is VortexMC's own Launch control (so Preparing, Stop and the crash states behave as everywhere), dressed as Crit's:
// "LAUNCH" with the instance and its version under it, and the split showing the instance's picture and a caret.
// The scene redraws the control when another instance is picked, so this runs again for each new one.
function dress(launch, instTab, listing) {
  const quick = launch.querySelector('.quick-row');
  if (quick) { instTab.querySelector('.quick-row')?.remove(); instTab.append(quick); }
  const split = launch.querySelector('.launch');
  const pick = split?.querySelector('.launch-pick');
  if (!split || !pick || split.dataset.cr) return;
  split.dataset.cr = '1';
  const sub = h('span', { class: 'cr-launch-sub', 'aria-hidden': 'true' });
  const face = h('span', { class: 'cr-pick-face', 'aria-hidden': 'true' });
  pick.prepend(face);
  split.append(sub);
  listing.then((list) => {
    const cur = currentOf(list);
    if (!cur) return;
    sub.textContent = `${cur.name} · ${cur.mc_version}`;
    face.replaceChildren(instanceFace(cur, 30));
  });
}

let homes = 0;      // a newer Home may open before the older one is cleaned up: only the one that set the mark removes it

export default async function mount(host) {
  const stop = await vortexHome(host);
  const main = document.querySelector('.main');
  const mine = String((homes += 1));
  main.dataset.crHome = mine;      // the page background is the artwork while Home is open (css/layouts/critlayout.css)
  let cleanup = () => { if (main.dataset.crHome === mine) delete main.dataset.crHome; stop?.(); };
  const q = (sel) => host.querySelector(sel);
  const home = q('.cr-home');
  const launch = q('.scene-launch');
  const listing = api.list_instances().then((r) => r.instances).catch(() => []);
  const instTab = h('div', { class: 'cr-instance-tab', 'aria-label': t('critlayout.instance') });
  if (home && launch && !launch.querySelector('.scene-first')) {      // with no instance the New and Import buttons stay where VortexMC draws them
    home.append(h('div', { class: 'cr-launchbar' }, launch));
    const redress = () => dress(launch, instTab, listing);
    new MutationObserver(redress).observe(launch, { childList: true });
    redress();
    const head = q('.scene-head');
    if (head) instTab.prepend(head);   // name, versions and the health badge: the card's "Instance" tab
  }
  if (home && !launch) {      // Lite, or the player is off: Home has no scene, so the bar is made from the same Launch control (VortexMC's own)
    const list = await listing;
    const cur = currentOf(list);
    if (cur) {
      const { launchSplit } = await import('../../pages/home/launch.js');
      const split = launchSplit({ instances: list, current: cur, onPick: (i) => { setPick(i.id); window.dispatchEvent(new HashChangeEvent('hashchange')); } });
      const wrap = h('div', { class: 'scene-launch' }, split.el);
      home.append(h('div', { class: 'cr-launchbar' }, wrap));
      dress(wrap, instTab, listing);
      cleanup = () => { if (main.dataset.crHome === mine) delete main.dataset.crHome; split.stop(); stop?.(); };
    }
  }
  const more = q('.cr-more');
  const log = q('.home-log');
  if (more && log) {
    more.prepend(log);   // the Changelog is the first tab and the card Crit shows
    // Crit's header: a list icon and "Changelog". The card redraws its text when the release notes arrive, so it is set again then.
    const retitle = () => { const t3 = log.querySelector('.home-log-top h3'); if (t3 && !t3.dataset.cr) { t3.dataset.cr = '1'; t3.replaceChildren(icon('list', 16), t('critlayout.changelog')); } };
    new MutationObserver(retitle).observe(log, { childList: true });
    retitle();
    if (instTab.childElementCount) more.insertBefore(instTab, log.nextSibling);
    const items = [...more.children].map((el, i) => ({ el, id: String(i), label: i === 0 ? t('critlayout.changelog') : el.getAttribute('aria-label') ?? t('critlayout.more') }));
    const show = (id) => items.forEach((it) => { it.el.hidden = it.id !== id; });
    show('0');
    if (items.length > 1) more.append(tabs({ name: 'cr-more', label: t('critlayout.more_from_vortex'), items: items.map((it) => [it.id, it.label]), value: '0', onChange: show }));
  }
  return cleanup;
}
