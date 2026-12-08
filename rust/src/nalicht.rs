// Nalicht — Complexe heilige geometrie in Rust -> WebAssembly.
// Zero-allocation primitive buffers in WASM linear memory, OnceLock caches voor
// 8D E8, 4D H4, 4D F4 en hyperbolische {5,4} geodeten, irrationele priemklokken
// en deterministische FNV-1a boekomslag-selectie.

use std::f64::consts::PI;
use std::sync::OnceLock;

pub const MAX_SEGS: usize = 9000;
pub const MAX_CIRS: usize = 2400;
pub const PATTERN_COUNT: u32 = 12;

const TAU: f64 = 2.0 * PI;
const PHI: f64 = 1.6180339887498949;
const SQRT2: f64 = std::f64::consts::SQRT_2;
const INV_SQRT18: f64 = 0.23570226039551584;
const KEPLER_K: f64 = 0.1149420448532962;
const PRIMES: [f64; 12] = [2.0, 3.0, 5.0, 7.0, 11.0, 13.0, 17.0, 19.0, 23.0, 29.0, 31.0, 37.0];

// Herbruikbare lineaire WASM-buffers (zero-copy Float32Array-view aan de JS-kant)
static mut SEG_BUF: [f32; MAX_SEGS * 5] = [0.0; MAX_SEGS * 5];
static mut CIR_BUF: [f32; MAX_CIRS * 4] = [0.0; MAX_CIRS * 4];
static mut SEG_COUNT: usize = 0;
static mut CIR_COUNT: usize = 0;

pub struct DrawCtx {
    rot_c: f64,
    rot_s: f64,
    scale: f64,
    w_mul: f64,
    seg_count: usize,
    cir_count: usize,
}

impl DrawCtx {
    fn new(rot: f64, scale: f64, w_mul: f64) -> Self {
        Self {
            rot_c: rot.cos(),
            rot_s: rot.sin(),
            scale,
            w_mul,
            seg_count: 0,
            cir_count: 0,
        }
    }

    #[inline]
    fn add_seg(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, w: f64) {
        if self.seg_count >= MAX_SEGS {
            return;
        }
        if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
            return;
        }
        let rx1 = (x1 * self.rot_c - y1 * self.rot_s) * self.scale;
        let ry1 = (x1 * self.rot_s + y1 * self.rot_c) * self.scale;
        let rx2 = (x2 * self.rot_c - y2 * self.rot_s) * self.scale;
        let ry2 = (x2 * self.rot_s + y2 * self.rot_c) * self.scale;
        let i = self.seg_count * 5;
        unsafe {
            SEG_BUF[i] = rx1 as f32;
            SEG_BUF[i + 1] = ry1 as f32;
            SEG_BUF[i + 2] = rx2 as f32;
            SEG_BUF[i + 3] = ry2 as f32;
            SEG_BUF[i + 4] = (w * self.w_mul) as f32;
        }
        self.seg_count += 1;
    }

    #[inline]
    fn add_cir(&mut self, cx: f64, cy: f64, r: f64, w: f64) {
        if self.cir_count >= MAX_CIRS || r <= 0.0 || !r.is_finite() || !cx.is_finite() || !cy.is_finite() {
            return;
        }
        if r > 5.5 {
            let dist = cx.hypot(cy);
            if (dist - r).abs() > 1.8 {
                return;
            }
            let nx = cx / dist;
            let ny = cy / dist;
            let d = dist - r;
            let px = d * nx;
            let py = d * ny;
            let tx = -ny;
            let ty = nx;
            self.add_seg(px - 2.2 * tx, py - 2.2 * ty, px + 2.2 * tx, py + 2.2 * ty, w);
            return;
        }
        let rcx = (cx * self.rot_c - cy * self.rot_s) * self.scale;
        let rcy = (cx * self.rot_s + cy * self.rot_c) * self.scale;
        let i = self.cir_count * 4;
        unsafe {
            CIR_BUF[i] = rcx as f32;
            CIR_BUF[i + 1] = rcy as f32;
            CIR_BUF[i + 2] = (r * self.scale) as f32;
            CIR_BUF[i + 3] = (w * self.w_mul) as f32;
        }
        self.cir_count += 1;
    }
}

#[inline]
fn u_clock(idx1: usize, t: f64) -> f64 {
    0.20 * PRIMES[idx1 - 1].sqrt() * t
}

#[inline]
fn sm(a: f64, b: f64, x: f64) -> f64 {
    let u = ((x - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn clip_line_box(a: f64, b: f64, c: f64, lim: f64) -> Option<[f64; 4]> {
    let mut pts: Vec<[f64; 2]> = Vec::with_capacity(4);
    if b.abs() > 1e-12 {
        for x in [-lim, lim] {
            let y = -(a * x + c) / b;
            if y >= -lim - 1e-7 && y <= lim + 1e-7 {
                pts.push([x, y.clamp(-lim, lim)]);
            }
        }
    }
    if a.abs() > 1e-12 {
        for y in [-lim, lim] {
            let x = -(b * y + c) / a;
            if x >= -lim - 1e-7 && x <= lim + 1e-7 {
                pts.push([x.clamp(-lim, lim), y]);
            }
        }
    }
    let mut uniq: Vec<[f64; 2]> = Vec::with_capacity(2);
    for p in pts {
        if !uniq.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < 1e-5) {
            uniq.push(p);
        }
    }
    if uniq.len() >= 2 {
        Some([uniq[0][0], uniq[0][1], uniq[1][0], uniq[1][1]])
    } else {
        None
    }
}

#[inline]
fn q_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3],
        a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
        a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1],
        a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0],
    ]
}

