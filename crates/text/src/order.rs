// SPDX-License-Identifier: MIT
//! The order of names that people expect: that of the alphabet of their own language, then the Latin letters, then the other
//! scripts, then numbers and signs; 1, 2, 10; capitals and marks do not matter, unless the alphabet has a place of its own for
//! such a letter. Signs at the beginning and an English `The` do not count. The shelf order uses CLDR 48 with local choices (tools/cldr.mjs), written as
//! alphabets. Each letter of the alphabet is a shelf to jump to.
use crate::{
    fold::{self, fold},
    han::{Han, Kana, Strokes},
    hangul,
    tongue::{by_code, Script, ALL},
};
use alloc::{string::String, sync::Arc, vec::Vec};

/// To be raised when names come to be sorted differently: libraries on the cards are then sorted once more.
pub const REVISION: u8 = 2;
/// No order has more shelves.
pub const SHELVES: usize = 128;

/// An alphabet. Its place among the others is kept in the libraries on the cards: new ones go to the end.
struct Rule {
    /// The languages, by their codes. Whoever is in none has the first one
    codes: &'static str,
    /// Its letters in capitals
    base: &'static str,
    /// Letters behind some of those: `c Č;h Ch`. Behind `=` is what counts as the letter before it: `i=y;z Å Ä=æ`
    more: &'static str,
}
const LATIN: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const HANGUL: &str = "ㄱㄴㄷㄹㅁㅂㅅㅇㅈㅊㅋㅌㅍㅎ";
const fn r(codes: &'static str, base: &'static str, more: &'static str) -> Rule {
    Rule { codes, base, more }
}
static RULES: &[Rule] = &[
    r("en", LATIN, ""),
    r("ko", HANGUL, ""),
    r("ja", "あかさたなはまやらわ漢", ""),
    // by pinyin, on the shelves of the Latin letters
    r("zh-Hans", LATIN, ""),
    // by the number of strokes
    r("zh-Hant", "", " 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30"),
    r("es gl eu", LATIN, "n Ñ"),
    r("fil", LATIN, "n Ñ Ng"),
    r("fi", LATIN, "y=ü;z Å Ä=æ Ö=ø"),
    r("da", LATIN, "y=ü=ű;z Æ=ä Ø=ö=ő Å=aa"),
    r("is", LATIN, "a Á;d Ð;e É;i Í;o Ó;u Ú;y Ý;z Þ Æ=ä Ö=ø Å"),
    r("pl", LATIN, "a Ą;c Ć;e Ę;l Ł;n Ń;o Ó;s Ś;z Ź Ż"),
    r("cs", LATIN, "c Č;h Ch;r Ř;s Š;z Ž"),
    r("sk", LATIN, "a Ä;c Č;h Ch;o Ô;r Ř;s Š;z Ž"),
    r("hu", LATIN, "c Cs;d Dz Dzs;g Gy;l Ly;n Ny;o Ö=ő;s Sz;t Ty;u Ü=ű;z Zs"),
    r("ro", LATIN, "a Ă Â;i Î;s Ș=ş;t Ț=ţ"),
    r("hr", LATIN, "c Č Ć;d Dž Đ;l Lj;n Nj;s Š;z Ž"),
    r("sl", LATIN, "c Č Ć;d Đ;s Š;z Ž"),
    r("sq", LATIN, "c Ç;d Dh;e Ë;g Gj;l Ll;n Nj;r Rr;s Sh;t Th;x Xh;z Zh"),
    r("tr", "ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZ", ""),
    r("az", "ABCÇDEƏFGĞHXIİJKQLMNOÖPRSŞTUÜVYZW", ""),
    r("uz", LATIN, "z Oʻ Gʻ Sh Ch"),
    r("et", "ABCDEFGHIJKLMNOPQRSŠZŽTUVWÕÄÖÜXY", ""),
    r("lv", "AĀBCČDEĒFGĢHIYĪJKĶLĻMNŅOŌPQRŖSŠTUŪVWXZŽ", ""),
    r("lt", LATIN, "c Č;i=y;s Š;z Ž"),
    r("eo", LATIN, "c Ĉ;g Ĝ;h Ĥ;j Ĵ;s Ŝ;u Ŭ"),
    r("vi", LATIN, "a Ă Â;d Đ;e Ê;o Ô Ơ;u Ư"),
    r("cy", LATIN, "c Ch;d Dd;f Ff;g Ng;l Ll;p Ph;r Rh;t Th"),
    r("ru bg", "АБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ", "е=є;и=і"),
    r("uk", "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯ", "я Ъ Ы Э"),
    r("be", "АБВГДЕЁЖЗІЙКЛМНОПРСТУЎФХЦЧШЫЬЭЮЯ", "е=є;я И Щ Ъ"),
    r("sr", "АБВГДЂЕЖЗИЈКЛЉМНЊОПРСТЋУФХЦЧЏШ", "ш Щ Ъ Ы Ь Э Ю Я"),
    r("mk", "АБВГДЃЕЖЗЅИЈКЛЉМНЊОПРСТЌУФХЦЧЏШ", "ш Щ Ъ Ы Ь Э Ю Я"),
    r("kk", "АӘБВГҒДЕЁЖЗИЙКҚЛМНҢОӨПРСТУҰҮФХҺЦЧШЩЪЫІЬЭЮЯ", ""),
    r("mn", "АБВГДЕЁЖЗИЙКЛМНОӨПРСТУҮФХЦЧШЩЪЫЬЭЮЯ", ""),
    r("el", "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ", ""),
    r("ka", "აბგდევზთიკლმნოპჟრსტუფქღყშჩცძწჭხჯჰ", ""),
    r("hy", "ԱԲԳԴԵԶԷԸԹԺԻԼԽԾԿՀՁՂՃՄՅՆՇՈՉՊՋՌՍՎՏՐՑՒՓՔՕՖ", ""),
    r("th", "กขฃคฅฆงจฉชซฌญฎฏฐฑฒณดตถทธนบปผฝพฟภมยรฤลฦวศษสหฬอฮฯะัาำิีึืุูเแโใไๅๆ", ""),
    r("he", "אבגדהוזחטיכלמנסעפצקרשת", ""),
    r("ar", "ءابتثجحخدذرزسشصضطظعغفقكلمنهوي", "ت=ة"),
    r("fa", "ءآابپتثجچحخدذرزژسشصضطظعغفقکگلمنوهی", ""),
    r("sv", LATIN, "y=ü=ű;z Å Ä=æ=ę Ö=ø=ő=œ=ô"),
    r("nb", LATIN, "y=ü=ű;z Æ=ä=ę Ø=ö=ő=œ Å=aa"),
];
/// The other scripts behind the own one, the Latin letters and Hangul: a shelf for each
const OTHERS: [&str; 10] = ["あ", "漢", "Я", "Ω", "ა", "Ա", "ก", "א", "ع", "#"];
const KANA: usize = 0;
const HAN: usize = 1;
const SIGNS: usize = 9;

