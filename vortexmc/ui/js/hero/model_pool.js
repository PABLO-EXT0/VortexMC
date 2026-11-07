// One player model for the whole app run. Pages borrow it (Home hero, skin page) and hand it back; the canvas moves
// between pages and keeps walking from where it was. A borrower that is replaced while it still holds the model (the
// router builds the next page before the old one leaves) is told through onStolen and shows its flat figure.
import { createModel } from './skin_model.js';

let shared = null;      // { model, holder, image, variant }
let creating = null;    // Promise of a model being built

/**
 * opts: { width, height, skin, variant, cape, accent, zoom, startYaw, lift, onLost, onQuality, onPainted, onStolen }
 * Returns { model, el, release(), discard() }. The caller puts `el` (the canvas) in its host.
 */
export async function borrowModel(opts) {
  const holder = { opts, released: false };
  if (shared?.model.lost) dropShared();
  if (!shared) {
    creating ??= createModel(opts)
      .then((model) => { shared = { model, holder: null, image: opts.skin, variant: opts.variant }; return model; })
      .finally(() => { creating = null; });
    await creating;
    if (!shared) throw new Error('The player model did not start');
  } else if (shared.image !== opts.skin || shared.variant !== opts.variant) {
    await shared.model.setSkin(opts.skin, opts.variant);
    shared.image = opts.skin; shared.variant = opts.variant;
  }
  const prev = shared.holder;
  if (prev && prev !== holder && !prev.released) { prev.released = true; prev.opts.onStolen?.(); }
  shared.holder = holder;
  const { model } = shared;
  model.configure(opts);
  await model.setCape(opts.cape ?? null).catch(() => {});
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
        model.el.remove();              // kept, off screen, for the next page
      }
    },
    /** The model threw: throw it away so the next borrow builds a new one. */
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
  old.model.dispose();
}

/** A model is already built: borrowing it is instant. */
export const modelReady = () => Boolean(shared && !shared.model.lost);
