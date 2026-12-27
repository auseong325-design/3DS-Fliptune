// SPDX-License-Identifier: MIT
//! QR versions 1 to 40 (legacy reader 1 to 10). All contents are inert text.
use super::*;
mod camera;
mod rs;
mod text;
pub use camera::{read, scan, Work};
use rs::Layout;
pub use text::{classify, Form, Message};
#[derive(Debug, PartialEq, Eq)]
pub struct Code {
    pub side: usize,
    pub modules: Vec<u8>,
}
fn positions(n: usize, i: usize) -> (usize, usize) {
    let a = match i {
        0..=5 => 8 + i * n,
        6 | 7 => 8 + (i + 1) * n,
        8 => 7 + 8 * n,
        _ => 14 - i + 8 * n,
    };
    let b = if i < 8 { n - 1 - i + 8 * n } else { 8 + (n - 15 + i) * n };
    (a, b)
}
fn bch(data: usize, bits: usize, poly: usize) -> usize {
    let mut r = data;
    for _ in 0..bits {
        r <<= 1;
        if r & (1 << bits) != 0 {
            r ^= poly
        }
    }
    data << bits | r
}
fn format(level: usize, mask: usize) -> usize {
    bch([1, 0, 3, 2][level] * 8 + mask, 10, 0x537) ^ 0x5412
}
fn pattern(v: usize) -> Res<Vec<u8>> {
    let n = 4 * v + 17;
    let mut p = array(n * n, 0u8)?;
    let mut set = |x: usize, y: usize, c: bool| p[y * n + x] = 2 | u8::from(c);
    for i in 0..n {
        set(6, i, i % 2 == 0);
        set(i, 6, i % 2 == 0)
    }
    for (x, y) in [(3usize, 3usize), (3, n - 4), (n - 4, 3)] {
        for b in y.saturating_sub(4)..=(y + 4).min(n - 1) {
            for a in x.saturating_sub(4)..=(x + 4).min(n - 1) {
                set(a, b, !matches!(a.abs_diff(x).max(b.abs_diff(y)), 2 | 4))
            }
        }
    }
    if v > 1 {
        let coords = ft_qr::centres(v);
        for &x in &coords {
            for &y in &coords {
                if (x == 6 && (y == 6 || y == n - 7)) || (y == 6 && x == n - 7) {
                    continue;
                }
                for j in y - 2..=y + 2 {
                    for i in x - 2..=x + 2 {
                        set(i, j, x.abs_diff(i).max(y.abs_diff(j)) != 1)
                    }
                }
            }
        }
    }
    if v >= 7 {
        let bits = bch(v, 12, 0x1f25);
        for i in 0..18 {
            let (x, y) = (n - 11 + i % 3, i / 3);
            set(x, y, bits >> i & 1 != 0);
            set(y, x, bits >> i & 1 != 0)
        }
    }
    set(8, n - 8, true);
    for i in 0..15 {
        let (a, b) = positions(n, i);
        p[a] = 2;
        p[b] = 2
    }
    Ok(p)
}
fn mask(id: usize, x: usize, y: usize) -> u8 {
    let z = x * y;
    let bit = match id {
        0 => (x + y) & 1,
        1 => y & 1,
        2 => x % 3,
        3 => (x + y) % 3,
        4 => (y / 2 + x / 3) & 1,
        5 => z % 6,
        6 => ((z & 1) + z % 3) & 1,
        _ => ((x + y) + z % 3) & 1,
    };
    u8::from(bit == 0)
}
// A turn covers whole pairs of columns. Keep the bit index across turns.
struct Zig {
    x: usize,
    up: bool,
    i: usize,
}
impl Zig {
    fn new(n: usize) -> Self {
        Self { x: n - 1, up: true, i: 0 }
    }
    fn visit(&mut self, n: usize, p: &[u8], pairs: usize, mut f: impl FnMut(usize, usize, usize, usize)) {
        let Self { mut x, mut up, mut i } = *self;
        for _ in 0..pairs {
            if x == 0 {
                break;
            }
            if x == 6 {
                x -= 1
            }
            for j in 0..n {
                let y = if up { n - 1 - j } else { j };
                for a in [x, x - 1] {
                    let at = y * n + a;
                    if p[at] == 0 {
                        f(i, at, a, y);
                        i += 1
                    }
                }
            }
            up = !up;
            x = x.saturating_sub(2);
        }
        *self = Self { x, up, i };
    }
}
fn penalty(n: usize, p: &[u8], rows: core::ops::Range<usize>) -> usize {
    let mut score = 0;
    for (line, step) in [(n, 1), (1, n)] {
        for k in rows.clone() {
            let (mut last, mut run, mut bits) = (2, 0, 0usize);
            for j in 0..n {
                let c = p[k * line + j * step];
                run = if last == c { run + 1 } else { 1 };
                last = c;
                score += match run {
                    5 => 3,
                    6.. => 1,
                    _ => 0,
                };
                bits = (bits << 1 | c as usize) & 2047;
                if j >= 10 && matches!(bits, 0x5d | 0x5d0) {
                    score += 40
                }
            }
        }
    }
    for y in rows.start.max(1)..rows.end {
        for x in 1..n {
            let i = y * n + x;
            if p[i] == p[i - 1] && p[i] == p[i - n] && p[i] == p[i - n - 1] {
                score += 3
            }
        }
    }
    score
}
pub fn make(s: &str) -> Res<Code> {
    if s.len() > 271 {
        return Err(Error::TooBig);
    }
    make_full(s)
}
/// Extended byte-mode writer. The caller supplies a quiet zone of four modules.
pub fn make_full(s: &str) -> Res<Code> {
    let mut writer = Maker::new(s)?;
    loop {
        if let Some(code) = writer.step()? {
            return Ok(code);
        }
    }
}
/// Byte-mode encoder for the worker. One block, stripe or scoring band per turn.
pub struct Maker {
    n: usize,
    level: usize,
    layout: Layout,
    plain: Vec<u8>,
    block: usize,
    coded: Vec<u8>,
    base: Vec<u8>,
    best: usize,
    modules: Vec<u8>,
    trial: Vec<u8>,
    id: usize,
    path: Zig,
    row: usize,
    score: usize,
    dark: usize,
}
impl Maker {
    pub fn new(s: &str) -> Res<Self> {
        if s.is_empty() || s.len() > 2953 {
            return Err(Error::TooBig);
        }
        let size = |v| s.len() + if v >= 10 { 3 } else { 2 };
        let v = (1..=40).find(|&v| size(v) <= Layout::new(v, 0).room).ok_or(Error::TooBig)?;
        let level = usize::from(size(v) <= Layout::new(v, 1).room);
        let l = Layout::new(v, level);
        let mut b = array(l.room, 0)?;
        b.clear();
        let mut rest = 0x40;
        let len = (s.len() as u16).to_be_bytes();
        for &x in len[usize::from(v < 10)..].iter().chain(s.as_bytes()) {
            b.push(rest | x >> 4);
            rest = x << 4
        }
        b.push(rest);
        let mut pad = 236;
        while b.len() < l.room {
            b.push(pad);
            pad ^= 253
        }
        let n = v * 4 + 17;
        let coded = array(l.total, 0)?;
        Ok(Self {
            n,
            level,
            layout: l,
            plain: b,
            block: 0,
            coded,
            base: pattern(v)?,
            best: usize::MAX,
            modules: array(n * n, 0)?,
            trial: array(n * n, 0)?,
            id: 0,
            path: Zig::new(n),
            row: 0,
            score: 0,
            dark: 0,
        })
    }
    pub fn step(&mut self) -> Res<Option<Code>> {
        if self.id >= 8 {
            return Err(BAD);
        }
        if self.block < self.layout.blocks() {
            self.layout.transform_one(&self.plain, true, self.block, &mut self.coded)?;
            self.block += 1;
            return Ok(None);
        }
        let (n, id) = (self.n, self.id);
        let trial = &mut self.trial;
        if self.path.x > 0 {
            if self.path.x == n - 1 {
                for (c, a) in trial.iter_mut().zip(&self.base) {
                    *c = a & 1
                }
            }
            self.path.visit(n, &self.base, 1050 / n, |i, at, x, y| {
                trial[at] = (self.coded.get(i / 8).copied().unwrap_or(0) >> (7 - i % 8) & 1) ^ mask(id, x, y)
            });
            if self.path.x > 0 {
                return Ok(None);
            }
            let bits = format(self.level, id);
            for i in 0..15 {
                let (a, b) = positions(n, i);
                trial[a] = (bits >> i & 1) as u8;
                trial[b] = trial[a]
            }
            if n > 33 {
                return Ok(None);
            }
        }
        let end = n.min(self.row + 1250 / n);
        self.score += penalty(n, trial, self.row..end);
        self.dark += trial[self.row * n..end * n].iter().filter(|&&b| b != 0).count();
        self.row = end;
        if end < n {
            return Ok(None);
        }
        self.score += (self.dark * 20).abs_diff(10 * n * n) / (n * n) * 10;
        if self.score < self.best {
            self.best = self.score;
            core::mem::swap(&mut self.modules, trial);
        }
        self.id += 1;
        self.path = Zig::new(n);
        self.row = 0;
        self.score = 0;
        self.dark = 0;
        Ok((self.id == 8).then(|| Code { side: n, modules: core::mem::take(&mut self.modules) }))
    }
}
pub fn decode(n: usize, m: &[u8]) -> Res<String> {
    if !(21..=57).contains(&n) || n % 4 != 1 || m.len() != n * n {
        return Err(BAD);
    }
    let v = (n - 17) / 4;
    let (mut first, mut second) = (0usize, 0usize);
    for i in 0..15 {
        let (a, b) = positions(n, i);
        first |= usize::from(m[a] & 1) << i;
        second |= usize::from(m[b] & 1) << i
    }
    let mut best = (4, 0, 0);
    for l in 0..4 {
        for id in 0..8 {
            let bits = format(l, id);
            let d = (bits ^ first).count_ones().min((bits ^ second).count_ones());
            if d < best.0 {
                best = (d, l, id)
            }
        }
    }
    if best.0 > 3 {
        return Err(BAD);
    }
    let l = Layout::new(v, best.1);
    let p = pattern(v)?;
    let mut words = array(l.total, 0)?;
    Zig::new(n).visit(n, &p, n, |i, at, x, y| {
        if i < 8 * l.total {
            words[i / 8] |= ((m[at] & 1) ^ mask(best.2, x, y)) << (7 - i % 8)
        }
    });
    let plain = l.transform(&words, false)?;
    text::payload(v, &plain)
}
