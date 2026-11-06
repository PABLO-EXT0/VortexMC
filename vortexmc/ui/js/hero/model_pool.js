// One 3D player model for the whole app run. Pages borrow it (Home hero, skin page) and hand it back; the canvas
// moves between pages with its WebGL context alive. Creating and force-losing a context on every visit is what made
// the figure come back black or empty on some webviews (Apple GPU / WebKit), and recompiling shaders each visit cost
// a visible pause. A borrower that is replaced while it still holds the model (the router builds the next page
// before the old one leaves) is told through onStolen and shows its flat figure.
import { createModel } from './skin_model.js';

let shared = null;      // { model, holder }
let creating = null;    // Promise of a model being built

function copyOf(image) {
  // A fresh canvas each time: the texture upload never reuses an image object another context saw.
  const w = image.naturalWidth || image.width; const hgt = image.naturalHeight || image.height;
  const c = document.createElement('canvas');
  c.width = w; c.height = hgt;
  c.getContext('2d').drawImage(image, 0, 0);
  return c;
}

/**
 * opts: { width, height, skin, variant, accent, zoom, startYaw, attempt, onLost, onQuality, onPainted, onBlank, onStolen }
 * Returns { model, el, release(), discard() }. The caller puts `el` (the GL canvas, plus its 2D copy on WebKit) in its host.
 */
export async function borrowModel(opts) {
  const holder = { opts, released: false };
  if (shared && (shared.model.lost || shared.model.attempt !== (opts.attempt ?? 0) || (opts.present && shared.model.present !== opts.present))) { dropShared(); }
  if (!shared) {
    if (!creating) {
      const canvas = document.createElement('canvas');
      creating = createModel({ ...opts, canvas, skin: copyOf(opts.skin) })
        .then((model) => { shared = { model, holder: null, image: opts.skin, variant: opts.variant }; return model; })
        .finally(() => { creating = null; });
    }
    await creating;
    if (!shared) throw new Error('The 3D viewer did not start');
  } else if (shared.image !== opts.skin || shared.variant !== opts.variant) {
    // Only a different picture is uploaded again; a revisit with the same skin touches no texture at all.
    await shared.model.setSkin(copyOf(opts.skin), opts.variant);
    shared.image = opts.skin; shared.variant = opts.variant;
  }
  const prev = shared.holder;
  if (prev && prev !== holder && !prev.released) { prev.released = true; prev.opts.onStolen?.(); }
  shared.holder = holder;
  const { model } = shared;
  model.configure(opts);
  await model.setCape(opts.cape ? copyOf(opts.cape) : null).catch(() => {});
  model.resize(opts.width, opts.height);
  return {
    model,
    el: model.el,
    release() {
      if (holder.released) return;
      holder.released = true;
      if (shared?.holder === holder) {
        shared.holder = null;
        model.setActive(false);
        model.el.remove();              // kept alive, off screen, for the next page
      }
    },
    /** The context really is gone (lost, or it drew nothing): throw this model away so the next borrow builds anew. */
    discard() {
      holder.released = true;
      if (shared?.model === model) dropShared();
    },
  };
}

function dropShared() {
  const old = shared; shared = null;
  if (!old) return;
  if (old.holder && !old.holder.released) { old.holder.released = true; old.holder.opts.onStolen?.(); }
  old.model.el.remove();
  setTimeout(() => old.model.dispose(), 0);
}

/** A model is already built: borrowing it is instant, no shader compile. */
export const modelReady = () => Boolean(shared && !shared.model.lost);
