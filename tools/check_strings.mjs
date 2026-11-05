#!/usr/bin/env node
// String-extraction check: lists every string in the UI code that looks like text a person reads but does not go
// through t(), and every sentence glued together with +. No dependencies: a small tokenizer, not a full parser.
// node tools/check_strings.mjs vortexmc/ui/js   (exit code 1 when anything is found)
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(process.argv[2]);
const SKIP = new Set(['preboot.js', 'i18n.js']);
const ALLOW_LINE = /console\.|i18n-ok|^\s*(\/\/|\*|import )/;

function* strings(src) {
  let i = 0, line = 1;
  const n = src.length;
  while (i < n) {
    const c = src[i], d = src[i + 1];
    if (c === '\n') line += 1;
    if (c === '/' && d === '/') { while (i < n && src[i] !== '\n') i += 1; continue; }
    if (c === '/' && d === '*') { const e = src.indexOf('*/', i + 2); for (let k = i; k < e; k++) if (src[k] === '\n') line += 1; i = e + 2; continue; }
    if (c === '/' && /[(,=:[!&|?{};\n]\s*$/.test(src.slice(Math.max(0, i - 12), i))) {   // a regular expression
      i += 1;
      let cls = false;
      while (i < n && (src[i] !== '/' || cls) && src[i] !== '\n') { if (src[i] === '\\') i += 1; else if (src[i] === '[') cls = true; else if (src[i] === ']') cls = false; i += 1; }
      i += 1; continue;
    }
    if (c === "'" || c === '"') {
      const start = i; i += 1; let text = '';
      while (i < n && src[i] !== c) { if (src[i] === '\\') { text += src[i + 1]; i += 2; } else text += src[i++]; }
      i += 1;
      yield { text, line, start, end: i, template: false };
      continue;
    }
    if (c === '`') {
      const start = i, at = line; i += 1; let text = '', depth = 0;
      while (i < n && (src[i] !== '`' || depth)) {
        if (src[i] === '\\') { i += 2; continue; }
        if (src[i] === '\n') line += 1;
        if (src[i] === '$' && src[i + 1] === '{' && !depth) { depth = 1; i += 2; text += '\u0000'; continue; }
        if (depth) { if (src[i] === '{') depth += 1; else if (src[i] === '}') depth -= 1; i += 1; continue; }
        text += src[i++];
      }
      i += 1;
      yield { text, line: at, start, end: i, template: true };
      continue;
    }
    i += 1;
  }
}

function looksLikeText(raw) {
  const s = raw.replace(/\u0000/g, ' ').trim();
  if (!/[A-Za-z]{2}/.test(s)) return false;
  if (/^[A-Z][a-z]+( [\w'"(),.:?!/-]+)+[.?!]?$/.test(s)) return true;           // A sentence
  return /^[A-Z][a-z]+[.?!…]?$/.test(s);
}

const ID_CONTEXT = /(?:\bh\(|\bicon\(|\bicon: |iconName: |\bkind: |\bclass: |\bfont|Style = |\.font = |\bfetch\(|\bnew Error\(|=== |!== |case |\.key\b|\btoken\(|\bname: |KeyboardEvent|\bkey === )\s*$/;
const problems = [];
const walk = (dir) => {
  for (const f of fs.readdirSync(dir)) {
    const p = path.join(dir, f);
    if (fs.statSync(p).isDirectory()) { if (f !== 'i18n') walk(p); continue; }
    if (!f.endsWith('.js') || f.startsWith('mock') || SKIP.has(f)) continue;
    const src = fs.readFileSync(p, 'utf8');
    const lines = src.split('\n');
    for (const s of strings(src)) {
      if (ALLOW_LINE.test(lines[s.line - 1] ?? '')) continue;
      const before = src.slice(Math.max(0, s.start - 14), s.start);
      const after = src.slice(s.end, s.end + 4);
      if (/\b(?:t|tr)\($/.test(before) || ID_CONTEXT.test(before)) continue;
      if (looksLikeText(s.text) && !/^\s*:/.test(after)) problems.push(`${path.relative(root, p)}:${s.line}: not in the dictionary: ${s.text.replace(/\u0000/g, '{}').slice(0, 70)}`);
      if (!s.template && /\S \s*$|^\s+\S/.test(s.text) && /[a-z]{2}/.test(s.text) && (/^\s*\+/.test(after) || /\+\s*$/.test(before))) problems.push(`${path.relative(root, p)}:${s.line}: sentence glued with +: ${s.text.slice(0, 70)}`);
    }
  }
};
walk(root);
if (problems.length) { console.log(problems.join('\n')); console.log(`\n${problems.length} problem(s)`); process.exit(1); }
console.log('strings ok');
