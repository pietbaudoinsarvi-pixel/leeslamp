// Nalicht — WebGL2 HDR & 2D-canvas presentatielaag bovenop de Rust/WASM geometrie-engine
// (rust/src/nalicht.rs -> wasm/leeslamp_core.wasm via zero-copy Float32Array lineair geheugen).

import { isWasmActive, buildPatternWasm, hashStringWasm } from './wasm-core.js';

const PI = Math.PI;
const TAU = 2 * PI;

export const MAX_SEGS = 9000;
export const MAX_CIRS = 2400;

export const PATTERNS = [
    {
        id: 'dertigkroon', index: 0, dim: '8D E₈',
        nl: 'Dertigkroon', en: 'Thirty-Crown',
        descNl: '8-dimensionaal E₈ Gosset-wortelsysteem in het 30-voudige Coxetervlak.',
        descEn: '8-dimensional E₈ Gosset root system tilting through the 30-fold Coxeter plane.',
    },
    {
        id: 'binnengewelf', index: 1, dim: '4D H₄',
        nl: 'Binnengewelf', en: 'Inner Vault',
        descNl: 'De 4-dimensionale 600-cel onder dubbele isokliene SO(4)-rotatie.',
        descEn: 'The 4-dimensional 600-cell under double isoclinic SO(4) rotation.',
    },
    {
        id: 'lotus4d', index: 2, dim: '4D S³',
        nl: 'Clifford-Lotus', en: 'Clifford Lotus',
        descNl: 'Een 4D botanische lotus op de Clifford-torus die binnenstebuiten bloeit.',
        descEn: 'A 4D botanical lotus blooming inside-out along the Clifford torus in S³.',
    },
    {
        id: 'wisselhart', index: 3, dim: '4D F₄',
        nl: 'Wisselhart', en: 'Dual Heart',
        descNl: 'Zelf-duale 4D 24-cel en zijn duaal die geruisloos van plaats wisselen.',
        descEn: 'Self-dual 4D 24-cell and its exact dual continuously trading places.',
    },
    {
        id: 'keerwater', index: 4, dim: 'T⁴ ⊂ ℝ⁸',
        nl: 'Keerwater', en: 'Turning Tide',
        descNl: '180 rechte lichtdraden die een negenpuntige ster zonder buigen laten ademen.',
        descEn: '180 rigid straight threads breathing a nine-pointed luminous star.',
    },
    {
        id: 'nadering', index: 5, dim: '∞D Kepler',
        nl: 'Nadering', en: 'Convergence',
        descNl: 'Analytische veelhoeken die een nieuwe hoek groeien rond de Kepler-Bouwkamp-pupil.',
        descEn: 'Real-sided polygons growing new vertices around the Kepler-Bouwkamp pupil.',
    },
    {
        id: 'zeventij', index: 6, dim: '5D in ℤ⁷',
        nl: 'Zeventij', en: 'Sevenfold Tide',
        descNl: '2D-snede door het 7D-rooster ℤ⁷ met een 5-dimensionale quasikristal-fasongolf.',
        descEn: '2D cut through the 7D lattice ℤ⁷ modulated by a 5D quasicrystal phason wave.',
    },
    {
        id: 'guldendrift', index: 7, dim: '{5,4} ℍ²',
        nl: 'Guldendrift', en: 'Golden Drift',
        descNl: 'Hyperbolische {5,4}-geodeten in de Poincaré-schijf onder gouden Möbius-drift.',
        descEn: 'Hyperbolic {5,4} geodesics in the Poincaré disk under golden Möbius drift.',
    },
    {
        id: 'scheefslot', index: 8, dim: 'Poncelet T⁴',
        nl: 'Scheefslot', en: 'Poncelet Lock',
        descNl: '24 zevenpuntige Poncelet-lichtketens rond een excentrische binnen-ellips.',
        descEn: '24 seven-point Poncelet light chains gliding around an eccentric inner ellipse.',
    },
    {
        id: 'splijtoog', index: 9, dim: 'Topologie T⁴',
        nl: 'Splijtoog', en: 'Splitting Eye',
        descNl: '360 gouden koorden P(θ) → P(k·θ) waarvan de orde vloeiend door 2 tot 7 glijdt.',
        descEn: '360 golden envelope chords P(θ) → P(k·θ) smoothly gliding across orders 2 to 7.',
    },
    {
        id: 'zesadem', index: 10, dim: 'T⁶ in 12D',
        nl: 'Zesadem', en: 'Six-Breath',
        descNl: 'Gesloten Fibonacci-geodeet (1,2,3,5,8,13) op de vlakke 6-torus met koordenweefsel.',
        descEn: 'Closed Fibonacci geodesic (1,2,3,5,8,13) on a flat 6-torus in ℝ¹².',
    },
    {
        id: 'spookweef', index: 11, dim: '4D S³ Tori',
        nl: 'Spookweef', en: 'Phantom Weave',
        descNl: 'Twee gescheiden Clifford-tori in S³ die als gouden lichtgolven door elkaar glijden.',
        descEn: 'Two disjoint Clifford tori in S³ gliding through each other in 2D projection.',
    },
];

