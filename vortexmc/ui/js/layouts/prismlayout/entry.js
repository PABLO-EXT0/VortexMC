// Prism Layout: VortexMC arranged and behaving like Prism Launcher (https://prismlauncher.org), named after it with its
// developers' consent. Spec, credits and asset sources: docs/layouts/prism/. No Prism code or images are used.
// The look is measured from the reference screenshots (SPEC.md 2.2); it is an ordinary look, editable after picking.
// Dim text and the danger colour are lighter than Prism's so the look passes theme_audit.js (4.5:1 on every surface).
export const prismlayout = {
  id: 'prismlayout', name: 'Prism Layout', icon: 'layers', hint: 'layouts.prismlayout_hint', css: '', nav: 'top', density: 'compact',
  look: { theme: 'dark', theme_id: 'dark', tint_strength: 0, warmth: 0, accent: '#308cc6', surface_style: 'solid', radius: 2, font: 'native',
    colors: { bg: '#242424', surface: '#323232', 'surface-2': '#414141', 'surface-hover': '#474747', border: '#575757', text: '#f0f0f0', 'text-dim': '#d8d8d8', 'text-3': '#c0c0c0', danger: '#ffa49c' } },
  shell: () => import('./index.js'),
};
