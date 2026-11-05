// The console's memory. It lives for the whole app, not in a page: lines keep arriving while the instance page is
// closed, and a page that opens later reads them from here. Lines are ordered by the session's `seq`, so a dropped
// event or a late reply can be repaired by asking the backend for everything after the last line seen.
export const KEEP = 5000;
const RESYNC_MS = 2000;

// Pure. Adds `batch` to `state` ({lines, last}) and says whether a hole remains before it.
// replay: the batch is an answer to get_console, so seq 1 in it is old history and not a new session.
export function mergeLines(state, batch, { replay = false } = {}) {
  if (!batch.length) return { lines: state.lines, last: state.last, gap: false };
  let { lines, last } = state;
  if (!replay && batch[0].seq === 1 && last > 0) { lines = []; last = 0; }   // the game was started again
  const fresh = batch.filter((l) => l.seq > last);
  const gap = !replay && fresh.length > 0 && fresh[0].seq > last + 1;
  if (fresh.length === batch.length && (!lines.length || batch[0].seq > lines.at(-1).seq)) {
    lines = lines.concat(batch);
  } else {   // history that arrived after newer live lines: merged by seq, never dropped
    const bySeq = new Map(lines.map((l) => [l.seq, l]));
    for (const l of batch) bySeq.set(l.seq, l);
    lines = [...bySeq.values()].sort((a, b) => a.seq - b.seq);
  }
  lines = lines.slice(-KEEP);
  return { lines, last: Math.max(last, lines.at(-1)?.seq ?? 0), gap };
}

// fetch(id, after) -> lines. isLive(id) -> is a game preparing or running there. timers are injectable for tests.
export function createFeed({ fetch, isLive, every = setInterval, stopEvery = clearInterval }) {
  const buffers = new Map();
  const watchers = new Map();
  let timer = null;
  const buffer = (id) => { if (!buffers.has(id)) buffers.set(id, { lines: [], last: 0, whole: false, session: 0, syncing: false, again: false }); return buffers.get(id); };
  const tell = (id) => { for (const fn of watchers.get(id) ?? []) fn(buffer(id).lines); };

  const apply = (id, batch, opts) => {
    const b = buffer(id);
    const before = b.lines;
    const out = mergeLines(b, batch, opts);
    b.lines = out.lines; b.last = out.last;
    if (b.lines !== before) tell(id);
    return out.gap;
  };

  async function sync(id) {
    const b = buffer(id);
    if (b.syncing) { b.again = true; return; }
    b.syncing = true;
    try {
      do {
        b.again = false;
        // Until one full reply has landed, or after a hole, ask for everything: `last` may sit above lines never seen.
        const after = b.whole ? b.last : 0;
        const session = b.session;
        const reply = await fetch(id, after);
        if (session !== b.session) { b.again = true; continue; }   // the game restarted meanwhile: this reply is the old run's
        apply(id, reply, { replay: true });
        if (!b.again) b.whole = true;
      } while (b.again);
    } finally { b.syncing = false; }
  }
  const quiet = (id) => sync(id).catch(() => { /* the next pass tries again */ });
  const stopTimer = () => { if (timer !== null && !watchers.size) { stopEvery(timer); timer = null; } };

  return {
    // A live `console` event.
    push(id, batch) { if (apply(id, batch)) { buffer(id).whole = false; quiet(id); } },
    // A new session starts counting from 1 again.
    reset(id) { const b = buffer(id); b.lines = []; b.last = 0; b.whole = false; b.session += 1; tell(id); quiet(id); },
    // Lines now, the replay of anything missed, then every change. Returns the detach function.
    async attach(id, onLines) {
      if (!watchers.has(id)) watchers.set(id, new Set());
      watchers.get(id).add(onLines);
      timer ??= every(() => { for (const key of watchers.keys()) if (isLive(key)) quiet(key); }, RESYNC_MS);
      onLines(buffer(id).lines);
      await sync(id);
      return () => {
        watchers.get(id)?.delete(onLines);
        if (!watchers.get(id)?.size) watchers.delete(id);
        stopTimer();
      };
    },
    lines: (id) => buffer(id).lines,
  };
}
