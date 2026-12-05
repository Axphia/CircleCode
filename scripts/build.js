import fs from 'fs';
import path from 'path';
import vm from 'vm';
import { fileURLToPath } from 'url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const distDir = path.resolve(root, 'dist');

if (!fs.existsSync(distDir)) {
  fs.mkdirSync(distDir, { recursive: true });
}

const REGEX_PREV_KEYWORDS = new Set([
  'return', 'throw', 'case', 'in', 'instanceof', 'typeof',
  'void', 'delete', 'new', 'else', 'do', 'yield', 'await'
]);

const REGEX_PREV_PUNCT = new Set([
  '(', '[', '{', ',', ';', ':', '=', '!', '&', '|', '?', '~', '^', '+', '-', '*', '%', '<', '>'
]);

/**
 * Strip JS comments (`//` and `/* ... *\/`) without corrupting strings,
 * template literals, or regex literals.
 */
function stripCommentsSafely(code) {
  let out = '';
  const len = code.length;
  let i = 0;
  let lastSig = '';
  let lastWord = '';

  const canStartRegex = () => {
    if (!lastSig) return true;
    if (REGEX_PREV_PUNCT.has(lastSig)) return true;
    if (lastSig === 'word' && REGEX_PREV_KEYWORDS.has(lastWord)) return true;
    return false;
  };

  while (i < len) {
    const ch = code[i];

    // Single or double quoted string
    if (ch === "'" || ch === '"') {
      const quote = ch;
      out += ch;
      i++;
      while (i < len) {
        const c = code[i];
        out += c;
        i++;
        if (c === '\\' && i < len) {
          out += code[i++];
        } else if (c === quote) {
          break;
        }
      }
      lastSig = 'str';
      lastWord = '';
      continue;
    }

    // Template literal
    if (ch === '`') {
      out += ch;
      i++;
      let tplDepth = 0;
      while (i < len) {
        const c = code[i];
        if (c === '\\' && i + 1 < len) {
          out += c + code[i + 1];
          i += 2;
          continue;
        }
        if (c === '$' && code[i + 1] === '{') {
          out += '${';
          i += 2;
          tplDepth++;
          continue;
        }
        if (tplDepth > 0) {
          if (c === '{') tplDepth++;
          else if (c === '}') tplDepth--;
          out += c;
          i++;
          continue;
        }
        out += c;
        i++;
        if (c === '`') break;
      }
      lastSig = 'tpl';
      lastWord = '';
      continue;
    }

    // Comments or regex literal
    if (ch === '/') {
      const next = code[i + 1];
      if (next === '/') {
        i += 2;
        while (i < len && code[i] !== '\n') i++;
        continue;
      }
      if (next === '*') {
        i += 2;
        while (i < len && !(code[i] === '*' && code[i + 1] === '/')) i++;
        i += 2;
        out += ' ';
        continue;
      }
      if (canStartRegex()) {
        out += ch;
        i++;
        let inClass = false;
        while (i < len) {
          const c = code[i];
          out += c;
          i++;
          if (c === '\\' && i < len) {
            out += code[i++];
          } else if (c === '[' && !inClass) {
            inClass = true;
          } else if (c === ']' && inClass) {
            inClass = false;
          } else if (c === '/' && !inClass) {
            break;
          } else if (c === '\n') {
            break;
          }
        }
        while (i < len && /[a-z]/i.test(code[i])) {
          out += code[i++];
        }
        lastSig = 'regex';
        lastWord = '';
        continue;
      }
    }

    // Identifiers / keywords
    if (/[a-zA-Z_$]/.test(ch)) {
      let word = ch;
      i++;
      while (i < len && /[a-zA-Z0-9_$]/.test(code[i])) {
        word += code[i++];
      }
      out += word;
      lastSig = 'word';
      lastWord = word;
      continue;
    }

    // Numbers
    if (/[0-9]/.test(ch)) {
      let num = ch;
      i++;
      while (i < len && /[0-9a-fA-FxXoObBn._]/.test(code[i])) {
        num += code[i++];
      }
      out += num;
      lastSig = 'num';
      lastWord = '';
      continue;
    }

    if (!/\s/.test(ch)) {
      lastSig = ch;
      lastWord = '';
    }
    out += ch;
    i++;
  }

  return out;
}

/**
 * Strip top-level ESM `export` keywords and `export default ...;` statements.
 */
function stripEsmExports(source) {
  return source
    .replace(/\r\n/g, '\n')
    .replace(/^export\s+default\s+[^;\n]+;\s*$/gm, '')
    .replace(/^export\s+(?=(?:const|let|var|function|async\s+function|class)\b)/gm, '');
}

function wrapUmd(version, body) {
  return `/**
 * CircleCode v${version} — Universal Module Definition (UMD)
 * https://circlecode.js.org
 * (c) 2026 Axphia Project. MIT License.
 */
(function (root, factory) {
  var exports = factory();
  if (typeof define === 'function' && define.amd) {
    define([], function () { return exports; });
  } else if (typeof module === 'object' && module.exports) {
    module.exports = exports;
  }
  if (typeof root !== 'undefined' && root) {
    root.CircleCode = exports;
    root.CircleScanner = exports.CircleScanner;
  }
}(typeof globalThis !== 'undefined' ? globalThis : (typeof window !== 'undefined' ? window : (typeof self !== 'undefined' ? self : this)), function () {
  'use strict';

${body}
}));
`;
}

