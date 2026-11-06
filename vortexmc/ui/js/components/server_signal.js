// Four bars for how quick a server answers. Text stays beside it; the bars are for reading a list at a glance.
import { h } from './dom.js';
import { t } from '../i18n.js';

const STEPS = [60, 120, 250];   // milliseconds: under each, one more bar
export const signalLevel = (ms) => 4 - [...STEPS, Infinity].findIndex((limit) => ms < limit);

export function serverSignal(ms) {
  const level = signalLevel(ms);
  return h('span', { class: 'srv-signal', dataset: { level }, role: 'img', 'aria-label': t('common_server.latency', { ms }) }, [1, 2, 3, 4].map((n) => h('i', { class: n <= level ? 'is-on' : '' })));
}
