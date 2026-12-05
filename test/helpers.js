import { getRuns } from '../index.js';

/**
 * Render a CircleCode model into a synthetic RGBA image buffer for testing.
 * @param {object} model - Model returned by buildModel().
 * @param {number} [w=400] - Image width in pixels.
 * @param {number} [h=400] - Image height in pixels.
 * @param {number} [rot=0.4] - Rotation angle in radians.
 * @param {'circle'|'loncle'} [style='circle'] - Rendering style.
 * @param {typeof Uint8ClampedArray | typeof Uint8Array} [ArrayType=Uint8ClampedArray] - TypedArray constructor for pixel buffer.
 * @returns {{ data: Uint8ClampedArray | Uint8Array, width: number, height: number }}
 */
export function renderSyntheticCode(
  model,
  w = 400,
  h = 400,
  rot = 0.4,
  style = 'circle',
  ArrayType = Uint8ClampedArray
) {
  const rgba = new ArrayType(w * h * 4).fill(255);
  function setPx(x, y, r, g, b) {
    if (x < 0 || y < 0 || x >= w || y >= h) return;
    const idx = (y * w + x) * 4;
    rgba[idx] = r;
    rgba[idx + 1] = g;
    rgba[idx + 2] = b;
    rgba[idx + 3] = 255;
  }

  const cx = w / 2;
  const cy = h / 2;
  const scale = w / 400;
  const badgeR = 42 * scale;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const dx = x - cx;
      const dy = y - cy;
      if (dx * dx + dy * dy <= badgeR * badgeR) setPx(x, y, 20, 20, 20);
    }
  }

  if (style === 'loncle') {
    model.rings.forEach(rg => {
      const r = rg.r * scale;
      const n = rg.slots.length;
      const slot = (Math.PI * 2) / n;
      const bits = rg.slots.map(sl => (sl.finder || sl.bit === 1) ? 1 : 0);
      const runs = getRuns(bits);
      runs.forEach(({ start, len, full }) => {
        const a0 = full ? rot : (rot + (start / n) * Math.PI * 2 + slot * 0.15);
        const a1 = full ? (rot + Math.PI * 2) : (a0 + (len - 1) * slot + slot * 0.70);
        for (let th = a0; th <= a1; th += 0.003) {
          for (let dr = -3.2 * scale; dr <= 3.2 * scale; dr += 0.7 * scale) {
            setPx(
              Math.round(cx + (r + dr) * Math.cos(th)),
              Math.round(cy + (r + dr) * Math.sin(th)),
              20, 20, 20
            );
          }
        }
      });
    });
  } else {
    model.rings.forEach(rg => {
      const r = rg.r * scale;
      const n = rg.slots.length;
      const slot = (Math.PI * 2) / n;
      rg.slots.forEach((d, j) => {
        const color = d.bit ? 20 : 150;
        const a0 = (j / n) * Math.PI * 2 + rot + slot * 0.28;
        const a1 = a0 + slot * 0.44;
        for (let th = a0; th <= a1; th += 0.003) {
          for (let dr = -3.2 * scale; dr <= 3.2 * scale; dr += 0.7 * scale) {
            setPx(
              Math.round(cx + (r + dr) * Math.cos(th)),
              Math.round(cy + (r + dr) * Math.sin(th)),
              color, color, color
            );
          }
        }
      });
    });
  }

  return { data: rgba, width: w, height: h };
}