#[inline]
fn q_exp(ax: f64, ay: f64, az: f64, ang: f64) -> [f64; 4] {
    let (s, c) = ang.sin_cos();
    [c, ax * s, ay * s, az * s]
}

#[inline]
fn proj_d(q: [f64; 4]) -> [f64; 2] {
    [
        0.96 * (q[0] + 2.0 * q[1] + 2.0 * q[2]) / 3.0,
        0.96 * (2.0 * q[0] - 2.0 * q[1] + q[2] + 3.0 * q[3]) * INV_SQRT18,
    ]
}

#[inline]
fn proj_lotus_4d(x: f64, y: f64, z: f64, w: f64, a_xw: f64, a_yz: f64, tilt: f64) -> [f64; 2] {
    let (s1, c1) = a_xw.sin_cos();
    let (s2, c2) = a_yz.sin_cos();
    let rx = x * c1 - w * s1;
    let rw = x * s1 + w * c1;
    let ry = y * c2 - z * s2;
    let rz = y * s2 + z * c2;
    let k4 = 2.65 / (2.65 - rw).max(0.55);
    let x3 = rx * k4;
    let y3 = ry * k4;
    let z3 = rz * k4;
    let (st, ct) = tilt.sin_cos();
    let py = y3 * ct - z3 * st;
    let pz = y3 * st + z3 * ct;
    let k3 = 3.2 / (3.2 - pz).max(0.9);
    [x3 * k3 * 1.15, py * k3 * 1.15]
}

// =========================================================================
// LAZY CACHES (OnceLock)
// =========================================================================

struct NaderingTables {
    cos3: [f64; 64],
    psi: [f64; 66],
}

fn nadering_tables() -> &'static NaderingTables {
    static CACHE: OnceLock<NaderingTables> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut cos3 = [0.0; 64];
        for (k, slot) in cos3.iter_mut().enumerate() {
            *slot = (PI / (3 + k) as f64).cos();
        }
        let mut psi = [0.0; 66];
        psi[2] = PI / 2.0 + PI / 3.0;
        psi[3] = PI / 2.0;
        for n in 4..66 {
            psi[n] = psi[n - 1] - PI / (n - 1) as f64;
        }
        NaderingTables { cos3, psi }
    })
}

fn nadering_p(x: f64) -> f64 {
    let tbl = nadering_tables();
    let mut prod = 1.0;
    for k in 0..64 {
        prod *= tbl.cos3[k] / (PI / (x + k as f64)).cos();
    }
    prod * ((PI * PI * 0.5) * (1.0 / (x + 63.5) - 1.0 / 66.5)).exp()
}

pub struct E8Cache {
    pub z_table: Vec<f32>,
    pub edges: Vec<u16>,
}

pub fn get_e8() -> &'static E8Cache {
    static CACHE: OnceLock<E8Cache> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut roots: Vec<[f64; 8]> = Vec::with_capacity(240);
        for i in 0..8 {
            for j in (i + 1)..8 {
                for si in [-1.0, 1.0] {
                    for sj in [-1.0, 1.0] {
                        let mut v = [0.0; 8];
                        v[i] = si;
                        v[j] = sj;
                        roots.push(v);
                    }
                }
            }
        }
        for mask in 0u32..256 {
            if mask.count_ones() % 2 == 0 {
                let mut v = [0.0; 8];
                for i in 0..8 {
                    v[i] = if (mask >> i) & 1 != 0 { -0.5 } else { 0.5 };
                }
                roots.push(v);
            }
        }
        let b: [[f64; 8]; 8] = [
            [0.5, -0.5, -0.5, -0.5, -0.5, -0.5, -0.5, 0.5],
            [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [-1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, -1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, -1.0, 1.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0],
        ];
        let dot8 = |x: &[f64; 8], y: &[f64; 8]| -> f64 {
            x.iter().zip(y.iter()).map(|(a, b)| a * b).sum()
        };
        let apply_c = |x: [f64; 8]| -> [f64; 8] {
            let mut y = x;
            for r in (0..8).rev() {
                let d = dot8(&y, &b[r]);
                for i in 0..8 {
                    y[i] -= d * b[r][i];
                }
            }
            y
        };

        let mut dirs = [[0.0; 8]; 30];
        let mut cur = b[0];
        for slot in &mut dirs {
            *slot = cur;
            cur = apply_c(cur);
        }

        let mut edges: Vec<u16> = Vec::with_capacity(1680);
        for i in 0..240 {
            for j in (i + 1)..240 {
                let mut n2 = 0.0;
                let mut diff = [0.0; 8];
                for k in 0..8 {
                    diff[k] = roots[i][k] - roots[j][k];
                    n2 += diff[k] * diff[k];
                }
                if (n2 - 2.0).abs() < 1e-6 {
                    for dir in &dirs {
                        if (0..8).all(|k| (diff[k] - dir[k]).abs() <= 1e-6) {
                            edges.push(i as u16);
                            edges.push(j as u16);
                            break;
                        }
                    }
                }
            }
        }

        let mut planes: Vec<([f64; 8], [f64; 8])> = Vec::with_capacity(4);
        for m in [1.0, 7.0, 11.0, 13.0] {
            let alpha = TAU * m / 30.0;
            let mut am = [0.0; 8];
            for ei in 0..8 {
                let mut v = [0.0; 8];
                v[ei] = 1.0;
                let mut sum = [0.0; 8];
                let mut ck = v;
                for k in 0..30 {
                    let w = (k as f64 * alpha).cos() / 15.0;
                    for c in 0..8 {
                        sum[c] += w * ck[c];
                    }
                    ck = apply_c(ck);
                }
                let norm = dot8(&sum, &sum).sqrt();
                if norm > 1e-9 {
                    for c in 0..8 {
                        am[c] = sum[c] / norm;
                    }
                    break;
                }
            }
            let cam = apply_c(am);
            let (s, c) = alpha.sin_cos();
            let mut bm = [0.0; 8];
            for i in 0..8 {
                bm[i] = (cam[i] - c * am[i]) / s;
            }
            planes.push((am, bm));
        }

        let mut z_table = vec![0.0f32; 240 * 8];
        for i in 0..240 {
            for j in 0..4 {
                z_table[i * 8 + j * 2] = dot8(&roots[i], &planes[j].0) as f32;
                z_table[i * 8 + j * 2 + 1] = dot8(&roots[i], &planes[j].1) as f32;
            }
        }
        E8Cache { z_table, edges }
    })
}

