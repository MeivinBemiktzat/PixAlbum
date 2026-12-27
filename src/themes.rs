//! Design styles. Every style combines backgrounds, palette, typography, photo frames and stickers.
pub struct Theme {
    pub name: &'static str, pub group: u8, pub bgs: &'static [(u8, [u32; 3])], pub text: u32, pub accent: u32,
    pub tf: u8, pub bf: u8, pub frame: u8, pub shapes: &'static [u8], pub gap: f32, pub margin: f32, pub shadow: bool,
    /// share of free-form (non grid) compositions
    pub free: f32, pub st: &'static [&'static str], pub dens: u8, pub corner: u8, pub filter: u8,
}
pub const GROUPS: [&str; 7] = ["יוקרתי", "מודרני", "צבעוני", "קלאסי", "ילדים", "טבע", "חגים ושמחות"];
pub const FONTS: [(&str, &str); 17] = [
    ("PX Heebo", "חיבו"), ("PX Frank Ruhl Libre", "פרנק ריהל"), ("PX Secular One", "סקולר"), ("PX Suez One", "סואץ"), ("PX Amatic SC", "אמטיק"),
    ("PX Varela Round", "ורלה עגול"), ("PX Rubik", "רוביק"), ("PX Assistant", "אסיסטנט"), ("PX David Libre", "דוד"), ("PX Bellefair", "בלפייר"),
    ("PX Karantina", "קרנטינה"), ("PX Playpen Sans Hebrew", "כתב ילדים"), ("PX Solitreo", "כתב יד"), ("PX Miriam Libre", "מרים"), ("PX Fredoka", "פרדוקה"),
    ("PX Noto Serif Hebrew", "נוטו סריף"), ("PX Alef", "אלף")];
pub const FRAMES: [&str; 10] = ["ללא", "שוליים לבנים", "פולארויד", "קו דק", "קו כפול", "סרט הדבקה", "פינות תצלום", "סרט צילום", "תפר", "פספרטו"];
pub const SHAPES: [&str; 13] = ["מלבן", "מעוגל", "עיגול", "קשת", "משושה", "לב", "כתם אורגני", "מתומן", "כרטיס", "עלה", "גלי", "מעוין", "ריבוע רך"];
pub const FILTERS: [&str; 9] = ["מקורי", "שחור־לבן", "ספיה", "חם", "קריר", "חי", "דהוי", "דרמטי", "בהיר"];
pub const BGS: [&str; 30] = ["צבע אחיד", "מעבר צבע", "זוהר", "נייר", "פשתן", "שיש", "צבעי מים", "קונפטי", "נקודות", "פסים", "משבצות", "טראצו", "גלים", "משולשים", "אורות", "קראפט", "לוח גיר", "ליל כוכבים", "מניפות", "קרני שמש", "ענפי עלים", "פרחים בפינות", "זיגזג", "צורות", "מסגרת קווים", "תמונה מטושטשת", "ערבסק", "עץ", "כוורת", "אריג"];
macro_rules! th { ($n:literal,$g:literal,[$($b:expr),*],$t:literal,$a:literal,$tf:literal,$bf:literal,$fr:literal,[$($s:literal),*],$gap:literal,$m:literal,$sh:literal,$free:literal,[$($st:literal),*],$d:literal,$c:literal,$f:literal) => {
    Theme { name: $n, group: $g, bgs: &[$($b),*], text: $t, accent: $a, tf: $tf, bf: $bf, frame: $fr, shapes: &[$($s),*], gap: $gap, margin: $m, shadow: $sh, free: $free, st: &[$($st),*], dens: $d, corner: $c, filter: $f } } }
