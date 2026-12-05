/**
 * CircleCode Encoder — TypeScript definitions (v1.1.8)
 */
export type {
  ModelOptions,
  Slot,
  Ring,
  CircleCodeModel,
  RenderOptions,
  ArcRun,
  ScanResult
} from '../index.js';

export {
  VERSION,
  DISC_R,
  R_START,
  R_END,
  CENTER_R,
  DASH_OFF,
  DASH_LEN,
  xmur3,
  mulberry32,
  rngFrom,
  radii,
  slotCount,
  buildModel,
  getRuns,
  renderToCanvas,
  renderToSVG,
  modelToBits,
  parseBitsAt,
  parseBits,
  parsePayloadBits,
  repairLens,
  correctBitFlips,
  finishBits,
  orderMirroredBits,
  otsuThreshold,
  kmeansThreshold
} from '../index.js';

import type {
  VERSION,
  DISC_R,
  R_START,
  R_END,
  CENTER_R,
  DASH_OFF,
  DASH_LEN,
  xmur3,
  mulberry32,
  rngFrom,
  radii,
  slotCount,
  buildModel,
  getRuns,
  renderToCanvas,
  renderToSVG,
  modelToBits,
  parseBitsAt,
  parseBits,
  parsePayloadBits,
  repairLens,
  correctBitFlips,
  finishBits,
  orderMirroredBits,
  otsuThreshold,
  kmeansThreshold
} from '../index.js';

declare const CircleCode: {
  VERSION: typeof VERSION;
  DISC_R: typeof DISC_R;
  R_START: typeof R_START;
  R_END: typeof R_END;
  CENTER_R: typeof CENTER_R;
  DASH_OFF: typeof DASH_OFF;
  DASH_LEN: typeof DASH_LEN;
  xmur3: typeof xmur3;
  mulberry32: typeof mulberry32;
  rngFrom: typeof rngFrom;
  radii: typeof radii;
  slotCount: typeof slotCount;
  buildModel: typeof buildModel;
  getRuns: typeof getRuns;
  renderToCanvas: typeof renderToCanvas;
  renderToSVG: typeof renderToSVG;
  modelToBits: typeof modelToBits;
  parseBits: typeof parseBits;
  parsePayloadBits: typeof parsePayloadBits;
  parseBitsAt: typeof parseBitsAt;
  repairLens: typeof repairLens;
  correctBitFlips: typeof correctBitFlips;
  finishBits: typeof finishBits;
  orderMirroredBits: typeof orderMirroredBits;
  otsuThreshold: typeof otsuThreshold;
  kmeansThreshold: typeof kmeansThreshold;
};

export default CircleCode;