pub struct H4Cache {
    pub verts: Vec<[f64; 4]>,
    pub edges: Vec<u16>,
}

pub fn get_h4() -> &'static H4Cache {
    static CACHE: OnceLock<H4Cache> = OnceLock::new();
    CACHE.get_or_init(|| {
        let inv_phi = 1.0 / PHI;
        let mut verts: Vec<[f64; 4]> = Vec::with_capacity(120);
        for i in 0..4 {
            for s in [-1.0, 1.0] {
                let mut q = [0.0; 4];
                q[i] = s;
                verts.push(q);
            }
        }
        for m in 0..16 {
            verts.push([
                if m & 1 != 0 { -0.5 } else { 0.5 },
                if m & 2 != 0 { -0.5 } else { 0.5 },
                if m & 4 != 0 { -0.5 } else { 0.5 },
                if m & 8 != 0 { -0.5 } else { 0.5 },
            ]);
        }
        let even_perms: [[usize; 4]; 12] = [
            [0, 1, 2, 3], [0, 2, 3, 1], [0, 3, 1, 2], [1, 0, 3, 2],
            [1, 2, 0, 3], [1, 3, 2, 0], [2, 0, 1, 3], [2, 1, 3, 0],
            [2, 3, 0, 1], [3, 0, 2, 1], [3, 1, 0, 2], [3, 2, 1, 0],
        ];
        let vals = [PHI * 0.5, 0.5, inv_phi * 0.5, 0.0];
        for p in &even_perms {
            for m in 0..8 {
                let mut q = [0.0; 4];
                let mut bit = 0;
                for pos in 0..4 {
                    let v = vals[p[pos]];
                    if v != 0.0 {
                        q[pos] = if (m >> bit) & 1 != 0 { -v } else { v };
                        bit += 1;
                    }
                }
                verts.push(q);
            }
        }
        let mut edges = Vec::with_capacity(1440);
        let target = PHI * 0.5;
        for i in 0..verts.len() {
            for j in (i + 1)..verts.len() {
                let d = verts[i][0] * verts[j][0]
                    + verts[i][1] * verts[j][1]
                    + verts[i][2] * verts[j][2]
                    + verts[i][3] * verts[j][3];
                if (d - target).abs() < 1e-4 {
                    edges.push(i as u16);
                    edges.push(j as u16);
                }
            }
        }
        H4Cache { verts, edges }
    })
}

pub struct F4Cache {
    pub a: Vec<[f64; 4]>,
    pub b: Vec<[f64; 4]>,
    pub edges_a: Vec<u16>,
    pub edges_b: Vec<u16>,
    pub rays: Vec<[f64; 4]>,
}

pub fn get_f4() -> &'static F4Cache {
    static CACHE: OnceLock<F4Cache> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut a: Vec<[f64; 4]> = Vec::with_capacity(24);
        for i in 0..4 {
            for s in [-1.0, 1.0] {
                let mut q = [0.0; 4];
                q[i] = s;
                a.push(q);
            }
        }
        for m in 0..16 {
            a.push([
                if m & 1 != 0 { -0.5 } else { 0.5 },
                if m & 2 != 0 { -0.5 } else { 0.5 },
                if m & 4 != 0 { -0.5 } else { 0.5 },
                if m & 8 != 0 { -0.5 } else { 0.5 },
            ]);
        }
        let s2 = 1.0 / SQRT2;
        let mut b: Vec<[f64; 4]> = Vec::with_capacity(24);
        for i in 0..4 {
            for j in (i + 1)..4 {
                for si in [-1.0, 1.0] {
                    for sj in [-1.0, 1.0] {
                        let mut q = [0.0; 4];
                        q[i] = si * s2;
                        q[j] = sj * s2;
                        b.push(q);
                    }
                }
            }
        }
        let build_edges = |v: &[[f64; 4]]| -> Vec<u16> {
            let mut e = Vec::new();
            for i in 0..v.len() {
                for j in (i + 1)..v.len() {
                    let d = v[i][0] * v[j][0] + v[i][1] * v[j][1] + v[i][2] * v[j][2] + v[i][3] * v[j][3];
                    if (d - 0.5).abs() < 1e-4 {
                        e.push(i as u16);
                        e.push(j as u16);
                    }
                }
            }
            e
        };
        let mut rays: Vec<[f64; 4]> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for i in 0..24 {
            for j in (i + 1)..24 {
                let d1 = a[i][0] * a[j][0] + a[i][1] * a[j][1] + a[i][2] * a[j][2] + a[i][3] * a[j][3];
                if (d1 - 0.5).abs() > 1e-4 {
                    continue;
                }
                for k in (j + 1)..24 {
                    let d2 = a[i][0] * a[k][0] + a[i][1] * a[k][1] + a[i][2] * a[k][2] + a[i][3] * a[k][3];
                    let d3 = a[j][0] * a[k][0] + a[j][1] * a[k][1] + a[j][2] * a[k][2] + a[j][3] * a[k][3];
                    if (d2 - 0.5).abs() < 1e-4 && (d3 - 0.5).abs() < 1e-4 {
                        let c = [
                            (a[i][0] + a[j][0] + a[k][0]) / 3.0,
                            (a[i][1] + a[j][1] + a[k][1]) / 3.0,
                            (a[i][2] + a[j][2] + a[k][2]) / 3.0,
                            (a[i][3] + a[j][3] + a[k][3]) / 3.0,
                        ];
                        let key = (
                            (c[0] * 100.0).round() as i32,
                            (c[1] * 100.0).round() as i32,
                            (c[2] * 100.0).round() as i32,
                            (c[3] * 100.0).round() as i32,
                        );
                        if seen.insert(key) {
                            rays.push(c);
                        }
                    }
                }
            }
        }
        let edges_a = build_edges(&a);
        let edges_b = build_edges(&b);
        F4Cache { a, b, edges_a, edges_b, rays }
    })
}