export const PATTERN_MAP = new Map(PATTERNS.map(p => [p.id, p]));
export { isWasmActive };

// Minimal emergency fallback buffer only if WebAssembly is unavailable in the browser.
const fallbackBuf = {
    segBuf: new Float32Array(256 * 5),
    cirBuf: new Float32Array(8 * 4),
    segCount: 0,
    cirCount: 0,
};

function buildFallback(t, rot, scale) {
    let sc = 0;
    const n = 72;
    const k = 3.5 + 1.5 * Math.sin(t * 0.3);
    for (let i = 0; i < n; i++) {
        const a1 = (TAU * i) / n + rot;
        const a2 = a1 * k;
        const o = sc * 5;
        fallbackBuf.segBuf[o] = 0.9 * scale * Math.cos(a1);
        fallbackBuf.segBuf[o + 1] = 0.9 * scale * Math.sin(a1);
        fallbackBuf.segBuf[o + 2] = 0.9 * scale * Math.cos(a2);
        fallbackBuf.segBuf[o + 3] = 0.9 * scale * Math.sin(a2);
        fallbackBuf.segBuf[o + 4] = 0.6;
        sc++;
    }
    fallbackBuf.segCount = sc;
    fallbackBuf.cirCount = 0;
    return fallbackBuf;
}

export function buildPattern(id, t, { rot = 0, scale = 1, weight = 1 } = {}) {
    const pattern = PATTERN_MAP.get(id) || PATTERNS[0];
    const wasmResult = buildPatternWasm(pattern.index, t, rot, scale, weight);
    return wasmResult || buildFallback(t, rot, scale);
}

export function hashString(input) {
    const wasmHash = hashStringWasm(input);
    if (wasmHash !== null) return wasmHash;
    let h = 2166136261;
    for (let i = 0; i < input.length; i++) {
        h ^= input.charCodeAt(i);
        h = Math.imul(h, 16777619);
    }
    return h >>> 0;
}

export function isLightMode() {
    const mode = document.documentElement.dataset.mode;
    if (mode === 'light') return true;
    if (mode === 'dark') return false;
    return !matchMedia('(prefers-color-scheme: dark)').matches;
}

// =========================================================================
// WEBGL2 EXACT HDR ADDITIVE NALICHT RENDERER (met stille 2D-fallback)
// =========================================================================

