import assert from 'assert';
import { createRequire } from 'module';
import {
  VERSION,
  buildModel,
  getRuns,
  renderToSVG,
  radii,
  slotCount,
  findCenterAndScale,
  scanImageData
} from '../index.js';
import { renderSyntheticCode } from './helpers.js';

console.log('--- Running CircleCode Package Test Suite ---');
console.log('Version:', VERSION);

// 1. Test radii and slotCount
const r5 = radii(5);
assert.strictEqual(r5.length, 5);
assert.strictEqual(r5[0], 55);
assert.strictEqual(r5[4], 157);
console.log('✓ radii() works');

// 2. Test getRuns (contiguous arc grouping with circular wrap-around)
const runs1 = getRuns([1, 1, 0, 1, 1, 1, 1]);
assert.strictEqual(runs1.length, 1);
assert.strictEqual(runs1[0].start, 3);
assert.strictEqual(runs1[0].len, 6);
const runs2 = getRuns([1, 0, 1, 1, 0]);
assert.strictEqual(runs2.length, 2);
assert.strictEqual(runs2[0].start, 2);
assert.strictEqual(runs2[0].len, 2);
console.log('✓ getRuns() works with wrap-around');

// 3. Test Model Generation
const shortText = 'A';
const mShort = buildModel(shortText, { rings: 5, density: 0.35 });
assert.strictEqual(mShort.bytes, 1);
assert.strictEqual(mShort.payload, 'A');
console.log('✓ buildModel(shortText) works');

const standardText = 'Table-24';
const mStd = buildModel(standardText, { rings: 5, density: 0.35 });
assert.strictEqual(mStd.bytes, 8);
console.log('✓ buildModel(standardText) works');

const longText = 'user-12345vvsvssdvdsvsvsdvvsvsvssdvsd';
const mLong = buildModel(longText, { rings: 9, density: 0.35 });
assert.strictEqual(mLong.bytes, 37);
console.log('✓ buildModel(longText) works');

const defaultModel = buildModel('A'.repeat(19));
assert.strictEqual(defaultModel.rings.length, 5);
assert.strictEqual(defaultModel.cap, 179);
assert.throws(() => buildModel('A'.repeat(20)), /Payload too long/);
assert.strictEqual(buildModel('ก'.repeat(6)).bytes, 18);
assert.throws(() => buildModel('ก'.repeat(7)), /Payload too long/);
assert.doesNotThrow(() => buildModel('https://circlecode.js.org', { rings: 7, density: 0.35 }));
console.log('✓ Default ring count and UTF-8 capacity match the documented limits');

// 4. Test SVG Rendering (Circle and LonCle Modes)
const svgCircle = renderToSVG(mStd, { style: 'circle', dark: '#000', light: '#8e8e93', center: 'Test Table' });
assert.ok(svgCircle.startsWith('<svg'));
assert.ok(svgCircle.includes('Test Table'));
console.log('✓ renderToSVG({ style: "circle" }) works');

const svgLonCle = renderToSVG(mStd, { style: 'loncle', dark: '#000', center: 'Pay' });
assert.ok(svgLonCle.startsWith('<svg'));
assert.ok(svgLonCle.includes('stroke-linecap="round"'));
console.log('✓ renderToSVG({ style: "loncle" }) works');

