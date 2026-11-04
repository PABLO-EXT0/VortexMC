// Matching for the command palette. Pure functions (no DOM), checked by node in tests/test_palette.py.
// A query matches when its letters appear in order. Better matches: a whole word, a word start, letters in a row.

const norm = (s) => String(s ?? '').toLowerCase().normalize('NFKD').replace(/[̀-ͯ]/g, '');
const isStart = (t, i) => i === 0 || /[\s\-_./·:]/.test(t[i - 1]);

// 0 = no match; larger = better. `text` is one searchable string.
export function score(query, text) {
  const q = norm(query).replace(/\s+/g, ' ').trim();
  const t = norm(text);
  if (!q) return 1;
  if (t === q) return 1000;
  if (t.startsWith(q)) return 800 - Math.min(t.length, 100);
  const at = t.indexOf(q);
  if (at >= 0) return (isStart(t, at) ? 600 : 400) - Math.min(at, 100);
  let ti = 0, s = 0, run = 0;
  for (const c of q) {
    if (c === ' ') continue;
    const found = t.indexOf(c, ti);
    if (found < 0) return 0;
    run = found === ti ? run + 1 : 0;
    s += 10 + run * 6 + (isStart(t, found) ? 12 : 0);
    ti = found + 1;
  }
  return Math.max(1, Math.min(300, s) - Math.floor(ti / 4));
}

// Items are { label, keywords?, ... }. Empty query keeps the given order. Ties keep the given order too.
export function rank(items, query, limit = 50) {
  if (!String(query ?? '').trim()) return items.slice(0, limit);
  return items
    .map((item, i) => ({ item, i, s: Math.max(score(query, item.label), score(query, item.keywords ?? '') * 0.8, score(query, `${item.group} ${item.label}`) * 0.6) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || a.i - b.i)
    .slice(0, limit)
    .map((x) => x.item);
}