function tryCreateWebGLRenderer(canvas) {
    let gl = null;
    try {
        gl = canvas.getContext('webgl2', { antialias: false, alpha: true, premultipliedAlpha: true, powerPreference: 'low-power' });
    } catch { return null; }
    if (!gl) return null;

    const extFloat = gl.getExtension('EXT_color_buffer_float');
    const extHalf = gl.getExtension('EXT_color_buffer_half_float');
    let useFloat = Boolean(extFloat || extHalf);
    let fboInternal = useFloat ? gl.RGBA16F : gl.RGBA8;
    let fboType = useFloat ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE;

    const compile = (type, src) => {
        const s = gl.createShader(type);
        gl.shaderSource(s, src);
        gl.compileShader(s);
        if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) { gl.deleteShader(s); return null; }
        return s;
    };
    const makeProg = (vs, fs) => {
        const s1 = compile(gl.VERTEX_SHADER, vs);
        const s2 = compile(gl.FRAGMENT_SHADER, fs);
        if (!s1 || !s2) return null;
        const p = gl.createProgram();
        gl.attachShader(p, s1); gl.attachShader(p, s2);
        gl.linkProgram(p);
        gl.deleteShader(s1); gl.deleteShader(s2);
        if (!gl.getProgramParameter(p, gl.LINK_STATUS)) { gl.deleteProgram(p); return null; }
        return p;
    };

    const segProg = makeProg(`#version 300 es
        precision highp float;
        layout(location = 0) in vec2 aQuad;
        layout(location = 1) in vec4 aSeg;
        layout(location = 2) in float aW;
        uniform vec2 uRes; uniform vec2 uCenter; uniform float uScale; uniform float uPad;
        out vec2 vP; out vec2 vA; out vec2 vB; out float vW;
        void main() {
            vec2 A = vec2(uCenter.x + aSeg.x * uScale, uCenter.y + aSeg.y * uScale);
            vec2 B = vec2(uCenter.x + aSeg.z * uScale, uCenter.y + aSeg.w * uScale);
            vec2 d = B - A;
            float len = length(d);
            vec2 dir = len > 1e-4 ? d / len : vec2(1.0, 0.0);
            vec2 perp = vec2(-dir.y, dir.x);
            vec2 pos = mix(A, B, aQuad.x) + dir * ((aQuad.x * 2.0 - 1.0) * uPad) + perp * (aQuad.y * uPad);
            vP = pos; vA = A; vB = B; vW = aW;
            gl_Position = vec4((pos / uRes) * 2.0 - 1.0, 0.0, 1.0);
        }`, `#version 300 es
        precision highp float;
        in vec2 vP; in vec2 vA; in vec2 vB; in float vW;
        uniform float uInv2S1; uniform float uInv2S2; uniform float uPad2; uniform float uHdrScale;
        out vec4 fragColor;
        void main() {
            vec2 ab = vB - vA;
            float l2 = dot(ab, ab);
            float t = l2 > 1e-6 ? clamp(dot(vP - vA, ab) / l2, 0.0, 1.0) : 0.0;
            vec2 e = (vP - vA) - t * ab;
            float d2 = dot(e, e);
            if (d2 > uPad2) discard;
            float k = 0.94 * exp(-d2 * uInv2S1) + 0.06 * exp(-d2 * uInv2S2);
            fragColor = vec4(vW * k * uHdrScale, 0.0, 0.0, 1.0);
        }`);

    const cirProg = makeProg(`#version 300 es
        precision highp float;
        layout(location = 0) in vec2 aQuad;
        layout(location = 1) in vec4 aCir;
        uniform vec2 uRes; uniform vec2 uCenter; uniform float uScale; uniform float uPad;
        out vec2 vP; out vec2 vC; out float vR; out float vW;
        void main() {
            vec2 C = vec2(uCenter.x + aCir.x * uScale, uCenter.y + aCir.y * uScale);
            float R = aCir.z * uScale;
            vec2 pos = C + aQuad * (R + uPad);
            vP = pos; vC = C; vR = R; vW = aCir.w;
            gl_Position = vec4((pos / uRes) * 2.0 - 1.0, 0.0, 1.0);
        }`, `#version 300 es
        precision highp float;
        in vec2 vP; in vec2 vC; in float vR; in float vW;
        uniform float uInv2S1; uniform float uInv2S2; uniform float uPad2; uniform float uHdrScale;
        out vec4 fragColor;
        void main() {
            float d = abs(length(vP - vC) - vR);
            float d2 = d * d;
            if (d2 > uPad2) discard;
            float k = 0.94 * exp(-d2 * uInv2S1) + 0.06 * exp(-d2 * uInv2S2);
            fragColor = vec4(vW * k * uHdrScale, 0.0, 0.0, 1.0);
        }`);

    const toneProg = makeProg(`#version 300 es
        precision highp float;
        out vec2 vUv;
        void main() {
            vec2 p = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
            vUv = p * 0.5 + 0.5;
            gl_Position = vec4(p, 0.0, 1.0);
        }`, `#version 300 es
        precision highp float;
        in vec2 vUv;
        uniform sampler2D uAccum;
        uniform float uExposure;
        uniform float uInvHdrScale;
        uniform float uLight;
        uniform float uTransparent;
        out vec4 fragColor;
        void main() {
            float S = texture(uAccum, vUv).r * uInvHdrScale * uExposure;
            if (uLight > 0.5) {
                float a = clamp(1.0 - exp(-0.48 * S), 0.0, 1.0);
                vec3 ink = mix(vec3(0.61, 0.43, 0.17), vec3(0.32, 0.21, 0.08), a);
                if (uTransparent > 0.5) fragColor = vec4(ink * a, a);
                else fragColor = vec4(mix(vec3(0.965, 0.945, 0.906), ink, a), 1.0);
            } else {
                vec3 B = vec3(0.00182, 0.00212, 0.00304);
                vec3 C = vec3(0.60, 0.28, 0.08);
                vec3 energy = 1.0 - exp(-C * S);
                vec3 lin = uTransparent > 0.5 ? energy : (B + (1.0 - B) * energy);
                vec3 srgb = mix(12.92 * lin, 1.055 * pow(max(lin, 0.0), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, lin));
                float a = uTransparent > 0.5 ? clamp(max(srgb.r, max(srgb.g, srgb.b)), 0.0, 1.0) : 1.0;
                fragColor = vec4(clamp(srgb, 0.0, 1.0), a);
            }
        }`);

    if (!segProg || !cirProg || !toneProg) return null;

    const segQuadVBO = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, segQuadVBO);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, -1, 1, -1, 0, 1, 1, 1]), gl.STATIC_DRAW);

    const cirQuadVBO = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, cirQuadVBO);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

    const segInstVBO = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, segInstVBO);
    gl.bufferData(gl.ARRAY_BUFFER, MAX_SEGS * 5 * 4, gl.DYNAMIC_DRAW);

    const cirInstVBO = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, cirInstVBO);
    gl.bufferData(gl.ARRAY_BUFFER, MAX_CIRS * 4 * 4, gl.DYNAMIC_DRAW);

    const segVAO = gl.createVertexArray();
    gl.bindVertexArray(segVAO);
    gl.bindBuffer(gl.ARRAY_BUFFER, segQuadVBO);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, segInstVBO);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 20, 0); gl.vertexAttribDivisor(1, 1);
    gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 1, gl.FLOAT, false, 20, 16); gl.vertexAttribDivisor(2, 1);

    const cirVAO = gl.createVertexArray();
    gl.bindVertexArray(cirVAO);
    gl.bindBuffer(gl.ARRAY_BUFFER, cirQuadVBO);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, cirInstVBO);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 16, 0); gl.vertexAttribDivisor(1, 1);

    const emptyVAO = gl.createVertexArray();

    let fbo = null, accumTex = null, fboW = 0, fboH = 0;
    const ensureFBO = (w, h) => {
        if (fbo && fboW === w && fboH === h) return true;
        if (accumTex) gl.deleteTexture(accumTex);
        if (fbo) gl.deleteFramebuffer(fbo);
        fboW = w; fboH = h;
        accumTex = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, accumTex);
        gl.texImage2D(gl.TEXTURE_2D, 0, fboInternal, w, h, 0, gl.RGBA, fboType, null);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        fbo = gl.createFramebuffer();
        gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, accumTex, 0);
        if (useFloat && gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            useFloat = false; fboInternal = gl.RGBA8; fboType = gl.UNSIGNED_BYTE;
            gl.bindTexture(gl.TEXTURE_2D, accumTex);
            gl.texImage2D(gl.TEXTURE_2D, 0, fboInternal, w, h, 0, gl.RGBA, fboType, null);
            gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, accumTex, 0);
        }
        const ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        return ok;
    };

    const getU = (prog, names) => Object.fromEntries(names.map(n => [n, gl.getUniformLocation(prog, n)]));
    const uSeg = getU(segProg, ['uRes', 'uCenter', 'uScale', 'uPad', 'uInv2S1', 'uInv2S2', 'uPad2', 'uHdrScale']);
    const uCir = getU(cirProg, ['uRes', 'uCenter', 'uScale', 'uPad', 'uInv2S1', 'uInv2S2', 'uPad2', 'uHdrScale']);
    const uTone = getU(toneProg, ['uAccum', 'uExposure', 'uInvHdrScale', 'uLight', 'uTransparent']);

    return {
        render(buf, { w, h, cx, cy, rad, dpr, exposure = 1, light = false, transparent = true }) {
            if (!ensureFBO(w, h)) return false;
            const s1 = 0.72 * dpr;
            const s2 = 2.85 * dpr;
            const pad = 10.5 * dpr;
            const inv2S1 = 1 / (2 * s1 * s1);
            const inv2S2 = 1 / (2 * s2 * s2);
            const hdrScale = useFloat ? 1.0 : 0.05;
            const glCy = h - cy;

            gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
            gl.viewport(0, 0, w, h);
            gl.clearColor(0, 0, 0, 0);
            gl.clear(gl.COLOR_BUFFER_BIT);
            gl.enable(gl.BLEND);
            gl.blendFunc(gl.ONE, gl.ONE);

            if (buf.segCount > 0) {
                gl.useProgram(segProg);
                gl.bindVertexArray(segVAO);
                gl.bindBuffer(gl.ARRAY_BUFFER, segInstVBO);
                gl.bufferSubData(gl.ARRAY_BUFFER, 0, buf.segBuf.subarray(0, buf.segCount * 5));
                gl.uniform2f(uSeg.uRes, w, h);
                gl.uniform2f(uSeg.uCenter, cx, glCy);
                gl.uniform1f(uSeg.uScale, rad);
                gl.uniform1f(uSeg.uPad, pad);
                gl.uniform1f(uSeg.uInv2S1, inv2S1);
                gl.uniform1f(uSeg.uInv2S2, inv2S2);
                gl.uniform1f(uSeg.uPad2, pad * pad);
                gl.uniform1f(uSeg.uHdrScale, hdrScale);
                gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, buf.segCount);
            }
            if (buf.cirCount > 0) {
                gl.useProgram(cirProg);
                gl.bindVertexArray(cirVAO);
                gl.bindBuffer(gl.ARRAY_BUFFER, cirInstVBO);
                gl.bufferSubData(gl.ARRAY_BUFFER, 0, buf.cirBuf.subarray(0, buf.cirCount * 4));
                gl.uniform2f(uCir.uRes, w, h);
                gl.uniform2f(uCir.uCenter, cx, glCy);
                gl.uniform1f(uCir.uScale, rad);
                gl.uniform1f(uCir.uPad, pad);
                gl.uniform1f(uCir.uInv2S1, inv2S1);
                gl.uniform1f(uCir.uInv2S2, inv2S2);
                gl.uniform1f(uCir.uPad2, pad * pad);
                gl.uniform1f(uCir.uHdrScale, hdrScale);
                gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, buf.cirCount);
            }

            gl.bindFramebuffer(gl.FRAMEBUFFER, null);
            gl.viewport(0, 0, w, h);
            gl.disable(gl.BLEND);
            gl.clearColor(0, 0, 0, 0);
            gl.clear(gl.COLOR_BUFFER_BIT);
            gl.useProgram(toneProg);
            gl.bindVertexArray(emptyVAO);
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, accumTex);
            gl.uniform1i(uTone.uAccum, 0);
            gl.uniform1f(uTone.uExposure, exposure);
            gl.uniform1f(uTone.uInvHdrScale, 1.0 / hdrScale);
            gl.uniform1f(uTone.uLight, light ? 1.0 : 0.0);
            gl.uniform1f(uTone.uTransparent, transparent ? 1.0 : 0.0);
            gl.drawArrays(gl.TRIANGLES, 0, 3);
            return true;
        },
        destroy() {
            if (accumTex) gl.deleteTexture(accumTex);
            if (fbo) gl.deleteFramebuffer(fbo);
            gl.deleteProgram(segProg); gl.deleteProgram(cirProg); gl.deleteProgram(toneProg);
            gl.deleteBuffer(segQuadVBO); gl.deleteBuffer(cirQuadVBO);
            gl.deleteBuffer(segInstVBO); gl.deleteBuffer(cirInstVBO);
            gl.deleteVertexArray(segVAO); gl.deleteVertexArray(cirVAO); gl.deleteVertexArray(emptyVAO);
        },
    };
}

