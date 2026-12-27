//! Minimal PDF 1.6 writer: one full-page JPEG per page, print boxes and crop marks.
use std::io::{self, Seek, Write};
pub struct Pdf<W: Write + Seek> { o: W, off: Vec<u64>, pages: Vec<usize>, title: String }
fn hexs(s: &str) -> String { let mut o = String::from("<FEFF"); for u in s.encode_utf16() { o += &format!("{u:04X}") } o + ">" }
impl<W: Write + Seek> Pdf<W> {
    pub fn new(mut o: W, title: &str) -> io::Result<Self> { o.write_all(b"%PDF-1.6\n%\xe2\xe3\xcf\xd3\n")?; Ok(Pdf { o, off: vec![0; 3], pages: vec![], title: title.into() }) }
    fn obj(&mut self) -> io::Result<usize> { let p = self.o.stream_position()?; self.off.push(p); let n = self.off.len(); write!(self.o, "{n} 0 obj\n")?; Ok(n) }
    fn at(&mut self, n: usize) -> io::Result<()> { self.off[n - 1] = self.o.stream_position()?; write!(self.o, "{n} 0 obj\n") }
    /// `w`,`h` are the trimmed size in mm; the picture covers the trimmed area plus `bleed` on every side.
    pub fn page(&mut self, jpg: &[u8], pw: u32, ph: u32, w: f32, h: f32, bleed: f32, marks: bool) -> io::Result<()> {
        let k = 72. / 25.4; let m = if marks { 8. } else { 0. }; let (iw, ih) = ((w + 2. * bleed) * k, (h + 2. * bleed) * k); let mk = m * k; let (fw, fh) = (iw + 2. * mk, ih + 2. * mk);
        let im = self.obj()?; write!(self.o, "<</Type/XObject/Subtype/Image/Width {pw}/Height {ph}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>stream\n", jpg.len())?; self.o.write_all(jpg)?; self.o.write_all(b"\nendstream\nendobj\n")?;
        let mut c = format!("q {iw:.3} 0 0 {ih:.3} {mk:.3} {mk:.3} cm /I Do Q\n");
        if marks { let b = mk + bleed * k; let l = 5. * k; c += "0.25 w 0 G\n"; for x in [b, fw - b] { c += &format!("{x:.3} 0 m {x:.3} {l:.3} l S {x:.3} {fh:.3} m {x:.3} {:.3} l S\n", fh - l) } for y in [b, fh - b] { c += &format!("0 {y:.3} m {l:.3} {y:.3} l S {fw:.3} {y:.3} m {:.3} {y:.3} l S\n", fw - l) } }
        let cs = self.obj()?; write!(self.o, "<</Length {}>>stream\n{c}endstream\nendobj\n", c.len())?;
        let t = mk + bleed * k; let p = self.obj()?; write!(self.o, "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {fw:.3} {fh:.3}]/BleedBox[{mk:.3} {mk:.3} {:.3} {:.3}]/TrimBox[{t:.3} {t:.3} {:.3} {:.3}]/Resources<</XObject<</I {im} 0 R>>>>/Contents {cs} 0 R>>\nendobj\n", fw - mk, fh - mk, fw - t, fh - t)?; self.pages.push(p); Ok(())
    }
    pub fn finish(mut self) -> io::Result<()> {
        self.at(1)?; write!(self.o, "<</Type/Catalog/Pages 2 0 R/ViewerPreferences<</Direction/R2L/DisplayDocTitle true>>/PageLayout/TwoPageRight/Lang(he-IL)>>\nendobj\n")?;
        self.at(2)?; let k: Vec<String> = self.pages.iter().map(|p| format!("{p} 0 R")).collect(); write!(self.o, "<</Type/Pages/Count {}/Kids[{}]>>\nendobj\n", k.len(), k.join(" "))?;
        self.at(3)?; let t = hexs(&self.title); write!(self.o, "<</Title{t}/Creator(PixAlbum)/Producer(PixAlbum)>>\nendobj\n")?;
        let x = self.o.stream_position()?; write!(self.o, "xref\n0 {}\n0000000000 65535 f \n", self.off.len() + 1)?; for o in &self.off { write!(self.o, "{o:010} 00000 n \n")? } write!(self.o, "trailer\n<</Size {}/Root 1 0 R/Info 3 0 R>>\nstartxref\n{x}\n%%EOF\n", self.off.len() + 1)?; self.o.flush()
    }
}
