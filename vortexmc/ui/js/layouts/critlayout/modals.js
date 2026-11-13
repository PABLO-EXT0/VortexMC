// The modals an instance opens in Crit layout. Crit has no instance page: Console, Screenshots and View addons are modals
// over the Instances page, and VortexMC's own instance features (Health, Settings with Performance, Worlds, Packs, Mods and
// modpack, Appearance) are modals in the same frame. Each reuses VortexMC's own view, so no behaviour is copied.
import { store } from '../../store.js';
import { toast } from '../../components/toast.js';
import { gameState } from '../../components/play.js';
import { t } from '../../i18n.js';
import { consoleCard } from '../../pages/instance/console.js';
import { h, icon, button, critModal, instanceFace } from './kit.js';

const label = (i, what) => `${i.name} · ${what}`;
const versionLine = (i) => [i.mc_version, i.loader ? `${i.loader[0].toUpperCase()}${i.loader.slice(1)} ${i.loader_version ?? ''}`.trim() : ''].filter(Boolean).join(' · ');
const runState = (i) => { const s = gameState(i); return s === 'running' ? t('common.running') : s === 'preparing' ? t('play.preparing') : t('critlayout.not_running'); };

export async function openConsole(i) {
  const log = consoleCard(i);
  const copy = button({ ic: 'copy', label: t('critlayout.copy'), onclick: () => navigator.clipboard?.writeText(log.text()).then(() => toast.success(t('critlayout.copied')), (e) => toast.error(e.message)) });
  const clear = button({ ic: 'trash-2', label: t('critlayout.clear'), onclick: () => log.clear() });
  const modal = critModal({ title: label(i, t('instance_console.console')), sub: runState(i), face: icon('terminal', 28), size: 'wide', body: log.el, actions: [clear, copy], from: document.activeElement });
  const off = store.select((s) => s.games[i.id]?.state, () => modal.setSub(runState(i)));
  modal.el.addEventListener('close', () => { off(); log.stop(); });
  await log.start();
}

export async function openScreenshots(i) {
  const { screenshotsTab } = await import('../../pages/instance/screenshots.js');
  const shots = screenshotsTab(i);
  const modal = critModal({ title: label(i, t('instance_screenshots.screenshots')), body: shots.el, size: 'md', from: document.activeElement });
  modal.el.addEventListener('close', shots.stop);
  shots.start();
}

// A Horizon instance has no Java mods: its Mods button opens VortexMC's Horizon manager (browse, add a file or folder, on/off, updates,
// sets, and the build panel that rebuilds the game), in the same frame.
export const openAddons = (i) => (i.type === 'horizon' ? openFeature('content', i) : import('./addons_modal.js').then((m) => m.openAddons(i))).catch((e) => toast.error(e.message));

// VortexMC's instance features: the key, its tab on VortexMC's own instance page (pages/instance/views.js), and its title.
export const FEATURES = {
  health: ['health', () => t('critlayout.feature_health')],
  settings: ['settings', () => t('critlayout.feature_settings')],
  worlds: ['worlds', () => t('critlayout.feature_worlds')],
  content: ['mods', () => t('critlayout.feature_content')],
  appearance: ['appearance', () => t('critlayout.feature_appearance')],
  packs: [null, () => t('critlayout.feature_packs')],
};
export const featureLabel = (key) => FEATURES[key][1]();

// The feature's own VortexMC page module is mounted inside the modal with its plate and tab bar hidden (css), so Health,
// Settings and the rest keep every control they have on the instance page.
export async function openFeature(key, i, { onChanged } = {}) {
  const [tab] = FEATURES[key];
  const host = h('div', { class: 'cr-feature page', dataset: { feature: key } });
  const modal = critModal({ title: label(i, featureLabel(key)), sub: versionLine(i), face: instanceFace(i, 28), size: 'wide', body: host, from: document.activeElement });
  host.addEventListener('click', (e) => { if (e.target.closest?.('a[href^="#/"]')) modal.close(); });      // a link out of the modal (Browse mods) leaves it
  try {
    const title = document.getElementById('page-title');
    const before = title.textContent;      // the Packs page writes its own name into the header title; it is put back when the modal closes
    const page = await (tab ? import('../../pages/instance.js') : import('../../pages/packs.js'));
    const stop = await page.default(host, { query: tab ? { id: i.id, tab } : { id: i.id } });
    if (!tab) title.textContent = before;
    modal.el.addEventListener('close', () => { stop?.(); title.textContent = before; onChanged?.(); });
  } catch (e) { toast.error(e.message); modal.close(); }
  return modal;
}
