// Which Minecraft versions can start straight into a world or server (the game gained quick play in 1.20 / 23w14a).
// The backend checks the version's own launch description too: this only decides whether to offer the items.
export function quickPlayOk(mcVersion, type = '') {
  if (type === 'horizon') return false;
  const v = String(mcVersion || '');
  let m = /^1\.(\d+)/.exec(v);
  if (m) return Number(m[1]) >= 20;
  m = /^(\d{2})w(\d{2})/.exec(v);                       // snapshots: 23w14a and later
  if (m) return Number(m[1]) > 23 || (Number(m[1]) === 23 && Number(m[2]) >= 14);
  return /^\d{2}\./.test(v) || v === '';                  // year-based releases (26.x) and unknown: offer it, the backend decides
}
