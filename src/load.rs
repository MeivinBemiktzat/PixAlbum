//! Image decoding through the Windows Imaging Component, colour filters and encoders.
use crate::gfx::Pix;
use crate::img::Rgb;
use crate::model::Bg;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;

thread_local! { static WIC: std::cell::RefCell<Option<IWICImagingFactory>> = const { std::cell::RefCell::new(None) }; }
pub fn wic() -> Result<IWICImagingFactory> { WIC.with(|w| { let mut w = w.borrow_mut(); if w.is_none() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); *w = Some(CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?) } } Ok(w.clone().unwrap()) }) }

/// Decodes a file so that its longer side is at most `max` px; applies the EXIF orientation.
pub fn decode(path: &Path, orient: u8, max: u32) -> Result<Pix> { unsafe {
    let f = wic()?; let d = f.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?; let fr = d.GetFrame(0)?;
    let (mut w, mut h) = (0, 0); fr.GetSize(&mut w, &mut h)?; let mut src: IWICBitmapSource = fr.cast()?;
    if w.max(h) > max { let k = max as f64 / w.max(h) as f64; let (nw, nh) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1)); let s = f.CreateBitmapScaler()?; s.Initialize(&src, nw, nh, WICBitmapInterpolationModeFant)?; src = s.cast()?; w = nw; h = nh }
    let c = f.CreateFormatConverter()?; c.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
    let mut b = vec![0u8; w as usize * h as usize * 4]; c.CopyPixels(std::ptr::null(), w * 4, &mut b)?; Ok(orient_pix(Pix { w, h, d: b }, orient))
} }
/// Pixel size of the stored image (before orientation).
pub fn size(path: &Path) -> Result<(u32, u32)> { unsafe { let f = wic()?; let d = f.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?; let fr = d.GetFrame(0)?; let (mut w, mut h) = (0, 0); fr.GetSize(&mut w, &mut h)?; Ok((w, h)) } }
fn orient_pix(p: Pix, o: u8) -> Pix {
    if !(2..=8).contains(&o) { return p; } let (w, h) = (p.w as usize, p.h as usize); let (nw, nh) = if o >= 5 { (h, w) } else { (w, h) }; let mut d = vec![0u8; p.d.len()];
    for y in 0..nh { for x in 0..nw { let (sx, sy) = match o { 2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y), 5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) }; let (a, b) = ((y * nw + x) * 4, (sy * w + sx) * 4); d[a..a + 4].copy_from_slice(&p.d[b..b + 4]) } }
    Pix { w: nw as u32, h: nh as u32, d }
}
pub fn rgb(p: &Pix) -> Rgb { let mut d = Vec::with_capacity(p.d.len() / 4 * 3); for q in p.d.chunks_exact(4) { d.extend_from_slice(&[q[2], q[1], q[0]]) } Rgb { w: p.w as usize, h: p.h as usize, d } }
pub fn filter(p: &mut Pix, k: u8) {
    if k == 0 { return; }
    for q in p.d.chunks_exact_mut(4) {
        let (b, g, r) = (q[0] as f32, q[1] as f32, q[2] as f32); let l = 0.299 * r + 0.587 * g + 0.114 * b; let sat = |s: f32| (l + (r - l) * s, l + (g - l) * s, l + (b - l) * s); let con = |v: f32, c: f32| (v - 128.) * c + 128.;
        let (r, g, b) = match k { 1 => { let v = con(l, 1.12); (v, v, v) } 2 => { let v = con(l, 0.96); (v * 0.82 + 58., v * 0.76 + 42., v * 0.64 + 24.) } 3 => (r * 1.05 + 6., g * 1.01 + 2., b * 0.9), 4 => (r * 0.92, g, b * 1.06 + 6.), 5 => { let (r, g, b) = sat(1.28); (con(r, 1.06), con(g, 1.06), con(b, 1.06)) } 6 => { let (r, g, b) = sat(0.72); (r * 0.86 + 30., g * 0.86 + 28., b * 0.86 + 28.) } 7 => { let (r, g, b) = sat(0.92); (con(r, 1.3), con(g, 1.3), con(b, 1.3)) } _ => (255. * (r / 255.).powf(0.8), 255. * (g / 255.).powf(0.8), 255. * (b / 255.).powf(0.8)) };
        q[0] = b.clamp(0., 255.) as u8; q[1] = g.clamp(0., 255.) as u8; q[2] = r.clamp(0., 255.) as u8;
    }
}
/// Upscales small sticker art with a smooth cubic so that it stays clean in print.
pub fn sticker(path: &Path, px: u32) -> Result<Pix> { unsafe {
    let (w, h) = size(path)?; let m = w.max(h); if px <= m { return decode(path, 1, px.max(64)); } let k = (px as f32 / m as f32).min(4.); let (nw, nh) = ((w as f32 * k) as u32, (h as f32 * k) as u32);
    let p = decode(path, 1, m)?; let f = wic()?; let b = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppPBGRA, p.w * 4, &p.d)?; let s = f.CreateBitmapScaler()?; if s.Initialize(&b, nw, nh, WICBitmapInterpolationModeHighQualityCubic).is_err() { s.Initialize(&b, nw, nh, WICBitmapInterpolationModeCubic)? }
    let mut d = vec![0u8; (nw * nh * 4) as usize]; s.CopyPixels(std::ptr::null(), nw * 4, &mut d)?; for q in d.chunks_exact_mut(4) { let a = q[3]; for c in 0..3 { q[c] = q[c].min(a) } } Ok(Pix { w: nw, h: nh, d })
} }
/// Page background, including the bleed area.
pub fn background(bg: &Bg, w: f32, h: f32, bleed: f32, pw: u32, ph: u32, photo: Option<(&Path, u8)>) -> Pix {
    if bg.photo >= 0 { if let Some((p, o)) = photo { if let Ok(mut s) = decode(p, o, 160) {
        for _ in 0..3 { blur(&mut s, 7) } let src = rgb(&s); let (tw, th) = (pw.min(900), (ph as f32 * pw.min(900) as f32 / pw as f32) as u32); let k = (src.w as f32 / tw as f32).min(src.h as f32 / th as f32); let (ox, oy) = ((src.w as f32 - tw as f32 * k) / 2., (src.h as f32 - th as f32 * k) / 2.); let t = bg.c[0]; let tc = [(t & 255) as f32, ((t >> 8) & 255) as f32, ((t >> 16) & 255) as f32]; let mut d = Vec::with_capacity((tw * th * 4) as usize);
        for y in 0..th { for x in 0..tw { let c = src.sample(ox + x as f32 * k, oy + y as f32 * k); for i in 0..3 { d.push((c[2 - i] * 0.62 + tc[i] * 0.38) as u8) } d.push(255) } } return Pix { w: tw, h: th, d };
    } } }
    Pix { w: pw, h: ph, d: crate::texture::render(bg, w, h, bleed, pw as usize, ph as usize) }
}
fn blur(p: &mut Pix, r: i32) { let (w, h) = (p.w as i32, p.h as i32); for pass in 0..2 { let s = p.d.clone(); let (n, m, sn, sm) = if pass == 0 { (h, w, w * 4, 4) } else { (w, h, 4, w * 4) }; for a in 0..n { for b in 0..m { for c in 0..3 { let mut t = 0u32; for k in -r..=r { t += s[(a * sn + (b + k).clamp(0, m - 1) * sm + c) as usize] as u32 } p.d[(a * sn + b * sm + c) as usize] = (t / (2 * r + 1) as u32) as u8 } } } } }

