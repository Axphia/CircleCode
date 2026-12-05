import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import assert from 'assert';
import { buildModel } from '../index.js';
import { renderSyntheticCode } from './helpers.js';
import init, { scan_frame_wasm } from '../wasm/circlecode_core.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const wasmPath = path.resolve(__dirname, '../wasm/circlecode_core_bg.wasm');

console.log('--- Testing Full Rust WebAssembly Decoder ---');
console.log('Loading WASM binary from:', wasmPath);

const wasmBytes = fs.readFileSync(wasmPath);
console.log('WASM Binary Size:', (wasmBytes.length / 1024).toFixed(1), 'KB');

await init({ module_or_path: wasmBytes });
console.log('✓ WebAssembly module instantiated successfully!');

// 1. Test standard payload
const expectedText = 'Table-24';
const model = buildModel(expectedText, { rings: 5, density: 0.35 });
const img = renderSyntheticCode(model, 400, 400, 0.4, 'circle', Uint8Array);

console.log('Running WASM scan on synthetic code ("' + expectedText + '")...');
const t0 = performance.now();
const res = scan_frame_wasm(img.data, img.width, img.height, true);
const t1 = performance.now();

console.log('WASM Execution time:', (t1 - t0).toFixed(2), 'ms');
console.log('WASM Decoded Result:', res);

assert.strictEqual(res.ok, true, 'WASM scanner should succeed');
assert.strictEqual(res.text, expectedText, 'WASM decoded text should match exactly');
console.log('✓ Successfully decoded text: "' + res.text + '"');

// 2. Test long payload
const longText = 'user-12345vvsvssdvdsvsvsdvvsvsvssdvsd';
const mLong = buildModel(longText, { rings: 9, density: 0.35 });
const imgLong = renderSyntheticCode(mLong, 800, 800, 1.1, 'circle', Uint8Array);

console.log('Running WASM scan on long payload ("' + longText + '")...');
const t2 = performance.now();
const resLong = scan_frame_wasm(imgLong.data, imgLong.width, imgLong.height, true);
const t3 = performance.now();

console.log('WASM Execution time (800x800):', (t3 - t2).toFixed(2), 'ms');
console.log('WASM Decoded Long Result:', resLong);

assert.strictEqual(resLong.ok, true, 'WASM scanner should succeed on long payload');
assert.strictEqual(resLong.text, longText, 'WASM decoded text should match long payload');
console.log('✓ Successfully decoded long text: "' + resLong.text + '"');

console.log('🎉 Full Rust WebAssembly Scanner is 100% verified and operational!');
