import { api } from '../api.js';
import { store } from '../store.js';
import { currentUi } from '../theme.js';
import { noticeCard } from '../components/states.js';
import { loadSummaries } from '../components/health.js';
import { plainHero } from './home/plain.js';
import { heroScene, startInstance } from './home/scene.js';
import { prepareScene } from './home/scene_data.js';
import { serversSection } from './home/servers.js';
import { statusCard } from './home/status.js';
import { horizonCard } from './home/horizon.js';
import { changelogCard, statsCard } from './home/info.js';
import { accountCard, communityCard, instancesSection } from './home/side.js';
import { updateBanner } from './home/update.js';
import { heroPrefs } from '../hero/prefs.js';
import { composeHome } from './home/compose.js';
import { layoutOf } from '../layouts.js';
import { t } from '../i18n.js';

const activeAccount = () => { const a = store.get().accounts; return a.accounts.find((x) => x.id === a.active) ?? null; };

export default async function mount(host) {
  const { instances, broken } = await api.list_instances();
  loadSummaries(instances);
  const ui = currentUi();
  // The player model ignores the system's reduce-motion wish (as Crit Launcher's did): only VortexMC's own Reduce motion
  // and Lite stop it. Pointer effects still follow the system (js/alive, Settings > Motion and effects).
  const prefs = heroPrefs(ui, {});
  const status = statusCard(instances);
  const last = instances.find((i) => i.last_played) ?? instances[0];
  let scene = null;
  let hero;
  if (prefs.hero) {
    const data = await prepareScene(startInstance(instances), prefs, ui, activeAccount());
    scene = heroScene({ instances, prefs, data });
    hero = scene.el;
  } else hero = plainHero(instances);
  const servers = serversSection({ getInstance: () => (scene ? scene.current() : last) });
  const account = accountCard();
  const side = instancesSection(instances);
  host.append(...composeHome(layoutOf(ui), {
    banner: updateBanner(), hero, scene, changelog: changelogCard(layoutOf(ui)), stats: statsCard(), servers: servers.el,
    account: account.el, status: status.el, instances: side.el, horizon: horizonCard().el, community: communityCard(),
    broken: broken.length ? noticeCard({ title: t('home.some_instance_folders_could_not_be'), body: broken.join(', ') }) : null,
  }));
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
  return () => { status.stop(); scene?.stop(); servers.stop(); account.stop(); side.stop(); };
}
