/**
 * CircleCode Encoder v1.1.8 — CommonJS
 * https://circlecode.js.org
 * (c) 2026 Axphia Project. MIT License.
 */
'use strict';

module.exports = (function () {
/* Circle Code codec v1 — dependency-free JavaScript library.
 *
 * Use as an ES module:
 *   import { buildModel, renderToCanvas, parsePayloadBits } from 'https://circlecode.js.org/circle-code.js';
 *   import { buildModel } from './circle-code.js';
 *
 * Or with a module script tag + window global:
 *   <script type="module">import 'https://circlecode.js.org/circle-code.js';
 *     const m = window.CircleCode.buildModel('hello', { rings: 5, density: 0.35 });</script>
 *
 * No DOM is touched at import time. Canvas/SVG renderers take explicit
 * contexts/strings, so this file also imports cleanly in Node.
 */

const VERSION = '1.1.8';
const DISC_R = 190;
const R_START = 55;
const R_END = 157;
const CENTER_R = 42;
const DASH_OFF = 0.28; // dash start, centered at 0.50 of slot
const DASH_LEN = 0.44; // dash length, leaves generous gap for optical scanning

function xmur3(str) {
  let h = 1779033703 ^ str.length;
  for (let i = 0; i < str.length; i++) { h = Math.imul(h ^ str.charCodeAt(i), 3432918353); h = h << 13 | h >>> 19; }
  return function () { h = Math.imul(h ^ h >>> 16, 2246822507); h = Math.imul(h ^ h >>> 13, 3266489909); return (h ^= h >>> 16) >>> 0; };
}
function mulberry32(a) {
  return function () {
    a |= 0; a = a + 0x6D2B79F5 | 0;
    let t = Math.imul(a ^ a >>> 15, 1 | a);
    t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
    return ((t ^ t >>> 14) >>> 0) / 4294967296;
  };
}
function rngFrom(s) { return mulberry32(xmur3(s)()); }

function radii(k) {
  const out = [];
  if (k === 1) return [110];
  for (let i = 0; i < k; i++) out.push(R_START + (R_END - R_START) * i / (k - 1));
  return out;
}
function slotCount(r, density) { return Math.max(12, Math.floor(r * density)); }

// ---- encode ----
function buildModel(payload, opts) {
  const o = Object.assign({ mode: 'data', rings: 5, density: 0.35 }, opts);
  const bytes = new TextEncoder().encode(payload);
  const rs = radii(o.rings);
  const ns = rs.map(r => slotCount(r, o.density));
  const cap = ns.reduce((a, n) => a + (n - 1), 0);
  let bits = new Array(cap).fill(0), used = 0, checksum = 0;
  if (o.mode === 'data') {
    bytes.forEach(b => checksum = (checksum + b) & 255);
    const need = 16 + bytes.length * 8 + 8;
    if (need > cap) throw new Error('Payload too long: need ' + need + ' bits, capacity ' + cap + '. Shorten text or add rings.');
    const seq = [];
    for (let i = 15; i >= 0; i--) seq.push((bytes.length >> i) & 1);
    bytes.forEach(b => { for (let i = 7; i >= 0; i--) seq.push((b >> i) & 1); });
    for (let i = 7; i >= 0; i--) seq.push((checksum >> i) & 1);
    const rnd = rngFrom(payload + '#pad');
    while (seq.length < cap) seq.push(rnd() > 0.5 ? 1 : 0);
    bits = seq; used = need;
  } else {
    const rnd = rngFrom(payload + '#art');
    bits = bits.map(() => rnd() > 0.5 ? 1 : 0);
    used = cap;
  }
  const rings = []; let idx = 0;
  rs.forEach((r, i) => {
    const n = ns[i], slots = [];
    for (let j = 0; j < n; j++) {
      if (j === 0) slots.push({ finder: true, bit: 1 });
      else slots.push({ finder: false, bit: bits[idx++] });
    }
    rings.push({ r, n, slots });
  });
  return { rings, cap, used, bytes: bytes.length, checksum, payload };
}

function drawCenterLogo(ctx, cx, cy, s, center, centerBg) {
  if (!center) return;
  const isWhiteBg = centerBg === '#ffffff';
  const textFill = isWhiteBg ? '#000000' : '#ffffff';

  // 1. Image object or image element
  const isImage = typeof Image !== 'undefined' && center instanceof Image;
  if (isImage || (typeof center === 'object' && center.img)) {
    const img = isImage ? center : center.img;
    ctx.save();
    ctx.beginPath();
    ctx.arc(cx, cy, 39 * s, 0, Math.PI * 2);
    ctx.clip();
    const targetSize = 64 * s;
    const aspect = (img.width || 1) / (img.height || 1);
    let dw, dh;
    if (aspect >= 1) { dw = targetSize; dh = targetSize / aspect; }
    else { dh = targetSize; dw = targetSize * aspect; }
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(img, cx - dw / 2, cy - dh / 2, dw, dh);
    ctx.restore();
    return;
  }

  // Custom text
  const text = typeof center === 'object' ? (center.text || '') : String(center);
  ctx.fillStyle = textFill;
  ctx.font = 'bold ' + Math.round(19 * s) + 'px system-ui, "Segoe UI", Arial, sans-serif';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(text, cx, cy);
}

function getRuns(bits) {
  const n = bits.length;
  let allOnes = true;
  for (let i = 0; i < n; i++) {
    if (bits[i] !== 1) { allOnes = false; break; }
  }
  if (allOnes) return [{ start: 0, len: n, full: true }];

  let firstZero = 0;
  while (firstZero < n && bits[firstZero] === 1) firstZero++;

  const runs = [];
  let i = 0;
  while (i < n) {
    const idx = (firstZero + i) % n;
    if (bits[idx] === 1) {
      const runStart = idx;
      let len = 0;
      while (i < n && bits[(firstZero + i) % n] === 1) {
        len++;
        i++;
      }
      runs.push({ start: runStart, len });
    } else {
      i++;
    }
  }
  return runs;
}

function renderToCanvas(model, ctx, size, style) {
  const o = Object.assign({ dark: '#000000', light: '#8e8e93', center: 'Pay', centerBg: '#000000' }, style);
  const s = size / 400, cx = size / 2, cy = size / 2;
  const isLonCle = !!(o.style === 'loncle' || o.loncle || o.lonCle || o.connectedArcs || o.merged);
  ctx.clearRect(0, 0, size, size);
  if (o.bg !== 'transparent') {
    ctx.fillStyle = o.bg || '#ffffff';
    ctx.fillRect(0, 0, size, size);
  }

  if (isLonCle) {
    // LonCle Mode: connected sweeping arcs with variable lengths
    model.rings.forEach((rg) => {
      const n = rg.n;
      const slot = (Math.PI * 2) / n;
      const bits = rg.slots.map(sl => (sl.finder || sl.bit === 1) ? 1 : 0);
      const runs = getRuns(bits);
      ctx.strokeStyle = o.dark || '#000000';
      ctx.lineWidth = (o.lineWidth || 7.5) * s;
      ctx.lineCap = 'round';
      runs.forEach(({ start, len, full }) => {
        ctx.beginPath();
        if (full) {
          ctx.arc(cx, cy, rg.r * s, 0, Math.PI * 2);
        } else {
          const a0 = (start / n) * Math.PI * 2 + slot * DASH_OFF;
          const a1 = a0 + (len - 1) * slot + slot * DASH_LEN;
          ctx.arc(cx, cy, rg.r * s, a0, a1);
        }
        ctx.stroke();
      });
    });
  } else {
    // Circle Mode: classic discrete dashed pills
    model.rings.forEach((rg) => {
      const slot = Math.PI * 2 / rg.n;
      rg.slots.forEach((sl, j) => {
        const isBit1 = sl.finder || sl.bit === 1;
        const col = isBit1 ? (o.dark || '#000000') : (o.light || '#8e8e93');
        const a0 = (j / rg.n) * Math.PI * 2 + slot * DASH_OFF;
        const a1 = a0 + slot * DASH_LEN;
        ctx.beginPath();
        ctx.strokeStyle = col;
        ctx.lineWidth = (o.lineWidth || 7.5) * s;
        ctx.lineCap = 'round';
        ctx.arc(cx, cy, rg.r * s, a0, a1);
        ctx.stroke();
      });
    });
  }

  if (o.centerBg !== 'transparent') {
    ctx.beginPath(); ctx.fillStyle = o.centerBg || '#000000';
    ctx.arc(cx, cy, CENTER_R * s, 0, Math.PI * 2); ctx.fill();
  }
  drawCenterLogo(ctx, cx, cy, s, o.center, o.centerBg);
}

function escapeXml(value) {
  return String(value).replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\uD800-\uDFFF\uFFFE\uFFFF]/gu, '\uFFFD')
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;').replace(/'/g, '&apos;');
}

