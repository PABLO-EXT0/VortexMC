// First-run setup: a modal walk through welcome, look, data folder, profile, import and first instance.
// The step is saved after every move, so closing the app mid-way resumes where it stopped. Skipping or finishing saves
// "done" and the setup never opens by itself again (Settings > Setup runs it again). Steps are small modules that fill the
// body and describe their footer through the context they receive.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../dom.js';
import { trapTab } from '../dialog.js';
import { toast } from '../toast.js';
import { motionOff, settle, swapContent } from '../../motion.js';
import { welcomeStep } from './welcome.js';
import { lookStep } from './look.js';
import { folderStep } from './folder.js';
import { profileStep } from './profile.js';
import { importStep } from './importstep.js';
import { instanceStep } from './instance.js';
import { doneStep } from './done.js';
import { t } from '../../i18n.js';

const STEPS = { welcome: welcomeStep, look: lookStep, folder: folderStep, profile: profileStep, import: importStep, instance: instanceStep, done: doneStep };
const fail = (e) => toast.error(e.message || String(e));

export function openWizard(onboarding, { onFinished } = {}) {
  const order = onboarding.steps;
  const shared = { instance: null };            // what the steps tell each other (the instance made in this run)
  let step = order.includes(onboarding.step) ? onboarding.step : 'welcome';
  let closing = false;

  const dots = h('ol', { class: 'wizard-dots', 'aria-label': t('wizard_index.setup_progress') });
  const skip = h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => skipSetup() }, t('wizard_index.skip_setup'));
  const body = h('div', { class: 'dialog-body wizard-body' });
  const back = h('button', { class: 'btn', type: 'button', onclick: () => go(order[order.indexOf(step) - 1]) }, t('wizard_index.back'));
  const extra = h('div', { class: 'wizard-extra' });
  const primary = h('button', { class: 'btn btn-primary', type: 'button' });
  const el = h('dialog', { class: 'dialog dialog-wide wizard', 'aria-label': t('wizard_index.set_up_vortexmc') },
    h('div', { class: 'dialog-head' }, h('div', { class: 'row tight' }, h('span', { class: 'brand-mark', 'aria-hidden': 'true' }), h('span', { class: 't-eyebrow' }, t('wizard_index.setup'))), dots, skip),
    body, h('div', { class: 'row dialog-actions wizard-foot' }, back, extra, h('span', { class: 'spacer' }), primary));

  const drawDots = () => {
    const at = order.indexOf(step);
    dots.setAttribute('aria-label', `Step ${at + 1} of ${order.length}`);
    dots.replaceChildren(...order.map((id, i) => h('li', { class: i < at ? 'is-past' : i === at ? 'is-now' : '', 'aria-current': i === at ? 'step' : undefined })));
  };

  // A step calls this to set the footer. Calling it again updates the same buttons (for example once a field is valid).
  const footer = ({ back: showBack = true, primary: p, extra: more = null }) => {
    back.hidden = !showBack || order.indexOf(step) === 0;
    primary.hidden = !p;
    if (p) {
      primary.replaceChildren(...(p.icon ? [p.icon] : []), p.label);
      primary.disabled = Boolean(p.disabled);
      primary.setAttribute('aria-busy', p.busy ? 'true' : 'false');
      primary.onclick = p.onclick;
    }
    extra.replaceChildren(...(more ? [more] : []));
  };

  const ctx = { shared, footer, next: () => go(order[order.indexOf(step) + 1]), back: () => go(order[order.indexOf(step) - 1]), finish: (target) => finish(target), fail };

  function draw(animate) {
    drawDots();
    const content = h('div', { class: 'stack-lg wizard-step' });
    STEPS[step](content, ctx);
    if (animate) swapContent(body, content); else body.replaceChildren(content);
    body.scrollTop = 0;
    content.querySelector('h2')?.focus({ preventScroll: true });
  }

  function go(next) {
    if (!next || closing) return;
    step = next;
    api.set_onboarding_step(step).catch(fail);
    draw(true);
  }

  async function close() {
    if (closing) return;
    closing = true;
    if (!motionOff()) { el.classList.add('is-closing'); await settle(el); }
    el.close();
  }

  async function skipSetup() {
    try { await api.finish_onboarding(true); } catch (e) { fail(e); return; }
    await close();
    toast.info(t('wizard_index.setup_skipped_you_can_run_it'));
    onFinished?.(null);
  }

  async function finish(target) {
    try { await api.finish_onboarding(false); } catch (e) { fail(e); return; }
    await close();
    onFinished?.(target ?? null);
  }

  el.addEventListener('cancel', (e) => { e.preventDefault(); skipSetup(); });   // Esc is the same as Skip setup
  el.addEventListener('close', () => el.remove());
  trapTab(el);
  document.body.append(el);
  el.showModal();
  draw(false);
  return { close, el, store };
}
