// Gallery > Motion: every motion pattern, live, with replay buttons. Reduced motion turns them all into instant changes.
import { h } from '../../components/dom.js';
import { button, progressBar, setProgress, skeletonLines } from '../../components/ui.js';
import { segmented } from '../../components/controls.js';
import { playButton } from '../../components/play.js';
import { store } from '../../store.js';
import { flip, loadingGate, numberEl, pulse, removeItem, setNumber, stagger, swapContent, tokens } from '../../motion.js';
import { block } from './foundations.js';
import { formatMemory, formatPercent } from '../../components/format.js';
import { t as tr } from '../../i18n.js';

const label = (text) => h('div', { class: 't-eyebrow' }, text);

function tokenReadout() {
  const t = tokens();
  const row = (name, ms) => h('div', { class: 'gx-lane' }, h('code', { class: 'dim' }, name), h('span', { class: 'num' }, t.off ? '0 ms (motion is reduced)' : `${Math.round(ms)} ms`));
  return block(tr('design_motion.durations_in_use'), tr('design_motion.read_from_the_tokens_so_this'),
    row('--dur-1  press, tint', t.d1), row('--dur-2  hover, swap', t.d2), row('--dur-3  enter, exit, move', t.d3), row(tr('design_motion.dur_4_numbers_large_moves'), t.d4));
}

function pages() {
  const stage = h('div', { class: 'gx-stage card card-flat' });
  const fill = () => stage.replaceChildren(...[0, 1, 2, 3].map((i) => h('div', { class: 'skeleton sk-card' })));
  const play = (cls) => {
    fill();
    stage.className = 'gx-stage card card-flat';
    if (cls) stage.classList.add(cls); else stagger(stage.children);
    void stage.offsetWidth;
    stage.classList.add('page-enter');
    stage.addEventListener('animationend', (e) => { if (e.target === stage) stage.classList.remove('page-enter', 'is-forward', 'is-back'); }, { once: true });
  };
  fill();
  return block(tr('design_motion.page_transitions'), 'The old page fades out fast; the new one comes in. Child pages slide from the side they belong to.',
    h('div', { class: 'row' }, button({ label: tr('design_motion.sibling_page'), size: 'sm', onclick: () => play('') }), button({ label: tr('design_motion.open_a_child_page'), size: 'sm', onclick: () => play('is-forward') }),
      button({ label: tr('design_motion.go_back'), size: 'sm', onclick: () => play('is-back') })), stage);
}

function lists() {
  let n = 4;
  const item = (id) => h('li', { class: 'gx-item', dataset: { flip: String(id) } }, h('span', {}, tr('design_motion.item_id', { id })));
  const list = h('ul', { class: 'gx-list' }, [1, 2, 3, 4].map(item));
  const shuffle = () => flip(list, () => list.replaceChildren(...[...list.children].sort(() => Math.random() - 0.5)));
  const add = () => flip(list, () => list.insertBefore(item(++n), list.children[Math.floor(Math.random() * (list.children.length + 1))]));
  const remove = () => { const kids = [...list.children].filter((c) => !c.classList.contains('is-leaving')); if (kids.length) removeItem(list, kids[Math.floor(Math.random() * kids.length)]); };
  return block(tr('design_motion.lists_flip'), tr('design_motion.items_slide_to_their_new_place'),
    h('div', { class: 'row' }, button({ label: tr('design_motion.shuffle'), icon: 'refresh-cw', size: 'sm', onclick: shuffle }), button({ label: tr('design_motion.add'), icon: 'plus', size: 'sm', onclick: add }), button({ label: tr('common.remove'), icon: 'trash-2', size: 'sm', onclick: remove })), list);
}

function numbers() {
  const size = numberEl(1240, { format: (v) => formatMemory(Math.round(v)) });
  const pct = numberEl(0, { format: (v) => formatPercent(v / 100) });
  const bar = progressBar(0);
  const go = (v) => { setNumber(size, v * 36); setNumber(pct, v); setProgress(bar, v / 100); };
  return block(tr('design_motion.numbers_and_progress'), tr('design_motion.only_the_digits_change_in_tabular'),
    h('div', { class: 'row' }, h('span', { class: 't-title' }, size), h('span', { class: 't-title' }, pct)), bar,
    h('div', { class: 'row' }, button({ label: tr('design_motion.jump_to_80'), size: 'sm', onclick: () => go(80) }), button({ label: tr('design_motion.back_to_10'), size: 'sm', onclick: () => go(10) }), button({ label: tr('design_motion.random'), size: 'sm', onclick: () => go(Math.round(Math.random() * 100)) })));
}

function loading() {
  const slot = h('div', { class: 'gx-slot card card-flat' }, h('p', { class: 'dim' }, tr('design_motion.nothing_loaded_yet')));
  const run = async (ms) => {
    const gate = loadingGate({ show: () => slot.replaceChildren(skeletonLines(3)) });
    gate.start();
    await new Promise((r) => setTimeout(r, ms));
    await gate.finish();
    slot.replaceChildren(h('p', {}, tr('design_motion.loaded_in_ms_ms', { ms })));
    stagger(slot.children);
    pulse(slot, 'is-swapped');
  };
  return block(tr('design_motion.loading_without_flashing'), tr('design_motion.a_load_under_120_ms_shows'),
    h('div', { class: 'row' }, button({ label: tr('design_motion.fast_load_60_ms'), size: 'sm', onclick: () => run(60) }), button({ label: tr('design_motion.slow_load_900_ms'), size: 'sm', onclick: () => run(900) })), slot);
}

function launch() {
  const demo = { id: 'gx-launch', name: tr('design_motion.demo_instance'), state: 'idle' };
  const set = (state) => store.set((s) => ({ games: { ...s.games, [demo.id]: { instance_id: demo.id, state } } }));
  set('idle');
  const badge = h('span', { class: 'badge' }, tr('design_motion.ready'));
  const names = { idle: tr('design_motion.ready'), preparing: tr('design_motion.preparing'), running: tr('common.running'), crashed: tr('common.crashed') };
  const choose = (state) => { set(state); swapContent(badge, h('span', {}, names[state])); badge.className = `badge${state === 'running' ? ' badge-ok' : state === 'crashed' ? ' badge-bad' : ''}`; };
  return block(tr('design_motion.launch_flow'), tr('design_motion.play_becomes_preparing_with_a_bar'),
    label(tr('design_motion.state')), segmented({ name: 'gx-launch-state', label: tr('design_motion.launch_state'), value: 'idle', options: Object.entries(names), onChange: choose }),
    h('div', { class: 'row' }, playButton(demo), badge));
}

export default () => [tokenReadout(), pages(), lists(), numbers(), loading(), launch()];
