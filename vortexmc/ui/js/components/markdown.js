// A small Markdown reader for registry text. Remote text: it only ever becomes text nodes built here, never HTML.
// Headings, lists, paragraphs, bold, italic, code and https links. Anything else stays as plain text.
import { h } from './dom.js';
import { openPage } from './external.js';

const INLINE = /(\*\*[^*]+\*\*|\*[^*\s][^*]*\*|`[^`]+`|\[[^\]]+\]\([^)\s]+\))/g;

// Pure: pieces of one line. [{text, kind: plain|bold|em|code|link, href}]
export function inlinePieces(line) {
  return line.split(INLINE).filter(Boolean).map((part) => {
    if (part.startsWith('**') && part.endsWith('**') && part.length > 4) return { kind: 'bold', text: part.slice(2, -2) };
    if (part.startsWith('`') && part.endsWith('`') && part.length > 2) return { kind: 'code', text: part.slice(1, -1) };
    const link = /^\[([^\]]+)\]\(([^)\s]+)\)$/.exec(part);
    if (link) return link[2].startsWith('https://') ? { kind: 'link', text: link[1], href: link[2] } : { kind: 'plain', text: link[1] };
    if (part.startsWith('*') && part.endsWith('*') && part.length > 2) return { kind: 'em', text: part.slice(1, -1) };
    return { kind: 'plain', text: part };
  });
}

// Pure: blocks of a text. [{kind: heading|item|para, level?, text}]
export function blocks(text) {
  const out = [];
  let para = [];
  const flush = () => { if (para.length) { out.push({ kind: 'para', text: para.join(' ') }); para = []; } };
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    const head = /^(#{1,6})\s+(.*)$/.exec(line);
    const item = /^[-*+]\s+(.*)$/.exec(line);
    if (!line) flush();
    else if (head) { flush(); out.push({ kind: 'heading', level: head[1].length, text: head[2] }); }
    else if (item) { flush(); out.push({ kind: 'item', text: item[1] }); }
    else para.push(line);
  }
  flush();
  return out;
}

const piece = (p) => {
  if (p.kind === 'bold') return h('strong', {}, p.text);
  if (p.kind === 'em') return h('em', {}, p.text);
  if (p.kind === 'code') return h('code', {}, p.text);
  if (p.kind === 'link') return h('a', { href: '#', onclick: (e) => { e.preventDefault(); openPage(p.href); } }, p.text);
  return p.text;
};
const line = (text) => inlinePieces(text).map(piece);

export function markdown(text) {
  const el = h('div', { class: 'md' });
  let list = null;
  for (const b of blocks(text)) {
    if (b.kind === 'item') {
      if (!list) { list = h('ul', {}); el.append(list); }
      list.append(h('li', {}, line(b.text)));
      continue;
    }
    list = null;
    el.append(b.kind === 'heading' ? h('h4', {}, line(b.text)) : h('p', {}, line(b.text)));
  }
  return el;
}
