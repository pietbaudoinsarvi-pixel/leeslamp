// Verifies the compiled Rust WebAssembly core (wasm/leeslamp_core.wasm) via wasm-core.js.
import assert from 'node:assert/strict';
import {
    isWasmActive,
    buildPatternWasm,
    hashStringWasm,
    normalizeIdentityWasm,
    normalizeNameWasm,
    groupDedupeWireWasm,
    normalizeCategoryWasm,
    matchAutocatWireWasm,
    truncateWasm,
    plainSnippetWasm,
} from '../wasm-core.js';

assert.equal(isWasmActive(), true, 'Rust WASM core must load and activate');

// 1. All 12 Nalicht geometric patterns build non-empty finite zero-copy buffers in WASM linear memory
const expectedMinSegs = [800, 700, 400, 150, 180, 100, 40, 200, 160, 300, 600, 1000];
for (let idx = 0; idx < 12; idx++) {
    const res = buildPatternWasm(idx, 1.35, 0.25, 0.92, 1.0);
    assert.ok(res, `pattern ${idx} returned null`);
    assert.ok(res.segCount >= expectedMinSegs[idx], `pattern ${idx} segCount ${res.segCount} < ${expectedMinSegs[idx]}`);
    assert.ok(res.segBuf instanceof Float32Array);
    assert.ok(res.cirBuf instanceof Float32Array);
    for (let i = 0; i < res.segCount * 5; i++) {
        assert.ok(Number.isFinite(res.segBuf[i]), `non-finite seg float in pattern ${idx}`);
    }
    for (let i = 0; i < res.cirCount * 4; i++) {
        assert.ok(Number.isFinite(res.cirBuf[i]), `non-finite cir float in pattern ${idx}`);
    }
}

// 2. Deterministic FNV-1a hashing
const h1 = hashStringWasm('Testboek\0Piet');
const h2 = hashStringWasm('Testboek\0Piet');
const h3 = hashStringWasm('Ander Boek\0Piet');
assert.equal(h1, h2);
assert.notEqual(h1, h3);

// 3. Dedupe identity & Union-Find grouping in Rust
assert.equal(normalizeIdentityWasm('  Café   Één  '), 'cafe een');
assert.equal(normalizeNameWasm('Mijn Boek.epub'), 'mijn boek');
const dedupeOut = groupDedupeWireWasm([
    '0\t0\t12000\tpdf\tboek.pdf\tDe Zee\tPiet\t1\t2\t100\ta',
    '1\t0\t9000\tepub\tboek.epub\tDe Zee\tPiet\t1\t0\t50\tb',
].join('\n'));
assert.equal(dedupeOut, '1\t0');

// 4. Autocat normalization & bilingual keyword matching in Rust
assert.equal(normalizeCategoryWasm('  poëzie... '), 'Poëzie');
assert.equal(matchAutocatWireWasm('Sales\nSales\nMarketing & branding\tSales & overtuigen'), 'Sales & overtuigen');
assert.equal(matchAutocatWireWasm('FIC000000\nFIC000000\nFictie'), '');

// 5. Lookup truncation & HTML entity stripping in Rust
assert.equal(truncateWasm('een twee drie vier vijf', 12), 'een twee…');
assert.equal(plainSnippetWasm('<span>A &amp; B &#60;script&#62;ok</span>'), 'A & B ok');

console.log('PASS: Rust/WASM core (12 Nalicht patterns, FNV-1a hash, dedupe, autocat, lookup).');
