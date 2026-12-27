//! Reads the header of a GGUF model file.
use std::io::{BufReader, Error, Read};
#[derive(Default, Debug, Clone)]
pub struct Info { pub arch: String, pub name: String, pub kind: String }
/// Returns None when the file is not a readable GGUF model.
pub fn info(p: &std::path::Path) -> Option<Info> { std::fs::File::open(p).ok().and_then(|f| parse(&mut BufReader::new(f))) }
fn num<const N: usize>(r: &mut dyn Read) -> Option<[u8; N]> { let mut b = [0; N]; r.read_exact(&mut b).ok()?; Some(b) }
fn u32_(r: &mut dyn Read) -> Option<u32> { num(r).map(u32::from_le_bytes) }
fn u64_(r: &mut dyn Read) -> Option<u64> { num(r).map(u64::from_le_bytes) }
fn skip(r: &mut dyn Read, n: u64) -> Option<()> { if n > 1 << 24 { return None; } let k: Result<u64, Error> = std::io::copy(&mut r.take(n), &mut std::io::sink()); (k.ok()? == n).then_some(()) }
fn text(r: &mut dyn Read) -> Option<String> { let n = u64_(r)?; if n > 1 << 20 { return None; } let mut b = vec![0; n as usize]; r.read_exact(&mut b).ok()?; Some(String::from_utf8_lossy(&b).into_owned()) }
fn size(t: u32) -> Option<u64> { Some(match t { 0 | 1 | 7 => 1, 2 | 3 => 2, 4..=6 => 4, 10..=12 => 8, _ => return None }) }
pub fn parse(r: &mut dyn Read) -> Option<Info> {
    if &num::<4>(r)? != b"GGUF" || !(2..=3).contains(&u32_(r)?) { return None; } let _ = u64_(r)?; let n = u64_(r)?; let mut o = Info::default();
    // general.* comes first; long tokenizer tables follow and are not needed
    for _ in 0..n.min(200) {
        let k = text(r)?; if k.starts_with("tokenizer.") { break; } let t = u32_(r)?;
        match t { 8 => { let v = text(r)?; match k.as_str() { "general.architecture" => o.arch = v, "general.name" => o.name = v, "general.type" => o.kind = v, _ => {} } }
            9 => { let e = u32_(r)?; let c = u64_(r)?; if e == 8 { for _ in 0..c.min(100_000) { let l = u64_(r)?; skip(r, l)? } } else { skip(r, size(e)?.checked_mul(c)?)? } }
            t => skip(r, size(t)?)? }
    }
    if o.arch.is_empty() { None } else { Some(o) }
}
/// The part of a file name that identifies the model, without size and precision marks.
pub fn core(name: &str) -> String {
    let n = name.to_lowercase().replace("mmproj", "").replace(".gguf", ""); let mut v = vec![];
    for t in n.split(['-', '_', '.', ' ']).filter(|t| !t.is_empty()) { let q = ["q", "iq", "f", "bf", "ud"].iter().any(|p| t.strip_prefix(p).is_some_and(|x| x.is_empty() || x.starts_with(|c: char| c.is_ascii_digit()))); if q { break; } if t != "model" && t != "gguf" { v.push(t) } } v.join("-")
}
/// Finds the vision companion (mmproj) of a model among the files of its folder.
pub fn companion<'a>(model: &str, files: &'a [String]) -> Option<&'a String> {
    let g: Vec<&String> = files.iter().filter(|f| f.to_lowercase().ends_with(".gguf")).collect(); let mm: Vec<&&String> = g.iter().filter(|f| f.to_lowercase().contains("mmproj")).collect(); let c = core(model);
    if let Some(m) = mm.iter().find(|f| { let k = core(f); !k.is_empty() && k == c }) { return Some(m); }
    // a folder that holds one model only: its projector often has a generic name
    let mut o: Vec<String> = g.iter().filter(|f| !f.to_lowercase().contains("mmproj")).map(|f| core(f)).collect(); o.dedup(); if o.len() == 1 && mm.len() == 1 && core(mm[0]).is_empty() { return Some(mm[0]); } None
}
/// Models split into several files are opened through the first one.
pub fn first_part(name: &str) -> String { if let Some(i) = name.find("-of-") { if i >= 6 && name.is_char_boundary(i - 5) && name[i - 5..i].bytes().all(|c| c.is_ascii_digit()) { return format!("{}00001{}", &name[..i - 5], &name[i..]); } } name.into() }
#[cfg(test)]
mod tests { use super::*;
    fn s(v: &mut Vec<u8>, t: &str) { v.extend((t.len() as u64).to_le_bytes()); v.extend(t.as_bytes()) }
    #[test] fn header() { let mut v = b"GGUF".to_vec(); v.extend(3u32.to_le_bytes()); v.extend(5u64.to_le_bytes()); v.extend(4u64.to_le_bytes());
        s(&mut v, "general.architecture"); v.extend(8u32.to_le_bytes()); s(&mut v, "qwen2"); s(&mut v, "general.tags"); v.extend(9u32.to_le_bytes()); v.extend(8u32.to_le_bytes()); v.extend(2u64.to_le_bytes()); s(&mut v, "a"); s(&mut v, "bc");
        s(&mut v, "x"); v.extend(4u32.to_le_bytes()); v.extend(7u32.to_le_bytes()); s(&mut v, "general.name"); v.extend(8u32.to_le_bytes()); s(&mut v, "מודל");
        let i = parse(&mut &v[..]).unwrap(); assert_eq!((i.arch.as_str(), i.name.as_str()), ("qwen2", "מודל")); for n in 0..v.len() { assert!(parse(&mut &v[..n]).is_none()) } assert!(parse(&mut &b"PK\x03\x04aaaaaaaaaaaaaaaaaaaaaaaaaaa"[..]).is_none()) }
    #[test] fn names() { let f = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let d = f(&["Qwen3-VL-4B-Instruct-Q4_K_M.gguf", "mmproj-Qwen3-VL-4B-Instruct-F16.gguf", "gemma-3-4b-it-Q4_K_M.gguf", "a.txt"]); assert_eq!(companion("Qwen3-VL-4B-Instruct-Q4_K_M.gguf", &d), Some(&d[1])); assert_eq!(companion("gemma-3-4b-it-Q4_K_M.gguf", &d), None);
        let d = f(&["gemma-3-4b-it-Q4_K_M.gguf", "mmproj-model-f16.gguf"]); assert_eq!(companion(&d[0], &d), Some(&d[1])); assert_eq!(first_part("m-00003-of-00004.gguf"), "m-00001-of-00004.gguf"); assert_eq!(first_part("מ-of-a.gguf"), "מ-of-a.gguf") }
}