pub fn get_gulden_geodesics() -> &'static Vec<[f64; 2]> {
    static CACHE: OnceLock<Vec<[f64; 2]>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let sphi = PHI.sqrt();
        let r_diag2 = 5.0_f64.sqrt() - 2.0;
        let c_diag = (2.0 / PHI).sqrt() * (PI / 4.0).cos();
        let refl = |m: usize, zx: f64, zy: f64| -> [f64; 2] {
            match m {
                0 => [zx, -zy],
                1 => [-zx, zy],
                2 => {
                    let dx = zx - sphi;
                    let s = (1.0 / PHI) / (dx * dx + zy * zy);
                    [sphi + dx * s, zy * s]
                }
                3 => {
                    let dy = zy - sphi;
                    let s = (1.0 / PHI) / (zx * zx + dy * dy);
                    [zx * s, sphi + dy * s]
                }
                _ => {
                    let dx = zx - c_diag;
                    let dy = zy - c_diag;
                    let s = r_diag2 / (dx * dx + dy * dy);
                    [c_diag + dx * s, c_diag + dy * s]
                }
            }
        };
        let norm_pair = |mut a: f64, mut b: f64| -> [f64; 2] {
            a = a.rem_euclid(TAU);
            b = b.rem_euclid(TAU);
            if a <= b { [a, b] } else { [b, a] }
        };
        let geod_rad = |a: f64, b: f64| -> f64 {
            let mut diff = (b - a).abs();
            if diff > PI {
                diff = TAU - diff;
            }
            let d = 0.5 * diff;
            if (PI * 0.5 - d).abs() < 1e-6 { 1e9 } else { d.tan() }
        };
        let key_of = |p: [f64; 2]| ((p[0] * 1e4).round() as i64, (p[1] * 1e4).round() as i64);

        let th_ax = (1.0 / sphi).acos();
        let th_d = (PHI * 0.5).sqrt().acos();
        let seeds = [
            norm_pair(0.0, PI),
            norm_pair(PI * 0.5, 1.5 * PI),
            norm_pair(-th_ax, th_ax),
            norm_pair(PI * 0.5 - th_ax, PI * 0.5 + th_ax),
            norm_pair(PI * 0.25 - th_d, PI * 0.25 + th_d),
        ];

        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::with_capacity(360);
        let mut queue = Vec::with_capacity(360);
        for s in seeds {
            if seen.insert(key_of(s)) {
                out.push(s);
                queue.push(s);
            }
        }
        let mut head = 0;
        while head < queue.len() && out.len() < 360 {
            let [a, b] = queue[head];
            head += 1;
            let (zay, zax) = a.sin_cos();
            let (zby, zbx) = b.sin_cos();
            for m in 0..5 {
                let p1 = refl(m, zax, zay);
                let p2 = refl(m, zbx, zby);
                let pair = norm_pair(p1[1].atan2(p1[0]), p2[1].atan2(p2[0]));
                if geod_rad(pair[0], pair[1]) >= 0.02 && seen.insert(key_of(pair)) {
                    out.push(pair);
                    queue.push(pair);
                    if out.len() >= 360 {
                        break;
                    }
                }
            }
        }
        out
    })
}

// =========================================================================
// 12 FAVORIETE PATRONEN
// =========================================================================

fn build_dertigkroon(ctx: &mut DrawCtx, t: f64) {
    let e8 = get_e8();
    let u = [u_clock(1, t), u_clock(2, t), u_clock(3, t), u_clock(4, t)];
    let d = [1.0, 0.36 * u[1].sin(), 0.30 * u[2].sin(), 0.24 * u[3].sin()];
    let d_norm = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + d[3] * d[3]).sqrt();
    let sc = 0.94 / (SQRT2 * d_norm);
    let cu = [u[0].cos(), u[1].cos(), u[2].cos(), u[3].cos()];
    let su = [u[0].sin(), u[1].sin(), u[2].sin(), u[3].sin()];
    let mut px = [0.0f64; 240];
    let mut py = [0.0f64; 240];
    for i in 0..240 {
        let mut rx = 0.0;
        let mut ry = 0.0;
        let base = i * 8;
        for j in 0..4 {
            let zr = e8.z_table[base + j * 2] as f64;
            let zi = e8.z_table[base + j * 2 + 1] as f64;
            rx += d[j] * (cu[j] * zr - su[j] * zi);
            ry += d[j] * (su[j] * zr + cu[j] * zi);
        }
        px[i] = rx * sc;
        py[i] = ry * sc;
    }
    for pair in e8.edges.chunks_exact(2) {
        let i = pair[0] as usize;
        let j = pair[1] as usize;
        ctx.add_seg(px[i], py[i], px[j], py[j], 0.34);
    }
}

