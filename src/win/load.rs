//! Image decoding and encoding through the Windows Imaging Component.
use crate::gfx::Pix;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;

thread_local! { static WIC: std::cell::RefCell<Option<IWICImagingFactory>> = const { std::cell::RefCell::new(None) }; }
pub fn wic() -> Result<IWICImagingFactory> { WIC.with(|w| { let mut w = w.borrow_mut(); if w.is_none() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); *w = Some(CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?) } } Ok(w.clone().unwrap()) }) }

/// Decodes a file so that its longer side is at most `max` px, as stored.
pub fn read(path: &Path, max: u32) -> Result<Pix> { unsafe {
    let f = wic()?; let d = f.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?; let fr = d.GetFrame(0)?;
    let (mut w, mut h) = (0, 0); fr.GetSize(&mut w, &mut h)?; let mut src: IWICBitmapSource = fr.cast()?;
    if w.max(h) > max { let k = max as f64 / w.max(h) as f64; let (nw, nh) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1)); let s = f.CreateBitmapScaler()?; s.Initialize(&src, nw, nh, WICBitmapInterpolationModeFant)?; src = s.cast()?; w = nw; h = nh }
    let c = f.CreateFormatConverter()?; c.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
    let mut b = vec![0u8; w as usize * h as usize * 4]; c.CopyPixels(std::ptr::null(), w * 4, &mut b)?; Ok(Pix { w, h, d: b })
} }
/// Pixel size of the stored image (before orientation).
pub fn size(path: &Path) -> Result<(u32, u32)> { unsafe { let f = wic()?; let d = f.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?; let fr = d.GetFrame(0)?; let (mut w, mut h) = (0, 0); fr.GetSize(&mut w, &mut h)?; Ok((w, h)) } }
/// Enlarges with a smooth cubic filter.
pub fn grow(p: &Pix, nw: u32, nh: u32) -> Result<Pix> { unsafe {
    let f = wic()?; let b = f.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppPBGRA, p.w * 4, &p.d)?; let s = f.CreateBitmapScaler()?; if s.Initialize(&b, nw, nh, WICBitmapInterpolationModeHighQualityCubic).is_err() { s.Initialize(&b, nw, nh, WICBitmapInterpolationModeCubic)? }
    let mut d = vec![0u8; (nw * nh * 4) as usize]; s.CopyPixels(std::ptr::null(), nw * 4, &mut d)?; Ok(Pix { w: nw, h: nh, d })
} }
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
