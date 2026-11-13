// The "current instance": the one Home's Launch bar starts and the rail rings. It is Home's own pick (localStorage, the same
// key as pages/home/scene.js), else the last played, else the first, so the two always agree and nothing new is saved.
const KEY = 'vx.hero.instance';
export const pick = () => { try { return localStorage.getItem(KEY); } catch { return null; } };
export const setPick = (id) => { try { localStorage.setItem(KEY, id); } catch { /* storage can be unavailable */ } };
export const currentOf = (list) => list.find((i) => i.id === pick()) ?? list.find((i) => i.last_played) ?? list[0] ?? null;