fn build_binnengewelf(ctx: &mut DrawCtx, t: f64) {
    let h4 = get_h4();
    let s2 = 1.0 / SQRT2;
    let ql = q_exp(s2, 0.0, s2, u_clock(1, t));
    let qr = q_exp(0.0, 1.0, 0.0, u_clock(2, t));
    let mut px = [0.0f64; 120];
    let mut py = [0.0f64; 120];
    for i in 0..120 {
        let p = proj_d(q_mul(q_mul(ql, h4.verts[i]), qr));
        px[i] = p[0];
        py[i] = p[1];
    }
    for pair in h4.edges.chunks_exact(2) {
        let i = pair[0] as usize;
        let j = pair[1] as usize;
        ctx.add_seg(px[i], py[i], px[j], py[j], 0.38);
    }
}

fn build_lotus4d(ctx: &mut DrawCtx, t: f64) {
    let a_xw = t * 0.20;
    let a_yz = 0.34 + 0.16 * (t * 0.17).sin();
    let tilt = 0.42 + 0.12 * (t * 0.13).cos();
    let tiers = 3usize;
    for tier in 0..tiers {
        let n_petals = 8 + tier * 3;
        let eta_base = 0.42 + (tier as f64 / tiers as f64) * 0.56;
        let petal_len = 0.35 + 0.14 * tier as f64;
        let sign = if tier % 2 == 0 { 1.0 } else { -1.0 };
        let phase_off = tier as f64 * (PI / n_petals as f64) + t * 0.05 * sign;
        let steps = 14usize;
        for i in 0..n_petals {
            let ang0 = (i as f64 / n_petals as f64) * TAU + phase_off;
            let w_blade = 0.56 - tier as f64 * 0.08;
            let mut prev_l: Option<[f64; 2]> = None;
            let mut prev_r: Option<[f64; 2]> = None;
            let mut prev_s: Option<[f64; 2]> = None;
            for s_idx in 0..=steps {
                let s = s_idx as f64 / steps as f64;
                let arch = (s * PI).sin();
                let ruffle = 0.08 * (s * PI * 3.0 + t * 0.65 + i as f64).sin() * s;
                let eta = eta_base + s * petal_len;
                let spread = (0.24 / (n_petals as f64 / 8.0).sqrt()) * arch.powf(0.78);
                let mk_pt = |d_ang: f64, d_w: f64| {
                    let th1 = ang0 + d_ang;
                    let th2 = s * PI * 0.85 + tier as f64 * 0.65 + d_w + t * 0.15;
                    let r1 = 0.56 * eta.sin();
                    let r2 = 0.56 * eta.cos();
                    proj_lotus_4d(
                        r1 * th1.cos(),
                        r1 * th1.sin(),
                        r2 * th2.cos() + 0.22 * arch - 0.12,
                        r2 * th2.sin() + ruffle * 0.35,
                        a_xw,
                        a_yz,
                        tilt,
                    )
                };
                let p_l = mk_pt(-spread, 0.08 * arch);
                let p_r = mk_pt(spread, 0.08 * arch);
                if let Some(pl) = prev_l {
                    ctx.add_seg(pl[0], pl[1], p_l[0], p_l[1], w_blade);
                }
                if let Some(pr) = prev_r {
                    ctx.add_seg(pr[0], pr[1], p_r[0], p_r[1], w_blade);
                }
                prev_l = Some(p_l);
                prev_r = Some(p_r);
                if s_idx % 2 == 0 {
                    let p_s = mk_pt(0.0, -0.04 * arch);
                    if let Some(ps) = prev_s {
                        ctx.add_seg(ps[0], ps[1], p_s[0], p_s[1], w_blade * 0.48);
                    }
                    prev_s = Some(p_s);
                }
            }
        }
    }
    let g_rad = 137.508 * PI / 180.0;
    for k in 0..34 {
        let f = (k as f64 + 0.5) / 34.0;
        let r = 0.24 * f.sqrt();
        let a = k as f64 * g_rad + t * 0.10;
        let p_b = proj_lotus_4d(r * 0.45 * a.cos(), r * 0.45 * a.sin(), -0.04, 0.08 * (f * PI).cos(), a_xw, a_yz, tilt);
        let p_t = proj_lotus_4d(r * a.cos(), r * a.sin(), 0.18 + 0.10 * (1.0 - f), 0.20 * (f * PI + t * 0.35).sin(), a_xw, a_yz, tilt);
        ctx.add_seg(p_b[0], p_b[1], p_t[0], p_t[1], 0.36);
    }
    ctx.add_cir(0.0, 0.0, 0.032, 0.95);
}

