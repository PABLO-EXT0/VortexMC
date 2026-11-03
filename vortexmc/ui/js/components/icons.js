// Original line icons (24x24 grid), drawn from simple primitives.
const SHAPES = {
  home: ['path:M4 11.5 12 5l8 6.5V19a1 1 0 0 1-1 1h-4v-5H9v5H5a1 1 0 0 1-1-1z'],
  box: ['path:M12 3 4 7.5v9L12 21l8-4.5v-9z', 'path:M4 7.5 12 12l8-4.5', 'path:M12 12v9'],
  compass: ['circle:12,12,9', 'path:M15.5 8.5 13.5 13.5 8.5 15.5 10.5 10.5z'],
  user: ['circle:12,8,3.5', 'path:M5 20c0-3.6 3.1-6 7-6s7 2.4 7 6'],
  sliders: ['path:M4 7h9M19 7h1M4 17h1M11 17h9', 'circle:16,7,2.5', 'circle:8,17,2.5'],
  tasks: ['path:M5 6h14M5 12h14M5 18h9'],
};

const NS = 'http://www.w3.org/2000/svg';

export function icon(name) {
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('fill', 'none');
  svg.setAttribute('stroke', 'currentColor');
  svg.setAttribute('stroke-width', '1.8');
  svg.setAttribute('stroke-linecap', 'round');
  svg.setAttribute('stroke-linejoin', 'round');
  svg.setAttribute('aria-hidden', 'true');
  for (const spec of SHAPES[name] ?? []) {
    const [kind, arg] = spec.split(':');
    const el = document.createElementNS(NS, kind);
    if (kind === 'path') el.setAttribute('d', arg);
    else {
      const [cx, cy, r] = arg.split(',');
      el.setAttribute('cx', cx); el.setAttribute('cy', cy); el.setAttribute('r', r);
    }
    svg.append(el);
  }
  return svg;
}
