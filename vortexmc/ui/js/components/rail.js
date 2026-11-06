// Compact rail: the rail's width changes at once and transforms carry the eye. Layout never animates: the rail slides
// under the window edge while its contents slide the other way by the same amount (so the icons stay put), and the page
// glides into its new place. Collapsing keeps the wide rail on top until the slide ends, so nothing shows behind it.
import { store } from '../store.js';
import { commit, currentUi } from '../theme.js';
import { iconButton } from './ui.js';
import { animate, motionOff } from '../motion.js';
import { t } from '../i18n.js';

const shift = (px) => ({ transform: `translateX(${px}px)` });
const HOME = { transform: 'none' };
const slide = (rail, inner, from, to) => Promise.all([
  animate(rail, [shift(from), shift(to)], { dur: 'd4', ease: 'out', id: 'vx-rail' }),
  animate(inner, [shift(-from), shift(-to)], { dur: 'd4', ease: 'out', id: 'vx-rail' }),
]);

export function setRailCompact(next) {
  const rail = document.getElementById('sidebar');
  const inner = rail?.querySelector('.rail-inner');
  const main = document.querySelector('.main');
  if (!rail || next === Boolean(currentUi().nav_compact)) return;
  const before = rail.offsetWidth;
  const quiet = motionOff() || document.documentElement.dataset.nav !== 'sidebar';
  if (quiet) { commit({ nav_compact: next }); return; }
  if (next) {
    commit({ nav_compact: true });
    const gone = before - rail.offsetWidth;
    if (!gone) return;
    rail.style.width = `${before}px`;      // stays wide over the page while it slides away
    rail.style.marginRight = `${-gone}px`;
    animate(main, [shift(gone), HOME], { dur: 'd4', ease: 'out', id: 'vx-rail' });
    slide(rail, inner, 0, -gone).then(() => { rail.style.width = ''; rail.style.marginRight = ''; });
    return;
  }
  commit({ nav_compact: false });
  const grown = rail.offsetWidth - before;
  if (!grown) return;
  animate(main, [shift(-grown), HOME], { dur: 'd4', ease: 'out', id: 'vx-rail' });
  slide(rail, inner, -grown, 0);
}

export function initRailToggle(host) {
  const label = () => (currentUi().nav_compact ? t('shell.expand_the_rail') : t('shell.collapse_the_rail'));
  const button = iconButton({ icon: 'chevron-left', label: label(), size: 'sm', class: 'btn btn-icon btn-ghost btn-sm rail-toggle', onclick: () => setRailCompact(!currentUi().nav_compact) });
  store.select((s) => s.config?.ui.nav_compact, () => button.setAttribute('aria-label', label()));
  host.append(button);
}