fn build_wisselhart(ctx: &mut DrawCtx, t: f64) {
    let f4 = get_f4();
    let ql = q_exp(1.0, 0.0, 0.0, PI * t / 40.0);
    let qr = q_exp(0.0, 1.0, 0.0, 0.38 * (PI * t / 10.0).sin());
    let pa: Vec<[f64; 2]> = f4.a.iter().map(|&q| proj_d(q_mul(q_mul(ql, q), qr))).collect();
    let pb: Vec<[f64; 2]> = f4.b.iter().map(|&q| proj_d(q_mul(q_mul(ql, q), qr))).collect();
    for pair in f4.edges_a.chunks_exact(2) {
        let a = pa[pair[0] as usize];
        let b = pa[pair[1] as usize];
        ctx.add_seg(a[0], a[1], b[0], b[1], 0.72);
    }
    for pair in f4.edges_b.chunks_exact(2) {
        let a = pb[pair[0] as usize];
        let b = pb[pair[1] as usize];
        ctx.add_seg(a[0], a[1], b[0], b[1], 0.32);
    }
    for &ray in &f4.rays {
        let p = proj_d(q_mul(q_mul(ql, ray), qr));
        ctx.add_seg(0.0, 0.0, p[0], p[1], 0.16);
    }
}

fn build_keerwater(ctx: &mut DrawCtx, t: f64) {
    let b = (PI * t / 20.0).sin().powi(2);
    let u = [u_clock(1, t), u_clock(2, t), u_clock(3, t), u_clock(4, t)];
    let amps = [0.27 * u[0].sin(), 0.15 * u[1].sin(), 0.11 * u[2].sin(), 0.42 * u[3].cos()];
    let ms = [3.0, 5.0, 7.0, 9.0];
    let eval_g = |th: f64| -> (f64, f64) {
        let t0 = th - PI * 0.5;
        let u0 = (3.0 * t0).cos();
        let g0 = (u0 * u0 * u0) / 39.0;
        let dg0 = -9.0 * u0 * u0 * (3.0 * t0).sin() / 39.0;
        let mut g1 = 0.0;
        let mut dg1 = 0.0;
        for k in 0..4 {
            let m = ms[k];
            let c = amps[k] / (1.0 - m * m);
            let ph = m * th + u[k];
            g1 += c * ph.cos();
            dg1 -= c * m * ph.sin();
        }
        ((1.0 - b) * g0 + b * g1, (1.0 - b) * dg0 + b * dg1)
    };
    let dx = eval_g(0.0).0;
    let dy = eval_g(PI * 0.5).0;
    let sc = 0.92;
    for j in 0..180 {
        let th = PI * j as f64 / 180.0 + PI * 0.5;
        let (g, dg) = eval_g(th);
        let (ny, nx) = th.sin_cos();
        let (vx, vy) = (-ny, nx);
        ctx.add_seg(
            ((g + 1.0) * nx + dg * vx - dx) * sc,
            ((g + 1.0) * ny + dg * vy - dy) * sc,
            ((g - 1.0) * nx + dg * vx - dx) * sc,
            ((g - 1.0) * ny + dg * vy - dy) * sc,
            0.70,
        );
    }
}

fn build_nadering(ctx: &mut DrawCtx, t: f64) {
    let sc = 0.94;
    let tau = (t / 8.0).rem_euclid(1.0);
    let tbl = nadering_tables();
    ctx.add_cir(0.0, 0.0, KEPLER_K * sc, 1.30);
    ctx.add_cir(0.0, 0.0, (KEPLER_K + 0.005) * sc, 0.72);
    for j in 2..=42usize {
        let x = j as f64 + tau;
        let r_in = nadering_p(x + 1.0);
        let r_out = r_in / (PI / x).cos();
        let w = sm(2.0, 3.0, x) * (1.0 - sm(40.0, 42.0, x));
        if w < 1e-4 {
            continue;
        }
        let psi = tbl.psi[j];
        let mut verts = Vec::with_capacity(j + 1);
        for i in 0..j {
            let ang = psi - PI * tau / x - TAU * i as f64 / x - PI / x;
            verts.push([r_out * ang.cos() * sc, r_out * ang.sin() * sc]);
        }
        let r_new = r_in / (PI * tau / x).cos();
        verts.push([r_new * psi.cos() * sc, r_new * psi.sin() * sc]);
        let w_edge = w * ((r_out - r_in) * 60.0).min(1.0);
        for i in 0..=j {
            let a = verts[i];
            let b = verts[(i + 1) % (j + 1)];
            if a[0].abs().max(a[1].abs()).max(b[0].abs()).max(b[1].abs()) > 1.8 {
                if let Some(seg) = clip_line_box(a[1] - b[1], b[0] - a[0], a[0] * b[1] - a[1] * b[0], 1.2) {
                    ctx.add_seg(seg[0], seg[1], seg[2], seg[3], w_edge);
                }
            } else {
                ctx.add_seg(a[0], a[1], b[0], b[1], w_edge);
            }
        }
        if j >= 3 {
            let th0 = psi - PI * tau / x;
            ctx.add_seg(verts[j][0], verts[j][1], r_in * th0.cos() * sc, r_in * th0.sin() * sc, w_edge * 0.85);
        }
    }
}

