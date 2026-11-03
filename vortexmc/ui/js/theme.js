// Applies config.ui to the document. The implementation lives in preboot.js (shared with first paint).
export function applyTheme(ui) {
  window.__vxTheme.apply(ui);
}
