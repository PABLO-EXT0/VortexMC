// Prism's Minecraft Log page (LogPage): the log, Keep updating / Wrap lines / Color lines, Copy, Upload, Clear, and a
// search field with Find and Bottom. Ctrl+F finds, F3 and Shift+F3 go to the next and previous match.
// Lines come from VortexMC's console feed (console_store.js), the same one its own console card reads.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { toast } from '../../components/toast.js';
import { consoleFeed } from '../../console_store.js';
import { t } from '../../i18n.js';
import { NA, check, pushButton } from './kit.js';

const SHOWN = 5000;          // Prism's default log limit is 100000 lines; this view keeps the newest 5000 on screen

export function logPage({ instance }) {
  let lines = [], shownUpTo = 0, clearedAt = 0, follow = true, hit = -1, frame = 0, detach = null;
  const opts = { keep: true, wrap: true, color: true };
  const view = h('div', { class: 'pl-log is-wrap is-color', tabindex: '0', role: 'log', 'aria-label': t('prismlayout.minecraft_log'), dataset: { key: 'log' } });
  const find = h('input', { class: 'input pl-field pl-grow', type: 'search', placeholder: t('prismlayout.search'), 'aria-label': t('prismlayout.search'), dataset: { key: 'log-search' } });
  const visible = () => lines.filter((l) => l.seq > clearedAt).slice(-SHOWN);

  function render() {
    frame = 0;
    if (!opts.keep && view.childElementCount) return;
    const rows = visible();
    const atEnd = view.scrollTop + view.clientHeight >= view.scrollHeight - 8;
    const last = Number(view.lastElementChild?.dataset.seq ?? 0);
    if (last && rows.some((l) => l.seq === last)) view.append(...rows.filter((l) => l.seq > last).map(line));   // only the new lines
    else view.replaceChildren(...rows.map(line));                                                           // a new session or a clear
    while (view.childElementCount > SHOWN) view.firstElementChild.remove();
    shownUpTo = rows.at(-1)?.seq ?? shownUpTo;
    if (follow && atEnd) view.scrollTop = view.scrollHeight;
  }
  const line = (l) => h('div', { class: `pl-log-line lv-${l.level ?? 'info'}`, dataset: { seq: String(l.seq) } }, l.text);
  const schedule = () => { if (!frame) frame = requestAnimationFrame(render); };

  function findNext(step = 1) {
    const q = find.value.trim().toLowerCase();
    const rows = [...view.children];
    rows[hit]?.classList.remove('is-hit');
    if (!q || !rows.length) return;
    for (let k = 1; k <= rows.length; k++) {
      const i = (hit + step * k + rows.length * 2) % rows.length;
      if (rows[i].textContent.toLowerCase().includes(q)) {
        hit = i;
        rows[i].classList.add('is-hit');
        rows[i].scrollIntoView({ block: 'center' });
        follow = false;
        return;
      }
    }
    toast.info(t('prismlayout.not_found', { text: find.value.trim() }));
  }
  find.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); findNext(e.shiftKey ? -1 : 1); } });   // i18n-ok: key name
  view.addEventListener('scroll', () => { follow = view.scrollTop + view.clientHeight >= view.scrollHeight - 8; });

  const copy = async () => {
    try { await navigator.clipboard.writeText(visible().map((l) => l.text).join('\n')); toast.success(t('prismlayout.log_copied')); } catch { toast.error(t('prismlayout.copy_failed')); }
  };
  const toggles = h('div', { class: 'pl-row-fields' },
    check(t('prismlayout.keep_updating'), { checked: true, key: 'log-keep', onChange: (v) => { opts.keep = v; if (v) { view.replaceChildren(); schedule(); } } }),
    check(t('prismlayout.wrap_lines'), { checked: true, key: 'log-wrap', onChange: (v) => view.classList.toggle('is-wrap', v) }),
    check(t('prismlayout.color_lines'), { checked: true, key: 'log-color', onChange: (v) => view.classList.toggle('is-color', v) }),
    h('span', { class: 'pl-spacer' }),
    pushButton(t('prismlayout.copy'), copy, { title: t('prismlayout.copy_log_tip'), dataset: { key: 'log-copy' } }),
    pushButton(t('prismlayout.upload'), null, { disabled: true, title: NA() }),
    pushButton(t('prismlayout.clear'), () => { clearedAt = shownUpTo; hit = -1; view.replaceChildren(); }, { title: t('prismlayout.clear_log_tip'), dataset: { key: 'log-clear' } }),
    pushButton(t('common.export'), async () => {      // VortexMC: the whole log to a file
      try { toast.success(t('instance_console.saved_to_value1', { value1: await api.export_console(instance.id) })); } catch (e) { toast.error(e.message); }
    }, { title: t('prismlayout.export_log_tip'), dataset: { key: 'log-export' } }));
  const searchRow = h('div', { class: 'pl-row-fields' }, find,
    pushButton(t('prismlayout.find'), () => findNext(1), { dataset: { key: 'log-find' } }),
    pushButton(t('prismlayout.bottom'), () => { follow = true; view.scrollTop = view.scrollHeight; }, { title: t('prismlayout.bottom_tip'), dataset: { key: 'log-bottom' } }));
  const el = h('div', { class: 'pl-logpage', dataset: { pane: 'console' } }, toggles, view, searchRow);
  const keys = (e) => {
    if (!el.isConnected || el.closest('[hidden]') || document.querySelector('dialog[open]')) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') { e.preventDefault(); find.focus(); find.select(); }
    else if (e.key === 'F3') { e.preventDefault(); findNext(e.shiftKey ? -1 : 1); }   // i18n-ok: key name
  };
  window.addEventListener('keydown', keys);
  return {
    el,
    onShow: async () => { if (!detach) detach = await consoleFeed.attach(instance.id, (next) => { lines = next; schedule(); }); },
    stop: () => { detach?.(); detach = null; window.removeEventListener('keydown', keys); cancelAnimationFrame(frame); },
  };
}