fn build_zeventij(ctx: &mut DrawCtx, t: f64) {
    let d = 0.92 / 11.0;
    let bound = 0.92;
    let sigma = t / 16.0;
    let s2 = (PI * sigma).sin().powi(2);
    let mut e = [[0.0; 2]; 7];
    let mut u = [[0.0; 2]; 7];
    let mut gam = [0.0; 7];
    for k in 0..7 {
        let th = k as f64 * PI / 7.0;
        let (s, c) = th.sin_cos();
        e[k] = [c, s];
        u[k] = [-s, c];
        let th2 = 2.0 * PI * k as f64 / 7.0;
        gam[k] = sigma + 0.35 * s2 * ((2.0 * th2 + TAU * t / 21.0).cos() + (3.0 * th2 - TAU * t / 34.0).cos());
    }
    for k in 0..7 {
        let [ex, ey] = e[k];
        let [ux, uy] = u[k];
        let shift = gam[k];
        let m_center = (-shift).round() as i32;
        for dm in -11..=11 {
            let off = ((m_center + dm) as f64 + shift) * d;
            if off.abs() > bound + 1e-6 {
                continue;
            }
            let p0x = off * ex;
            let p0y = off * ey;
            let mut t_min = -1e6_f64;
            let mut t_max = 1e6_f64;
            for j in 0..7 {
                if j == k {
                    continue;
                }
                let a = ux * e[j][0] + uy * e[j][1];
                let b = p0x * e[j][0] + p0y * e[j][1];
                if a.abs() > 1e-12 {
                    let t1 = (-bound - b) / a;
                    let t2 = (bound - b) / a;
                    t_min = t_min.max(t1.min(t2));
                    t_max = t_max.min(t1.max(t2));
                }
            }
            if t_max > t_min + 1e-4 {
                ctx.add_seg(p0x + t_min * ux, p0y + t_min * uy, p0x + t_max * ux, p0y + t_max * uy, 0.56);
            }
        }
    }
}

fn build_guldendrift(ctx: &mut DrawCtx, t: f64) {
    let geods = get_gulden_geodesics();
    let sc = 0.94;
    let (sr, cr) = (t * 0.08).sin_cos();
    let rho = 0.32 * u_clock(1, t).sin();
    let phi = u_clock(2, t);
    let ax = rho * phi.cos();
    let ay = rho * phi.sin();
    ctx.add_cir(0.0, 0.0, sc, 0.95);
    let mobius = |zx: f64, zy: f64| -> [f64; 2] {
        let nr = zx - ax;
        let ni = zy - ay;
        let dr = 1.0 - (ax * zx + ay * zy);
        let di = -(ax * zy - ay * zx);
        let den = dr * dr + di * di;
        let mx = (nr * dr + ni * di) / den;
        let my = (ni * dr - nr * di) / den;
        [mx * cr - my * sr, mx * sr + my * cr]
    };
    for &[a0, b0] in geods {
        let [ax1, ay1] = mobius(a0.cos(), a0.sin());
        let [bx1, by1] = mobius(b0.cos(), b0.sin());
        let ang_a = ay1.atan2(ax1);
        let ang_b = by1.atan2(bx1);
        let mut diff = ang_b - ang_a;
        while diff > PI { diff -= TAU; }
        while diff < -PI { diff += TAU; }
        let ad = diff.abs();
        if ad < 0.05 {
            continue;
        }
        let w = (0.25 + 0.55 * (ad / PI)).min(0.85);
        if (PI - ad).abs() < 0.04 {
            ctx.add_seg(ax1 * sc, ay1 * sc, bx1 * sc, by1 * sc, w);
        } else {
            let mid = ang_a + diff * 0.5;
            let d = ad * 0.5;
            let r = d.tan();
            let dist = 1.0 / d.cos();
            let cx = dist * mid.cos();
            let cy = dist * mid.sin();
            let start = (ay1 - cy).atan2(ax1 - cx);
            let end = (by1 - cy).atan2(bx1 - cx);
            let mut arc = end - start;
            while arc > PI { arc -= TAU; }
            while arc < -PI { arc += TAU; }
            let segs = (arc.abs() * 14.0).round().clamp(6.0, 20.0) as usize;
            let mut px = ax1 * sc;
            let mut py = ay1 * sc;
            for s in 1..=segs {
                let th = start + (arc * s as f64) / segs as f64;
                let nx = (cx + r * th.cos()) * sc;
                let ny = (cy + r * th.sin()) * sc;
                ctx.add_seg(px, py, nx, ny, w);
                px = nx;
                py = ny;
            }
        }
    }
}

fn build_scheefslot(ctx: &mut DrawCtx, t: f64) {
    let a = 0.53_f64;
    let s1a2 = (1.0 - a * a).sqrt();
    let u1 = u_clock(1, t);
    let u2 = u_clock(2, t);
    let u3 = u_clock(3, t);
    let u4 = u_clock(4, t);
    let map_f = |ang: f64| -> [f64; 2] {
        let (y, x) = ang.sin_cos();
        let den = 1.0 + a * x;
        [0.94 * (x + a) / den, 0.94 * s1a2 * y / den]
    };
    for r in 0..24 {
        let sr = TAU * r as f64 / 24.0;
        let beta = 0.23 * t
            + (sr
                + 0.48 * (sr + u1).sin()
                + 0.22 * (2.0 * sr + u2).sin()
                + 0.10 * (3.0 * sr + u3).sin()
                + 0.04 * (4.0 * sr + u4).sin())
                / 7.0;
        let mut pts = [[0.0; 2]; 7];
        for (k, slot) in pts.iter_mut().enumerate() {
            *slot = map_f(beta + 4.0 * PI * k as f64 / 7.0);
        }
        for k in 0..7 {
            let p0 = pts[k];
            let p1 = pts[(k + 1) % 7];
            ctx.add_seg(p0[0], p0[1], p1[0], p1[1], 0.54);
        }
    }
}

