// Gallery > Motion: every motion pattern, live, with replay buttons. Reduced motion turns them all into instant changes.
import { h } from '../../components/dom.js';
import { button, progressBar, setProgress, skeletonLines } from '../../components/ui.js';
import { segmented } from '../../components/controls.js';
import { playButton } from '../../components/play.js';
import { store } from '../../store.js';
import { flip, loadingGate, numberEl, pulse, removeItem, setNumber, stagger, swapContent, tokens } from '../../motion.js';
import { block } from './foundations.js';

const label = (text) => h('div', { class: 't-eyebrow' }, text);

function tokenReadout() {
  const t = tokens();
  const row = (name, ms) => h('div', { class: 'gx-lane' }, h('code', { class: 'dim' }, name), h('span', { class: 'num' }, t.off ? '0 ms (motion is reduced)' : `${Math.round(ms)} ms`));
  return block('Durations in use', 'Read from the tokens, so this matches what the scripts use. Reduced motion shows 0.',
    row('--dur-1  press, tint', t.d1), row('--dur-2  hover, swap', t.d2), row('--dur-3  enter, exit, move', t.d3), row('--dur-4  numbers, large moves', t.d4));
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
  return block('Page transitions', 'The old page fades out fast; the new one comes in. Child pages slide from the side they belong to.',
    h('div', { class: 'row' }, button({ label: 'Sibling page', size: 'sm', onclick: () => play('') }), button({ label: 'Open a child page', size: 'sm', onclick: () => play('is-forward') }),
      button({ label: 'Go back', size: 'sm', onclick: () => play('is-back') })), stage);
}

function lists() {
  let n = 4;
  const item = (id) => h('li', { class: 'gx-item', dataset: { flip: String(id) } }, h('span', {}, `Item ${id}`));
  const list = h('ul', { class: 'gx-list' }, [1, 2, 3, 4].map(item));
  const shuffle = () => flip(list, () => list.replaceChildren(...[...list.children].sort(() => Math.random() - 0.5)));
  const add = () => flip(list, () => list.insertBefore(item(++n), list.children[Math.floor(Math.random() * (list.children.length + 1))]));
  const remove = () => { const kids = [...list.children].filter((c) => !c.classList.contains('is-leaving')); if (kids.length) removeItem(list, kids[Math.floor(Math.random() * kids.length)]); };
  return block('Lists (FLIP)', 'Items slide to their new place, new ones rise in, removed ones fade and the gap closes. Starting a new change mid-move continues from where the item is.',
    h('div', { class: 'row' }, button({ label: 'Shuffle', icon: 'refresh-cw', size: 'sm', onclick: shuffle }), button({ label: 'Add', icon: 'plus', size: 'sm', onclick: add }), button({ label: 'Remove', icon: 'trash-2', size: 'sm', onclick: remove })), list);
}

function numbers() {
  const size = numberEl(1240, { format: (v) => `${Math.round(v).toLocaleString('en-US')} MB` });
  const pct = numberEl(0, { format: (v) => `${Math.round(v)}%` });
  const bar = progressBar(0);
  const go = (v) => { setNumber(size, v * 36); setNumber(pct, v); setProgress(bar, v / 100); };
  return block('Numbers and progress', 'Only the digits change, in tabular figures. Screen readers get the final value, not every step.',
    h('div', { class: 'row' }, h('span', { class: 't-title' }, size), h('span', { class: 't-title' }, pct)), bar,
    h('div', { class: 'row' }, button({ label: 'Jump to 80%', size: 'sm', onclick: () => go(80) }), button({ label: 'Back to 10%', size: 'sm', onclick: () => go(10) }), button({ label: 'Random', size: 'sm', onclick: () => go(Math.round(Math.random() * 100)) })));
}

function loading() {
  const slot = h('div', { class: 'gx-slot card card-flat' }, h('p', { class: 'dim' }, 'Nothing loaded yet.'));
  const run = async (ms) => {
    const gate = loadingGate({ show: () => slot.replaceChildren(skeletonLines(3)) });
    gate.start();
    await new Promise((r) => setTimeout(r, ms));
    await gate.finish();
    slot.replaceChildren(h('p', {}, `Loaded in ${ms} ms.`));
    stagger(slot.children);
    pulse(slot, 'is-swapped');
  };
  return block('Loading without flashing', 'A load under 120 ms shows no skeleton at all. A longer one shows it and keeps it for at least 300 ms.',
    h('div', { class: 'row' }, button({ label: 'Fast load (60 ms)', size: 'sm', onclick: () => run(60) }), button({ label: 'Slow load (900 ms)', size: 'sm', onclick: () => run(900) })), slot);
}

function launch() {
  const demo = { id: 'gx-launch', name: 'Demo instance', state: 'idle' };
  const set = (state) => store.set((s) => ({ games: { ...s.games, [demo.id]: { instance_id: demo.id, state } } }));
  set('idle');
  const badge = h('span', { class: 'badge' }, 'Ready');
  const names = { idle: 'Ready', preparing: 'Preparing', running: 'Running', crashed: 'Crashed' };
  const choose = (state) => { set(state); swapContent(badge, h('span', {}, names[state])); badge.className = `badge${state === 'running' ? ' badge-ok' : state === 'crashed' ? ' badge-bad' : ''}`; };
  return block('Launch flow', 'Play becomes Preparing with a bar along the bottom (pressing it cancels), then Stop. A crash nudges the button once.',
    label('State'), segmented({ name: 'gx-launch-state', label: 'Launch state', value: 'idle', options: Object.entries(names), onChange: choose }),
    h('div', { class: 'row' }, playButton(demo), badge));
}

export default () => [tokenReadout(), pages(), lists(), numbers(), loading(), launch()];