function renderToSVG(model, style) {
  const o = Object.assign({ dark: '#000000', light: '#8e8e93', center: 'Pay', centerBg: '#000000' }, style);
  for (const key of ['dark', 'light', 'bg', 'centerBg', 'lineWidth']) {
    if (o[key]) o[key] = escapeXml(o[key]);
  }
  const cx = 200, cy = 200;
  const isLonCle = !!(o.style === 'loncle' || o.loncle || o.lonCle || o.connectedArcs || o.merged);
  const pol = (r, a) => [cx + r * Math.cos(a), cy + r * Math.sin(a)];
  const safePayload = escapeXml(model && model.payload !== undefined ? model.payload : '');
  const modeLabel = isLonCle ? 'LonCle' : 'Circle';
  const ringCount = model && Array.isArray(model.rings) ? model.rings.length : 0;
  const byteCount = model && typeof model.bytes === 'number' ? model.bytes : 0;
  let h = '<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-label="CircleCode barcode: ' + safePayload + '" viewBox="0 0 400 400">';
  h += '<title>CircleCode Barcode: ' + safePayload + '</title>';
  h += '<desc>Circular barcode in ' + modeLabel + ' mode containing ' + ringCount + ' data rings encoding ' + byteCount + ' bytes of UTF-8 payload.</desc>';
  if (o.bg !== 'transparent') {
    h += '<circle cx="200" cy="200" r="190" fill="' + (o.bg || '#ffffff') + '"/>';
  }
  const w = o.lineWidth || 7.5;

  if (isLonCle) {
    // LonCle Mode: connected sweeping arcs with variable lengths
    model.rings.forEach((rg) => {
      const n = rg.n;
      const slot = (Math.PI * 2) / n;
      const bits = rg.slots.map(sl => (sl.finder || sl.bit === 1) ? 1 : 0);
      const runs = getRuns(bits);
      runs.forEach(({ start, len, full }) => {
        if (full) {
          h += '<circle cx="200" cy="200" r="' + escapeXml(rg.r) + '" stroke="' + (o.dark || '#000000') +
            '" stroke-width="' + w + '" fill="none"/>';
        } else {
          const a0 = (start / n) * Math.PI * 2 + slot * DASH_OFF;
          const a1 = a0 + (len - 1) * slot + slot * DASH_LEN;
          const p0 = pol(rg.r, a0), p1 = pol(rg.r, a1);
          const largeArc = (a1 - a0) > Math.PI ? 1 : 0;
          h += '<path d="M ' + p0[0].toFixed(2) + ' ' + p0[1].toFixed(2) + ' A ' + escapeXml(rg.r) + ' ' + escapeXml(rg.r) +
            ' 0 ' + largeArc + ' 1 ' + p1[0].toFixed(2) + ' ' + p1[1].toFixed(2) + '" stroke="' + (o.dark || '#000000') +
            '" stroke-width="' + w + '" stroke-linecap="round" fill="none"/>';
        }
      });
    });
  } else {
    // Circle Mode: classic discrete dashed pills
    model.rings.forEach((rg) => {
      const slot = Math.PI * 2 / rg.n;
      rg.slots.forEach((sl, j) => {
        const isBit1 = sl.finder || sl.bit === 1;
        const col = isBit1 ? (o.dark || '#000000') : (o.light || '#8e8e93');
        const a0 = (j / rg.n) * Math.PI * 2 + slot * DASH_OFF;
        const a1 = a0 + slot * DASH_LEN;
        const p0 = pol(rg.r, a0), p1 = pol(rg.r, a1);
        h += '<path d="M ' + p0[0].toFixed(2) + ' ' + p0[1].toFixed(2) + ' A ' + escapeXml(rg.r) + ' ' + escapeXml(rg.r) +
          ' 0 0 1 ' + p1[0].toFixed(2) + ' ' + p1[1].toFixed(2) + '" stroke="' + col +
          '" stroke-width="' + w + '" stroke-linecap="round" fill="none"/>';
      });
    });
  }

  const centerBg = o.centerBg || '#000000';
  if (centerBg !== 'transparent') {
    h += '<circle cx="200" cy="200" r="42" fill="' + centerBg + '"/>';
  }
  const textFill = centerBg === '#ffffff' ? '#000000' : '#ffffff';

  const image = o.center && typeof o.center === 'object' ? (o.center.img || o.center) : null;
  const imageSource = image && (o.center.dataUrl || image.currentSrc || image.src);
  if (imageSource) {
    const imageUrl = String(imageSource);
    const protocol = new URL(imageUrl, 'https://circlecode.invalid/').protocol;
    // Image URLs may be relative, HTTP(S), blob, or image data; executable schemes are rejected.
    if (!['http:', 'https:', 'blob:'].includes(protocol) &&
        !(protocol === 'data:' && /^data:image\/(?:png|jpeg|gif|webp|avif|bmp|x-icon|svg\+xml)[;,]/i.test(imageUrl))) {
      throw new Error('Unsupported center image URL');
    }
    const targetSize = 64;
    h += '<defs><clipPath id="centerClip"><circle cx="200" cy="200" r="39"/></clipPath></defs>';
    h += '<image href="' + escapeXml(imageUrl) + '" x="' + (200 - targetSize / 2) + '" y="' + (200 - targetSize / 2) + '" width="' + targetSize + '" height="' + targetSize + '" clip-path="url(#centerClip)" preserveAspectRatio="xMidYMid meet"/>';
  } else {
    const text = o.center && typeof o.center === 'object' ? o.center.text : o.center;
    const safe = escapeXml(text || '');
    h += '<text x="200" y="200" fill="' + textFill + '" font-family="system-ui,Segoe UI,Arial,sans-serif" font-size="19" font-weight="bold" text-anchor="middle" dominant-baseline="central">' + safe + '</text>';
  }
  h += '</svg>';
  return h;
}

