// What an instance is doing, as Crit writes it under the name: a dot and a word ("Ready", "Running", "Installing").
import { instanceStatus } from '../../components/instance_status.js';
import { h } from './kit.js';

/** The dot-and-word line for an instance; `draw()` brings it up to date. */
export function statusLine(instance) {
  const dot = h('span', { class: 'cr-dot' });
  const text = h('span', {});
  const el = h('span', { class: 'cr-status' }, dot, text);
  const draw = () => {
    const s = instanceStatus(instance);
    el.dataset.status = s.id;
    dot.dataset.kind = s.kind;
    if (text.textContent !== s.label) text.textContent = s.label;
  };
  draw();
  return { el, draw };
}