fn build_splijtoog(ctx: &mut DrawCtx, t: f64) {
    let k = 4.5 - 2.5 * (0.30 * (t + 5.0)).cos();
    let cu = [u_clock(1, t).cos(), u_clock(2, t).cos(), u_clock(3, t).cos(), u_clock(4, t).cos()];
    for j in 0..320 {
        let s = -PI + TAU * (j as f64 + 0.5) / 320.0;
        let th = s
            + 0.13 * s.sin() * cu[0]
            + 0.065 * (2.0 * s).sin() * cu[1]
            + (0.13 / 3.0) * (3.0 * s).sin() * cu[2]
            + 0.0325 * (4.0 * s).sin() * cu[3];
        ctx.add_seg(0.94 * th.cos(), 0.94 * th.sin(), 0.94 * (k * th).cos(), 0.94 * (k * th).sin(), 0.56);
    }
}

fn build_zesadem(ctx: &mut DrawCtx, t: f64) {
    let m = [1.0, 2.0, 3.0, 5.0, 8.0, 13.0];
    let a = [9.0 / 30.0, 7.0 / 30.0, 5.0 / 30.0, 4.0 / 30.0, 3.0 / 30.0, 2.0 / 30.0];
    let u = [
        u_clock(1, t), u_clock(2, t), u_clock(3, t),
        u_clock(4, t), u_clock(5, t), u_clock(6, t),
    ];
    const N: usize = 320;
    let mut xs = [0.0f64; N];
    let mut ys = [0.0f64; N];
    let mut r_max = 0.01_f64;
    for j in 0..N {
        let s = TAU * j as f64 / N as f64;
        let mut x = 0.0;
        let mut y = 0.0;
        for l in 0..6 {
            let ph = m[l] * s + u[l] + 0.41 * (l as f64 + 1.0);
            x += a[l] * ph.cos();
            y += a[l] * ph.sin();
        }
        xs[j] = x;
        ys[j] = y;
        r_max = r_max.max(x.hypot(y));
    }
    let sc = (0.93 / r_max).min(1.20);
    for j in 0..N {
        let j1 = (j + 1) % N;
        let j2 = (j + 25) % N;
        ctx.add_seg(xs[j] * sc, ys[j] * sc, xs[j1] * sc, ys[j1] * sc, 0.88);
        ctx.add_seg(xs[j] * sc, ys[j] * sc, xs[j2] * sc, ys[j2] * sc, 0.28);
    }
}

fn build_spookweef(ctx: &mut DrawCtx, t: f64) {
    let s2 = 1.0 / SQRT2;
    let ql = q_exp(s2, 0.0, s2, u_clock(2, t));
    let qr = q_exp(0.0, 1.0, 0.0, u_clock(3, t));
    let (se_a, ce_a) = (PI / 7.0).sin_cos();
    let (se_b, ce_b) = (PI / 3.0).sin_cos();
    const N: usize = 48;
    let mut pts_a = [[0.0; 2]; N];
    let mut pts_b = [[0.0; 2]; N];
    for r in 0..12 {
        let (sb_a, cb_a) = (TAU * r as f64 / 12.0).sin_cos();
        let (sa_b, ca_b) = (TAU * (r as f64 + 0.5) / 12.0).sin_cos();
        for k in 0..N {
            let (ss, cs) = (TAU * k as f64 / N as f64).sin_cos();
            pts_a[k] = proj_d(q_mul(q_mul(ql, [ce_a * cs, ce_a * ss, se_a * cb_a, se_a * sb_a]), qr));
            pts_b[k] = proj_d(q_mul(q_mul(ql, [ce_b * ca_b, ce_b * sa_b, se_b * cs, se_b * ss]), qr));
        }
        for k in 0..N {
            let kn = (k + 1) % N;
            ctx.add_seg(pts_a[k][0], pts_a[k][1], pts_a[kn][0], pts_a[kn][1], 0.56);
            ctx.add_seg(pts_b[k][0], pts_b[k][1], pts_b[kn][0], pts_b[kn][1], 0.40);
        }
    }
}

pub fn build_pattern(pattern_idx: u32, t: f64, rot: f64, scale: f64, weight: f64) -> (usize, usize) {
    let mut ctx = DrawCtx::new(rot, scale, weight);
    match pattern_idx % PATTERN_COUNT {
        0 => build_dertigkroon(&mut ctx, t),
        1 => build_binnengewelf(&mut ctx, t),
        2 => build_lotus4d(&mut ctx, t),
        3 => build_wisselhart(&mut ctx, t),
        4 => build_keerwater(&mut ctx, t),
        5 => build_nadering(&mut ctx, t),
        6 => build_zeventij(&mut ctx, t),
        7 => build_guldendrift(&mut ctx, t),
        8 => build_scheefslot(&mut ctx, t),
        9 => build_splijtoog(&mut ctx, t),
        10 => build_zesadem(&mut ctx, t),
        _ => build_spookweef(&mut ctx, t),
    }
    unsafe {
        SEG_COUNT = ctx.seg_count;
        CIR_COUNT = ctx.cir_count;
    }
    (ctx.seg_count, ctx.cir_count)
}

pub fn seg_buf_ptr() -> *const f32 {
    std::ptr::addr_of!(SEG_BUF) as *const f32
}

pub fn cir_buf_ptr() -> *const f32 {
    std::ptr::addr_of!(CIR_BUF) as *const f32
}

pub fn last_counts() -> (usize, usize) {
    unsafe { (SEG_COUNT, CIR_COUNT) }
}

/// Deterministische FNV-1a 32-bit hash over UTF-8 bytes voor unieke geometrische omslagen.
pub fn fnv1a_hash(bytes: &[u8]) -> u32 {
    let mut h: u32 = 2166136261;
    for &b in bytes {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}
