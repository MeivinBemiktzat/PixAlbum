//! Tiny CPU inference engine for the bundled face models (.pxm).
pub mod img;
pub mod texture;
use std::io::{self, Read};
#[derive(Clone, Default)]
pub struct T { pub c: usize, pub h: usize, pub w: usize, pub d: Vec<f32> }
enum Op {
    Conv { a: usize, o: usize, oc: usize, ic: usize, k: usize, s: usize, p: usize, g: usize, w: Vec<f32>, b: Vec<f32> },
    Relu(usize, usize), Sig(usize, usize), PRelu(usize, usize, Vec<f32>), Pool(usize, usize, usize, usize), Up(usize, usize),
    Add(usize, usize, usize), Scale(usize, usize, Vec<f32>, Vec<f32>), Fc(usize, usize, usize, usize, Vec<f32>, Vec<f32>),
}
pub struct Net { n: usize, ops: Vec<Op>, outs: Vec<usize>, last: Vec<usize> }

fn half(h: u16) -> f32 {
    let s = ((h >> 15) as u32) << 31; let e = ((h >> 10) & 31) as u32; let m = (h & 1023) as u32;
    if e == 0 { let v = m as f32 * 5.9604645e-8; return if s != 0 { -v } else { v }; }
    f32::from_bits(s | ((e + 112) << 23) | (m << 13))
}
impl Net {
    pub fn load(path: &std::path::Path) -> io::Result<Net> {
        let mut b = vec![]; std::fs::File::open(path)?.read_to_end(&mut b)?;
        Self::parse(&b).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad model"))
    }
    fn parse(b: &[u8]) -> Option<Net> {
        if b.get(..4)? != b"PXM1" { return None; }
        let mut i = 4;
        fn u(b: &[u8], i: &mut usize) -> Option<usize> { let v = u32::from_le_bytes(b.get(*i..*i + 4)?.try_into().ok()?); *i += 4; Some(v as usize) }
        fn ws(b: &[u8], i: &mut usize, n: usize) -> Option<Vec<f32>> { let s = b.get(*i..*i + n * 2)?; *i += n * 2; Some(s.chunks_exact(2).map(|c| half(u16::from_le_bytes([c[0], c[1]]))).collect()) }
        let n = u(b, &mut i)?; let no = u(b, &mut i)?; let nout = u(b, &mut i)?;
        let mut outs = vec![]; for _ in 0..nout { outs.push(u(b, &mut i)?) }
        let mut ops = vec![]; let mut last = vec![0; n];
        for oi in 0..no {
            let k = *b.get(i)?; i += 1;
            let a = u(b, &mut i)?; let o = u(b, &mut i)?; let np = u(b, &mut i)?;
            let mut p = vec![]; for _ in 0..np { p.push(u(b, &mut i)?) }
            if a >= n || o >= n { return None; }
            last[a] = oi;
            ops.push(match k {
                b'C' => { let w = ws(b, &mut i, p[0] * p[1] * p[2] * p[2])?; let bi = ws(b, &mut i, p[0])?; Op::Conv { a, o, oc: p[0], ic: p[1], k: p[2], s: p[3], p: p[4], g: p[5], w, b: bi } }
                b'R' => Op::Relu(a, o), b'G' => Op::Sig(a, o),
                b'P' => Op::PRelu(a, o, ws(b, &mut i, p[0])?),
                b'M' => Op::Pool(a, o, p[0], p[1]), b'U' => Op::Up(a, o),
                b'A' => { last[p[0]] = oi; Op::Add(a, o, p[0]) }
                b'S' => { let m = ws(b, &mut i, p[0])?; Op::Scale(a, o, m, ws(b, &mut i, p[0])?) }
                b'F' => { let w = ws(b, &mut i, p[0] * p[1])?; Op::Fc(a, o, p[0], p[1], w, ws(b, &mut i, p[0])?) }
                _ => return None,
            });
        }
        for &o in &outs { last[o] = usize::MAX }
        Some(Net { n, ops, outs, last })
    }
    pub fn run(&self, input: T) -> Vec<T> {
        let mut v: Vec<T> = vec![T::default(); self.n];
        v[0] = input;
        for (oi, op) in self.ops.iter().enumerate() {
            // reuse the input buffer when this is its last use
            let grab = |v: &mut Vec<T>, a: usize| if self.last[a] == oi { std::mem::take(&mut v[a]) } else { v[a].clone() };
            match op {
                Op::Conv { a, o, oc, ic, k, s, p, g, w, b } => { let r = conv(&v[*a], *oc, *ic, *k, *s, *p, *g, w, b); if self.last[*a] == oi { v[*a] = T::default() } v[*o] = r }
                Op::Relu(a, o) => { let mut t = grab(&mut v, *a); for x in &mut t.d { *x = x.max(0.0) } v[*o] = t }
                Op::Sig(a, o) => { let mut t = grab(&mut v, *a); for x in &mut t.d { *x = 1.0 / (1.0 + (-*x).exp()) } v[*o] = t }
                Op::PRelu(a, o, s) => { let mut t = grab(&mut v, *a); let n = t.h * t.w; for (ch, &s) in t.d.chunks_exact_mut(n).zip(s) { for x in ch { let y = *x; *x = y.max(0.0) + s * y.min(0.0) } } v[*o] = t }
                Op::Scale(a, o, m, b) => { let mut t = grab(&mut v, *a); let n = t.h * t.w; for (i, ch) in t.d.chunks_exact_mut(n).enumerate() { for x in ch { *x = *x * m[i] + b[i] } } v[*o] = t }
                Op::Add(a, o, b) => { let mut t = v[*a].clone(); for (x, y) in t.d.iter_mut().zip(&v[*b].d) { *x += *y } v[*o] = t }
                Op::Pool(a, o, k, s) => {
                    let t = &v[*a]; let (h, w) = ((t.h - k) / s + 1, (t.w - k) / s + 1);
                    let mut r = T { c: t.c, h, w, d: Vec::with_capacity(t.c * h * w) };
                    for c in 0..t.c { let q = &t.d[c * t.h * t.w..]; for y in 0..h { for x in 0..w { let mut m = f32::MIN; for j in 0..*k { for i in 0..*k { m = m.max(q[(y * s + j) * t.w + x * s + i]) } } r.d.push(m) } } }
                    v[*o] = r;
                }
                Op::Up(a, o) => {
                    let t = &v[*a]; let mut r = T { c: t.c, h: t.h * 2, w: t.w * 2, d: Vec::with_capacity(t.d.len() * 4) };
                    for c in 0..t.c { for y in 0..t.h * 2 { let q = &t.d[c * t.h * t.w + (y / 2) * t.w..][..t.w]; for x in q { r.d.push(*x); r.d.push(*x) } } }
                    v[*o] = r;
                }
                Op::Fc(a, o, n, m, w, b) => {
                    let d = (0..*n).map(|i| b[i] + dot(&w[i * m..(i + 1) * m], &v[*a].d)).collect();
                    v[*o] = T { c: *n, h: 1, w: 1, d };
                }
            }
        }
        self.outs.iter().map(|&o| std::mem::take(&mut v[o])).collect()
    }
}
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8]; let n = a.len().min(b.len()); let m = n / 8 * 8;
    for (x, y) in a[..m].chunks_exact(8).zip(b[..m].chunks_exact(8)) { for i in 0..8 { s[i] += x[i] * y[i] } }
    s.iter().sum::<f32>() + a[m..n].iter().zip(&b[m..n]).map(|(x, y)| x * y).sum::<f32>()
}
/// Accumulates `n` packed 16-wide input rows into `M` output channels.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn kern_m<const M: usize>(n: usize, pack: *const f32, w: *const f32, stride: usize, bias: &[f32], out: *mut f32) {
    use std::arch::x86_64::*;
    let mut a = [_mm256_setzero_ps(); M]; let mut b = [_mm256_setzero_ps(); M];
    for k in 0..M { a[k] = _mm256_set1_ps(bias[k]); b[k] = a[k] }
    for i in 0..n {
        let (x, y) = (_mm256_loadu_ps(pack.add(i * 16)), _mm256_loadu_ps(pack.add(i * 16 + 8)));
        for k in 0..M { let v = _mm256_broadcast_ss(&*w.add(k * stride + i)); a[k] = _mm256_fmadd_ps(x, v, a[k]); b[k] = _mm256_fmadd_ps(y, v, b[k]) }
    }
    for k in 0..M { _mm256_storeu_ps(out.add(k * 16), a[k]); _mm256_storeu_ps(out.add(k * 16 + 8), b[k]) }
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn kern_avx(n: usize, p: *const f32, w: *const f32, s: usize, m: usize, bias: &[f32], out: &mut [f32; 96]) {
    let o = out.as_mut_ptr();
    match m { 1 => kern_m::<1>(n, p, w, s, bias, o), 2 => kern_m::<2>(n, p, w, s, bias, o), 3 => kern_m::<3>(n, p, w, s, bias, o), 4 => kern_m::<4>(n, p, w, s, bias, o), 5 => kern_m::<5>(n, p, w, s, bias, o), _ => kern_m::<6>(n, p, w, s, bias, o) }
}
#[cfg(target_arch = "aarch64")]
unsafe fn kern_n<const M: usize>(n: usize, pack: *const f32, w: *const f32, stride: usize, bias: &[f32], out: *mut f32) {
    use std::arch::aarch64::*;
    let mut a = [[vdupq_n_f32(0.0); 4]; M];
    for k in 0..M { a[k] = [vdupq_n_f32(bias[k]); 4] }
    for i in 0..n {
        let r = pack.add(i * 16); let x = [vld1q_f32(r), vld1q_f32(r.add(4)), vld1q_f32(r.add(8)), vld1q_f32(r.add(12))];
        for k in 0..M { let v = vdupq_n_f32(*w.add(k * stride + i)); for j in 0..4 { a[k][j] = vfmaq_f32(a[k][j], x[j], v) } }
    }
    for k in 0..M { for j in 0..4 { vst1q_f32(out.add(k * 16 + j * 4), a[k][j]) } }
}
#[cfg(target_arch = "aarch64")]
unsafe fn kern_neon(n: usize, p: *const f32, w: *const f32, s: usize, m: usize, bias: &[f32], out: &mut [f32; 96]) {
    let o = out.as_mut_ptr();
    match m { 1 => kern_n::<1>(n, p, w, s, bias, o), 2 => kern_n::<2>(n, p, w, s, bias, o), 3 => kern_n::<3>(n, p, w, s, bias, o), 4 => kern_n::<4>(n, p, w, s, bias, o), 5 => kern_n::<5>(n, p, w, s, bias, o), _ => kern_n::<6>(n, p, w, s, bias, o) }
}
fn kern(avx: bool, n: usize, pack: &[f32], w: &[f32], stride: usize, m: usize, bias: &[f32], out: &mut [f32; 96]) {
    #[cfg(target_arch = "x86_64")]
    if avx { assert!(pack.len() >= n * 16 && w.len() >= (m - 1) * stride + n && bias.len() >= m); unsafe { return kern_avx(n, pack.as_ptr(), w.as_ptr(), stride, m, bias, out) } }
    #[cfg(target_arch = "aarch64")]
    if avx { assert!(pack.len() >= n * 16 && w.len() >= (m - 1) * stride + n && bias.len() >= m); unsafe { return kern_neon(n, pack.as_ptr(), w.as_ptr(), stride, m, bias, out) } }
    let _ = avx;
    for k in 0..m {
        let mut a = [bias[k]; 16];
        for i in 0..n { let v = w[k * stride + i]; let r = &pack[i * 16..i * 16 + 16]; for x in 0..16 { a[x] += r[x] * v } }
        out[k * 16..k * 16 + 16].copy_from_slice(&a);
    }
}
#[allow(clippy::too_many_arguments)]
fn conv(t: &T, oc: usize, ic: usize, k: usize, s: usize, p: usize, g: usize, w: &[f32], b: &[f32]) -> T {
    #[cfg(target_arch = "x86_64")]
    let avx = is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma");
    #[cfg(not(target_arch = "x86_64"))]
    let avx = cfg!(target_arch = "aarch64"); // every ARM64 processor has NEON
    let (oh, ow) = ((t.h + 2 * p - k) / s + 1, (t.w + 2 * p - k) / s + 1);
    let mut out = vec![0f32; oc * oh * ow];
    let (n, og) = (ic * k * k, oc / g);
    let mut pack = vec![0f32; n * 16]; let mut buf = [0f32; 96];
    for gi in 0..g { for y in 0..oh { let mut x0 = 0; while x0 < ow {
        let bw = 16.min(ow - x0);
        // gather the input rows this block of 16 output columns depends on
        for c in 0..ic { for ky in 0..k {
            let sy = (y * s + ky) as isize - p as isize;
            for kx in 0..k {
                let d = &mut pack[((c * k + ky) * k + kx) * 16..][..16];
                if sy < 0 || sy >= t.h as isize { d.fill(0.0); continue; }
                let r = &t.d[((gi * ic + c) * t.h + sy as usize) * t.w..][..t.w];
                let sx = (x0 * s + kx) as isize - p as isize;
                if s == 1 && sx >= 0 && sx as usize + 16 <= t.w { d.copy_from_slice(&r[sx as usize..sx as usize + 16]) }
                else { for (i, v) in d.iter_mut().enumerate() { let q = sx + (i * s) as isize; *v = if q >= 0 && q < t.w as isize { r[q as usize] } else { 0.0 } } }
            }
        } }
        let mut o = 0; while o < og {
            let m = 6.min(og - o); let oo = gi * og + o;
            kern(avx, n, &pack, &w[oo * n..], n, m, &b[oo..], &mut buf);
            for j in 0..m { out[((oo + j) * oh + y) * ow + x0..][..bw].copy_from_slice(&buf[j * 16..j * 16 + bw]) }
            o += m;
        }
        x0 += 16;
    } } }
    T { c: oc, h: oh, w: ow, d: out }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The fast path of this processor must agree with the plain one.
    #[test]
    fn fast_path_agrees() {
        #[cfg(target_arch = "x86_64")]
        if !(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma")) { return }
        let mut q = 7u32; let mut f = |n: usize| (0..n).map(|_| { q = q.wrapping_mul(1664525).wrapping_add(1013904223); (q >> 8) as f32 / 8388608.0 - 1.0 }).collect::<Vec<f32>>();
        for n in [1, 9, 144] { for m in 1..=6 {
            let (p, w, b) = (f(n * 16), f(n * m), f(m)); let (mut x, mut y) = ([0f32; 96], [0f32; 96]);
            kern(true, n, &p, &w, n, m, &b, &mut x); kern(false, n, &p, &w, n, m, &b, &mut y);
            for i in 0..96 { assert!((x[i] - y[i]).abs() < 1e-4, "{n} {m} {i}: {} {}", x[i], y[i]) }
        } }
    }
}
