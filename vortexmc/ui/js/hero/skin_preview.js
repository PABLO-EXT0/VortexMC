// The skin page preview: the same 3D figure as Home (drag to turn, head follows the cursor), sized to its box.
// Falls back to the CSS box model when WebGL is missing or motion is reduced.
import { h } from '../components/dom.js';
import { skinViewer } from '../components/skinviewer.js';
import { webglAvailable } from './skin_model.js';
import { borrowModel } from './model_pool.js';
import { lookTarget } from './look.js';
import { osReducedMotion } from './prefs.js';
import { t } from '../i18n.js';

export function skinPreview({ reduced = osReducedMotion() || document.documentElement.dataset.motion === 'reduced' } = {}) {
  const box = h('div', { class: 'skin-preview', role: 'img', tabindex: '0', 'aria-label': t('hero_skin_preview.player_model_drag_or_use_the') });
  if (reduced || !webglAvailable()) {
    const css = skinViewer();
    box.removeAttribute('role'); box.removeAttribute('tabindex'); box.removeAttribute('aria-label');
    box.append(css.el);
    box.dataset.render = 'css';
    return { el: box, show: (img, variant) => css.show(img, variant), dispose() {} };
  }
  let model = null; let lease = null; let pending = null; let starting = null; let failed = false; let css = null;
  const onMove = (e) => { if (model) { const a = lookTarget(e.clientX, e.clientY, box.getBoundingClientRect(), { width: innerWidth, height: innerHeight }); model.lookAt(a.yaw, a.pitch); } };
  const fallback = () => {
    failed = true; lease?.discard(); lease = null; model = null;
    css = skinViewer(); box.replaceChildren(css.el); box.dataset.render = 'css';
    if (pending) css.show(pending.img, pending.variant);
  };
  const start = (img, variant) => {
    starting = (async () => {
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const r = box.getBoundingClientRect();
      try {
        lease = await borrowModel({ width: Math.max(200, Math.round(r.width)), height: Math.max(300, Math.round(r.height)), skin: img, variant, startYaw: -0.6, zoom: 0.78,
          onLost: fallback, onBlank: fallback, onStolen: () => { lease = null; model = null; } });
        model = lease.model;
        lease.el.classList.add('skin-preview-gl');
        lease.el.classList.remove('scene-gl');
        lease.el.setAttribute('aria-hidden', 'true');
        box.replaceChildren(lease.el);
        model.setActive(true); box.dataset.render = 'model';
      } catch { fallback(); }
    })();
    return starting;
  };
  const ro = new ResizeObserver(() => { const r = box.getBoundingClientRect(); model?.resize(Math.round(r.width), Math.round(r.height)); });
  ro.observe(box);
  window.addEventListener('pointermove', onMove, { passive: true });
  box.addEventListener('keydown', (e) => { const d = { ArrowLeft: -0.3, ArrowRight: 0.3 }[e.key]; if (d && model) { e.preventDefault(); model.turn(d); } });
  return {
    el: box,
    async show(img, variant) {
      pending = { img, variant };
      if (!img) return;
      if (failed) { css.show(img, variant); return; }
      if (!model && !starting) { await start(img, variant); return; }
      await starting;
      if (model) await model.setSkin(img, variant).catch(fallback);
    },
    dispose() { ro.disconnect(); window.removeEventListener('pointermove', onMove); lease?.release(); lease = null; model = null; },
  };
}