const injectedAttribute = '\"><script>alert(1)</script><path onload="alert(1)';
for (const style of ['circle', 'loncle']) {
  for (const key of ['dark', 'light', 'bg', 'centerBg', 'lineWidth', 'center']) {
    const svg = renderToSVG(mStd, { style, [key]: injectedAttribute });
    assert.ok(!svg.includes('<script>'), `${style}: ${key} must not inject elements`);
    assert.ok(!svg.includes(' onload="'), `${style}: ${key} must not inject attributes`);
  }
}
for (const url of ['javascript:alert(1)', 'java\nscript:alert(1)', 'data:text/html,<script>alert(1)</script>', 'file:///secret']) {
  assert.throws(() => renderToSVG(mStd, { center: { dataUrl: url } }), /Unsupported center image URL/);
}
for (const url of ['logo.png', 'https://example.com/logo.png', 'blob:https://example.com/id', 'data:image/png;base64,AA==', 'data:image/svg+xml,%3Csvg%2F%3E']) {
  assert.ok(renderToSVG(mStd, { center: { dataUrl: url } }).includes('<image href="'));
}
const imageSvg = renderToSVG(mStd, { center: { dataUrl: 'https://example.com/logo.png?x=" onload="alert(1)&y=2' } });
assert.ok(imageSvg.includes('x=&quot; onload=&quot;alert(1)&amp;y=2'));
assert.ok(!imageSvg.includes(' onload="'));
assert.ok(renderToSVG(mStd, { center: 'Pay' }).includes('>Pay</text>'));
assert.ok(!renderToSVG(mStd, { center: 'Pay' }).includes('transform="translate(177'));
for (const center of ['apple', 'appclip']) {
  const svg = renderToSVG(mStd, { center });
  assert.ok(svg.includes('>' + center + '</text>'));
  assert.ok(!svg.includes('<path transform='));
  assert.ok(!svg.includes('<rect '));
}
assert.ok(renderToSVG(mStd, { center: { text: 'apple<&' } }).includes('>apple&lt;&amp;</text>'));
assert.ok(renderToSVG(mStd, { center: { img: { src: 'https://example.com/logo.png' } } }).includes('<image href="https://example.com/logo.png"'));
assert.ok(renderToSVG(mStd, { center: { src: 'https://example.com/logo.png', currentSrc: 'https://example.com/logo@2x.png' } }).includes('<image href="https://example.com/logo@2x.png"'));
assert.throws(() => renderToSVG(mStd, { center: { img: { src: 'javascript:alert(1)' } } }), /Unsupported center image URL/);
const unicodeSvg = renderToSVG(mStd, { center: 'ก😀\u0000\ud800\ufffe\uffff' });
assert.ok(unicodeSvg.includes('>ก😀\ufffd\ufffd\ufffd\ufffd</text>'));
console.log('✓ SVG escaping, image URL validation, and logo presets work');

// 5. Test Synthetic Image Scan Roundtrip (Circle & LonCle Modes)
console.log('Testing full scanImageData roundtrips for Circle & LonCle...');

// Test roundtrip: Circle mode
const imgCircle = renderSyntheticCode(mStd, 400, 400, 0.5, 'circle');
const resCircle = scanImageData(imgCircle);
assert.strictEqual(resCircle.ok, true);
assert.strictEqual(resCircle.text, standardText);
console.log('✓ Decoded Circle mode payload ("' + resCircle.text + '")');

// Test roundtrip: LonCle mode
const imgLonCle = renderSyntheticCode(mStd, 400, 400, 0.7, 'loncle');
const resLonCle = scanImageData(imgLonCle);
assert.strictEqual(resLonCle.ok, true);
assert.strictEqual(resLonCle.text, standardText);
console.log('✓ Decoded LonCle mode payload ("' + resLonCle.text + '")');

// Test roundtrip: long payload (9 rings, 800px)
const imgLong = renderSyntheticCode(mLong, 800, 800, 1.2, 'loncle');
const resLong = scanImageData(imgLong);
assert.strictEqual(resLong.ok, true);
assert.strictEqual(resLong.text, longText);
console.log('✓ Decoded long payload ("' + resLong.text + '")');

// 6. Test CommonJS (index.cjs) require() exports and roundtrip
const require = createRequire(import.meta.url);
const cjs = require('../index.cjs');
const expectedCjsFunctions = [
  'buildModel',
  'getRuns',
  'renderToCanvas',
  'renderToSVG',
  'radii',
  'slotCount',
  'parsePayloadBits',
  'toGrayscale',
  'findCenterAndScale',
  'scanImageData',
  'scanCanvas',
  'scanImage',
  'CircleScanner'
];
for (const sym of expectedCjsFunctions) {
  assert.strictEqual(typeof cjs[sym], 'function', `index.cjs should export ${sym} as function`);
}
assert.strictEqual(cjs.VERSION, VERSION, 'index.cjs VERSION should match index.js VERSION');
const cjsModel = cjs.buildModel('CJS-Test', { rings: 5, density: 0.35 });
const cjsSvg = cjs.renderToSVG(cjsModel, { style: 'loncle' });
assert.ok(cjsSvg.startsWith('<svg '), 'index.cjs renderToSVG should produce valid SVG');
const cjsImg = renderSyntheticCode(cjsModel, 400, 400, 0.6, 'loncle');
const cjsScan = cjs.scanImageData(cjsImg);
assert.strictEqual(cjsScan.ok, true);
assert.strictEqual(cjsScan.text, 'CJS-Test');
console.log('✓ index.cjs require() exports and roundtrip work');

console.log('🎉 All Circle, LonCle, and CommonJS test cases passed cleanly!');