// What a letter begins with in a key: 1 a blank, 2 a number, then these
const CHINESE: u8 = 3;
const OWN: u8 = 0x10;
const FOREIGN_LATIN: u8 = 0x60;
const FOREIGN_HANGUL: u8 = 0x7E;
const FOREIGN: u8 = 0x80;

/// The shelves of the 19 first letters of Hangul: double letters stand with the single ones
const FIRST: [u8; 19] = [0, 0, 1, 2, 2, 3, 4, 5, 5, 6, 6, 7, 8, 8, 9, 10, 11, 12, 13];

/// Files that some of the orders need, see `Order::file`
#[derive(Clone, Debug, Default)]
pub enum Readings {
    #[default]
    None,
    Pinyin(Arc<Han>),
    Strokes(Arc<Strokes>),
    /// See `Kana::order`
    Japanese(Vec<(u16, u16)>),
}
impl Readings {
    /// Out of the bytes of `Order::file`
    pub fn new(number: u8, data: Vec<u8>) -> Readings {
        match script(number) {
            Script::Hans => Han::new(data).map(|h| Readings::Pinyin(Arc::new(h))),
            Script::Hant => Strokes::new(data).map(|s| Readings::Strokes(Arc::new(s))),
            Script::Kana => Kana::new(data).map(|k| Readings::Japanese(k.order())),
            _ => None,
        }
        .unwrap_or_default()
    }
}

/// How names are sorted
#[derive(Clone, Debug)]
pub struct Order {
    number: u8,
    script: Script,
    /// Letters of the alphabet in their comparing form, sorted, and the place of each
    letters: Vec<(char, u8)>,
    /// Letters that are written with several, the longest first
    pairs: Vec<(String, u8)>,
    /// What `fold` has to leave alone
    keep: Vec<(char, char)>,
    /// `a` to `z` in a key, or 0 if one of `pairs` begins with it
    latin: [u8; 26],
    /// Nothing of `keep` is ASCII.
    ascii: bool,
    /// `ʻ` belongs to some letters.
    sign: bool,
    /// Shelves of the own alphabet, and where those of the others begin
    own: u8,
    hangul: u8,
    others: [u8; OTHERS.len()],
    readings: Readings,
}
/// A letter of an alphabet, and what counts as the same
struct Letter {
    name: &'static str,
    forms: Vec<String>,
}

fn script(number: u8) -> Script {
    let first = RULES.get(number as usize).unwrap_or(&RULES[0]).codes.split(' ').next();
    first.and_then(by_code).map_or(Script::Latin, |t| ALL[t].script)
}
/// The alphabet of a rule in its order
fn alphabet(number: u8) -> Vec<Letter> {
    let rule = RULES.get(number as usize).unwrap_or(&RULES[0]);
    // with two letters i, the large one without a dot belongs to the small one without
    let two = rule.base.contains('İ');
    let small = |s: &str| match s {
        "İ" => "i".into(),
        "I" if two => "ı".into(),
        _ => s.to_lowercase(),
    };
    let letter = |s: &'static str| {
        let mut all = s.split('=');
        let name = all.next().unwrap_or("");
        Letter { name, forms: [small(name)].into_iter().chain(all.map(String::from)).collect() }
    };
    let mut out: Vec<Letter> = rule.base.char_indices().map(|(i, c)| letter(&rule.base[i..i + c.len_utf8()])).collect();
    for group in rule.more.split(';').filter(|g| !g.is_empty()) {
        let mut group = group.split(' ').map(letter);
        let Some(mut first) = group.next() else { continue };
        let at = out.iter().position(|l| l.forms[0] == first.forms[0]).map_or(out.len(), |i| i + 1);
        if at > 0 && at <= out.len() {
            out[at - 1].forms.extend(first.forms.drain(1..));
        }
        let behind = out.split_off(at.min(out.len()));
        out.extend(group.chain(behind));
    }
    // what counts as another letter has no place of its own
    let same: Vec<String> = out.iter().flat_map(|l| l.forms[1..].iter().cloned()).collect();
    out.retain(|l| !same.contains(&l.forms[0]));
    out
}
/// The other scripts that have a shelf in this order
fn others(script: Script) -> impl Iterator<Item = usize> {
    let own = match script {
        Script::Kana => [KANA, HAN],
        Script::Cyrillic => [2; 2],
        Script::Greek => [3; 2],
        Script::Georgian => [4; 2],
        Script::Armenian => [5; 2],
        Script::Thai => [6; 2],
        Script::Hebrew => [7; 2],
        Script::Arabic => [8; 2],
        _ => [usize::MAX; 2],
    };
    (0..OTHERS.len()).filter(move |i| !own.contains(i))
}
fn latin(script: Script) -> bool {
    matches!(script, Script::Latin | Script::Hans)
}
fn letters_of(all: &'static str) -> impl Iterator<Item = &'static str> {
    all.char_indices().map(move |(i, c)| &all[i..i + c.len_utf8()])
}

pub fn is_chinese(number: u8) -> bool {
    matches!(script(number), Script::Hans | Script::Hant)
}
pub fn is_japanese(number: u8) -> bool {
    script(number) == Script::Kana
}
/// What is written on the shelves of an order. They grow in the same way as the keys.
pub fn names(number: u8) -> Vec<&'static str> {
    let script = script(number);
    let mut out: Vec<&str> = alphabet(number).iter().map(|l| l.name).collect();
    if !latin(script) {
        out.extend(letters_of(LATIN));
    }
    if script != Script::Hangul {
        out.extend(letters_of(HANGUL));
    }
    out.extend(others(script).map(|i| OTHERS[i]));
    out
}

