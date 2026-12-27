// SPDX-License-Identifier: GPL-3.0-only
//! The inside of the calculator: numbers with twenty decimal digits, of which twelve are shown, and what its keys do. It works
//! like the one of the DSi edition, key for key.
use alloc::{format, string::String, vec::Vec};
use core::cmp::Ordering;
use ft_base::{Error, Rd, Res, Wr};
use ft_text::tongue::Tongue;

const DIGITS: usize = 20;
pub const SHOWN: usize = 12;
/// Lines that stay on the strip of paper
pub const TAPE: usize = 24;

/// 0.d0d1d2… times ten to the `exp`; zero has only zeros
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Num {
    neg: bool,
    exp: i16,
    d: [u8; DIGITS],
}
impl Num {
    pub fn is_zero(&self) -> bool {
        self.d[0] == 0
    }
    /// Out of digits before which stands the point after `exp` of them, rounded to `keep` digits
    fn rounded(neg: bool, mut exp: i32, digits: &[u8], keep: i32) -> Num {
        let Some(first) = digits.iter().position(|&d| d != 0) else { return Num::default() };
        exp -= first as i32;
        let digits = &digits[first..];
        if keep < 0 {
            return Num::default();
        }
        let keep = (keep as usize).min(DIGITS);
        let mut d = [0; DIGITS];
        let n = digits.len().min(keep);
        d[..n].copy_from_slice(&digits[..n]);
        if digits.get(keep).is_some_and(|&x| x >= 5) {
            let mut i = keep;
            loop {
                if i == 0 {
                    // 9.99 has become 10
                    d = [0; DIGITS];
                    d[0] = 1;
                    exp += 1;
                    break;
                }
                i -= 1;
                if d[i] < 9 {
                    d[i] += 1;
                    break;
                }
                d[i] = 0;
            }
        }
        if d[0] == 0 {
            return Num::default();
        }
        Num { neg, exp: exp.clamp(-9999, 9999) as i16, d }
    }
    fn size(&self, o: &Num) -> Ordering {
        self.exp.cmp(&o.exp).then(self.d.cmp(&o.d))
    }
    fn plus(&self, o: &Num) -> Num {
        if self.is_zero() {
            return *o;
        }
        if o.is_zero() {
            return *self;
        }
        let (a, b) = if self.size(o) == Ordering::Less { (o, self) } else { (self, o) };
        let gap = (a.exp - b.exp) as usize;
        if gap > DIGITS {
            return *a;
        }
        const ROOM: usize = 2 * DIGITS + 2;
        let mut w = [0i8; ROOM];
        a.d.iter().enumerate().for_each(|(i, &d)| w[i + 1] = d as i8);
        let sign = if a.neg == b.neg { 1 } else { -1 };
        b.d.iter().enumerate().for_each(|(i, &d)| w[i + 1 + gap] += sign * d as i8);
        for i in (1..ROOM).rev() {
            let carry = w[i].div_euclid(10);
            w[i] -= carry * 10;
            w[i - 1] += carry;
        }
        Num::rounded(a.neg, a.exp as i32 + 1, &w.map(|v| v as u8), DIGITS as i32)
    }
    fn times(&self, o: &Num) -> Num {
        let mut w = [0u16; 2 * DIGITS];
        for (i, &a) in self.d.iter().enumerate() {
            for (j, &b) in o.d.iter().enumerate() {
                w[i + j + 1] += a as u16 * b as u16;
            }
        }
        for i in (1..w.len()).rev() {
            w[i - 1] += w[i] / 10;
            w[i] %= 10;
        }
        Num::rounded(self.neg != o.neg, self.exp as i32 + o.exp as i32, &w.map(|v| v as u8), DIGITS as i32)
    }
    /// `o` is not zero.
    fn over(&self, o: &Num) -> Num {
        if self.is_zero() {
            return *self;
        }
        // by hand, digit after digit; the rest keeps one more place than the divisor
        let mut rest = [0i8; DIGITS + 1];
        self.d.iter().enumerate().for_each(|(i, &d)| rest[i + 1] = d as i8);
        let mut w = [0u8; DIGITS + 2];
        for q in &mut w {
            while rest[0] > 0 || rest[1..].iter().map(|&r| r as u8).cmp(o.d.iter().copied()) != Ordering::Less {
                let mut borrow = 0;
                for j in (0..=DIGITS).rev() {
                    let v = rest[j] - borrow - if j > 0 { o.d[j - 1] as i8 } else { 0 };
                    borrow = (v < 0) as i8;
                    rest[j] = v + 10 * borrow;
                }
                *q += 1;
            }
            rest.rotate_left(1);
            rest[DIGITS] = 0;
        }
        Num::rounded(self.neg != o.neg, self.exp as i32 - o.exp as i32 + 1, &w, DIGITS as i32)
    }
    /// At most twelve digits, the 0 before the point counted; `None` when it is too large for them
    pub fn text(&self) -> Option<String> {
        let keep = if self.exp > 0 { SHOWN as i32 } else { SHOWN as i32 - 1 + self.exp as i32 };
        let r = Num::rounded(self.neg, self.exp as i32, &self.d, keep);
        if r.is_zero() {
            return Some("0".into());
        }
        if r.exp as usize > SHOWN && r.exp > 0 {
            return None;
        }
        let mut s = String::from(if r.neg { "-" } else { "" });
        if r.exp <= 0 {
            s.push('0');
        }
        let last = r.d.iter().rposition(|&d| d != 0).map_or(1, |i| i as i32 + 1);
        for i in 0..r.exp.max(0) as i32 {
            s.push((b'0' + r.d[i as usize]) as char);
        }
        if last > r.exp as i32 {
            s.push('.');
            for i in r.exp as i32..last {
                s.push(if i < 0 { '0' } else { (b'0' + r.d[i as usize]) as char });
            }
        }
        Some(s)
    }
    fn read(s: &str) -> Num {
        let digits: Vec<u8> = s.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
        let whole = s.trim_start_matches('-').split('.').next().map_or(0, str::len);
        Num::rounded(s.starts_with('-'), whole as i32, &digits, DIGITS as i32)
    }
}
/// Commas between the thousands
pub fn grouped(s: &str) -> String {
    let (sign, s) = s.strip_prefix('-').map_or(("", s), |s| ("-", s));
    let whole = s.find('.').unwrap_or(s.len());
    let mut out = String::from(sign);
    for (i, c) in s.char_indices() {
        if i > 0 && i < whole && (whole - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
/// The same with the signs of a language: `1.234,5`
pub fn as_written(s: &str, t: &Tongue) -> String {
    let own = |c| match c {
        ',' => t.thousands,
        '.' => t.tenths,
        c => c,
    };
    s.chars().map(own).collect()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// Divided by zero
    Zero,
    /// More than twelve digits
    Long,
}
/// One sum on the strip
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub sum: String,
    /// `None`: there was none
    pub result: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sums {
    x: Num,
    left: Num,
    pub memory: Num,
    again: Num,
    /// What is being typed; empty: `x` is shown
    typed: String,
    pub op: Option<char>,
    again_op: Option<char>,
    last: char,
    /// The right side was entered.
    given: bool,
    pub wrong: Option<Wrong>,
    /// The newest last
    pub tape: Vec<Line>,
    /// Sums printed so far
    pub printed: u32,
}
impl Sums {
    pub fn text(&self) -> Option<String> {
        match (self.wrong, self.typed.is_empty()) {
            (Some(_), _) => None,
            (_, false) => Some(self.typed.clone()),
            _ => self.x.text(),
        }
    }
    fn works_out(&mut self, op: char, a: Num, b: Num) -> Option<Num> {
        let r = match op {
            '+' => Some(a.plus(&b)),
            '-' => Some(a.plus(&Num { neg: !b.neg, ..b })),
            '*' => Some(a.times(&b)),
            _ if b.is_zero() => None,
            _ => Some(a.over(&b)),
        };
        let result = r.and_then(|r| r.text());
        if result.is_none() {
            self.wrong = Some(if r.is_none() { Wrong::Zero } else { Wrong::Long });
        }
        let side = |n: Num| n.text().map_or("E".into(), |s| grouped(&s));
        let sign = match op {
            '*' => '×',
            '/' => '÷',
            o => o,
        };
        if self.tape.len() == TAPE {
            self.tape.remove(0);
        }
        self.tape.push(Line { sum: format!("{} {sign} {}", side(a), side(b)), result: result.as_deref().map(grouped) });
        self.printed += 1;
        r.filter(|_| self.wrong.is_none())
    }
    /// What is typed becomes the number shown.
    fn settle(&mut self) {
        if !self.typed.is_empty() {
            self.x = Num::read(&self.typed);
            self.typed.clear();
        }
    }
    fn equals(&mut self) {
        self.settle();
        if let Some(op) = self.op.take() {
            self.again = if self.given { self.x } else { self.left };
            self.again_op = Some(op);
            if let Some(r) = self.works_out(op, self.left, self.again) {
                self.x = r;
            }
        } else if let Some(op) = self.again_op {
            if let Some(r) = self.works_out(op, self.x, self.again) {
                self.x = r;
            }
        }
        self.given = false;
    }
    /// `0`-`9 . + - * / = %`, `C` clear, `B` one digit back, `N` the sign, `R` the memory (twice: empty it), `P` M+, `Q` M-,
    /// `Z` two zeros
    pub fn key(&mut self, key: char) {
        if key == 'Z' {
            self.key('0');
            if self.typed != "0" {
                self.key('0');
            }
            return;
        }
        if self.wrong.is_some() && key != 'C' {
            return;
        }
        let before = core::mem::replace(&mut self.last, key);
        match key {
            '0'..='9' | '.' => {
                if self.typed.is_empty() {
                    self.typed.push('0');
                    if self.op.is_none() {
                        self.again_op = None;
                    }
                }
                self.given = true;
                let full = self.typed.bytes().filter(u8::is_ascii_digit).count() >= SHOWN;
                if key == '.' && self.typed.contains('.') || key != '.' && full {
                    return;
                }
                if key != '.' && matches!(&*self.typed, "0" | "-0") {
                    self.typed.pop();
                }
                self.typed.push(key);
            }
            'C' => {
                // the number first, then the sum; the memory and the strip stay
                if self.wrong.is_none() && !matches!(&*self.typed, "" | "0") {
                    self.typed = "0".into();
                    return;
                }
                let (memory, tape) = (self.memory, core::mem::take(&mut self.tape));
                *self = Sums { memory, tape, printed: self.printed, last: key, ..Sums::default() };
            }
            'B' => {
                if !self.typed.is_empty() {
                    self.typed.pop();
                    if matches!(&*self.typed, "" | "-") {
                        self.typed = "0".into();
                    }
                }
            }
            'N' => {
                if let Some(s) = self.typed.strip_prefix('-') {
                    self.typed = s.into();
                } else if !self.typed.is_empty() {
                    self.typed.insert(0, '-');
                } else if !self.x.is_zero() {
                    self.x.neg = !self.x.neg;
                    self.given |= self.op.is_some();
                }
            }
            '%' => {
                self.settle();
                self.x.exp = if self.x.is_zero() { 0 } else { self.x.exp - 2 };
                if matches!(self.op, Some('+' | '-')) {
                    self.x = self.x.times(&self.left);
                }
                self.given |= self.op.is_some();
            }
            'R' if before == 'R' => self.memory = Num::default(),
            'R' => {
                self.typed.clear();
                self.x = self.memory;
                self.given |= self.op.is_some();
            }
            'P' | 'Q' => {
                if self.op.is_some() && self.given {
                    self.equals();
                }
                self.settle();
                if self.wrong.is_some() {
                    return;
                }
                let v = Num { neg: self.x.neg != (key == 'Q'), ..self.x };
                let v = self.memory.plus(&v);
                match v.text() {
                    Some(_) => self.memory = v,
                    None => self.wrong = Some(Wrong::Long),
                }
            }
            '=' => self.equals(),
            '+' | '-' | '*' | '/' => {
                self.settle();
                if let Some(op) = self.op.filter(|_| self.given) {
                    let Some(r) = self.works_out(op, self.left, self.x) else { return };
                    self.x = r;
                }
                (self.left, self.op, self.given) = (self.x, Some(key), false);
            }
            _ => {}
        }
    }
}

impl Num {
    fn write(&self, w: &mut Wr) {
        w.u8(self.neg as u8).i16(self.exp).bytes(&self.d);
    }
    fn from(r: &mut Rd) -> Res<Num> {
        let (neg, exp, d) = (r.u8()? != 0, r.u16le()? as i16, r.array::<DIGITS>()?);
        let good = d.iter().all(|&d| d < 10) && exp.abs() < 9999 && (d[0] > 0 || d == [0; DIGITS]);
        good.then_some(Num { neg, exp, d }).ok_or(Error::Bad("number"))
    }
}
/// What is remembered for the next time: the number that is shown, the memory and the last lines of the strip
impl Sums {
    pub fn write(&self) -> Vec<u8> {
        let mut w = Wr::new();
        w.u8(1);
        if self.typed.is_empty() { self.x } else { Num::read(&self.typed) }.write(&mut w);
        self.memory.write(&mut w);
        let last = &self.tape[self.tape.len().saturating_sub(10)..];
        for l in last {
            w.str(&l.sum).str(l.result.as_deref().unwrap_or(""));
        }
        w.data
    }
    pub fn read(data: &[u8]) -> Sums {
        let mut s = Sums::default();
        let mut r = Rd::new(data);
        if r.u8() != Ok(1) {
            return s;
        }
        let (Ok(x), Ok(memory)) = (Num::from(&mut r), Num::from(&mut r)) else { return s };
        (s.x, s.memory) = (x, memory);
        while let (Ok(sum), Ok(result)) = (r.str(), r.str()) {
            s.tape.push(Line { sum, result: Some(result).filter(|r| !r.is_empty()) });
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_text::tongue;
    fn after(keys: &str) -> String {
        let mut s = Sums::default();
        keys.chars().for_each(|k| s.key(k));
        s.text().unwrap_or("E".into())
    }
    #[test]
    fn sums() {
        for (keys, shows) in [
            ("1+2=", "3"),
            ("0.1+0.2=", "0.3"),
            ("1/3*3=", "1"),
            ("2/3=", "0.66666666667"),
            ("999999999999+1=", "E"),
            ("5/0=", "E"),
            ("5/0=C", "0"),
            ("200+10%=", "220"),
            ("50*20%=", "10"),
            ("3+==", "9"),
            ("2*3===", "54"),
            ("12.50B", "12.5"),
            ("5N", "-5"),
            ("8-12=", "-4"),
            ("7P3PCR", "10"),
            ("7PRR5+R=", "5"),
            ("1Z0", "1000"),
            ("Z", "0"),
            ("123456789012345", "123456789012"),
            ("0.00001*0.00001=", "0.0000000001"),
            ("0.000001*0.000001=", "0"),
            ("1-0.9-0.1=", "0"),
            ("9999999.5*2=", "19999999"),
            ("100-1/3=", "33"),
        ] {
            assert_eq!(after(keys), shows, "{keys}");
        }
        assert_eq!((grouped("-1234567.891"), grouped("123")), ("-1,234,567.891".into(), "123".into()));
        let of = |code| as_written("1,234.5 + 2", &tongue::ALL[tongue::by_code(code).unwrap()]);
        assert_eq!(["ko", "de", "fr"].map(of), ["1,234.5 + 2", "1.234,5 + 2", "1\u{202f}234,5 + 2"]);
    }
    #[test]
    fn like_whole_numbers() {
        let mut rng = ft_base::Rng::new(5);
        for _ in 0..20_000 {
            let (a, b) = (rng.below(2_000_000) as i64 - 1_000_000, rng.below(90_000) as i64 - 45_000);
            let n = |v: i64| Num::read(&format!("{v}"));
            let same = |r: Num, v: i64| assert_eq!(r.text().unwrap(), format!("{v}"), "{a} {b}");
            same(n(a).plus(&n(b)), a + b);
            same(n(a).times(&n(b)), a * b);
            if b != 0 {
                same(n(a * b).over(&n(b)), a);
            }
        }
    }
    #[test]
    fn any_keys() {
        let (mut s, mut rng) = (Sums::default(), ft_base::Rng::new(9));
        for _ in 0..200_000 {
            let k = b"0123456789.+-*/=%CBNRPQZ"[rng.below(24) as usize] as char;
            s.key(k);
            assert!(s.text().is_none_or(|t| t.bytes().filter(u8::is_ascii_digit).count() <= SHOWN), "{s:?}");
            assert!(s.tape.len() <= TAPE);
            if rng.below(100) == 0 {
                let kept = s.write();
                assert!(kept.len() <= 1024, "{}", kept.len());
                assert_eq!(Sums::read(&kept).memory, s.memory);
                Sums::read(&kept[..kept.len() / 2]);
            }
        }
    }
}
