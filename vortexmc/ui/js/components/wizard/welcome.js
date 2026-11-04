import { h } from '../dom.js';
import { icon } from '../icons.js';

const POINTS = [
  ['box', 'Instances that stay apart', 'Every instance has its own version, mods, worlds and settings.'],
  ['shield-check', 'Checked before you play', 'VortexMC looks for broken mods and missing files before it launches.'],
  ['zap', 'Horizon included', 'Vanilla, Fabric, Quilt, Forge, NeoForge and Horizon in one place.'],
];

export function welcomeStep(root, ctx) {
  root.append(
    h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, 'Welcome to VortexMC'),
      h('p', { class: 'dim' }, 'Five quick steps and you can play: pick a look, choose where files live, name your player and make your first instance. Everything can be changed later.')),
    h('ul', { class: 'wizard-points' }, POINTS.map(([name, title, text]) => h('li', { class: 'wizard-point' },
      h('span', { class: 'folder-icon', 'aria-hidden': 'true' }, icon(name)), h('div', {}, h('strong', {}, title), h('p', { class: 'dim' }, text))))));
  ctx.footer({ back: false, primary: { label: 'Get started', onclick: ctx.next } });
}