// =========================================================================
// HOOG-CONTRAST ADDITIEVE 2D-CANVAS RENDERER (stille fallback & snapshots)
// =========================================================================

export function drawBuffer2D(ctx, buf, {
    w, h, cx, cy, rad, dpr = 1,
    exposure = 1.0,
    light = false,
    accentRGB = null,
    transparent = true,
    glow = true,
}) {
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (transparent) ctx.clearRect(0, 0, w, h);
    else {
        ctx.fillStyle = light ? '#f6f1e7' : '#05060a';
        ctx.fillRect(0, 0, w, h);
    }

    const baseRGB = accentRGB || (light ? [146, 102, 39] : [234, 192, 118]);
    const brightRGB = light ? [102, 68, 22] : [248, 224, 166];
    ctx.globalCompositeOperation = light ? 'source-over' : 'lighter';
    ctx.lineCap = 'round';

    const seg = buf.segBuf;
    const cir = buf.cirBuf;
    const nSeg = buf.segCount;
    const nCir = buf.cirCount;
    const densityAtten = nSeg > 500 ? Math.max(0.28, 520 / nSeg) : 1;
    const sizeAtten = Math.min(1, Math.max(0.68, rad / 56));

    if (glow && rad >= 26) {
        const haloAlpha = Math.min(0.42, (light ? 0.08 : 0.13) * exposure * densityAtten * sizeAtten);
        ctx.strokeStyle = `rgba(${baseRGB[0]},${baseRGB[1]},${baseRGB[2]},${haloAlpha.toFixed(3)})`;
        ctx.lineWidth = Math.max(1.2, 2.4 * dpr * sizeAtten);
        ctx.beginPath();
        for (let i = 0; i < nSeg; i++) {
            const o = i * 5;
            ctx.moveTo(cx + seg[o] * rad, cy - seg[o + 1] * rad);
            ctx.lineTo(cx + seg[o + 2] * rad, cy - seg[o + 3] * rad);
        }
        ctx.stroke();
        if (nCir > 0) {
            ctx.beginPath();
            for (let i = 0; i < nCir; i++) {
                const o = i * 4;
                const x = cx + cir[o] * rad, y = cy - cir[o + 1] * rad, r = cir[o + 2] * rad;
                ctx.moveTo(x + r, y);
                ctx.arc(x, y, r, 0, TAU);
            }
            ctx.stroke();
        }
    }

    const coreAlpha = Math.min(0.84, (light ? 0.36 : 0.42) * exposure * densityAtten * sizeAtten);
    ctx.strokeStyle = `rgba(${brightRGB[0]},${brightRGB[1]},${brightRGB[2]},${coreAlpha.toFixed(3)})`;
    ctx.lineWidth = Math.max(0.6, 0.90 * dpr * Math.max(0.65, sizeAtten));
    ctx.beginPath();
    for (let i = 0; i < nSeg; i++) {
        const o = i * 5;
        ctx.moveTo(cx + seg[o] * rad, cy - seg[o + 1] * rad);
        ctx.lineTo(cx + seg[o + 2] * rad, cy - seg[o + 3] * rad);
    }
    ctx.stroke();
    if (nCir > 0) {
        ctx.beginPath();
        for (let i = 0; i < nCir; i++) {
            const o = i * 4;
            const x = cx + cir[o] * rad, y = cy - cir[o + 1] * rad, r = cir[o + 2] * rad;
            ctx.moveTo(x + r, y);
            ctx.arc(x, y, r, 0, TAU);
        }
        ctx.stroke();
    }
    ctx.restore();
}

