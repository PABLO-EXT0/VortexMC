import { api } from '../api.js';
import { store } from '../store.js';
import { currentUi } from '../theme.js';
import { h } from '../components/dom.js';
import { noticeCard } from '../components/states.js';
import { loadSummaries } from '../components/health.js';
import { instanceCard } from './instances.js';
import { plainHero } from './home/plain.js';
import { heroScene, startInstance } from './home/scene.js';
import { prepareScene } from './home/scene_data.js';
import { serversSection } from './home/servers.js';
import { statusCard } from './home/status.js';
import { horizonCard } from './home/horizon.js';
import { quickActions } from './home/actions.js';
import { infoCards } from './home/info.js';
import { updateBanner } from './home/update.js';
import { heroPrefs, osReducedMotion } from '../hero/prefs.js';
import { webglAvailable } from '../hero/skin_model.js';
import { t } from '../i18n.js';

const RECENT = 6;
const activeAccount = () => { const a = store.get().accounts; return a.accounts.find((x) => x.id === a.active) ?? null; };

export default async function mount(host) {
  const { instances, broken } = await api.list_instances();
  loadSummaries(instances);
  const ui = currentUi();
  const prefs = heroPrefs(ui, { osReducedMotion: osReducedMotion(), webgl: ui.hero_skin && !ui.lite ? webglAvailable() : true });
  const status = statusCard(instances);
  const last = instances.find((i) => i.last_played) ?? instances[0];
  let scene = null;
  let hero;
  if (instances.length && prefs.hero) {
    const data = await prepareScene(startInstance(instances), prefs, ui, activeAccount());
    scene = heroScene({ instances, prefs, data });
    hero = scene.el;
  } else hero = plainHero(instances);
  const servers = serversSection({ getInstance: () => (scene ? scene.current() : last) });
  const others = instances.filter((i) => i !== last).slice(0, RECENT);
  host.append(...[
    updateBanner(),
    hero,
    h('div', { class: 'home-pair' }, status.el, horizonCard().el),
    servers.el,
    quickActions(),
    others.length ? h('section', { class: 'stack', 'aria-label': t('home.recent_instances') },
      h('div', { class: 'section-head' }, h('h2', { class: 'section-title' }, t('home.recent_instances')), h('a', { class: 'btn btn-sm btn-ghost', href: '#/instances' }, t('home.all_instances'))),
      h('div', { class: 'grid' }, others.map((i) => instanceCard(i)))) : null,
    infoCards(),
    broken.length ? noticeCard({ title: t('home.some_instance_folders_could_not_be'), body: broken.join(', ') }) : null,
  ].filter(Boolean));
  // Keyboard focus starts on Launch, unless the player has already moved somewhere (a dialog, the sidebar).
  // The router puts the page in after this returns, so wait (a few frames at most) until the button is really on screen.
  let tries = 0;
  const focusLater = () => {
    const a = document.activeElement;
    if (!scene || !(a === document.body || a?.id === 'view')) return;
    if (scene.el.isConnected && scene.el.offsetParent !== null && !scene.el.closest('[inert]')) { scene.focusLaunch(); return; }
    if (++tries < 40) requestAnimationFrame(focusLater);
  };
  requestAnimationFrame(focusLater);
  return () => { status.stop(); scene?.stop(); servers.stop(); };
}