// ---- decode (bits level) ----
function modelToBits(model) {
  const flat = [];
  model.rings.forEach(rg => rg.slots.forEach(sl => { if (!sl.finder) flat.push(sl.bit); }));
  return flat;
}
function parseBitsAt(bits, len) {
  if (len < 0 || len > 120 || 16 + len * 8 + 8 > bits.length) return { ok: false, reason: 'bad len' };
  const bytes = [];
  for (let q = 0; q < len; q++) { let b = 0; for (let i = 0; i < 8; i++) b = (b << 1) | bits[16 + q * 8 + i]; bytes.push(b); }
  let chk = 0; for (let i = 0; i < 8; i++) chk = (chk << 1) | bits[16 + len * 8 + i];
  let sum = 0; bytes.forEach(b => sum = (sum + b) & 255);
  if (sum !== chk) return { ok: false, reason: 'checksum', needFix: true, len, bytes, chk, sum };
  let text = '';
  try { text = new TextDecoder('utf-8', { fatal: true }).decode(new Uint8Array(bytes)); }
  catch (e) { return { ok: false, reason: 'utf8' }; }
  if (/[\x00-\x08\x0B\x0C\x0E-\x1F\x7F]/.test(text)) return { ok: false, reason: 'implausible text' };
  return { ok: true, text, len, chk };
}
function parseBits(bits) {
  return parsePayloadBits(bits);
}
function parsePayloadBits(bits) {
  if (bits.length < 24) return { ok: false, reason: 'too few bits' };
  let len = 0; for (let i = 0; i < 16; i++) len = (len << 1) | bits[i];
  if (len < 0 || len > 120 || 16 + len * 8 + 8 > bits.length) return { ok: false, reason: 'bad header len=' + len };
  return parseBitsAt(bits, len);
}
function repairLens(header16, capBits) {
  const out = [], seen = {};
  const max = Math.min(120, Math.floor((capBits - 24) / 8));
  const push = L => { if (L >= 1 && L <= max && !seen[L]) { seen[L] = 1; out.push(L); } };
  let base = 0; for (let i = 0; i < 16; i++) base = (base << 1) | header16[i];
  push(base);
  for (let f = 0; f < 16; f++) {
    const h = header16.slice(); h[f] ^= 1;
    let L = 0; for (let i = 0; i < 16; i++) L = (L << 1) | h[i];
    push(L);
  }
  return out;
}
function correctBitFlips(bits, conf, len, aggressive) {
  const end = 16 + len * 8 + 8, order = [];
  for (let i = 16; i < end && i < bits.length; i++) order.push(i);
  order.sort((a, b) => conf[a] - conf[b]);
  const weak = order.filter(i => conf[i] < 30);
  for (const i of weak.slice(0, 8)) {
    const t = bits.slice(); t[i] ^= 1;
    const r = parseBitsAt(t, len);
    if (r.ok) return Object.assign({}, r, { fixed: 1 });
  }
  if (aggressive) {
    const pool = weak.slice(0, 7);
    for (let a = 0; a < pool.length; a++) for (let b = a + 1; b < pool.length; b++) {
      const t = bits.slice(); t[pool[a]] ^= 1; t[pool[b]] ^= 1;
      const r = parseBitsAt(t, len);
      if (r.ok) return Object.assign({}, r, { fixed: 2 });
    }
    const pool3 = weak.slice(0, 6);
    for (let a = 0; a < pool3.length; a++) for (let b = a + 1; b < pool3.length; b++) for (let c = b + 1; c < pool3.length; c++) {
      const t = bits.slice(); t[pool3[a]] ^= 1; t[pool3[b]] ^= 1; t[pool3[c]] ^= 1;
      const r = parseBitsAt(t, len);
      if (r.ok) return Object.assign({}, r, { fixed: 3 });
    }
  }
  return null;
}
// full bit-level decode: checksum fix + header repair (gate repair to aligned patterns)
function finishBits(bits, conf, aggressive, gate) {
  let p = parsePayloadBits(bits), fixed = 0;
  if (!p.ok && p.reason === 'checksum') {
    const c = correctBitFlips(bits, conf, p.len, aggressive);
    if (c) { p = c; fixed = c.fixed; }
  }
  if (!p.ok && p.reason.indexOf('bad header') === 0 && gate && gate.fMean < 70 && gate.minSep > 35) {
    const cands = repairLens(bits.slice(0, 16), bits.length);
    for (const L of cands) {
      const q = parseBitsAt(bits, L);
      if (q.ok) { p = q; fixed = 1; break; }
      if (q.needFix) {
        const c = correctBitFlips(bits, conf, L, aggressive);
        if (c) { p = c; fixed = 1 + c.fixed; break; }
      }
    }
  }
  return { p, fixed };
}
// reorder per-ring luminance arrays sampled in mirrored order (jp ascending,
// finder excluded) back into original bitstream order; needs rotation from
// mirrored-finder alignment (see scanner app)
function orderMirroredBits(ringsLums, ringThr) {
  const bits = [], conf = [];
  ringsLums.forEach((lums, ri) => {
    const thr = ringThr[ri];
    for (let k = lums.length - 1; k >= 0; k--) {
      bits.push(lums[k] < thr ? 1 : 0); conf.push(Math.abs(lums[k] - thr));
    }
  });
  return { bits, conf };
}
function otsuThreshold(vals) {
  const hist = new Array(256).fill(0);
  for (const v of vals) hist[Math.max(0, Math.min(255, Math.round(v)))]++;
  const total = vals.length; let sum = 0;
  for (let i = 0; i < 256; i++) sum += i * hist[i];
  let sumB = 0, wB = 0, best = -1, thr = 128;
  for (let t = 0; t < 256; t++) {
    wB += hist[t]; if (wB === 0) continue;
    const wF = total - wB; if (wF === 0) break;
    sumB += t * hist[t];
    const mB = sumB / wB, mF = (sum - sumB) / wF;
    const between = wB * wF * (mB - mF) * (mB - mF);
    if (between > best) { best = between; thr = t; }
  }
  let s0 = 0, n0 = 0, s1 = 0, n1 = 0;
  for (const v of vals) { if (v <= thr) { s0 += v; n0++; } else { s1 += v; n1++; } }
  if (!n0 || !n1) return { thr: thr + 0.5, sep: 0 };
  return { thr: (s0 / n0 + s1 / n1) / 2, sep: Math.abs(s1 / n1 - s0 / n0) };
}
function kmeansThreshold(vals) {
  const lo = Math.min.apply(null, vals), hi = Math.max.apply(null, vals);
  if (hi - lo < 8) return { thr: (lo + hi) / 2, sep: hi - lo };
  let c0 = lo, c1 = hi;
  for (let it = 0; it < 12; it++) {
    let s0 = 0, n0 = 0, s1 = 0, n1 = 0;
    for (const v of vals) { if (Math.abs(v - c0) < Math.abs(v - c1)) { s0 += v; n0++; } else { s1 += v; n1++; } }
    if (!n0 || !n1) break;
    const nc0 = s0 / n0, nc1 = s1 / n1;
    if (Math.abs(nc0 - c0) < 0.5 && Math.abs(nc1 - c1) < 0.5) { c0 = nc0; c1 = nc1; break; }
    c0 = nc0; c1 = nc1;
  }
  return { thr: (c0 + c1) / 2, sep: Math.abs(c1 - c0), dark: Math.min(c0, c1) };
}

