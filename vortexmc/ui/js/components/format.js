// Plain-language sizes and dates for lists.
export function formatBytes(n, exact = true) {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let v = Math.max(0, Number(n) || 0);
  let u = 0;
  while (v >= 1024 && u < units.length - 1) { v /= 1024; u += 1; }
  const text = `${u === 0 || v >= 100 ? Math.round(v) : v.toFixed(1)} ${units[u]}`;
  return exact ? text : `at least ${text}`;
}

// A date a person can place: "Today, 14:05", "Yesterday", "12 Mar 2026".
// lower: for the middle of a sentence ("played today, 14:05"); month names keep their capital.
export function formatWhen(seconds, { lower = false } = {}) {
  const out = whenText(seconds);
  return lower ? out.replace(/^(Today|Yesterday|Never)/, (w) => w.toLowerCase()) : out;
}

function whenText(seconds) {
  if (!seconds) return 'Never';
  const d = new Date(seconds * 1000);
  const now = new Date();
  const day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(now) - day(d)) / 86400000);
  const time = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  if (diff === 0) return `Today, ${time}`;
  if (diff === 1) return 'Yesterday';
  return d.toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' });
}

// How long ago, for lists: "just now", "5 min ago", "3 h ago", "2 d ago". Older than a month falls back to the date.
export function timeAgo(seconds, now = Date.now() / 1000) {
  if (!seconds) return '';
  const s = Math.max(0, now - seconds);
  if (s < 60) return 'just now';
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  if (s < 2592000) return `${Math.floor(s / 86400)} d ago`;
  return new Date(seconds * 1000).toLocaleDateString([], { day: 'numeric', month: 'short', year: 'numeric' });
}
