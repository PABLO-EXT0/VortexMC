// XMCL layout's Home. VortexMC's Home builds the pieces and the registry entry (entry.js) arranges them; this adds what
// an arrangement cannot say: the instance title joins the Launch control, and VortexMC's extra pieces become tabs.
import vortexHome from '../../pages/home.js';
import { h } from '../../components/dom.js';
import { tabs } from '../../components/controls.js';
import { t } from '../../i18n.js';
import { mi } from './index.js';

export default async function mount(host) {
  const stop = await vortexHome(host);
  const q = (sel) => host.querySelector(sel);
  q('.xm-news .xm-section-title')?.prepend(mi('article'));   // i18n-ok: icon name
  const current = q('.xm-current');
  if (current) {
    current.querySelector('.xm-section-title').prepend(mi('apps'));   // i18n-ok: icon name
    const head = q('.xm-home-side .scene-head');
    if (head) current.insertBefore(head, current.querySelector('.scene-launch'));
    if (current.querySelector('.scene-first')) head?.prepend(mi('sports_esports'));   // i18n-ok: icon name; XMCL's empty state
  } else {   // no 3D scene (Lite, or the scene is off): VortexMC's plain hero holds Launch, so it is the current instance
    const plain = q('.xm-home-side > :not(.home-account)');
    const news = q('.xm-news');
    if (plain && news) news.after(h('section', { class: 'xm-section xm-current' }, h('h2', { class: 'xm-section-title' }, mi('apps'), t('xmcllayout.current_instance')), plain));   // i18n-ok: icon name
  }
  const more = q('.xm-more');
  if (more) {
    // Each piece names itself (aria-label), so the tab takes that name.
    const items = [...more.children].map((el, i) => ({ el, id: String(i), label: el.getAttribute('aria-label') ?? t('xmcllayout.more') }));
    const show = (id) => items.forEach((it) => { it.el.hidden = it.id !== id; });
    if (items.length > 1) more.prepend(tabs({ name: 'xm-more', label: t('xmcllayout.more_from_vortex'), items: items.map((it) => [it.id, it.label]), value: '0', onChange: show }));
    show('0');
  }
  return stop;
}