// =========================================================================
// DETERMINISTISCHE STEMPEL-RENDERER (Omslagen, Medaillons, Panelen)
// =========================================================================

export function renderStaticPattern(canvas, patternId, {
    t = 0,
    rot = 0,
    scale = 0.90,
    exposure = 1.0,
    light = isLightMode(),
    accentRGB = null,
    transparent = true,
    centerOffsetY = 0,
    maxDpr = 2,
} = {}) {
    const cssW = canvas.clientWidth || Number(canvas.getAttribute('width')) || 160;
    const cssH = canvas.clientHeight || Number(canvas.getAttribute('height')) || 160;
    const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
    const w = Math.max(2, Math.round(cssW * dpr));
    const h = Math.max(2, Math.round(cssH * dpr));
    if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const buf = buildPattern(patternId, t, { rot, scale });
    const rad = Math.min(w, h) * 0.45;
    drawBuffer2D(ctx, buf, {
        w, h,
        cx: w * 0.5,
        cy: h * (0.5 + centerOffsetY),
        rad, dpr, exposure, light, accentRGB, transparent,
    });
}

const COVER_ACCENTS_DARK = [
    [245, 214, 143],
    [224, 178, 108],
    [138, 212, 240],
    [232, 184, 134],
    [194, 178, 232],
    [164, 214, 186],
];

