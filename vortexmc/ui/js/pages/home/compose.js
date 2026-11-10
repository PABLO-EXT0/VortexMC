// Where the Home pieces go in each app layout. The arrangement is data (layouts/registry.js `home`): a list of pieces and
// named regions. The pieces are the same everywhere and keep all their behaviour; only their order and grouping change,
// plus a class the layout CSS (css/layouts/*.css) styles. One function renders every layout.
import { h } from '../../components/dom.js';
import { t } from '../../i18n.js';
import { layoutEntry } from '../../layouts.js';

// A piece by name: the nodes home.js built (banner, hero, ...), or the Launch control taken out of the hero.
const pieceOf = (p) => ({ ...p, launch: p.scene?.parts.launch ?? null });

function build(node, pieces, entry) {
  if (typeof node === 'string') return pieces[node] ?? null;
  const kids = node.kids.map((k) => build(k, pieces, entry)).filter(Boolean);
  if (node.skipEmpty && !kids.length) return null;
  const attrs = { class: (node.class ?? '').replace('$css', entry.css).trim() };
  if (node.label) attrs['aria-label'] = t(node.label);
  const heading = node.heading ? h(node.heading.tag ?? 'h2', { class: node.heading.class }, t(node.heading.text)) : null;
  return h(node.tag ?? 'div', attrs, ...(heading ? [heading, ...kids] : kids));
}

export function composeHome(layout, p) {
  const entry = layoutEntry(layout);
  const pieces = pieceOf(p);
  return entry.home.map((node) => build(node, pieces, entry)).filter(Boolean);
}
