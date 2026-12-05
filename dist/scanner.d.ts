/**
 * CircleCode Scanner — TypeScript definitions (v1.1.8)
 */
export type {
  ScanOptions,
  ScanResult,
  FrameTelemetry,
  WasmScannerEngine,
  CircleScannerOptions
} from '../index.js';

export {
  VERSION,
  DISC_R,
  R_START,
  R_END,
  CENTER_R,
  radii,
  slotCount,
  fastCos,
  fastSin,
  toGrayscale,
  sample,
  sampleRadialMin,
  median3,
  otsuThr,
  kmeans2,
  parseBitsAt,
  parseBits,
  correctBits,
  repairLens,
  finderScore,
  mirrorFinderScore,
  tryConfig,
  tryConfigMirrored,
  findCenterAndScale,
  estimateDisc,
  scanImageData,
  scanCanvas,
  scanImage,
  CircleScanner
} from '../index.js';