const COVER_ACCENTS_LIGHT = [
    [146, 102, 39],
    [122, 82, 42],
    [54, 102, 122],
    [142, 82, 54],
    [98, 76, 132],
    [56, 108, 86],
];

export function renderBookCoverPattern(canvas, title, author = '', light = isLightMode()) {
    const hash = hashString(`${title}\0${author}`);
    const pattern = PATTERNS[hash % PATTERNS.length];
    const phase = ((hash >>> 4) % 97) * 0.37 + 0.65;
    const rot = (((hash >>> 11) % 360) * PI) / 180;
    const palette = light ? COVER_ACCENTS_LIGHT : COVER_ACCENTS_DARK;
    const accentRGB = palette[(hash >>> 18) % palette.length];
    renderStaticPattern(canvas, pattern.id, {
        t: phase,
        rot,
        scale: 0.80,
        exposure: light ? 0.88 : 0.92,
        light,
        accentRGB,
        transparent: true,
        centerOffsetY: -0.09,
        maxDpr: 2,
    });
    return pattern;
}

// =========================================================================
// LEVENDE NALICHT-CONTROLLER (Rust WASM -> WebGL2 HDR of stille 2D-fallback)
// =========================================================================

const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

export function createLiveCanvas(canvas, {
    patternId = 'dertigkroon',
    speed = 0.24,
    exposure = 0.85,
    scale = 0.92,
    useWebGL = true,
    transparent = true,
    maxDpr = 1.75,
    paused = false,
    offsetX = 0,
    offsetY = 0,
    interactive = false,
} = {}) {
    let glRenderer = useWebGL ? tryCreateWebGLRenderer(canvas) : null;
    let ctx2d = glRenderer ? null : canvas.getContext('2d');

    let currentPattern = PATTERN_MAP.has(patternId) ? patternId : PATTERNS[0].id;
    let currentSpeed = speed;
    let currentExposure = exposure;
    let isPaused = paused;
    let isExternallyPaused = false;
    let inView = true;
    let simTime = 0;
    let pointerRot = 0;
    let targetRot = 0;
    let rafId = 0;
    let lastNow = 0;
    let destroyed = false;

    const shouldAnimate = () => !destroyed && !isPaused && !isExternallyPaused && inView && !document.hidden && !reducedMotion.matches;

    function drawFrame() {
        if (destroyed) return;
        const cssW = canvas.clientWidth;
        const cssH = canvas.clientHeight;
        if (cssW < 2 || cssH < 2) return;
        const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
        const w = Math.max(2, Math.floor(cssW * dpr));
        const h = Math.max(2, Math.floor(cssH * dpr));
        if (canvas.width !== w || canvas.height !== h) {
            canvas.width = w;
            canvas.height = h;
        }
        const buf = buildPattern(currentPattern, simTime, { rot: pointerRot, scale });
        const rad = Math.min(w, h) * 0.46;
        const cx = w * (0.5 + offsetX);
        const cy = h * (0.5 + offsetY);
        const light = isLightMode();

        if (glRenderer) {
            const ok = glRenderer.render(buf, { w, h, cx, cy, rad, dpr, exposure: currentExposure, light, transparent });
            if (!ok) {
                glRenderer.destroy();
                glRenderer = null;
                ctx2d = canvas.getContext('2d');
            }
        }
        if (ctx2d) {
            drawBuffer2D(ctx2d, buf, { w, h, cx, cy, rad, dpr, exposure: currentExposure, light, transparent });
        }
    }

    function tick(now) {
        rafId = 0;
        if (destroyed) return;
        if (!lastNow) lastNow = now;
        const dt = Math.min(0.05, Math.max(0, (now - lastNow) * 0.001));
        lastNow = now;
        if (shouldAnimate()) {
            simTime += dt * currentSpeed;
            pointerRot += (targetRot - pointerRot) * Math.min(1, dt * 4);
            drawFrame();
            rafId = requestAnimationFrame(tick);
        }
    }

    function kick() {
        if (destroyed) return;
        drawFrame();
        if (shouldAnimate() && !rafId) {
            lastNow = 0;
            rafId = requestAnimationFrame(tick);
        }
    }

    const onVisibility = () => {
        if (!document.hidden) kick();
        else if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
    };
    document.addEventListener('visibilitychange', onVisibility);

    const onMotion = () => kick();
    reducedMotion.addEventListener('change', onMotion);

    let io = null;
    if (typeof IntersectionObserver === 'function') {
        io = new IntersectionObserver(entries => {
            inView = entries.some(e => e.isIntersecting);
            if (inView) kick();
            else if (rafId) { cancelAnimationFrame(rafId); rafId = 0; }
        }, { threshold: 0.01 });
        io.observe(canvas);
    }

    let ro = null;
    if (typeof ResizeObserver === 'function') {
        ro = new ResizeObserver(() => { drawFrame(); });
        ro.observe(canvas);
    }

    const onPointerMove = e => {
        const rect = canvas.getBoundingClientRect();
        if (!rect.width || !rect.height) return;
        const nx = ((e.clientX - rect.left) / rect.width - 0.5) * 2;
        const ny = ((e.clientY - rect.top) / rect.height - 0.5) * 2;
        targetRot = nx * 0.45 + ny * 0.25;
        if (!rafId && !destroyed && inView) drawFrame();
    };
    const onPointerLeave = () => { targetRot = 0; };
    if (interactive) {
        canvas.addEventListener('pointermove', onPointerMove, { passive: true });
        canvas.addEventListener('pointerleave', onPointerLeave, { passive: true });
    }

    kick();

    return {
        setPattern(id) {
            if (!PATTERN_MAP.has(id)) return;
            currentPattern = id;
            drawFrame();
        },
        setExposure(value) {
            currentExposure = value;
            drawFrame();
        },
        setSpeed(value) {
            currentSpeed = value;
        },
        setPaused(value) {
            isPaused = Boolean(value);
            if (isPaused && rafId) { cancelAnimationFrame(rafId); rafId = 0; }
            kick();
        },
        setExternalPause(value) {
            isExternallyPaused = Boolean(value);
            if (isExternallyPaused && rafId) { cancelAnimationFrame(rafId); rafId = 0; }
            else kick();
        },
        redraw() {
            drawFrame();
        },
        destroy() {
            destroyed = true;
            if (rafId) cancelAnimationFrame(rafId);
            document.removeEventListener('visibilitychange', onVisibility);
            reducedMotion.removeEventListener('change', onMotion);
            io?.disconnect();
            ro?.disconnect();
            if (interactive) {
                canvas.removeEventListener('pointermove', onPointerMove);
                canvas.removeEventListener('pointerleave', onPointerLeave);
            }
            glRenderer?.destroy();
        },
    };
}
