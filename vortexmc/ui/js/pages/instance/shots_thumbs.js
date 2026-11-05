// Small copies of screenshots. Python has no image decoder, so the webview draws the copy off the main thread and the backend
// checks and keeps it in the data folder. A failure only means the tile keeps showing the full picture.
import { api } from '../../api.js';

const WIDTH = 480;
const QUALITY = 0.8;
const AT_ONCE = 2;
const waiting = [];
let running = 0;

async function make(instanceId, shot) {
  const blob = await (await fetch(shot.url)).blob();
  const bitmap = await createImageBitmap(blob, { resizeWidth: WIDTH, resizeQuality: 'medium' });
  const canvas = document.createElement('canvas');
  canvas.width = bitmap.width; canvas.height = bitmap.height;
  canvas.getContext('2d').drawImage(bitmap, 0, 0);
  bitmap.close();
  const small = await new Promise((resolve) => { canvas.toBlob(resolve, 'image/jpeg', QUALITY); });
  const reader = new FileReader();
  const encoded = await new Promise((resolve, reject) => { reader.onload = () => resolve(String(reader.result).split(',')[1]); reader.onerror = reject; reader.readAsDataURL(small); });
  await api.put_screenshot_thumb(instanceId, shot.id, encoded);
  return `${shot.url}.thumb`;
}

function next() {
  while (running < AT_ONCE && waiting.length) {
    const job = waiting.shift();
    if (!job.wanted()) continue;
    running += 1;
    make(job.instanceId, job.shot).then(job.done, () => {}).finally(() => { running -= 1; next(); });
  }
}

// wanted() is asked when the job's turn comes: a tile scrolled away costs nothing.
export function queueThumb(instanceId, shot, wanted, done) {
  if (!shot.url.startsWith('/')) return;
  waiting.push({ instanceId, shot, wanted, done });
  next();
}

// A PNG for the clipboard, whatever the file is: clipboards only promise PNG.
export async function pngBlob(url) {
  const blob = await (await fetch(url)).blob();
  if (blob.type === 'image/png') return blob;
  const bitmap = await createImageBitmap(blob);
  const canvas = document.createElement('canvas');
  canvas.width = bitmap.width; canvas.height = bitmap.height;
  canvas.getContext('2d').drawImage(bitmap, 0, 0);
  bitmap.close();
  return new Promise((resolve) => { canvas.toBlob(resolve, 'image/png'); });
}
