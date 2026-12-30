//! Image decoding and encoding on macOS, Linux and Android.
use crate::gfx::Pix;
use std::path::Path;
type Res<T> = Result<T, String>;

fn is_heic(b: &[u8]) -> bool { b.len() > 12 && &b[4..8] == b"ftyp" && [&b"heic"[..], b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1", b"heif"].contains(&&b[8..12]) }
fn head(p: &Path) -> Res<Vec<u8>> { use std::io::Read; let mut v = vec![]; std::fs::File::open(p).and_then(|f| f.take(32).read_to_end(&mut v)).map_err(|e| e.to_string())?; Ok(v) }
fn reader(p: &Path) -> Res<image::ImageReader<std::io::BufReader<std::fs::File>>> { image::ImageReader::open(p).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string()) }
/// Decodes a file so that its longer side is at most `max` px, as stored.
pub fn read(p: &Path, max: u32) -> Res<Pix> {
    if is_heic(&head(p)?) { let d = std::fs::read(p).map_err(|e| e.to_string())?; let i = heic_decoder::decode(&d).map_err(|e| e.to_string())?; drop(d); let c = i.to_rgba8().map_err(|e| e.to_string())?; return Ok(scale(&c.data, c.width as usize, c.height as usize, 4, max)); }
    let i = reader(p)?.decode().map_err(|e| e.to_string())?; let (w, h) = (i.width() as usize, i.height() as usize);
    match i { image::DynamicImage::ImageRgb8(b) => Ok(scale(b.as_raw(), w, h, 3, max)), image::DynamicImage::ImageLuma8(b) => Ok(scale(b.as_raw(), w, h, 1, max)), i => Ok(scale(i.into_rgba8().as_raw(), w, h, 4, max)) }
}
/// Pixel size of the stored image.
pub fn size(p: &Path) -> Res<(u32, u32)> { if is_heic(&head(p)?) { let i = heic_decoder::probe(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?; return Ok((i.width as u32, i.height as u32)); } reader(p)?.into_dimensions().map_err(|e| e.to_string()) }

/// Averages `c`-channel pixels down to at most `max` and returns premultiplied BGRA.
fn scale(s: &[u8], w: usize, h: usize, c: usize, max: u32) -> Pix {
    let k = (max as f64 / w.max(h) as f64).min(1.); let (nw, nh) = (((w as f64 * k).round() as usize).max(1), ((h as f64 * k).round() as usize).max(1)); let get = |p: &[u8]| -> [f32; 4] { match c { 1 => [p[0] as f32, p[0] as f32, p[0] as f32, 255.], 3 => [p[2] as f32, p[1] as f32, p[0] as f32, 255.], _ => { let a = p[3] as f32 / 255.; [p[2] as f32 * a, p[1] as f32 * a, p[0] as f32 * a, p[3] as f32] } } };
    if nw == w && nh == h { let mut d = Vec::with_capacity(w * h * 4); for p in s.chunks_exact(c) { d.extend(get(p).map(|v| (v + 0.5) as u8)) } return Pix { w: w as u32, h: h as u32, d }; }
    // every source pixel is shared between at most two target columns and rows
    let cuts = |n: usize, m: usize| -> Vec<(usize, f32)> { let q = m as f64 / n as f64; (0..n).map(|i| { let (a, b) = (i as f64 * q, (i + 1) as f64 * q); let j = (a as usize).min(m - 1); let e = (j + 1) as f64; (j, if b <= e || j + 1 >= m { 1. } else { ((e - a) / q) as f32 }) }).collect() }; let (cx, cy) = (cuts(w, nw), cuts(h, nh)); let norm = (nw as f64 / w as f64 * nh as f64 / h as f64) as f32;
    let mut d = vec![0u8; nw * nh * 4]; let mut acc = vec![[0f32; 4]; (nh.min(2) + 1) * nw]; let mut row = vec![[0f32; 4]; nw + 1]; let mut at = 0; let put = |d: &mut [u8], y: usize, a: &[[f32; 4]]| for (o, v) in d[y * nw * 4..(y + 1) * nw * 4].chunks_exact_mut(4).zip(a) { for i in 0..4 { o[i] = (v[i] * norm + 0.5).min(255.) as u8 } };
    for y in 0..h { row.fill([0.; 4]); for (p, (j, f)) in s[y * w * c..(y + 1) * w * c].chunks_exact(c).zip(&cx) { let v = get(p); let q = &mut row[*j]; for i in 0..4 { q[i] += v[i] * f } if *f < 1. { let q = &mut row[*j + 1]; for i in 0..4 { q[i] += v[i] * (1. - f) } } }
        let (j, f) = cy[y]; if j > at { put(&mut d, at, &acc[..nw]); acc.copy_within(nw..2 * nw, 0); acc[nw..2 * nw].fill([0.; 4]); at = j } for x in 0..nw { for i in 0..4 { acc[x][i] += row[x][i] * f } } if f < 1. { for x in 0..nw { for i in 0..4 { acc[nw + x][i] += row[x][i] * (1. - f) } } } }
    put(&mut d, at, &acc[..nw]); Pix { w: nw as u32, h: nh as u32, d }
}
/// Makes a picture small enough for the graphics card.
pub fn shrink(p: &Pix, max: u32) -> Pix { let mut s = p.d.clone(); for q in s.chunks_exact_mut(4) { q.swap(0, 2) } let mut o = scale(&s, p.w as usize, p.h as usize, 4, max); if p.d.chunks_exact(4).any(|q| q[3] < 255) { for (y, r) in o.d.chunks_exact_mut(o.w as usize * 4).enumerate() { for (x, q) in r.chunks_exact_mut(4).enumerate() { let i = ((y * p.h as usize / o.h as usize) * p.w as usize + x * p.w as usize / o.w as usize) * 4; q.copy_from_slice(&p.d[i..i + 4]) } } } o }
/// Enlarges with a smooth cubic filter.
pub fn grow(p: &Pix, nw: u32, nh: u32) -> Res<Pix> {
    let (w, h, nw, nh) = (p.w as usize, p.h as usize, nw.max(1) as usize, nh.max(1) as usize); let tab = |n: usize, m: usize| -> Vec<[(usize, f32); 4]> { (0..n).map(|i| { let s = (i as f32 + 0.5) * m as f32 / n as f32 - 0.5; let b = s.floor(); let t = s - b; let k = |x: f32| { let x = x.abs(); if x < 1. { 1.5 * x * x * x - 2.5 * x * x + 1. } else if x < 2. { -0.5 * x * x * x + 2.5 * x * x - 4. * x + 2. } else { 0. } }; std::array::from_fn(|j| ((b as isize + j as isize - 1).clamp(0, m as isize - 1) as usize, k(t - (j as f32 - 1.)))) }).collect() }; let (tx, ty) = (tab(nw, w), tab(nh, h));
    let mut a = vec![0f32; nw * h * 4]; for y in 0..h { for (x, t) in tx.iter().enumerate() { for c in 0..4 { a[(y * nw + x) * 4 + c] = t.iter().map(|(i, k)| p.d[(y * w + i) * 4 + c] as f32 * k).sum() } } }
    let mut d = vec![0u8; nw * nh * 4]; for (y, t) in ty.iter().enumerate() { for x in 0..nw * 4 { d[y * nw * 4 + x] = (t.iter().map(|(i, k)| a[i * nw * 4 + x] * k).sum::<f32>() + 0.5).clamp(0., 255.) as u8 } } Ok(Pix { w: nw as u32, h: nh as u32, d }) }
/// Encodes opaque BGRA pixels. `png` selects lossless output; otherwise JPEG with `q` quality.
pub fn encode(p: &Pix, png: bool, q: f32, dpi: f64) -> Res<Vec<u8>> {
    let mut o = vec![]; if png { let mut e = png::Encoder::new(&mut o, p.w, p.h); e.set_color(png::ColorType::Rgb); let k = (dpi / 0.0254).round() as u32; e.set_pixel_dims(Some(png::PixelDimensions { xppu: k, yppu: k, unit: png::Unit::Meter })); let mut w = e.write_header().map_err(|e| e.to_string())?; let d: Vec<u8> = p.d.chunks_exact(4).flat_map(|q| [q[2], q[1], q[0]]).collect(); w.write_image_data(&d).map_err(|e| e.to_string())?; w.finish().map_err(|e| e.to_string())?; }
    else { let mut e = jpeg_encoder::Encoder::new(&mut o, (q * 100.).round().clamp(1., 100.) as u8); e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1); let k = dpi.round() as u16; e.set_density(jpeg_encoder::PixelDensity::dpi(k)); e.encode(&p.d, p.w as u16, p.h as u16, jpeg_encoder::ColorType::Bgra).map_err(|e| e.to_string())?; } Ok(o)
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn scaling() { let d: Vec<u8> = (0..100 * 60).flat_map(|i| { let x = i % 100; [if x < 50 { 200 } else { 100 }, 40, 7] }).collect(); let p = scale(&d, 100, 60, 3, 30); assert_eq!((p.w, p.h), (30, 18)); assert_eq!(&p.d[..4], &[7, 40, 200, 255]); assert_eq!(&p.d[(17 * 30 + 29) * 4..], &[7, 40, 100, 255]); let g = grow(&p, 60, 36).unwrap(); assert_eq!(&g.d[..4], &[7, 40, 200, 255]) } }