/// That of Korean, which was the only one once
impl Default for Order {
    fn default() -> Order {
        Order::new(1, Readings::None)
    }
}
impl Order {
    /// The number of the order of a language: its place in `tongue::ALL`. Languages that sort alike have the same.
    pub fn of(tongue: usize) -> u8 {
        let code = ALL.get(tongue).map_or("", |t| t.code);
        RULES.iter().position(|r| r.codes.split(' ').any(|c| c == code)).unwrap_or(0) as u8
    }
    /// A file of the app that this order needs. Without it Chinese characters stand in the order of their numbers.
    pub fn file(number: u8) -> Option<&'static str> {
        match script(number) {
            Script::Hans => Some(Han::FILE),
            Script::Hant => Some(Strokes::FILE),
            Script::Kana => Some(Kana::FILE),
            _ => None,
        }
    }
    /// An unknown number gives the first order.
    pub fn new(number: u8, readings: Readings) -> Order {
        let number = if (number as usize) < RULES.len() { number } else { 0 };
        let script = script(number);
        let all = alphabet(number);
        let own = all.len() as u8;
        let hangul = if script == Script::Hangul { 0 } else { own + if latin(script) { 0 } else { 26 } };
        let behind = if script == Script::Hangul { own + 26 } else { hangul + 14 };
        let mut o = Order {
            number,
            script,
            letters: Vec::new(),
            pairs: Vec::new(),
            keep: Vec::new(),
            latin: [0; 26],
            ascii: true,
            sign: false,
            own,
            hangul,
            others: [0; OTHERS.len()],
            readings,
        };
        // the own script has no shelf among the others: what is not in its alphabet stands with the signs
        o.others = [behind + others(script).count() as u8 - 1; OTHERS.len()];
        others(script).zip(behind..).for_each(|(i, shelf)| o.others[i] = shelf);
        if !matches!(script, Script::Hangul | Script::Kana | Script::Hant) {
            o.learn(&all);
        }
        o.sign = o.pairs.iter().any(|p| p.0.ends_with('ʻ'));
        o.ascii = !o.keep.iter().any(|k| k.0.is_ascii());
        for (i, letter) in (b'a'..=b'z').enumerate() {
            let place = o.letters.iter().find(|l| l.0 == letter as char);
            let pair = o.pairs.iter().any(|p| p.0.as_bytes()[0] == letter);
            o.latin[i] = if pair { 0 } else { place.map_or(FOREIGN_LATIN + i as u8, |l| OWN + l.1) };
        }
        o
    }
    pub fn number(&self) -> u8 {
        self.number
    }
    /// Is there such an order?
    pub fn known(number: u8) -> bool {
        (number as usize) < RULES.len()
    }
    fn learn(&mut self, all: &[Letter]) {
        let one = |s: &str| {
            let mut c = s.chars();
            c.next().filter(|_| c.next().is_none())
        };
        // first the letters that `fold` leaves as they are, then those that would become one of these
        for marked in [false, true] {
            for (l, place) in all.iter().zip(0u8..) {
                let mut form = None;
                for f in &l.forms {
                    let folded = fold(f);
                    let plain = one(&folded).filter(|c| !self.letters.iter().any(|l| l.0 == *c));
                    match one(f) {
                        Some(c) if (plain != Some(c)) == marked && !self.letters.contains(&(c, place)) => {
                            // letters of Persian and Hebrew that only look different become the usual ones
                            if let Some(c) = plain {
                                self.letters.push((c, place));
                                continue;
                            }
                            let to = *form.get_or_insert(c);
                            if to == c {
                                self.letters.push((c, place));
                            }
                            self.keep.push((c, to));
                            let mut large = c.to_uppercase();
                            if let (Some(large), 1) = (large.next().filter(|&l| l != c), large.len() + 1) {
                                self.keep.push((large, to));
                            }
                        }
                        None if marked => self.pairs.push((f.clone(), place)),
                        _ => {}
                    }
                }
            }
        }
        // marks inside of a pair
        for c in self.pairs.iter().flat_map(|p| p.0.chars()).filter(|c| !c.is_ascii()) {
            if !self.keep.iter().any(|k| k.0 == c) {
                self.keep.push((c, c));
            }
        }
        self.keep.sort_unstable();
        // Those letters with one more mark, as in Vietnamese: `Ẩ` is `Â`, not `A`
        let known = |c: char| self.keep.binary_search_by_key(&c, |k| k.0).ok().map(|i| self.keep[i].1);
        let more: Vec<_> = fold::pairs()
            // not `İ`, which is no Turkish `I`
            .filter(|p| !p.0.is_ascii() || known(p.0).is_none())
            .filter_map(|(base, mark, both)| {
                let other =
                    || fold::apart(base).filter(|_| !base.is_ascii()).and_then(|(b, _)| known(fold::attach(b, mark)?));
                known(both).is_none().then_some((both, known(base).or_else(other)?))
            })
            .collect();
        self.keep.extend(more);
        self.letters.sort_unstable();
        self.keep.sort_unstable();
        self.keep.dedup_by_key(|k| k.0);
        self.pairs.sort_by_key(|p| core::cmp::Reverse(p.0.len()));
    }
    fn folded(&self, name: &str) -> String {
        if self.keep.is_empty() && self.script != Script::Armenian
            || self.ascii && name.is_ascii() && !(self.sign && name.contains(SIGNS_LIKE_IT))
        {
            return fold(name);
        }
        // the Uzbek sign behind o and g, however it was typed
        let uzbek;
        let name = if self.sign && name.contains(SIGNS_LIKE_IT) {
            uzbek = signed(name);
            &uzbek
        } else {
            name
        };
        let mut out = String::with_capacity(name.len());
        if name.chars().any(fold::is_mark) {
            fold::fold_but(&fold::compose(name), &self.keep, &mut out);
        } else {
            fold::fold_but(name, &self.keep, &mut out);
        }
        if self.script == Script::Armenian {
            return out.replace('և', "եվ");
        }
        out
    }
    /// Appends a key to `out`. Comparing two keys byte by byte gives the order of the names. No key is a beginning of another
    /// one unless the names count as equal. The first byte is the shelf. A letter takes one to five bytes.
    pub fn key(&self, name: &str, out: &mut Vec<u8>) {
        let folded = self.folded(name);
        let text = counted(&folded);
        out.reserve(text.len() + 2);
        out.push(self.shelf_of(text));
        // Names that are nothing but signs are sorted by those
        let text = if text.is_empty() { name.trim() } else { text };
        let mut rest = text;
        let mut kana = Vec::new();
        while let Some(c) = rest.chars().next() {
            let from = rest;
            rest = &rest[c.len_utf8()..];
            match c {
                'a'..='z' if self.latin[(c as u8 - b'a') as usize] > 0 => {
                    out.push(self.latin[(c as u8 - b'a') as usize]);
                }
                ' ' => out.push(1),
                '0'..='9' => {
                    // More digits, larger number
                    let digits = from.bytes().take(255).take_while(u8::is_ascii_digit).count();
                    let number = from[..digits].trim_start_matches('0');
                    out.extend([2, number.len() as u8]);
                    out.extend_from_slice(number.as_bytes());
                    rest = &from[digits..];
                }
                _ => {
                    if let Some((after, vowel)) = ('เ'..='ไ').contains(&c).then_some(from).and_then(turned) {
                        // a Thai vowel that is written before its consonant is spoken behind it
                        let consonant = &from[vowel.len_utf8()..from.len() - after.len()];
                        self.letter(consonant, out, &mut kana);
                        self.letter(&from[..vowel.len_utf8()], out, &mut kana);
                        rest = after;
                    } else {
                        rest = &from[self.letter(from, out, &mut kana)..];
                    }
                }
            }
        }
        out.push(0);
        // small, voiced and long letters decide between names that are the same otherwise
        if !kana.is_empty() {
            out.append(&mut kana);
            out.push(0);
        }
    }
    /// The letter at the beginning of `s` goes into the key. Answers how many bytes of `s` it was.
    fn letter(&self, s: &str, out: &mut Vec<u8>, kana: &mut Vec<u8>) -> usize {
        let Some(c) = s.chars().next() else { return 0 };
        let han = ('\u{4e00}'..='\u{9fff}').contains(&c);
        if let Some((place, len)) = if han { None } else { self.place(s) } {
            out.push(OWN + place);
            return len;
        }
        let code = c as u32;
        let [_, high, mid, low] = code.to_be_bytes();
        match c {
            'a'..='z' => out.push(FOREIGN_LATIN + (c as u8 - b'a')),
            _ if let Some((_, place)) = if han { None } else { korean(c) } => {
                if self.script == Script::Hangul {
                    out.extend((((OWN as u16) << 8) + place).to_be_bytes());
                } else {
                    out.push(FOREIGN_HANGUL);
                    out.extend(place.to_be_bytes());
                }
            }
            _ if !han && self.script == Script::Kana && class(c) == KANA => {
                let (base, kind) = kana_of(c).unwrap_or((out.last().map_or(0, |&l| vowel(l.wrapping_sub(OWN))), 4));
                out.push(OWN + base);
                kana.push(1 + kind);
            }
            _ if han || class(c) == HAN => match (&self.readings, self.chinese(c)) {
                (Readings::Japanese(_), Some(place)) => {
                    out.push(OWN + 46);
                    out.extend(place.to_be_bytes());
                }
                (Readings::None, _) | (_, None) => out.extend([
                    if self.script == Script::Kana { OWN + 47 } else { FOREIGN + HAN as u8 },
                    high,
                    mid,
                    low,
                ]),
                (_, Some(place)) => {
                    let [a, b] = place.to_be_bytes();
                    out.extend([CHINESE, a, b, mid, low]);
                }
            },
            _ => out.extend([FOREIGN + class(c) as u8, high, mid, low]),
        }
        c.len_utf8()
    }
    /// The place in the own alphabet of the letter at the beginning of `s`, and how many bytes it is long
    fn place(&self, s: &str) -> Option<(u8, usize)> {
        if self.letters.is_empty() {
            return None;
        }
        if let Some(p) = self.pairs.iter().find(|p| s.starts_with(&*p.0)) {
            return Some((p.1, p.0.len()));
        }
        let c = s.chars().next()?;
        let i = self.letters.binary_search_by_key(&c, |l| l.0).ok()?;
        Some((self.letters[i].1, c.len_utf8()))
    }
    /// The place of a Chinese character among all: by its sound, its strokes or as in JIS X 0208
    fn chinese(&self, c: char) -> Option<u16> {
        match &self.readings {
            Readings::None => None,
            Readings::Pinyin(h) => h.usual(c).map(|(syllable, tone)| syllable << 3 | tone as u16),
            Readings::Strokes(s) => s.of(c).map(u16::from),
            Readings::Japanese(order) => {
                let i = order.binary_search_by_key(&u16::try_from(c as u32).ok()?, |o| o.0).ok()?;
                Some(order[i].1)
            }
        }
    }
    /// Does a name stand where its reading belongs? It does if the people here have no letters for the name, but for how
    /// it is read: `夏` among the kana, `방탄소년단` that a file wants under `BTS` among the Latin letters.
    pub fn by_reading(&self, name: &str, read: &str) -> bool {
        if read.is_empty() {
            return false;
        }
        let (name, read) = (self.shelf(name), self.shelf(read));
        let foreign = name >= self.own + 26 * !latin(self.script) as u8 && name != self.others[SIGNS];
        match self.script {
            // the last shelf holds the kanji, and nothing is read as those
            Script::Kana => read < self.own - 1 && (foreign || name < self.own),
            _ => read < self.own && foreign,
        }
    }
    /// The shelf of a name; the same as the first byte of its key.
    pub fn shelf(&self, name: &str) -> u8 {
        self.shelf_of(counted(&self.folded(name)))
    }
    /// The shelf of what counts of a folded name
    fn shelf_of(&self, text: &str) -> u8 {
        let signs = self.others[SIGNS];
        let text = turned(text).map_or(text, |(_, vowel)| &text[vowel.len_utf8()..]);
        let Some(c) = text.chars().next() else { return signs };
        if let Some((place, _)) = self.place(text) {
            return place;
        }
        if let Some((first, _)) = korean(c) {
            return self.hangul + FIRST[first as usize];
        }
        match (c, class(c)) {
            ('a'..='z', _) => self.own + (c as u8 - b'a'),
            (_, KANA) if self.script == Script::Kana => match kana_of(c).map_or(0, |k| k.0) {
                base @ 0..=34 => base / 5,
                35..=37 => 7,
                38..=42 => 8,
                _ => 9,
            },
            (_, HAN) if self.script == Script::Kana => 10,
            (_, HAN) => match (&self.readings, self.chinese(c)) {
                (Readings::Pinyin(h), Some(place)) => h.pinyin(place >> 3)[0] - b'a',
                (Readings::Strokes(_), Some(strokes)) => strokes.min(self.own as u16) as u8 - 1,
                _ => self.others[HAN],
            },
            (_, class) => self.others[class],
        }
    }
}
const SIGNS_LIKE_IT: [char; 5] = ['\'', '`', '‘', '’', 'ʼ'];
/// `O'zbek` as `Oʻzbek`
fn signed(name: &str) -> String {
    let mut before = ' ';
    let one = |c| {
        let is = SIGNS_LIKE_IT.contains(&c) && matches!(before, 'o' | 'O' | 'g' | 'G');
        before = c;
        if is {
            'ʻ'
        } else {
            c
        }
    };
    name.chars().map(one).collect()
}
/// Which of `OTHERS`
fn class(c: char) -> usize {
    match c {
        '\u{3040}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' => KANA,
        '々' | '〇' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}' => HAN,
        '\u{400}'..='\u{52f}' => 2,
        '\u{370}'..='\u{3ff}' => 3,
        '\u{10a0}'..='\u{10ff}' => 4,
        '\u{530}'..='\u{58f}' => 5,
        '\u{e00}'..='\u{e7f}' => 6,
        '\u{590}'..='\u{5ff}' => 7,
        '\u{600}'..='\u{6ff}' | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' => 8,
        _ => SIGNS,
    }
}
/// A Thai vowel that stands before its consonant: what is behind both, and the vowel
fn turned(s: &str) -> Option<(&str, char)> {
    let mut c = s.chars();
    let vowel = c.next().filter(|v| ('เ'..='ไ').contains(v))?;
    c.next().filter(|c| ('ก'..='ฮ').contains(c))?;
    Some((c.as_str(), vowel))
}
/// The place of a hiragana among the 46, and what it is: 0 as it is, 1 small, 2 voiced, 3 half voiced. `None`: a long vowel
fn kana_of(c: char) -> Option<(u8, u8)> {
    let n = (c as u32).checked_sub('ぁ' as u32)? as u8;
    Some(match n {
        0..=9 => (n / 2, 1 - n % 2),
        10..=33 => (n / 2, 2 * (n % 2)),
        // っ つ づ
        34..=36 => (17, [1, 0, 2][n as usize - 34]),
        37..=40 => (18 + (n - 37) / 2, 2 * ((n - 37) % 2)),
        41..=45 => (n - 21, 0),
        46..=60 => (25 + (n - 46) / 3, [0, 2, 3][(n as usize - 46) % 3]),
        61..=65 => (n - 31, 0),
        66..=71 => (35 + (n - 66) / 2, 1 - (n - 66) % 2),
        72..=76 => (n - 34, 0),
        // ゎ わ ゐ ゑ を ん ゔ ゕ ゖ
        77..=85 => [(43, 1), (43, 0), (1, 4), (3, 4), (44, 0), (45, 0), (2, 2), (5, 1), (8, 1)][n as usize - 77],
        _ => return None,
    })
}
/// The vowel that a long one goes on with
fn vowel(base: u8) -> u8 {
    match base {
        0..=34 => base % 5,
        35..=37 => (base - 35) * 2,
        38..=42 => base - 38,
        44 => 4,
        _ => 0,
    }
}
/// The part of a folded name that counts.
fn counted(folded: &str) -> &str {
    folded.strip_prefix("the ").unwrap_or(folded)
}
/// First letter, and the place among all syllables. A consonant alone stands before its syllables, a vowel beside `아`, `야`…
fn korean(c: char) -> Option<(u8, u16)> {
    if let Some((f, m, l)) = hangul::split(c) {
        return Some((f, f as u16 * 589 + 1 + m as u16 * 28 + l as u16));
    }
    if hangul::is_vowel(c) {
        return korean(hangul::join(11, (c as u32 - 'ㅏ' as u32) as u8, 0));
    }
    let first = hangul::first(c)?;
    let f = hangul::FIRST.iter().position(|&f| f == first)?;
    Some((f as u8, f as u16 * 589))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::han::tests::{han, kana, strokes};
    use alloc::vec;
    use ft_base::Rng;

    fn order(code: &str) -> Order {
        let number = Order::of(by_code(code).unwrap());
        let readings = match code {
            "zh-Hans" => Readings::Pinyin(han()),
            "zh-Hant" => Readings::Strokes(strokes()),
            "ja" => Readings::Japanese(kana().order()),
            _ => Readings::None,
        };
        Order::new(number, readings)
    }
    fn key_of(o: &Order, name: &str) -> Vec<u8> {
        let mut k = vec![];
        o.key(name, &mut k);
        k
    }
    /// In the right order, no two of them equal
    const KOREAN: &str = "가|가 나|가 다라|가나|가나다|각|(강) 강물|검정치마|까만 밤|꿈|나비|눈의 꽃|다시|‘돌’|떠나요|라라라|“말”|무한궤도|봄|봄 2|봄 10|봄2|봄날|빨간 맛|\
        사랑 1|사랑 02|사랑 3|사랑했지만|쌍둥이|ㅇㅈ|아이유|여름 밤|여름밤|ㅠㅠ|이적|자우림|짝사랑|첫눈|캔디|토이|편지|하루|...힘내|A|ABBA|The Beatles|\
        Beck|Björk|Bjz|Don't Stop|Donald|Édith Piaf|eels|The The|The Thing|Track 1|Track 2|Track 09|\
        Track 10|Track 10 (Live)|Track 100|Zebra|あい|アユ|かな|ガラス|夏|宇多田|Кино|0|1집|2집|10집|The 1975|1989|\
        99999999999999999999999|100000000000000000000000|!!!";
    /// Names of singers and songs in the order of the CLDR for their language, written down by hand
    const SORTED: &[(&str, &str)] = &[
        ("ko", KOREAN),
        ("en", "ABBA|Adele|Ænima|Björk|Čechomor|Édith Piaf|Motörhead|Ñu|Øresund|The Who|ZZ Top|김광석|아이유|サカナ|周杰伦|Кино|Μαρίζα|50 Cent"),
        ("de", "Alphaville|Ärzte|Äther|Azad|Oomph!|Örtlich|Ost|Strasse|Straßenbahn|Über|Udo|Unheilig|Zoe"),
        ("fr", "À la claire fontaine|Air|Alizée|cœur|coeurs|Édith Piaf|élan|Etienne Daho|Ève|Zaz"),
        ("es", "Ana|Ángel|canto|caña|chico|cuna|llama|luna|nube|ñandú|Ñu|Ozuna"),
        ("sv", "ABBA|Avicii|Björk|Veronica|Vår|X|Über|Ylva|Zara Larsson|Åsa|Älskling|Ärlig|Æther|Öl|Ørsted|Œuvre"),
        ("da", "Alphabeat|Volbeat|Ylvis|Zindy|Ærlig|Ø|Østkyst|Ålborg|Aaron"),
        ("nb", "a-ha|Ylvis|Zindy|Ærlig|Œuvre|Øye|Åge|Aaron"),
        ("is", "Agent|Ágætis|Björk|Daði|Dýrð|Emilíana|Érla|Íslensk|Sigur Rós|Ylja|Ýr|Þú|Æði|Ör"),
        ("pl", "Czesław|Ćma|Dżem|Lady Pank|Łąki|Ola|Ósemka|Sanah|Sylwia|Śnieg|Zenek|Ziemia|Źródło|Żaba"),
        ("cs", "Cirkus|Čechomor|Hana|Hudba|Chinaski|Jana|Radek|Řeka|Sto|Šum|Úsměv|Zuzana|Žbirka"),
        ("sk", "Adam|Äro|Cesta|Čas|Hviezda|Chlapec|Ivan|Oko|Ôsmy|Pes|Rytmus|Řeka|Sokoly|Zima|Žena"),
        ("hu", "Ádám|Cukor|Csillag|Dal|Dzeta|Dzsungel|Ember|Galamb|Gyere|Oláh|Ónodi|Öröm|Őszi|Pál|Sarok|Szerelem|Tavasz|Tyúk|Utca|Üveg|Zene|Zsuzsa"),
        ("ro", "Andra|Ăsta|Âncă|Bosquito|Iris|Înger|Sandu|Șatra|Taxi|Țara"),
        ("hr", "Cvijet|Čaša|Ćiro|Dino|Džep|Đorđe|Emina|Lana|Ljubav|Mia|Nina|Njegoš|Oliver|Sanja|Škoro|Zoran|Život"),
        ("sq", "Cila|Çiljeta|Dafina|Dhurata|Elvana|Ëndrra|Gita|Gjallë|Lena|Llukë|Sara|Shpat|Tuna|Thëllëza|Zana|Zhurmë"),
        ("tr", "Can|Çelik|Duman|Gece|Ğ|Hande|Irmak|Işık|İbo|İzel|Jale|Orhan|Özgün|Sezen|Şebnem|Tarkan|Uğur|Ümit|Yalın"),
        ("az", "Çinarə|Dəniz|Elza|Əfqan|Fidan|Hava|Xatirə|Ilıq|İlham|Kərim|Qara|Leyla|Zümrüd"),
        ("uz", "Dildora|Ozoda|Yoshlik|Zafar|O'yin|O‘zbek|Oʻgʻil|Gʻazal|Shahzoda|Chaman"),
        ("et", "Saar|Šoti|Zarina|Žanna|Tõnis|Urmas|Vaiko|Õhtu|Ääres|Öö|Üks"),
        ("lv", "Alise|Atvars|Āboli|Cēsis|Čaks|Dārza|Dona|Dzeguze|Egle|Ēnas|Garām|Ģirts|Ieva|Ivars|Ylva|Īsziņa|Jumava|Kalnā|Ķiģelis|Līga|Ļaudis|Prāta Vētra|Saule|Šūpoles|Zeme|Žēl"),
        ("lt", "Cinkas|Čiurlionis|Eglė|Eya|Ėriukas|Fojė|Yla|Ilona|Inga|Jazzu|Saulė|Šventė|Zita|Žemė"),
        ("eo", "Cent|Ĉielo|Domo|Gaja|Ĝojo|Suno|Ŝi|Ujo|Ŭa"),
        ("vi", "An|Ảnh|Áo|Az|Ăn|Ắt|Âm|Ẩn|Ấy|Bay|Bắc|Bận|Dung|Đen|Em|Ếch|Êm|Oanh|Ổn|Ông|Ơi|Phở|Uyên|Ứng|Ước"),
        ("cy", "Calon|Candelas|Cwm|Chwarae|Du|Ddoe|Gwenno|Ngaio|Hen|Llwybr|Siân|Tân|Thomas"),
        ("ru", "Алла|Би-2|Елена|Ёлка|Ёлочка|Жуки|Иван|Йод|Кино|Цой|Чиж|Щука|Эхо|Юта|Яна|ABBA|김|7Б"),
        ("uk", "Гайдамаки|Ґонґ|Даша|Елка|Єва|Жадан|Иван|Іво|Їжак|Йорш|Океан Ельзи|Щедрик|Ялта"),
        ("be", "Еўропа|Ёсць|Жыта|Іван|Йод|Урок|Ўра|Фокус|Цішыня|Яна"),
        ("sr", "Дана|Ђорђе|Ена|Иво|Јелена|Коло|Лепа|Љубав|Мика|Ноћ|Његош|Тома|Ћира|Утеха|Чачак|Џез|Шабан"),
        ("mk", "Гоце|Дојран|Ѓорѓи|Елена|Зора|Ѕвезда|Иван|Тоше|Ќерка|Утро|Џез|Шар"),
        ("kk", "Айна|Әсем|Батыр|Гүл|Ғашық|Дос|Қайрат|Нұрлан|Ой|Өмір|Сәуле|Ұлан|Үміт|Фея|Һәм|Ыбырай|Інжу"),
        ("mn", "Болд|Оюун|Өнөр|Пунцаг|Уянга|Үүл|Хонгор"),
        ("el", "Άννα|Βάνα|Γιώργος|Έλενα|Ζωή|Ήλιος|Θάλασσα|Ίσως|Ξένη|Όνειρο|Ρίτα|Σαν|Χάρις|Ψέμα|Ώρα|ABBA"),
        ("ka", "ანა|ბუბა|გია|ვახტანგ|თბილისი|ნინო|ჟანა|ქეთი|შენ|ჩემი|ცა|ძმა|წვიმა|ჭრელი|ხე|ჯაზი|ჰაერი"),
        ("hy", "Արամ|Բամբիր|Գարուն|Եվա|Երգ|Երեկ|Երևան|Երևի|Երթ|Զարա|Էմմա|Թաթա|Ժամ|Իվետա|Խաչ|Ծով|Կոմիտաս|Հայ|Ձյուն|Մհեր|Շուշան|Սիրուշո|Տաթև|Քամի|Օրոր|Ֆորշ"),
        ("th", "กระต่าย|เก็บ|แก้ว|ขวัญ|คาราบาว|เจ|ดา|บอดี้สแลม|เบิร์ด|พลอย|เพลง|รัก|โลโซ|วันนี้|เสก|อัสนี"),
        ("he", "אביב|ברי|גלי|דנה|הדג נחש|ויקטור|זהר|חוה|טל|יהודית|כוורת|לאה|משינה|נועה|סטטיק|עידן|פורטיס|צביקה|קרן|ריטה|שלמה|תמוז"),
        ("ar", "أحلام|آمال|أنغام|باسم|تامر|ثامر|جورج|حسين|خالد|ديانا|راشد|سميرة|شيرين|صابر|طارق|عمرو دياب|فيروز|كاظم|ليلى|محمد|نانسي|هاني|وردة|يارا"),
        ("fa", "آرش|ابی|بهنام|پویا|ترانه|جمشید|چاوشی|حبیب|داریوش|رضا|ژیلا|ساسی|شادمهر|علی|فرامرز|کوروش|گوگوش|لیلا|محسن|نامجو|ویگن|هایده|یگانه"),
        ("ja", "ア|ああ|アイ|いきものがかり|カード|かい|かき|がき|きみ|サカナクション|スーパー|すし|ずっと|つき|っつ|ハナ|バナナ|パナマ|はは|ゆず|ラブ|わたし|ん|愛|夏|夜|A|YOASOBI|2月"),
        ("zh-Hans", "阿妹|爱|ABBA|Adele|蔡依林|陈奕迅|Coldplay|邓紫棋|李荣浩|林俊杰|刘德华|鹿晗|绿色|乱|王菲|五月天|Wham!|张学友|周杰伦|Zara|김|1989"),
        ("zh-Hant", "一人|十年|五月天|王菲|吳青峰|周杰倫|林俊傑|張學友|陳奕迅|鄧紫棋|蘇打綠|ABBA|Zara"),
        ("fil", "Nadine|Nora|Ñora|Ngayon|Ogie"),
        ("sl", "Cona|Čas|Dan|Sanje|Šport|Zala|Žar"),
    ];

    #[test]
    fn sorted() {
        assert_eq!(KOREAN.split('|').count(), 78);
        let mut wrong = vec![];
        for (code, names) in SORTED {
            let o = order(code);
            for pair in names.split('|').collect::<Vec<_>>().windows(2) {
                let (a, b) = (key_of(&o, pair[0]), key_of(&o, pair[1]));
                if a >= b || b.starts_with(&a) || o.shelf(pair[0]) > o.shelf(pair[1]) {
                    wrong.push((*code, pair[0], a, pair[1], b));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:x?}");
    }
    #[test]
    fn equal() {
        for (code, a, b) in [
            ("en", "Beyoncé", "BEYONCE"),
            ("en", "The Beatles", "Beatles"),
            ("ko", "[봄]", "봄"),
            ("ko", "가 01", "가 1"),
            ("ko", "", " "),
            ("ja", "ｱ", "あ"),
            ("sv", "A\u{30a}sa", "Åsa"),
            ("sv", "ænd", "Änd"),
            ("fa", "یک", "يك"),
            ("hy", "ԵՐԵՎԱՆ", "Երևան"),
            ("uz", "Goʻzal", "Go'zal"),
            ("uz", "Maʼno", "ma'no"),
            ("vi", "Ổn", "ôn"),
            ("cs", "CHINASKI", "Chinaski"),
        ] {
            let o = order(code);
            assert_eq!(key_of(&o, a), key_of(&o, b), "{a} {b}");
        }
    }
    #[test]
    fn shelves() {
        for (code, all) in [
            ("ko", "가ㄱ까ㄱㄸㄷㄳㄱㅏㅇ힣ㅎÄAサあ周漢々漢2#Дя"),
            ("sv", "ÅÅÄÄæÄÖÖøÖéEüY漢漢가ㄱДЯ1#"),
            ("tr", "ıIIIiİİİşŞ"),
            ("ru", "ёЕйЙяЯіИзЗaA漢漢ωΩ#"),
            ("ja", "がかパはーあんわ漢漢夏漢aA가ㄱ"),
            ("zh-Hans", "周Z爱AaAзЯ"),
            ("zh-Hant", "一1十2aA"),
            ("fa", "ککكکآآاايی"),
            ("en", "ßSÑNأع"),
        ] {
            let (o, names) = (order(code), names(order(code).number()));
            let all: Vec<char> = all.replace('я', "Я").chars().collect();
            for pair in all.as_chunks::<2>().0 {
                let (name, want) = (String::from(pair[0]), String::from(pair[1]));
                assert_eq!(names[o.shelf(&name) as usize], want, "{code} {name}");
            }
        }
        let o = order("cs");
        assert_eq!(["Chinaski", "Cirkus", "The Who"].map(|n| names(o.number())[o.shelf(n) as usize]), ["Ch", "C", "W"]);
        let o = order("th");
        assert_eq!(names(o.number())[o.shelf("เพลง") as usize], "พ");
        for (t, tongue) in ALL.iter().enumerate() {
            let number = Order::of(t);
            let (o, names) = (Order::new(number, Readings::None), names(number));
            assert!(names.len() < SHELVES && names.last() == Some(&"#"), "{}", tongue.code);
            assert_eq!((o.shelf("") as usize, o.shelf("★") as usize), (names.len() - 1, names.len() - 1));
            assert!((1..names.len()).all(|i| !names[..i].contains(&names[i])), "{} {names:?}", tongue.code);
            assert!(o.letters.iter().all(|l| l.1 < FOREIGN_LATIN - OWN));
        }
        assert_eq!(["de", "it", "sw"].map(|c| Order::of(by_code(c).unwrap())), [0; 3]);
        assert_eq!(Order::new(200, Readings::None).number(), 0);
    }
    #[test]
    fn any_letters() {
        let odd: Vec<char> = "가ㄱㅏaあーがっ漢Яйё019 .-éåchzsdžñThe 😀★・เกأیʻ\u{301}\0".chars().collect();
        let mut r = Rng::new(9);
        for code in ["ko", "en", "ja", "zh-Hans", "zh-Hant", "cs", "hu", "uz", "kk", "th", "fa", "da"] {
            let o = order(code);
            let mut last = (String::new(), key_of(&o, ""));
            for _ in 0..20_000 {
                let name: String = (0..r.below(9)).map(|_| odd[r.below(odd.len() as u32) as usize]).collect();
                let k = key_of(&o, &name);
                assert_eq!(k[0], o.shelf(&name), "{code} {name:?}");
                assert!(k.len() <= 4 * name.len() + 2, "{code} {name:?}");
                assert!(
                    k == last.1 || !k.starts_with(&last.1) && !last.1.starts_with(&k),
                    "{code} {name:?} {:?}",
                    last.0
                );
                last = (name, k);
            }
        }
        let long = |n| key_of(&order("en"), &"9".repeat(n));
        assert!(long(1000) > long(200));
    }
}