pub static THEMES: &[Theme] = &[
    th!("שמנת וזהב", 0, [(3,[0xfff8f3e8,0xffefe5d0,0xffc8a25a]),(24,[0xfffaf6ee,0xffc8a25a,0xffe0c78f]),(26,[0xfff7f0e2,0xffecdfc4,0xffc8a25a])], 0xff4a3b22, 0xffb88a3a, 1, 1, 4, [0,3], 4.0, 16.0, true, 0.3, ["ornaments/05","ornaments/06","ornaments/07"], 1, 1, 0),
    th!("שיש מלכותי", 0, [(5,[0xfff6f5f3,0xffb9b4ad,0xffc9a24f]),(5,[0xffefeeec,0xffa9a7a3,0xffb98f3d]),(24,[0xfff7f6f4,0xffc9a24f,0xffd9bf86])], 0xff2e2a26, 0xffb8903f, 9, 7, 3, [0,3,2], 4.0, 15.0, true, 0.3, ["ornaments/08","ornaments/13","shapes/04","shapes/10"], 1, 3, 0),
    th!("כחול מלכותי", 0, [(26,[0xff14213d,0xff1d2f57,0xffc9a24f]),(24,[0xff14213d,0xffd4af5f,0xffa88439]),(1,[0xff101a33,0xff27407a,0xffd4af5f])], 0xfff3e6c4, 0xffd4af5f, 1, 7, 3, [0,3], 4.0, 16.0, true, 0.3, ["ornaments/05","ornaments/14","shapes/12"], 1, 1, 0),
    th!("בורדו וקטיפה", 0, [(26,[0xff4a1220,0xff5c1a2b,0xffd9b36c]),(2,[0xff6a1b30,0xff330a16,0xffd9b36c]),(24,[0xff4a1220,0xffd9b36c,0xffb58b45])], 0xfff7e7ca, 0xffd9b36c, 3, 8, 4, [0,1], 4.0, 15.0, true, 0.25, ["ornaments/06","ornaments/15"], 1, 4, 0),
    th!("אמרלד", 0, [(20,[0xff12352c,0xff2c6b57,0xffcaa95c]),(24,[0xff133a30,0xffcaa95c,0xffa58440]),(1,[0xff0d2a23,0xff1f5a49,0xffcaa95c])], 0xfff2ead2, 0xffcaa95c, 9, 7, 3, [0,3], 4.0, 15.0, true, 0.3, ["ornaments/07","flowers/12"], 1, 9, 0),
    th!("ארט דקו", 0, [(18,[0xff1b1b22,0xff2a2a35,0xffc9a24f]),(18,[0xfff4eee0,0xffe6dcc4,0xffb8903f]),(24,[0xff1b1b22,0xffc9a24f,0xffc9a24f])], 0xffd8b566, 0xffd8b566, 10, 7, 4, [0,3,7], 4.0, 16.0, true, 0.3, ["ornaments/16","shapes/10"], 1, 0, 0),
    th!("פחם וכסף", 0, [(1,[0xff23252b,0xff3b3f48,0xffc7ccd4]),(2,[0xff43474f,0xff1b1d22,0xffc7ccd4]),(24,[0xff25272d,0xffb7bdc6,0xff7d838d])], 0xffeceff3, 0xffb9c0ca, 7, 7, 1, [0], 3.0, 14.0, true, 0.2, [], 0, 0, 0),
    th!("גלריה לבנה", 1, [(0,[0xffffffff,0xfff2f2f2,0xff222222]),(0,[0xfff7f7f5,0xffffffff,0xff222222])], 0xff222222, 0xff222222, 0, 0, 0, [0], 3.0, 14.0, false, 0.1, [], 0, 0, 0),
    th!("קו נקי", 1, [(0,[0xfff3f1ed,0xffffffff,0xff30343b]),(24,[0xffffffff,0xffd9d6d0,0xffb8b4ac])], 0xff30343b, 0xffd1623c, 0, 7, 0, [0,1], 4.0, 13.0, false, 0.15, [], 0, 0, 0),
    th!("מגזין", 1, [(0,[0xffffffff,0xffffffff,0xffe0402f]),(0,[0xff111111,0xff222222,0xffe0402f]),(0,[0xffe9e4da,0xffffffff,0xffe0402f])], 0xff888888, 0xffe0402f, 2, 0, 0, [0], 2.0, 0.0, false, 0.35, [], 0, 0, 0),
    th!("מונוכרום", 1, [(0,[0xffefefef,0xffffffff,0xff000000]),(1,[0xfffafafa,0xffd9d9d9,0xff000000])], 0xff1c1c1c, 0xff1c1c1c, 13, 0, 1, [0], 4.0, 14.0, true, 0.2, [], 0, 0, 1),
    th!("נורדי", 1, [(23,[0xfff4f1ec,0xffd8e0dc,0xffe7c9b5]),(11,[0xfff6f3ee,0xffc9d3cf,0xffd9a688]),(4,[0xffeeebe5,0xffe0dcd4,0xffb9c4bf])], 0xff3f4a4a, 0xffc07a55, 7, 7, 0, [1,3,2], 4.0, 14.0, false, 0.4, ["flowers/12","flowers/16","shapes/06"], 1, 0, 0),
    th!("טראצו", 1, [(11,[0xfff8f5f0,0xffe08e6d,0xff5a8f8a]),(11,[0xfff1ede6,0xffd9b45b,0xff4c6a92])], 0xff3b3b3b, 0xffd9704a, 2, 7, 1, [0,1], 4.0, 14.0, true, 0.35, ["shapes/03","shapes/09"], 1, 0, 0),
    th!("גיאומטרי", 1, [(13,[0xffe8eef5,0xffc9d9ea,0xff7fa3c9]),(28,[0xfff2f4f7,0xffd8e0ea,0xff6f93ba]),(22,[0xfff3f5f8,0xffdde5ee,0xff6f93ba])], 0xff24405e, 0xff2f6ea8, 6, 7, 1, [0,4,7], 4.0, 14.0, true, 0.5, ["shapes/02","shapes/08"], 1, 0, 0),
    th!("פסטל רך", 2, [(6,[0xfffdf5f6,0xfff6cfd6,0xffcfe3f2]),(23,[0xfffcf6f2,0xfff7d4cf,0xffd3e6dc]),(8,[0xfffbf3f5,0xfff3cdd8,0xffc7dff0])], 0xff6a5262, 0xffd98aa0, 5, 5, 1, [1,2,12], 4.0, 14.0, true, 0.5, ["shapes/01","shapes/03","shapes/06","shapes/09","shapes/05","shapes/13"], 2, 0, 0),
    th!("תכלת וענן", 2, [(6,[0xfff3f9fd,0xffbddcf2,0xffdcecf8]),(1,[0xffeaf5fc,0xffbfdcf1,0xff5b9bc8]),(12,[0xffeef7fc,0xffcfe6f5,0xffa9d1ea])], 0xff2e5876, 0xff4a94c4, 5, 7, 1, [1,2], 4.0, 14.0, true, 0.45, ["sports/15","seasons/21","shapes/06","sports/12"], 2, 0, 0),
    th!("קונפטי שמח", 2, [(7,[0xfffffdf8,0xffef6f6c,0xff4aa7c9]),(7,[0xfffff8ea,0xfff2b134,0xff62b58f]),(19,[0xfffff3d6,0xffffe3a3,0xfff2b134])], 0xff3a3f58, 0xffef6f6c, 14, 5, 2, [0,1,2], 4.0, 13.0, true, 0.6, ["party/07","party/05","party/11","party/12","party/09","baby/10"], 3, 0, 0),
    th!("שקיעה", 2, [(1,[0xfff9b487,0xffd76d77,0xff3a1c71]),(19,[0xffffd9a8,0xfff9b487,0xffe07a5f]),(12,[0xffffe6cc,0xfff9b487,0xffe07a5f])], 0xff4a2140, 0xffc8503f, 2, 7, 1, [0,1], 4.0, 13.0, true, 0.4, ["seasons/14","shapes/07"], 1, 0, 0),
    th!("פופ צבעוני", 2, [(23,[0xffffd84d,0xffff6b6b,0xff3bb3c3]),(22,[0xff3bb3c3,0xff52c4d3,0xffffd84d]),(8,[0xffff7f6e,0xffff9485,0xffffe27a]),(9,[0xfffff3cd,0xffffd84d,0xffff6b6b])], 0xff27303f, 0xffe64a5b, 14, 6, 1, [1,2,10], 4.0, 13.0, true, 0.6, ["shapes/08","shapes/15","shapes/18","shapes/11"], 2, 0, 5),
    th!("ים וחוף", 2, [(12,[0xffeaf7f8,0xffa9dbe0,0xff3b9ab2]),(1,[0xffe4f5f7,0xff8fd0d8,0xff2f8198]),(9,[0xfff7fbfc,0xffd3ebf0,0xff3b9ab2])], 0xff1f5767, 0xff2f8ba3, 6, 7, 1, [0,1,2], 4.0, 13.0, true, 0.5, ["school/12","seasons/03","seasons/19","school/19","seasons/20"], 2, 0, 0),
    th!("וינטג׳ קראפט", 3, [(15,[0xffc9a77c,0xffb08c5f,0xff5f4426]),(15,[0xffd8bd96,0xffbd9c70,0xff5f4426]),(3,[0xfff1e6d0,0xffe0cfad,0xff8a6a42])], 0xff4a331b, 0xff7a4f28, 8, 8, 6, [0], 5.0, 15.0, true, 0.6, ["vintage/03","vintage/06","vintage/07","vintage/12","vintage/09","vintage/10","vintage/04"], 3, 0, 6),
    th!("אלבום סבא", 3, [(3,[0xffefe3ca,0xffdcc9a3,0xff7a5b36]),(29,[0xffe9dcc0,0xffd8c69f,0xff7a5b36])], 0xff4b3820, 0xff8b5e34, 1, 8, 6, [0,2], 5.0, 16.0, true, 0.45, ["vintage/08","vintage/13","vintage/05","vintage/11","vintage/02"], 2, 2, 2),
    th!("לוח וגיר", 3, [(16,[0xff2f3b36,0xff3b4943,0xffe9efe9]),(16,[0xff2b2f36,0xff383d46,0xffe9edf2])], 0xfff4f4ec, 0xffffe08a, 4, 11, 8, [0,1], 5.0, 14.0, true, 0.5, ["nature/01","nature/03","nature/06","nature/07","nature/19"], 2, 0, 0),
    th!("עץ חם", 3, [(27,[0xffb98a5b,0xff8f6238,0xff4a2f17]),(27,[0xffe0c8a6,0xffc7a77b,0xff6b4a28])], 0xff3b2512, 0xff7a4a20, 3, 7, 2, [0], 5.0, 14.0, true, 0.6, ["sports/17","flowers/20","vintage/12"], 2, 0, 3),
    th!("כתב יד", 3, [(3,[0xfffbf8f2,0xfff0e9db,0xffa58f6b]),(4,[0xfff7f3ea,0xffece5d6,0xffa58f6b])], 0xff4d443a, 0xffa9784a, 12, 12, 5, [0], 5.0, 15.0, true, 0.6, ["flowers/16","flowers/03","flowers/20"], 2, 0, 0),
    th!("גן ילדים", 4, [(23,[0xfffff6dc,0xffffc857,0xff6bc5b4]),(8,[0xffeaf8f4,0xffbfe8dc,0xffffc857]),(7,[0xfffffaf0,0xffff8a5c,0xff5aa9e6])], 0xff3c4a63, 0xffff7b54, 11, 11, 1, [1,2,10], 4.0, 13.0, true, 0.6, ["nature/01","nature/05","nature/10","nature/08","nature/20","nature/11","nature/02"], 3, 0, 5),
    th!("תינוק תכלת", 4, [(8,[0xfff1f8fd,0xffcfe5f5,0xfff7dfa8]),(6,[0xfff5fafd,0xffcbe3f4,0xfffbeecb]),(10,[0xfff4f9fd,0xffd7e9f7,0xffb7d6ee])], 0xff44687f, 0xff6ba7cf, 5, 5, 1, [1,2,12], 4.0, 14.0, true, 0.5, ["baby/11","baby/04","baby/09","baby/12","baby/21","baby/16","baby/19","baby/25"], 3, 0, 0),
    th!("רכבות ומטוסים", 4, [(9,[0xffeef6fb,0xffd8eaf5,0xffe5533d]),(23,[0xfff3f8fb,0xffbfdcef,0xffffd166]),(10,[0xfff6fafc,0xffd4e6f1,0xffe5533d])], 0xff24476b, 0xffe5533d, 14, 5, 1, [1,8], 4.0, 13.0, true, 0.5, ["school/09","school/14","school/03","school/20","school/16","school/05","school/01"], 3, 0, 0),
    th!("בוטני", 5, [(20,[0xfffaf9f4,0xff8fae8b,0xff5f8465]),(20,[0xfff3f5ee,0xffa9bf9c,0xff6b8e6e]),(3,[0xfff5f6ef,0xffe5e9da,0xff6b8e6e])], 0xff33493a, 0xff5f8465, 9, 7, 3, [0,3,2], 4.0, 16.0, true, 0.4, ["flowers/12","flowers/16","flowers/20","flowers/10"], 2, 0, 0),
    th!("גן פורח", 5, [(21,[0xfffffaf7,0xffe99aa8,0xff86a97f]),(21,[0xfffbfbf3,0xfff0b86e,0xff86a97f]),(6,[0xfffffafa,0xfff8dadd,0xffdcead6])], 0xff5a4450, 0xffc9687f, 8, 7, 1, [1,3,2], 4.0, 16.0, true, 0.45, ["flowers/02","flowers/06","flowers/13","flowers/14","flowers/03","flowers/19"], 3, 0, 0),
    th!("יער וטיול", 5, [(20,[0xffeef0e4,0xff5f7d55,0xff3f5c3c]),(15,[0xffcfbb97,0xffb39d75,0xff3f5c3c]),(1,[0xffe7ecd9,0xffb8c9a0,0xff3f5c3c])], 0xff2f4030, 0xff6d5a2f, 13, 7, 2, [0,1], 5.0, 14.0, true, 0.6, ["sports/05","sports/07","sports/01","sports/06","sports/11","sports/13","sports/08"], 3, 0, 0),
    th!("סתיו", 5, [(1,[0xfff7e6cc,0xffe8b071,0xffa8481f]),(6,[0xfffdf4e6,0xffeebb84,0xffd98a55]),(20,[0xfffaf1e2,0xffc9743a,0xff8f4a1f])], 0xff5b2f16, 0xffb5531f, 1, 7, 1, [0,1], 4.0, 14.0, true, 0.45, ["sports/02","seasons/13","sports/17","sports/18"], 2, 0, 3),
    th!("חורף קפוא", 5, [(1,[0xfff2f8fc,0xffc4dcec,0xff4f86ad]),(14,[0xff6d9cc0,0xffcfe4f3,0xffffffff]),(17,[0xff1e3c5a,0xff2f5d88,0xffeaf4fb])], 0xff27506f, 0xff4f86ad, 5, 7, 1, [1,2], 4.0, 14.0, true, 0.45, ["seasons/02","seasons/06","seasons/11","seasons/08"], 2, 0, 4),
    th!("שבת שלום", 6, [(26,[0xfffdfcf8,0xffeef1f6,0xff3f5d8c]),(24,[0xfffdfcf8,0xff3f5d8c,0xffc9a24f]),(2,[0xffffffff,0xffe5ebf4,0xffc9a24f])], 0xff2b4168, 0xffc09a45, 1, 8, 4, [0,3], 4.0, 16.0, true, 0.3, ["ornaments/05","ornaments/08"], 1, 1, 0),
    th!("בר מצוה", 6, [(24,[0xfff8f6f1,0xff1f3a5f,0xffc9a24f]),(26,[0xff1f3a5f,0xff27476f,0xffc9a24f]),(5,[0xfff5f4f1,0xffaab4c0,0xffc9a24f])], 0xff8a6a2a, 0xffc9a24f, 3, 8, 4, [0,3], 4.0, 16.0, true, 0.3, ["ornaments/06","shapes/10","ornaments/13"], 1, 3, 0),
    th!("ליל כוכבים", 6, [(17,[0xff14183a,0xff2b2f6b,0xffffe9b0]),(17,[0xff101430,0xff3a2c66,0xffffe9b0]),(14,[0xff2a2350,0xffe9b95f,0xffb08be0])], 0xfffff0c9, 0xffffd873, 12, 7, 1, [1,2], 4.0, 14.0, true, 0.5, ["shapes/04","shapes/22","shapes/12","baby/21"], 2, 0, 0),
    th!("מזל טוב", 6, [(7,[0xfffffaf0,0xffd4af5f,0xff7d9cc0]),(14,[0xfff6ead0,0xffe9c877,0xffffffff]),(19,[0xfffdf4df,0xfff6e3b4,0xffd4af5f])], 0xff5c4720, 0xffc39536, 3, 5, 1, [0,1,2], 4.0, 14.0, true, 0.5, ["party/10","party/07","party/04","party/11","party/12","party/09"], 3, 0, 0),
    th!("חג אביב", 6, [(21,[0xfffdfcf2,0xfff2b5a7,0xff8dae6f]),(10,[0xfffbfbf3,0xffe3edd2,0xffa8c686]),(9,[0xfffbfcf5,0xffe6efd6,0xffa8c686])], 0xff44562f, 0xff7c9d53, 8, 5, 1, [1,3,2], 4.0, 15.0, true, 0.45, ["flowers/07","flowers/18","flowers/19","flowers/10","sports/10"], 2, 0, 0),
];
pub fn theme(i: u16) -> &'static Theme { THEMES.get(i as usize).unwrap_or(&THEMES[0]) }
pub fn find_theme(n: &str) -> Option<u16> {
    let c = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>(); let n = c(n); if n.is_empty() { return None; }
    THEMES.iter().position(|t| c(t.name) == n).or_else(|| THEMES.iter().position(|t| n.contains(&c(t.name)) || (n.chars().count() > 3 && c(t.name).contains(&n)))).map(|i| i as u16)
}
/// Sticker folders with titles that match their real content.
pub const STICKER_CATS: [(&str, &str); 17] = [("flowers", "פרחים"), ("ornaments", "עיטורי זהב"), ("frames", "מסגרות"), ("banners", "סרטים ותוויות"), ("party", "שמחה"), ("baby", "תינוקות"),
    ("shapes", "צורות"), ("vintage", "נוסטלגיה"), ("nature", "לימודים ויצירה"), ("school", "דרכים ותחבורה"), ("seasons", "עונות השנה"), ("sports", "טבע וטיולים"), ("travel", "משחק ופנאי"),
    ("food", "מטבח ואוכל"), ("garden", "גינה"), ("music", "נגינה"), ("pets", "בעלי חיים")];
pub fn luma(c: u32) -> f32 { (0.299 * ((c >> 16) & 255) as f32 + 0.587 * ((c >> 8) & 255) as f32 + 0.114 * (c & 255) as f32) / 255.0 }
/// A text colour from the theme that stays readable on `bg`.
pub fn readable(t: &Theme, bg: u32) -> u32 {
    let l = luma(bg);
    for c in [t.text, t.accent] { if (luma(c) - l).abs() > 0.36 { return c; } }
    if l > 0.5 { 0xff2a2622 } else { 0xfffaf4e6 }
}
