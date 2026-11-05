// Gallery > Foundations: color, type, spacing, radius, elevation, motion, icons.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { contrastOf } from './contrast.js';
import { t as tr } from '../../i18n.js';

// note is optional: a block may start straight with its content.
export const block = (title, note, ...body) => {
  const items = typeof note === 'string' || note == null ? body : [note, ...body];
  return h('section', { class: 'card gx-block' },
    h('div', {}, h('h2', { class: 'section-title' }, title), typeof note === 'string' ? h('p', { class: 'dim t-small' }, note) : null), ...items);
};

const ratioText = (fg, bg) => { const r = contrastOf(fg, bg); return r ? `${r.toFixed(1)}:1` : '-'; };

function swatch(token, { on = '--surface' } = {}) {
  return h('div', { class: 'gx-swatch' },
    h('div', { class: 'gx-chip', style: { background: `var(${token})` } }),
    h('code', {}, token), on ? h('span', { class: 'dim t-caption num' }, ratioText(token, on)) : null);
}

function colors() {
  const neutral = ['--bg', '--surface', '--surface-2', '--surface-hover', '--border', '--border-strong'];
  const ink = ['--text', '--text-dim', '--accent-text', '--danger', '--success', '--warning', '--info'];
  const ramp = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900].map((n) => `--accent-${n}`);
  return block(tr('design_foundations.color'), tr('design_foundations.numbers_are_contrast_against_the_surface'),
    h('div', { class: 'gx-grid' }, neutral.map((t) => swatch(t, { on: t === '--border-strong' ? '--surface-2' : null }))),
    h('div', { class: 't-eyebrow' }, tr('design_foundations.ink_on_surface')),
    h('div', { class: 'gx-grid' }, ink.map((t) => swatch(t))),
    h('div', { class: 't-eyebrow' }, tr('design_foundations.accent_ramp')),
    h('div', { class: 'gx-ramp' }, ramp.map((t) => h('div', { class: 'gx-ramp-step', style: { background: `var(${t})` }, title: t }))));
}

const TYPE = [['t-display', '40 / 600', tr('design_foundations.display')], ['t-title', '28 / 600', tr('design_foundations.page_title')], ['t-heading', '20 / 600', tr('design_foundations.heading')],
  ['t-subheading', '16 / 600', tr('design_foundations.subheading')], ['t-body', '14 / 400', tr('design_foundations.body_text_for_most_things')], ['t-small', '13 / 400', tr('design_foundations.small_text_and_hints')], ['t-caption', '12 / 400', tr('design_foundations.caption_and_fine_print')]];

function type() {
  return block(tr('design_foundations.type'), 'Inter variable. Scale 12, 13, 14, 16, 20, 28, 40; weights 400, 500, 600; tabular numbers for stats.',
    h('div', { class: 'stack' }, TYPE.map(([cls, spec, text]) => h('div', { class: 'gx-type' }, h('code', { class: 'dim' }, `${cls} ${spec}`), h('span', { class: cls }, text)))),
    h('p', { class: 'num' }, tr('design_foundations.tabular_figures_0123456789_1_234_56')));
}

function space() {
  return block(tr('design_foundations.spacing_and_radius'), '4px base. Radius follows the user setting.',
    h('div', { class: 'stack' }, [1, 2, 3, 4, 5, 6, 7].map((n) => h('div', { class: 'gx-space' }, h('code', {}, `--space-${n}`), h('i', { style: { width: `var(--space-${n})` } })))),
    h('div', { class: 'row' }, ['sm', 'md', 'lg', 'pill'].map((r) => h('div', { class: 'gx-radius', style: { borderRadius: `var(--radius-${r})` } }, r))));
}

function elevation() {
  return block(tr('design_foundations.elevation'), tr('design_foundations.four_layered_levels_1_resting_cards'),
    h('div', { class: 'gx-grid' }, [1, 2, 3, 4].map((n) => h('div', { class: 'gx-elev', style: { boxShadow: `var(--shadow-${n})` } }, tr('design_foundations.level_n', { n })))));
}

const DURATIONS = [['--dur-1', '90 ms', 'press'], ['--dur-2', '150 ms', 'hover'], ['--dur-3', '220 ms', 'enter'], ['--dur-4', '360 ms', tr('design_foundations.large_move')]];
const EASINGS = [['--ease-standard', 'standard'], ['--ease-out', tr('design_foundations.emphasized_out')], ['--ease-in', tr('design_foundations.emphasized_in')], ['--ease-spring', 'spring']];

function motion() {
  const dots = [];
  const lane = (label, dur, ease) => {
    const dot = h('i', { class: 'gx-dot', style: { transitionDuration: `var(${dur})`, transitionTimingFunction: `var(${ease})` } });
    dots.push(dot);
    return h('div', { class: 'gx-lane' }, h('code', { class: 'dim' }, label), h('div', { class: 'gx-track' }, dot));
  };
  let on = false;
  const play = () => {
    on = !on;
    dots.forEach((d) => { d.style.setProperty('--gx-track-w', `${d.parentElement.clientWidth - d.offsetWidth}px`); d.classList.toggle('is-moved', on); });
  };
  return block(tr('design_foundations.motion'), tr('design_foundations.transform_and_opacity_only_reduced_motion'),
    h('div', {}, button({ label: tr('common.play'), icon: 'play', size: 'sm', onclick: play })),
    h('div', { class: 'stack' },
      DURATIONS.map(([t, ms, use]) => lane(`${t} ${ms} ${use}`, t, '--ease-standard')),
      EASINGS.map(([t, name]) => lane(`${t} ${name}`, '--dur-4', t))));
}

function icons() {
  const grid = h('div', { class: 'gx-icons' });
  fetch(new URL('../../../assets/icons.svg', import.meta.url)).then((r) => r.text()).then((text) => {
    const names = [...text.matchAll(/<symbol id="([^"]+)"/g)].map((m) => m[1]);
    grid.replaceChildren(...names.map((n) => h('div', { class: 'gx-icon', title: n }, icon(n), h('code', {}, n))));
  }).catch(() => grid.replaceChildren(h('p', { class: 'dim' }, tr('design_foundations.the_icon_sprite_could_not_be'))));
  return block(tr('design_foundations.icons'), tr('design_foundations.lucide_one_sprite_1_5px_stroke'),
    h('div', { class: 'row' }, icon('house', 16), icon('house', 20), icon('house', 24)), grid);
}

export default () => [colors(), type(), space(), elevation(), motion(), icons()];
