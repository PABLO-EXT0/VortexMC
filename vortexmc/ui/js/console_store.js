// The app's one console feed, wired to the backend. Started once with the app.
import { api, on } from './api.js';
import { createFeed } from './console_feed.js';
import { store } from './store.js';

const LIVE = new Set(['preparing', 'running']);
export const consoleFeed = createFeed({
  fetch: (id, after) => api.get_console(id, after),
  isLive: (id) => LIVE.has(store.get().games[id]?.state),
});

export function initConsole() {
  on('console', (e) => consoleFeed.push(e.instance_id, e.lines));
  on('game', (g) => { if (g.state === 'preparing') consoleFeed.reset(g.instance_id); });
}
