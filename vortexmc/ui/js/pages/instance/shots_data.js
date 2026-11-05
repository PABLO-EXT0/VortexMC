// Pure helpers for the screenshots gallery: filter, sort, group by day, lay out rows. No DOM, so node tests run them.
const DAY_S = 86400;
export const RANGES = { all: 0, today: 1, week: 7, month: 30 };
export const SORTS = ['newest', 'oldest', 'name', 'largest'];
export const TILE_MIN_PX = 220;

const order = {
  newest: (a, b) => b.taken - a.taken || a.name.localeCompare(b.name),
  oldest: (a, b) => a.taken - b.taken || a.name.localeCompare(b.name),
  name: (a, b) => a.name.localeCompare(b.name),
  largest: (a, b) => b.size - a.size || a.name.localeCompare(b.name),
};

export function filterShots(shots, { query = '', range = 'all', sort = 'newest' } = {}, nowSeconds = Date.now() / 1000) {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const span = RANGES[range] ?? 0;
  const since = span ? nowSeconds - span * DAY_S : 0;
  return shots.filter((s) => s.taken >= since && words.every((w) => s.name.toLowerCase().includes(w))).sort(order[sort] ?? order.newest);
}

export const dayKey = (seconds) => {
  const d = new Date(seconds * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

// Rows for the windowed list: a heading per day when the order is by date, then rows of `columns` pictures.
export function layoutRows(list, columns, sort = 'newest') {
  const rows = [];
  const byDate = sort === 'newest' || sort === 'oldest';
  let day = null, row = null;
  for (const shot of list) {
    const key = dayKey(shot.taken);
    if (byDate && key !== day) { day = key; rows.push({ type: 'day', key: `day-${key}`, taken: shot.taken }); row = null; }
    if (!row || row.items.length >= columns) { row = { type: 'row', key: `row-${shot.id}`, items: [] }; rows.push(row); }
    row.items.push(shot);
  }
  return rows;
}

export const columnsFor = (width) => Math.max(1, Math.floor(width / TILE_MIN_PX));
