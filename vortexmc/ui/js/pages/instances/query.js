// Which instances show and in what order. Pure: no DOM, no store, so a test can walk it.
export const kindOf = (i) => (i.type === 'horizon' ? 'horizon' : i.loader ? 'modded' : 'vanilla');

const worstOf = (health, i) => health[i.id]?.worst ?? '';
export const needsLook = (health, i) => ['red', 'amber'].includes(worstOf(health, i));

export function matches(i, { q = '', filter = 'all', health = {}, running = () => false } = {}) {
  const needle = q.trim().toLowerCase();
  if (needle && !`${i.name} ${i.mc_version} ${i.loader ?? ''}`.toLowerCase().includes(needle)) return false;
  if (filter === 'all') return true;
  if (filter === 'attention') return needsLook(health, i);
  if (filter === 'running') return running(i);
  return kindOf(i) === filter;
}

const byName = (a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base', numeric: true });
const SORTS = {
  recent: (a, b) => (b.last_played || 0) - (a.last_played || 0) || (b.created || 0) - (a.created || 0) || byName(a, b),
  played: (a, b) => (b.playtime_s || 0) - (a.playtime_s || 0) || byName(a, b),
  name: byName,
};
export const sortInstances = (list, sort) => [...list].sort(SORTS[sort] ?? SORTS.recent);

// Only the filters that would show something different are offered.
export function filterCounts(list, { health = {}, running = () => false } = {}) {
  const count = (fn) => list.filter(fn).length;
  return { all: list.length, modded: count((i) => kindOf(i) === 'modded'), vanilla: count((i) => kindOf(i) === 'vanilla'), horizon: count((i) => kindOf(i) === 'horizon'),
    attention: count((i) => needsLook(health, i)), running: count(running) };
}
