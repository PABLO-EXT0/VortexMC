// Numbers, sizes and dates for people: everything goes through Intl, so a new locale needs no changes here.
import { intlLocale, t } from '../i18n.js';

const cached = new Map();
const formatter = (Kind, options) => {
  const id = `${Kind.name}:${JSON.stringify(options)}`;
  if (!cached.has(id)) cached.set(id, new Kind(intlLocale(), options));
  return cached.get(id);
};

export const formatNumber = (n, options = {}) => formatter(Intl.NumberFormat, options).format(n);
export const formatCompact = (n) => formatNumber(n, { notation: 'compact', maximumFractionDigits: 1 });
export const formatPercent = (share) => formatNumber(share, { style: 'percent', maximumFractionDigits: 0 });
export const formatDate = (date) => formatter(Intl.DateTimeFormat, { day: 'numeric', month: 'short', year: 'numeric' }).format(date);
export const formatTime = (date) => formatter(Intl.DateTimeFormat, { hour: '2-digit', minute: '2-digit' }).format(date);

const UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'];

// exact: false reads "at least 12 MB" (a size that is still growing or only partly known).
export function formatBytes(n, exact = true) {
  let v = Math.max(0, Number(n) || 0);
  let u = 0;
  while (v >= 1024 && u < UNITS.length - 1) { v /= 1024; u += 1; }
  const text = formatNumber(v, { style: 'unit', unit: UNITS[u], unitDisplay: 'short', maximumFractionDigits: u === 0 || v >= 100 ? 0 : 1 });
  return exact ? text : t('format.at_least', { size: text });
}

// Megabytes as a person says them: 512 MB, 2.5 GB.
export const formatMemory = (mb) => formatNumber(mb >= 1024 ? mb / 1024 : mb, { style: 'unit', unit: mb >= 1024 ? 'gigabyte' : 'megabyte', unitDisplay: 'short', maximumFractionDigits: 1 });

// A date a person can place: "Today, 14:05", "Yesterday", "12 Mar 2026".
// lower: for the middle of a sentence ("played today, 14:05"); month names keep their capital.
export function formatWhen(seconds, { lower = false } = {}) {
  const form = lower ? 'mid' : 'start';
  if (!seconds) return t(`format.never_${form}`);
  const d = new Date(seconds * 1000);
  const now = new Date();
  const day = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(now) - day(d)) / 86400000);
  if (diff === 0) return t(`format.today_${form}`, { time: formatTime(d) });
  if (diff === 1) return t(`format.yesterday_${form}`);
  return formatDate(d);
}

// How long ago, for lists: "just now", "5 min. ago", "3 hr. ago", "2 days ago". Older than a month falls back to the date.
export function timeAgo(seconds, now = Date.now() / 1000) {
  if (!seconds) return '';
  const s = Math.max(0, now - seconds);
  if (s < 60) return t('format.just_now');
  const relative = formatter(Intl.RelativeTimeFormat, { style: 'short' });
  if (s < 3600) return relative.format(-Math.floor(s / 60), 'minute');
  if (s < 86400) return relative.format(-Math.floor(s / 3600), 'hour');
  if (s < 2592000) return relative.format(-Math.floor(s / 86400), 'day');
  return formatDate(new Date(seconds * 1000));
}
