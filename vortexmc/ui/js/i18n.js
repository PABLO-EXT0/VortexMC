// All user-facing text lives in i18n/<locale>.json. t('area.key', { name }) returns the string with {name} filled in.
// When vars.count is a number the key may have .one/.other (any Intl.PluralRules category) forms.
// Top-level await: every module that imports this one starts after the strings are in, so t() is safe at module level.
export const LOCALES = ['en'];
export const DEFAULT_LOCALE = 'en';

async function read(locale) {
  // import.meta.url is the bundle's own address once bundled, so the browser resolves from the page.
  const url = typeof document === 'undefined' ? new URL(`./i18n/${locale}.json`, import.meta.url) : new URL(`js/i18n/${locale}.json`, document.baseURI);
  if (url.protocol === 'file:') {    // node, for the logic tests
    const { readFile } = await import('node:fs/promises');
    return JSON.parse(await readFile(url, 'utf8'));
  }
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${locale}.json: ${res.status}`);
  return res.json();
}

function chosenLocale() {
  const wanted = typeof location === 'undefined' ? null : new URLSearchParams(location.search).get('lang');
  return LOCALES.includes(wanted) ? wanted : DEFAULT_LOCALE;
}

const locale = chosenLocale();
const fallback = await read(DEFAULT_LOCALE).catch(() => ({}));
const strings = locale === DEFAULT_LOCALE ? fallback : { ...fallback, ...await read(locale).catch(() => ({})) };
// Development only: &pseudo=1 lengthens every string by 40% to prove the layout holds.
const PSEUDO = typeof location !== 'undefined' && new URLSearchParams(location.search).get('pseudo') === '1';
if (typeof document !== 'undefined') document.documentElement.lang = locale;

// Numbers and dates follow the person's region when it speaks the UI language (en-GB dates in English).
const systemLocale = typeof navigator === 'undefined' ? locale : navigator.language;
export const intlLocale = () => (systemLocale?.split('-')[0] === locale ? systemLocale : locale);

const rules = new Intl.PluralRules(locale);
const numbers = new Intl.NumberFormat(intlLocale());

function lookup(key, vars) {
  if (typeof vars?.count === 'number') {
    const form = strings[`${key}.${rules.select(vars.count)}`] ?? strings[`${key}.other`];
    if (form !== undefined) return form;
  }
  return strings[key];
}

const stretch = (text) => `${text} ${'xxxxx '.repeat(Math.ceil((text.length * 0.4) / 6))}`.trimEnd();

export function t(key, vars) {
  const text = lookup(key, vars);
  if (text === undefined) return key;    // a missing key shows itself; tests/test_i18n.py keeps this from shipping
  const out = vars ? text.replace(/\{(\w+)\}/g, (all, name) => {
    if (!(name in vars) || vars[name] == null) return name in vars ? '' : all;
    return name === 'count' && typeof vars.count === 'number' ? numbers.format(vars.count) : String(vars[name]);
  }) : text;
  return PSEUDO ? stretch(out) : out;
}

// The dictionary has this key (a backend error code with its own wording, say).
export const hasKey = (key) => strings[key] !== undefined;