const CircleCode = {
  VERSION, DISC_R, R_START, R_END, CENTER_R, DASH_OFF, DASH_LEN,
  xmur3, mulberry32, rngFrom, radii, slotCount,
  buildModel, renderToCanvas, renderToSVG,
  modelToBits, parseBits, parsePayloadBits, parseBitsAt, repairLens,
  correctBitFlips, finishBits, orderMirroredBits,
  otsuThreshold, kmeansThreshold
};

if (typeof window !== 'undefined') window.CircleCode = CircleCode;

  return {
    VERSION: VERSION,
    DISC_R: DISC_R,
    R_START: R_START,
    R_END: R_END,
    CENTER_R: CENTER_R,
    DASH_OFF: DASH_OFF,
    DASH_LEN: DASH_LEN,
    xmur3: xmur3,
    mulberry32: mulberry32,
    rngFrom: rngFrom,
    radii: radii,
    slotCount: slotCount,
    buildModel: buildModel,
    getRuns: getRuns,
    renderToCanvas: renderToCanvas,
    renderToSVG: renderToSVG,
    modelToBits: modelToBits,
    parseBits: parseBits,
    parsePayloadBits: parsePayloadBits,
    parseBitsAt: parseBitsAt,
    repairLens: repairLens,
    correctBitFlips: correctBitFlips,
    finishBits: finishBits,
    orderMirroredBits: orderMirroredBits,
    otsuThreshold: otsuThreshold,
    kmeansThreshold: kmeansThreshold
  };
})();
