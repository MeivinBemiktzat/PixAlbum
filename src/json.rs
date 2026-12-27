//! Minimal JSON reader / writer.
#[derive(Clone, Debug, PartialEq)]
pub enum J { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>) }
static NULL: J = J::Null;

impl J {
    pub fn get(&self, k: &str) -> &J {
        if let J::Obj(o) = self { for (a, v) in o { if a == k { return v; } } }
        &NULL
    }
    pub fn at(&self, i: usize) -> &J { if let J::Arr(a) = self { a.get(i).unwrap_or(&NULL) } else { &NULL } }
    pub fn arr(&self) -> &[J] { if let J::Arr(a) = self { a } else { &[] } }
    pub fn num(&self) -> Option<f64> {
        match self { J::Num(n) => Some(*n), J::Str(s) => s.trim().parse().ok(), _ => None }
    }
    pub fn f(&self, d: f32) -> f32 { self.num().map(|x| x as f32).unwrap_or(d) }
    pub fn i(&self, d: i64) -> i64 { self.num().map(|x| x as i64).unwrap_or(d) }
    pub fn b(&self, d: bool) -> bool { if let J::Bool(b) = self { *b } else { d } }
    pub fn s(&self) -> &str { if let J::Str(s) = self { s } else { "" } }
    pub fn string(&self) -> String { self.s().to_string() }
    pub fn parse(s: &str) -> Option<J> {
        let mut p = P { b: s.as_bytes(), i: 0, depth: 0 };
        let v = p.val()?;
        p.ws();
        if p.i == p.b.len() { Some(v) } else { None }
    }
    pub fn dump(&self) -> String { let mut s = String::new(); self.w(&mut s); s }
    fn w(&self, o: &mut String) {
        match self {
            J::Null => o.push_str("null"),
            J::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
            J::Num(n) => {
                if !n.is_finite() { o.push('0') }
                else if n.fract() == 0.0 && n.abs() < 1e15 { o.push_str(&(*n as i64).to_string()) }
                else { o.push_str(&((*n * 1e5).round() / 1e5).to_string()) }
            }
            J::Str(s) => esc(s, o),
            J::Arr(a) => { o.push('['); for (i, v) in a.iter().enumerate() { if i > 0 { o.push(',') } v.w(o) } o.push(']') }
            J::Obj(a) => { o.push('{'); for (i, (k, v)) in a.iter().enumerate() { if i > 0 { o.push(',') } esc(k, o); o.push(':'); v.w(o) } o.push('}') }
        }
    }
}
fn esc(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"), '\t' => o.push_str("\\t"),
            c if (c as u32) < 32 => { o.push_str("\\u00"); let h = b"0123456789abcdef"; o.push(h[(c as usize) >> 4] as char); o.push(h[c as usize & 15] as char) }
            c => o.push(c),
        }
    }
    o.push('"');
}
impl From<f32> for J { fn from(v: f32) -> J { J::Num(v as f64) } }
impl From<f64> for J { fn from(v: f64) -> J { J::Num(v) } }
impl From<i64> for J { fn from(v: i64) -> J { J::Num(v as f64) } }
impl From<i32> for J { fn from(v: i32) -> J { J::Num(v as f64) } }
impl From<u32> for J { fn from(v: u32) -> J { J::Num(v as f64) } }
impl From<u8> for J { fn from(v: u8) -> J { J::Num(v as f64) } }
impl From<usize> for J { fn from(v: usize) -> J { J::Num(v as f64) } }
impl From<bool> for J { fn from(v: bool) -> J { J::Bool(v) } }
impl From<&str> for J { fn from(v: &str) -> J { J::Str(v.into()) } }
impl From<String> for J { fn from(v: String) -> J { J::Str(v) } }
impl From<&String> for J { fn from(v: &String) -> J { J::Str(v.clone()) } }
impl From<Vec<J>> for J { fn from(v: Vec<J>) -> J { J::Arr(v) } }
#[macro_export]
macro_rules! obj { ($($k:expr => $v:expr),* $(,)?) => { $crate::json::J::Obj(vec![$(($k.to_string(), $crate::json::J::from($v))),*]) } }
#[macro_export]
macro_rules! arr { ($($v:expr),* $(,)?) => { $crate::json::J::Arr(vec![$($crate::json::J::from($v)),*]) } }

struct P<'a> { b: &'a [u8], i: usize, depth: u32 }
impl<'a> P<'a> {
    fn ws(&mut self) { while self.i < self.b.len() && self.b[self.i] <= 32 { self.i += 1 } }
    fn lit(&mut self, s: &str, v: J) -> Option<J> { if self.b[self.i..].starts_with(s.as_bytes()) { self.i += s.len(); Some(v) } else { None } }
    fn val(&mut self) -> Option<J> {
        self.ws();
        self.depth += 1;
        if self.depth > 200 { return None; }
        let r = match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1; let mut o = vec![]; self.ws();
                if *self.b.get(self.i)? == b'}' { self.i += 1; Some(J::Obj(o)) } else {
                    loop {
                        self.ws(); let k = self.st()?; self.ws();
                        if *self.b.get(self.i)? != b':' { return None } self.i += 1;
                        o.push((k, self.val()?)); self.ws();
                        match *self.b.get(self.i)? { b',' => self.i += 1, b'}' => { self.i += 1; break Some(J::Obj(o)) } _ => return None }
                    }
                }
            }
            b'[' => {
                self.i += 1; let mut a = vec![]; self.ws();
                if *self.b.get(self.i)? == b']' { self.i += 1; Some(J::Arr(a)) } else {
                    loop {
                        a.push(self.val()?); self.ws();
                        match *self.b.get(self.i)? { b',' => self.i += 1, b']' => { self.i += 1; break Some(J::Arr(a)) } _ => return None }
                    }
                }
            }
            b'"' => Some(J::Str(self.st()?)),
            b't' => self.lit("true", J::Bool(true)), b'f' => self.lit("false", J::Bool(false)), b'n' => self.lit("null", J::Null),
            _ => {
                let s = self.i;
                while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') { self.i += 1 }
                std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok().map(J::Num)
            }
        };
        self.depth -= 1;
        r
    }
    fn hex(&mut self) -> Option<u32> { let s = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?; self.i += 4; u32::from_str_radix(s, 16).ok() }
    fn st(&mut self) -> Option<String> {
        if *self.b.get(self.i)? != b'"' { return None }
        self.i += 1;
        let mut o: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.i)?; self.i += 1;
            match c {
                b'"' => return String::from_utf8(o).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?; self.i += 1;
                    let ch = match e {
                        b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\u{8}', b'f' => '\u{c}',
                        b'u' => {
                            let mut u = self.hex()?;
                            if (0xd800..0xdc00).contains(&u) && self.b.get(self.i..self.i + 2) == Some(b"\\u") { self.i += 2; let l = self.hex()?; u = 0x10000 + ((u - 0xd800) << 10) + (l.wrapping_sub(0xdc00) & 0x3ff) }
                            char::from_u32(u).unwrap_or('\u{fffd}')
                        }
                        x => x as char,
                    };
                    let mut t = [0; 4]; o.extend_from_slice(ch.encode_utf8(&mut t).as_bytes());
                }
                c => o.push(c),
            }
        }
    }
}
