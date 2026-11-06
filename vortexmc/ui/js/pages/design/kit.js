// Gallery building blocks: a section card, a row of labelled states, a caption. Gallery only.
import { h } from '../../components/dom.js';

// note is optional: a block may start straight with its content.
export const block = (title, note, ...body) => {
  const items = typeof note === 'string' || note == null ? body : [note, ...body];
  return h('section', { class: 'card gx-block' },
    h('div', { class: 'gx-head' }, h('h2', { class: 'section-title' }, title), typeof note === 'string' ? h('p', { class: 'dim t-small' }, note) : null), ...items);
};

export const caption = (text) => h('div', { class: 'gx-caption' }, text);

// Each state side by side with its name under it. force: a class that pins the look (is-hover, is-focus, is-active).
export const states = (cells) => h('div', { class: 'gx-states' },
  cells.map(([name, node]) => h('figure', { class: 'gx-state' }, h('div', { class: 'gx-state-stage' }, node), h('figcaption', {}, name))));

// Adds a pinned-state class to an element (or the first control inside a wrapper) and returns the wrapper.
export const force = (node, cls, inner) => { (inner ? node.querySelector(inner) : node)?.classList.add(cls); return node; };

export const noop = () => {};
