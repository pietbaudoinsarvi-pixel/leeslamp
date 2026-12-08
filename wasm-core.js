// Zero-copy WebAssembly bridge for rust/leeslamp-core (wasm/leeslamp_core.wasm).
// Works in both browsers (fetch + streaming/ArrayBuffer) and Node.js (fs.readFileSync).

const MAX_SEGS = 9000;
const MAX_CIRS = 2400;
const encoder = new TextEncoder();
const decoder = new TextDecoder();

let core = null;
let cachedBuffer = null;
let cachedSegView = null;
let cachedCirView = null;
let segPtr = 0;
let cirPtr = 0;

async function loadWasm() {
    try {
        const wasmUrl = new URL('./wasm/leeslamp_core.wasm', import.meta.url);
        let instance;
        if (typeof process !== 'undefined' && process.versions?.node) {
            const { readFileSync } = await import('node:fs');
            const bytes = readFileSync(wasmUrl);
            const result = await WebAssembly.instantiate(bytes);
            instance = result.instance;
        } else {
            const response = await fetch(wasmUrl);
            if (!response.ok) return null;
            const ct = response.headers.get('content-type') || '';
            if (typeof WebAssembly.instantiateStreaming === 'function' && ct.includes('application/wasm')) {
                const result = await WebAssembly.instantiateStreaming(response);
                instance = result.instance;
            } else {
                const bytes = await response.arrayBuffer();
                const result = await WebAssembly.instantiate(bytes);
                instance = result.instance;
            }
        }
        const exports = instance.exports;
        if (typeof exports.wasm_version !== 'function' || exports.wasm_version() !== 1) return null;
        segPtr = exports.nalicht_seg_buf_ptr();
        cirPtr = exports.nalicht_cir_buf_ptr();
        return exports;
    } catch {
        return null;
    }
}

core = await loadWasm();

function ensureViews() {
    const buf = core.memory.buffer;
    if (buf !== cachedBuffer) {
        cachedBuffer = buf;
        cachedSegView = new Float32Array(buf, segPtr, MAX_SEGS * 5);
        cachedCirView = new Float32Array(buf, cirPtr, MAX_CIRS * 4);
    }
}

function withUtf8(str, fn) {
    const bytes = encoder.encode(str);
    const len = bytes.length;
    const ptr = len ? core.alloc(len) : 0;
    try {
        if (len) new Uint8Array(core.memory.buffer, ptr, len).set(bytes);
        return fn(ptr, len);
    } finally {
        if (ptr) core.dealloc(ptr, len);
    }
}

function readOutString() {
    const len = core.out_len();
    if (!len) return '';
    const ptr = core.out_ptr();
    return decoder.decode(new Uint8Array(core.memory.buffer, ptr, len));
}

export const isWasmActive = () => core !== null;

export function buildPatternWasm(patternIdx, t, rot = 0, scale = 1, weight = 1) {
    if (!core) return null;
    core.nalicht_build(patternIdx >>> 0, t, rot, scale, weight);
    ensureViews();
    return {
        segBuf: cachedSegView,
        cirBuf: cachedCirView,
        segCount: core.nalicht_seg_count(),
        cirCount: core.nalicht_cir_count(),
    };
}

export function hashStringWasm(input) {
    if (!core) return null;
    return withUtf8(String(input), (ptr, len) => core.nalicht_hash(ptr, len) >>> 0);
}

export function normalizeIdentityWasm(input) {
    if (!core) return null;
    return withUtf8(String(input), (ptr, len) => {
        core.dedupe_normalize_identity(ptr, len);
        return readOutString();
    });
}

export function normalizeNameWasm(input) {
    if (!core) return null;
    return withUtf8(String(input), (ptr, len) => {
        core.dedupe_normalize_name(ptr, len);
        return readOutString();
    });
}

export function groupDedupeWireWasm(wire) {
    if (!core) return null;
    return withUtf8(wire, (ptr, len) => {
        core.dedupe_group_wire(ptr, len);
        return readOutString();
    });
}

export function normalizeCategoryWasm(input) {
    if (!core) return null;
    return withUtf8(String(input), (ptr, len) => {
        core.autocat_normalize(ptr, len);
        return readOutString();
    });
}

export function matchAutocatWireWasm(wire) {
    if (!core) return null;
    return withUtf8(wire, (ptr, len) => {
        core.autocat_match_wire(ptr, len);
        return readOutString();
    });
}

export function truncateWasm(input, maxChars) {
    if (!core) return null;
    return withUtf8(String(input), (ptr, len) => {
        core.lookup_truncate(ptr, len, maxChars >>> 0);
        return readOutString();
    });
}

export function plainSnippetWasm(input) {
    if (!core) return null;
    return withUtf8(String(input), (ptr, len) => {
        core.lookup_plain_snippet(ptr, len);
        return readOutString();
    });
}