/// Encodes opaque BGRA pixels. `png` selects lossless output; otherwise JPEG with `q` quality.
pub fn encode(p: &Pix, png: bool, q: f32, dpi: f64) -> Result<Vec<u8>> { unsafe {
    let f = wic()?; let st = CreateStreamOnHGlobal(windows::Win32::Foundation::HGLOBAL::default(), true)?; let e = f.CreateEncoder(if png { &GUID_ContainerFormatPng } else { &GUID_ContainerFormatJpeg }, std::ptr::null())?; e.Initialize(&st, WICBitmapEncoderNoCache)?;
    let mut fr = None; let mut bag = None; e.CreateNewFrame(&mut fr, &mut bag)?; let fr = fr.unwrap();
    if !png { if let Some(b) = &bag { let mut n = HSTRING::from("ImageQuality").as_wide().to_vec(); n.push(0); let o = PROPBAG2 { pstrName: PWSTR(n.as_mut_ptr()), ..Default::default() }; let v = windows::core::VARIANT::from(q); let _ = b.Write(1, &o, &v); let mut n = HSTRING::from("JpegYCrCbSubsampling").as_wide().to_vec(); n.push(0); let o = PROPBAG2 { pstrName: PWSTR(n.as_mut_ptr()), ..Default::default() }; let v = windows::core::VARIANT::from(WICJpegYCrCbSubsampling444.0 as u8); let _ = b.Write(1, &o, &v); } }
    fr.Initialize(bag.as_ref())?; fr.SetSize(p.w, p.h)?; let _ = fr.SetResolution(dpi, dpi); let mut pf = GUID_WICPixelFormat24bppBGR; fr.SetPixelFormat(&mut pf)?;
    let mut d = Vec::with_capacity((p.w * p.h * 3) as usize); let st4 = (p.w as usize * 3).div_ceil(4) * 4; for r in p.d.chunks_exact(p.w as usize * 4) { for q in r.chunks_exact(4) { d.extend_from_slice(&q[..3]) } d.resize(d.len().div_ceil(4) * 4, 0) }
    if pf == GUID_WICPixelFormat24bppBGR { fr.WritePixels(p.h, st4 as u32, &d)? } else { let b = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat24bppBGR, st4 as u32, &d)?; fr.WriteSource(&b, std::ptr::null())? }
    fr.Commit()?; e.Commit()?; let mut n = 0u64; st.Seek(0, STREAM_SEEK_END, Some(&mut n))?; st.Seek(0, STREAM_SEEK_SET, None)?; let mut o = vec![0u8; n as usize]; let mut got = 0; st.Read(o.as_mut_ptr() as _, n as u32, Some(&mut got)).ok()?; o.truncate(got as usize); Ok(o)
} }
