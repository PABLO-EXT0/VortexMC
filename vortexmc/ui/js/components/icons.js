// Original line icons (24x24 grid), drawn from simple primitives.
const SHAPES = {
  home: ['path:M4 11.5 12 5l8 6.5V19a1 1 0 0 1-1 1h-4v-5H9v5H5a1 1 0 0 1-1-1z'],
  box: ['path:M12 3 4 7.5v9L12 21l8-4.5v-9z', 'path:M4 7.5 12 12l8-4.5', 'path:M12 12v9'],
  compass: ['circle:12,12,9', 'path:M15.5 8.5 13.5 13.5 8.5 15.5 10.5 10.5z'],
  user: ['circle:12,8,3.5', 'path:M5 20c0-3.6 3.1-6 7-6s7 2.4 7 6'],
  sliders: ['path:M4 7h9M19 7h1M4 17h1M11 17h9', 'circle:16,7,2.5', 'circle:8,17,2.5'],
  tasks: ['path:M5 6h14M5 12h14M5 18h9'],
  up: ['path:M6 15l6-6 6 6'],
  down: ['path:M6 9l6 6 6-6'],
  eye: ['path:M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z', 'circle:12,12,2.8'],
  eyeoff: ['path:M4 4l16 16', 'path:M9.5 5.9A9 9 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-3 3.7', 'path:M6.3 7.6A16 16 0 0 0 2.5 12S6 18.5 12 18.5a9 9 0 0 0 4-.9'],
  bolt: ['path:M13 3 5 14h6l-1 7 8-11h-6z'],
  play: ['path:M8 5.5v13l10.5-6.5z'],
  stop: ['path:M7 7h10v10H7z'],
  plus: ['path:M12 5v14M5 12h14'],
  folder: ['path:M3.5 7a1.5 1.5 0 0 1 1.5-1.5h4l2 2.5h8A1.5 1.5 0 0 1 20.5 9.500V17a1.5 1.5 0 0 1-1.500 1.500H5A1.5 1.5 0 0 1 3.500 17z'],
  trash: ['path:M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12'],
  grip: ['path:M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01'],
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
