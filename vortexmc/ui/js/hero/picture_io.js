// Picked picture files, cleaned in the webview before anything is sent: the bytes are checked, the picture is decoded, and it
// is drawn through a canvas, which drops every piece of metadata. The backend checks what arrives again from its bytes.
const PNG_MAGIC = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
const JPEG_MAGIC = [0xff, 0xd8, 0xff];

export const isPng = (bytes) => PNG_MAGIC.every((b, i) => bytes[i] === b);
export const isJpeg = (bytes) => JPEG_MAGIC.every((b, i) => bytes[i] === b);
export const isWebp = (bytes) => String.fromCharCode(...bytes.slice(0, 4)) === 'RIFF' && String.fromCharCode(...bytes.slice(8, 12)) === 'WEBP';

export const SKIN_SIZES = [[64, 64], [64, 32]];
export const skinSizeOk = (w, h) => SKIN_SIZES.some(([a, b]) => a === w && b === h);

export async function decode(file) {
  const bytes = new Uint8Array(await file.slice(0, 16).arrayBuffer());
  const url = URL.createObjectURL(file);
  try {
    const img = await new Promise((resolve, reject) => {
      const i = new Image();
      i.onload = () => resolve(i);
      i.onerror = () => reject(new Error('not a picture'));
      i.src = url;
    });
    await img.decode?.().catch(() => {});
    return { img, bytes, width: img.naturalWidth, height: img.naturalHeight };
  } finally { URL.revokeObjectURL(url); }
}

// Draws into a canvas at most `side` pixels on its long edge and returns a base64 PNG or JPEG (no data: prefix).
export function encode(img, { side = Infinity, type = 'image/png', quality = 0.9, square = false } = {}) {
  const w = img.naturalWidth || img.width; const h = img.naturalHeight || img.height;
  const k = Math.min(1, side / Math.max(w, h));
  const c = document.createElement('canvas');
  c.width = Math.max(1, Math.round(w * k)); c.height = Math.max(1, Math.round(square ? c.width : h * k));
  const g = c.getContext('2d');
  if (k === 1) g.imageSmoothingEnabled = false;
  g.drawImage(img, 0, 0, c.width, c.height);
  return c.toDataURL(type, quality).split(',')[1] ?? '';
}
