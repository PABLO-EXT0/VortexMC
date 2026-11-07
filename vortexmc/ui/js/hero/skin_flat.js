// A flat picture of a skin, front view: the figure under reduced motion or when the model cannot start, and the
// stand-in shown while the 3D model starts. Drawn from the skin's own front faces, 16 x 32 skin pixels.
export function flatFigure(source, variant = 'classic') {
  const c = document.createElement('canvas');
  c.width = 16; c.height = 32;
  c.className = 'scene-flat';
  const g = c.getContext('2d');
  g.imageSmoothingEnabled = false;
  const modern = (source.naturalHeight ?? source.height) >= 64;
  const arm = variant === 'slim' ? 3 : 4;
  const draw = (sx, sy, w, t, dx, dy, mirror = false) => {
    if (!mirror) { g.drawImage(source, sx, sy, w, t, dx, dy, w, t); return; }
    g.save(); g.translate(dx + w, dy); g.scale(-1, 1); g.drawImage(source, sx, sy, w, t, 0, 0, w, t); g.restore();
  };
  draw(8, 8, 8, 8, 4, 0);                                  // head
  draw(20, 20, 8, 12, 4, 8);                               // body
  draw(44, 20, arm, 12, 4 - arm, 8);                       // right arm
  if (modern) draw(36, 52, arm, 12, 12, 8); else draw(44, 20, arm, 12, 12, 8, true);
  draw(4, 20, 4, 12, 4, 20);                               // right leg
  if (modern) draw(20, 52, 4, 12, 8, 20); else draw(4, 20, 4, 12, 8, 20, true);
  if (modern) {                                            // second layer: hat, jacket, sleeves, trousers
    draw(40, 8, 8, 8, 4, 0); draw(20, 36, 8, 12, 4, 8);
    draw(44, 36, arm, 12, 4 - arm, 8); draw(52, 52, arm, 12, 12, 8);
    draw(4, 36, 4, 12, 4, 20); draw(4, 52, 4, 12, 8, 20);
  }
  return c;
}
