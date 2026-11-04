// Tiny reactive store. set() accepts a partial object or an updater function.

export function createStore(initial) {
  let state = { ...initial };
  const subs = new Set();
  return {
    get: () => state,
    set(patch) {
      const prev = state;
      state = { ...state, ...(typeof patch === 'function' ? patch(state) : patch) };
      for (const fn of [...subs]) fn(state, prev);
    },
    subscribe(fn) {
      subs.add(fn);
      return () => subs.delete(fn);
    },
    // Call cb(value) only when selector(state) changes (strict equality).
    select(selector, cb) {
      let last = selector(state);
      return this.subscribe((s) => {
        const next = selector(s);
        if (next !== last) { last = next; cb(next); }
      });
    },
  };
}

export const store = createStore({ info: null, config: null, tasks: {}, games: {}, health: {}, accounts: { accounts: [], active: null }, notifications: { items: [], unread: 0 } });