function wrapCjs(version, label, body) {
  return `/**
 * CircleCode ${label} v${version} — CommonJS
 * https://circlecode.js.org
 * (c) 2026 Axphia Project. MIT License.
 */
'use strict';

module.exports = (function () {
${body}
})();
`;
}

function validateJs(code, filename) {
  new vm.Script(code, { filename });
}

console.log('Building CircleCode bundles...');

const pkg = JSON.parse(fs.readFileSync(path.resolve(root, 'package.json'), 'utf8'));
const encoderCode = stripEsmExports(fs.readFileSync(path.resolve(root, 'circle-code.js'), 'utf8'));
const scannerCode = stripEsmExports(fs.readFileSync(path.resolve(root, 'circle-scanner.js'), 'utf8'));

const ENCODER_EXPORTS = [
  'VERSION', 'DISC_R', 'R_START', 'R_END', 'CENTER_R', 'DASH_OFF', 'DASH_LEN',
  'xmur3', 'mulberry32', 'rngFrom', 'radii', 'slotCount',
  'buildModel', 'getRuns', 'renderToCanvas', 'renderToSVG',
  'modelToBits', 'parseBits', 'parsePayloadBits', 'parseBitsAt', 'repairLens',
  'correctBitFlips', 'finishBits', 'orderMirroredBits',
  'otsuThreshold', 'kmeansThreshold'
];

const SCANNER_EXPORTS = [
  'VERSION', 'DISC_R', 'R_START', 'R_END', 'CENTER_R',
  'radii', 'slotCount',
  'fastCos', 'fastSin',
  'toGrayscale', 'sample', 'sampleRadialMin', 'median3', 'otsuThr', 'kmeans2',
  'parseBitsAt', 'parseBits', 'repairLens', 'correctBits',
  'finderScore', 'mirrorFinderScore', 'tryConfig', 'tryConfigMirrored',
  'findCenterAndScale', 'estimateDisc', 'scanImageData', 'scanCanvas', 'scanImage',
  'CircleScanner'
];

const formatReturnObj = (names) =>
  '  return {\n' + names.map(n => `    ${n}: ${n}`).join(',\n') + '\n  };';

const encoderModuleBody = `${encoderCode}\n${formatReturnObj(ENCODER_EXPORTS)}`;
const scannerModuleBody = `${scannerCode}\n${formatReturnObj(SCANNER_EXPORTS)}`;

const umdBody = `  // --- Encoder ---
  var encoderExports = (function () {
${encoderModuleBody}
  })();

  // --- Scanner ---
  var scannerExports = (function () {
${scannerModuleBody}
  })();

  return Object.assign({}, encoderExports, scannerExports);`;

const umdBundle = wrapUmd(pkg.version, umdBody);
validateJs(umdBundle, 'dist/circlecode.umd.js');

fs.writeFileSync(path.resolve(distDir, 'circlecode.umd.js'), umdBundle, 'utf8');
console.log('✓ Created dist/circlecode.umd.js (' + (Buffer.byteLength(umdBundle) / 1024).toFixed(1) + ' KB)');

fs.writeFileSync(path.resolve(root, 'index.cjs'), umdBundle, 'utf8');
console.log('✓ Created index.cjs (' + (Buffer.byteLength(umdBundle) / 1024).toFixed(1) + ' KB)');

const encoderCjs = wrapCjs(pkg.version, 'Encoder', encoderModuleBody);
validateJs(encoderCjs, 'dist/encoder.cjs');
fs.writeFileSync(path.resolve(distDir, 'encoder.cjs'), encoderCjs, 'utf8');
console.log('✓ Created dist/encoder.cjs (' + (Buffer.byteLength(encoderCjs) / 1024).toFixed(1) + ' KB)');

const scannerCjs = wrapCjs(pkg.version, 'Scanner', scannerModuleBody);
validateJs(scannerCjs, 'dist/scanner.cjs');
fs.writeFileSync(path.resolve(distDir, 'scanner.cjs'), scannerCjs, 'utf8');
console.log('✓ Created dist/scanner.cjs (' + (Buffer.byteLength(scannerCjs) / 1024).toFixed(1) + ' KB)');

const minified = stripCommentsSafely(umdBundle)
  .split('\n')
  .map(line => line.trim())
  .filter(line => line.length > 0)
  .join('\n');
validateJs(minified, 'dist/circlecode.min.js');

fs.writeFileSync(path.resolve(distDir, 'circlecode.min.js'), minified, 'utf8');
console.log('✓ Created dist/circlecode.min.js (' + (Buffer.byteLength(minified) / 1024).toFixed(1) + ' KB)');
console.log('Build completed successfully!');
