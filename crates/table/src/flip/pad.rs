// SPDX-License-Identifier: GPL-3.0-only
//! The leaves of the pad. All of them are packed, only the one on top is open. Everything that is done can be taken back, as far as
//! the pad was when it was opened.
use alloc::{collections::VecDeque, sync::Arc, vec::Vec};
use ft_base::{Error, Res};
use ft_drawer::flip::{Frame, Packed, SPEEDS};

pub const WIDE: usize = 256;
pub const HIGH: usize = 192;
/// Bytes of one ink of a leaf
pub const PLANE: usize = WIDE * HIGH / 8;
/// The pad is that thick.
pub const MOST: usize = 300;
/// What is kept for the way back, in bytes
const BACK: usize = 1 << 20;
/// Leaves take no more than this; a hand that draws fills 1 to 3 KB of each
const ALL: usize = 3 << 20;

/// Black and red on white
pub const LOOK: u8 = 1 << 2;
/// The two inks of a leaf: 0 black, 1 red, 2 blue
pub fn inks(look: u8) -> [u8; 2] {
    [look & 3, look >> 2 & 3]
}
pub fn is_dark(look: u8) -> bool {
    look & 16 != 0
}
fn look(inks: [u8; 2], dark: bool) -> u8 {
    inks[0] | inks[1] << 2 | (dark as u8) << 4
}
/// How a colour covers: every point, every second one, every fourth one
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tone {
    #[default]
    Full,
    Half,
    Light,
}
impl Tone {
    /// Eight points of a row
    fn row(self, y: usize) -> u8 {
        match self {
            Tone::Full => 255,
            Tone::Half => [0x55, 0xAA][y & 1],
            Tone::Light => [0x55, 0, 0xAA, 0][y & 3],
        }
    }
    fn has(self, x: i32, y: i32) -> bool {
        self.row(y as usize) >> (x & 7) & 1 != 0
    }
}
/// Every point round this one, `far` to each side, as far as the leaf goes
fn round((x, y): (i32, i32), far: i32) -> impl Iterator<Item = (i32, i32)> {
    let row = move |v| (x - far..=x + far).map(move |u| (u, v));
    (y - far..=y + far).flat_map(row).filter(|p| (0..WIDE as i32).contains(&p.0) && (0..HIGH as i32).contains(&p.1))
}
/// Is there a ground of dots at this place, and which one? `point`: 0 paper, 1 and 2 the inks of the leaf
fn dots_at(point: &impl Fn(i32, i32) -> u8, at: (i32, i32)) -> Option<(u8, Tone)> {
    let all = [Tone::Half, Tone::Light].into_iter().flat_map(|t| [(1, t), (2, t)]);
    all.into_iter().find(|&(ink, tone)| {
        // dots that are there and that are missing, points between them with ink and all of these
        let mut n = [0; 4];
        round(at, 2).for_each(|(x, y)| match (tone.has(x, y), point(x, y) == ink) {
            (true, there) => n[!there as usize] += 1,
            (false, there) => {
                n[2] += there as u32;
                n[3] += 1;
            }
        });
        n[0] > n[1] && n[2] * 8 <= n[3] && in_dots(point, at, ink, tone)
    })
}
/// A dot, or the paper beside one
fn in_dots(point: &impl Fn(i32, i32) -> u8, at: (i32, i32), ink: u8, tone: Tone) -> bool {
    match tone.has(at.0, at.1) {
        true => point(at.0, at.1) == ink,
        false => point(at.0, at.1) == 0 && round(at, 1).any(|(x, y)| tone.has(x, y) && point(x, y) == ink),
    }
}
/// What a pen leaves: an ink (0 to 2), or nothing at all
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nib {
    pub ink: Option<u8>,
    pub tone: Tone,
    /// Points across
    pub wide: u8,
}
/// A piece of a leaf that is moved: which points it has, and both inks of them
#[derive(Clone)]
pub struct Piece {
    pub at: (i32, i32),
    pub w: usize,
    pub h: usize,
    /// 0 nothing, 1 and 2 the inks of its leaf
    dots: Vec<u8>,
}
impl Piece {
    /// As a leaf with this alone in its upper left corner
    pub fn planes(&self) -> Vec<u8> {
        let mut out = ft_base::room::zeros::<u8>(2 * PLANE).unwrap_or_default();
        for (i, &v) in self.dots.iter().enumerate().filter(|(_, v)| **v != 0) {
            let (x, y) = (i % self.w, i / self.w);
            if let Some(b) = out.get_mut((v as usize - 1) * PLANE + y * 32 + x / 8) {
                *b |= 1 << (x % 8);
            }
        }
        out
    }
}
enum Step {
    /// Points that have changed on a leaf, and its look before and after
    Drawn {
        leaf: usize,
        was: u8,
        now: u8,
        points: Packed,
    },
    /// A leaf came in, and what it was.
    In(usize, Arc<Packed>),
    Out(usize, Arc<Packed>),
}
impl Step {
    fn size(&self) -> usize {
        32 + match self {
            Step::Drawn { points, .. } => points.size(),
            Step::In(..) => 0,
            Step::Out(_, l) => l.size(),
        }
    }
}
pub struct Pad {
    leaves: Vec<Arc<Packed>>,
    /// The leaf on top: behind the last one lies a blank one
    at: usize,
    open: Frame,
    /// The open leaf as it is in `leaves`, or what it was before the stroke that is being drawn
    before: Option<Vec<u8>>,
    before_look: u8,
    pub speed: u16,
    pub looping: bool,
    back: VecDeque<Step>,
    forth: Vec<Step>,
    held: usize,
    bytes: usize,
    /// Rows and columns (from, to) of the open leaf that look otherwise since `fresh`
    news: Option<[usize; 4]>,
    /// The look for leaves that nobody has drawn on
    look: u8,
}
impl Pad {
    pub fn new() -> Res<Pad> {
        Pad::of(Vec::new(), 80, true)
    }
    pub fn of(leaves: Vec<Packed>, speed: u16, looping: bool) -> Res<Pad> {
        let mut all = Vec::new();
        all.try_reserve_exact(MOST).map_err(|_| Error::NoMemory)?;
        all.extend(leaves.into_iter().take(MOST).map(Arc::new));
        let look = all.last().map_or(LOOK, |l| l.look);
        let mut p = Pad {
            bytes: all.iter().map(|l| l.size()).sum(),
            leaves: all,
            at: 0,
            open: blank(look)?,
            before: None,
            before_look: look,
            speed: SPEEDS.into_iter().min_by_key(|s| s.abs_diff(speed)).unwrap_or(80),
            looping,
            back: VecDeque::new(),
            forth: Vec::new(),
            held: 0,
            news: None,
            look,
        };
        p.unfold();
        Ok(p)
    }
    pub fn at(&self) -> usize {
        self.at
    }
    /// Leaves up to the last one that was drawn on
    pub fn len(&self) -> usize {
        self.leaves.iter().rposition(|l| !l.is_blank()).map_or(0, |i| i + 1)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn look(&self) -> u8 {
        self.open.look
    }
    /// Both inks of the leaf on top
    pub fn open(&self) -> &[u8] {
        &self.open.bits
    }
    pub fn is_blank(&self) -> bool {
        self.open.bits.iter().all(|&b| b == 0)
    }
    /// A leaf, as far as there is one at this place
    pub fn leaf(&self, i: usize) -> Option<&Arc<Packed>> {
        self.leaves.get(i)
    }
    /// All that is drawn, for the card
    pub fn leaves(&self) -> Vec<Arc<Packed>> {
        self.leaves[..self.len()].to_vec()
    }
    /// The part of the open leaf that looks otherwise than the last time somebody asked
    pub fn fresh(&mut self) -> Option<[usize; 4]> {
        self.news.take()
    }
    fn unfold(&mut self) {
        let leaf = self.leaves.get(self.at).map(|l| l.open());
        // a leaf that cannot be read was refused when the file was opened
        match leaf {
            Some(Ok(f)) => self.open = f,
            _ => {
                self.open.look = self.look;
                self.open.bits.fill(0);
            }
        }
        self.news = Some([0, 0, WIDE, HIGH]);
    }
    /// To the next blank one behind the last at most. False when it is there already.
    pub fn go(&mut self, to: usize) -> bool {
        let to = to.min(self.len()).min(MOST - 1);
        if to == self.at {
            return false;
        }
        self.end();
        self.look = self.open.look;
        self.at = to;
        self.unfold();
        true
    }

    // ---- drawing

    /// Everything until `end` is one step back.
    pub fn begin(&mut self) -> bool {
        if self.before.is_some() {
            return true;
        }
        let mut v = Vec::new();
        if v.try_reserve_exact(2 * PLANE).is_err() {
            return false;
        }
        v.extend_from_slice(&self.open.bits);
        (self.before, self.before_look) = (Some(v), self.open.look);
        true
    }
    /// True when something has changed.
    pub fn end(&mut self) -> bool {
        let Some(mut was) = self.before.take() else { return false };
        let look = self.open.look;
        if was == self.open.bits && look == self.before_look {
            return false;
        }
        // The two complete planes, eight bytes at a time, like the packer below.
        for (a, b) in was.as_chunks_mut::<8>().0.iter_mut().zip(self.open.bits.as_chunks::<8>().0) {
            *a = (u64::from_le_bytes(*a) ^ u64::from_le_bytes(*b)).to_le_bytes();
        }
        let (points, now) = match (Packed::of(&Frame { look: LOOK, bits: was }), Packed::of(&self.open)) {
            (Ok(p), Ok(n)) if self.fits(n.size()) => (p, Arc::new(n)),
            // no memory: the leaf is again what it was
            _ => {
                self.unfold();
                return false;
            }
        };
        if let Some(blank) = (self.leaves.len()..=self.at).map(|_| self.blank()).collect::<Option<Vec<_>>>() {
            self.bytes += blank.iter().map(|l| l.size()).sum::<usize>();
            self.leaves.extend(blank);
        }
        let Some(l) = self.leaves.get_mut(self.at) else { return false };
        self.bytes = self.bytes + now.size() - l.size();
        *l = now;
        self.did(Step::Drawn { leaf: self.at, was: self.before_look, now: look, points });
        true
    }
    /// A stroke is being drawn: the leaf on top is not yet what the pad knows.
    pub fn is_begun(&self) -> bool {
        self.before.is_some()
    }
    fn fits(&self, more: usize) -> bool {
        self.bytes + more <= ALL
    }
    fn blank(&self) -> Option<Arc<Packed>> {
        Packed::of(&blank(self.look).ok()?).ok().map(Arc::new)
    }
    /// The ink with this number, if the leaf has it or can have it: one of its two is still unused.
    pub fn plane(&self, ink: u8) -> Option<usize> {
        let have = inks(self.open.look);
        have.iter().position(|&i| i == ink).or_else(|| (0..2).find(|&i| self.is_free(i)))
    }
    fn is_free(&self, plane: usize) -> bool {
        self.open.bits[plane * PLANE..][..PLANE].as_chunks::<8>().0.iter().all(|b| *b == [0; 8])
    }
    /// The plane for this ink; an unused one becomes it.
    fn take(&mut self, ink: u8) -> Option<usize> {
        let i = self.plane(ink)?;
        let mut have = inks(self.open.look);
        have[i] = ink;
        self.open.look = look(have, is_dark(self.open.look));
        Some(i)
    }
    /// A row of points gets the ink, or loses what it has. `bits`: which of the eight
    fn put(&mut self, at: usize, bits: u8, plane: Option<usize>, tone: u8) {
        let [a, b] = [at, at + PLANE];
        if plane.is_none() || tone != 0 {
            // what is drawn last lies on top
            let off = !(bits & if plane.is_some() { tone } else { 255 });
            self.open.bits[a] &= off;
            self.open.bits[b] &= off;
        }
        if let Some(p) = plane {
            self.open.bits[p * PLANE + at] |= bits & tone;
        }
    }
    fn span(&mut self, y: i32, from: i32, to: i32, plane: Option<usize>, tone: Tone) {
        let (from, to) = (from.max(0), to.min(WIDE as i32 - 1));
        if !(0..HIGH as i32).contains(&y) || from > to {
            return;
        }
        let (y, from, to) = (y as usize, from as usize, to as usize);
        let row = tone.row(y);
        for i in from / 8..=to / 8 {
            let mut bits = 255u8;
            if i == from / 8 {
                bits &= 255 << (from % 8);
            }
            if i == to / 8 {
                bits &= 255 >> (7 - to % 8);
            }
            self.put(y * 32 + i, bits, plane, row);
        }
        self.looks([from, y, to + 1, y + 1]);
    }
    fn looks(&mut self, r: [usize; 4]) {
        let n = self.news.get_or_insert(r);
        *n = [n[0].min(r[0]), n[1].min(r[1]), n[2].max(r[2]), n[3].max(r[3])];
    }
    /// A straight piece of a line, with round ends. Only between `begin` and `end`. False: the leaf has no room for this ink.
    pub fn line(&mut self, nib: &Nib, a: (f32, f32), b: (f32, f32)) -> bool {
        let plane = match nib.ink {
            Some(i) => match self.take(i) {
                Some(p) => Some(p),
                None => return false,
            },
            None => None,
        };
        let long = (b.0 - a.0).abs().max((b.1 - a.1).abs());
        let n = (long as i32).clamp(1, 600);
        let (w, half) = (nib.wide.clamp(1, 48) as i32, nib.wide as f32 / 2.0);
        for i in 0..=n {
            let k = i as f32 / n as f32;
            let (x, y) = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
            let (left, top) = (libm::floorf(x - half + 0.5) as i32, libm::floorf(y - half + 0.5) as i32);
            for j in 0..w {
                let dy = j as f32 + 0.5 - half;
                let room = half * half - dy * dy;
                // how much of the round is missing in this row
                let cut = if w < 3 { 0 } else { (half - libm::sqrtf(room.max(0.0)) + 0.3) as i32 };
                self.span(top + j, left + cut, left + w - 1 - cut, plane, nib.tone);
            }
        }
        true
    }
    /// Pours a colour into what looks alike round a point: the paper, one ink, or a ground of dots. False when nothing came of it.
    pub fn fill(&mut self, nib: &Nib, at: (i32, i32)) -> bool {
        if !(0..WIDE as i32).contains(&at.0) || !(0..HIGH as i32).contains(&at.1) {
            return false;
        }
        let Some(plane) = nib.ink.map_or(Some(None), |i| self.take(i).map(Some)) else { return false };
        // which points belong together: the same ink, and for the paper also what lies between the points of a pattern
        let [mut a, mut b] = [Vec::new(), Vec::new()];
        if a.try_reserve_exact(PLANE).is_err() || b.try_reserve_exact(PLANE).is_err() {
            return false;
        }
        a.extend_from_slice(&self.open.bits[..PLANE]);
        b.extend_from_slice(&self.open.bits[PLANE..]);
        let point = |x: i32, y: i32| {
            let (i, bit) = (y as usize * 32 + x as usize / 8, x as usize % 8);
            a[i] >> bit & 1 | (b[i] >> bit & 1) << 1
        };
        let dots = dots_at(&point, at);
        const DOTS: u8 = 4;
        let kind = |x: i32, y: i32| match dots {
            Some((ink, tone)) if in_dots(&point, (x, y), ink, tone) => DOTS,
            _ => point(x, y),
        };
        let alike = kind(at.0, at.1);
        let Ok(mut done) = ft_base::room::zeros::<u8>(PLANE) else { return false };
        let mut open: Vec<(i16, i16)> = Vec::new();
        open.push((at.0 as i16, at.1 as i16));
        while let Some((x, y)) = open.pop() {
            let (x, y) = (x as i32, y as i32);
            let seen = |done: &[u8], x: i32| done[y as usize * 32 + x as usize / 8] >> (x % 8) & 1 != 0;
            if seen(&done, x) || kind(x, y) != alike {
                continue;
            }
            let (mut l, mut r) = (x, x);
            while l > 0 && kind(l - 1, y) == alike {
                l -= 1;
            }
            while r + 1 < WIDE as i32 && kind(r + 1, y) == alike {
                r += 1;
            }
            (l..=r).for_each(|x| done[y as usize * 32 + x as usize / 8] |= 1 << (x % 8));
            // dots over another ink mix both; over their own they would not be seen
            if alike == DOTS || plane.is_some_and(|p| p as u8 + 1 == alike) {
                self.span(y, l, r, None, Tone::Full);
            }
            self.span(y, l, r, plane, nib.tone);
            for v in [y - 1, y + 1] {
                if !(0..HIGH as i32).contains(&v) {
                    continue;
                }
                let mut x = l;
                while x <= r {
                    let there =
                        |x: i32| kind(x, v) == alike && done[v as usize * 32 + x as usize / 8] >> (x % 8) & 1 == 0;
                    if there(x) {
                        if open.try_reserve(1).is_err() {
                            return true;
                        }
                        open.push((x as i16, v as i16));
                        while x <= r && there(x) {
                            x += 1;
                        }
                    }
                    x += 1;
                }
            }
        }
        true
    }
    /// White paper, or black
    pub fn set_dark(&mut self, dark: bool) {
        self.open.look = look(inks(self.open.look), dark);
        self.news = Some([0, 0, WIDE, HIGH]);
    }
    /// A picture that comes from somewhere else, in one ink
    pub fn paste(&mut self, ink: u8, plane: &[u8]) -> bool {
        let Some(p) = self.take(ink) else { return false };
        for (i, &v) in plane.iter().enumerate().take(PLANE) {
            self.put(i, v, Some(p), 255);
        }
        self.news = Some([0, 0, WIDE, HIGH]);
        true
    }
    fn dot(&self, x: i32, y: i32) -> u8 {
        let (i, bit) = (y as usize * 32 + x as usize / 8, x as usize % 8);
        let at = |p: usize| self.open.bits[p * PLANE + i] >> bit & 1;
        if at(0) != 0 {
            1
        } else {
            at(1) * 2
        }
    }
    /// Cuts out what lies inside a line that was drawn round it, and leaves the paper there.
    pub fn cut(&mut self, way: &[(f32, f32)]) -> Option<Piece> {
        let least = |f: fn(&(f32, f32)) -> f32, most: f32| {
            let (a, b) = way.iter().map(f).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
            (a.clamp(0.0, most) as i32, libm::ceilf(b.clamp(0.0, most)) as i32)
        };
        if way.len() < 3 {
            return None;
        }
        let ((x0, x1), (y0, y1)) = (least(|p| p.0, WIDE as f32), least(|p| p.1, HIGH as f32));
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        if w < 4 || h < 4 {
            return None;
        }
        let mut dots = ft_base::room::zeros::<u8>(w * h).ok()?;
        let mut some = false;
        for j in 0..h {
            // where the line crosses the middle of the row
            let y = y0 as f32 + j as f32 + 0.5;
            let mut at: Vec<f32> = way
                .iter()
                .zip(way.iter().cycle().skip(1))
                .filter(|(a, b)| (a.1 <= y) != (b.1 <= y))
                .map(|(a, b)| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1))
                .collect();
            at.sort_by(f32::total_cmp);
            for p in at.chunks_exact(2) {
                let (from, to) = (libm::roundf(p[0]) as i32, libm::roundf(p[1]) as i32);
                for x in from.max(x0)..to.min(x1) {
                    let v = self.dot(x, y0 + j as i32);
                    dots[j * w + (x - x0) as usize] = v;
                    some |= v != 0;
                }
                self.span(y0 + j as i32, from, to - 1, None, Tone::Full);
            }
        }
        some.then_some(Piece { at: (x0, y0), w, h, dots })
    }
    /// It lies on the leaf where it is now.
    pub fn lay(&mut self, p: &Piece) {
        for (i, &v) in p.dots.iter().enumerate().filter(|(_, v)| **v != 0) {
            let (x, y) = (p.at.0 + (i % p.w) as i32, p.at.1 + (i / p.w) as i32);
            self.span(y, x, x, Some(v as usize - 1), Tone::Full);
        }
    }

    // ---- leaves

    /// The leaf once more behind itself, and it is on top. The next blank one when nothing is on it.
    pub fn copy(&mut self) -> bool {
        self.end();
        let Some(l) = self.leaves.get(self.at).cloned() else { return false };
        self.insert(self.at + 1, l)
    }
    /// A blank leaf behind this one
    pub fn add(&mut self) -> bool {
        self.end();
        self.look = self.open.look;
        if self.at >= self.leaves.len() {
            return false;
        }
        let Some(l) = self.blank() else { return false };
        self.insert(self.at + 1, l)
    }
    fn insert(&mut self, at: usize, l: Arc<Packed>) -> bool {
        if self.len() >= MOST || at >= MOST || !self.fits(l.size()) {
            return false;
        }
        self.leaves.truncate(MOST - 1);
        self.bytes += l.size();
        self.leaves.insert(at.min(self.leaves.len()), l.clone());
        self.did(Step::In(at, l));
        self.at = at;
        self.unfold();
        true
    }
    /// Takes the leaf out of the pad.
    pub fn remove(&mut self) -> bool {
        self.end();
        if self.at >= self.leaves.len() {
            return false;
        }
        let l = self.leaves.remove(self.at);
        self.bytes -= l.size();
        self.did(Step::Out(self.at, l));
        self.at = self.at.min(self.len());
        self.unfold();
        true
    }

    // ---- the way back

    fn did(&mut self, s: Step) {
        self.held += s.size();
        self.back.push_back(s);
        self.held -= self.forth.drain(..).map(|s| s.size()).sum::<usize>();
        while self.held > BACK {
            let Some(s) = self.back.pop_front() else { break };
            self.held -= s.size();
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.back.is_empty() || self.before.is_some()
    }
    /// The leaf comes on top where it was done. False: nothing is left.
    pub fn undo(&mut self) -> bool {
        self.end();
        let Some(s) = self.back.pop_back() else { return false };
        self.turn(&s, false);
        self.forth.push(s);
        true
    }
    pub fn redo(&mut self) -> bool {
        self.end();
        let Some(s) = self.forth.pop() else { return false };
        self.turn(&s, true);
        self.back.push_back(s);
        true
    }
    fn turn(&mut self, s: &Step, on: bool) {
        let at = match s {
            Step::Drawn { leaf, was, now, points } => {
                if let (Some(l), Ok(p)) = (self.leaves.get_mut(*leaf), points.open()) {
                    if let Ok(mut f) = l.open() {
                        f.bits.iter_mut().zip(&p.bits).for_each(|(a, b)| *a ^= b);
                        f.look = if on { *now } else { *was };
                        if let Ok(n) = Packed::of(&f) {
                            self.bytes = self.bytes + n.size() - l.size();
                            *l = Arc::new(n);
                        }
                    }
                }
                *leaf
            }
            Step::In(at, l) if on => {
                self.leaves.insert(*at.min(&self.leaves.len()), l.clone());
                self.bytes += l.size();
                *at
            }
            Step::Out(at, l) if !on => {
                self.leaves.insert(*at.min(&self.leaves.len()), l.clone());
                self.bytes += l.size();
                *at
            }
            Step::In(at, _) | Step::Out(at, _) => {
                if *at < self.leaves.len() {
                    self.bytes -= self.leaves.remove(*at).size();
                }
                at.saturating_sub(matches!(s, Step::In(..)) as usize)
            }
        };
        self.at = at.min(self.len()).min(MOST - 1);
        self.unfold();
    }
}
fn blank(look: u8) -> Res<Frame> {
    Ok(Frame { look, bits: ft_base::room::zeros(2 * PLANE)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    const PEN: Nib = Nib { ink: Some(0), tone: Tone::Full, wide: 2 };

    fn draw(p: &mut Pad, ink: u8, y: f32) -> bool {
        p.begin();
        let ok = p.line(&Nib { ink: Some(ink), ..PEN }, (20.0, y), (90.0, y + 9.0));
        p.end();
        ok
    }
    #[test]
    fn two_inks_a_leaf() {
        let mut p = Pad::new().unwrap();
        assert!(draw(&mut p, 2, 10.0) && draw(&mut p, 0, 30.0));
        assert_eq!((p.plane(1), p.plane(0).is_some(), p.plane(2).is_some()), (None, true, true));
        assert!(!draw(&mut p, 1, 50.0));
        // the latest line lies on top
        assert!(draw(&mut p, 2, 30.0));
        let at = 33 * 32 + 5;
        let (a, b) = (p.open()[at], p.open()[at + PLANE]);
        assert!(a & b == 0 && a | b != 0);
    }
    /// A ground of dots is one thing for the bucket, like a ground of ink: it takes another pattern, and it ends at a line.
    #[test]
    fn a_fill_takes_the_place_of_dots() {
        let red = |tone| Nib { ink: Some(1), tone, wide: 1 };
        let mut p = Pad::new().unwrap();
        p.begin();
        let c = [(50.0, 50.0), (90.0, 50.0), (90.0, 90.0), (50.0, 90.0), (50.0, 50.0)];
        c.windows(2).for_each(|w| _ = p.line(&PEN, w[0], w[1]));
        for (from, to, dots) in [
            (Tone::Half, Tone::Light, 4),
            (Tone::Light, Tone::Full, 16),
            (Tone::Full, Tone::Half, 8),
            (Tone::Half, Tone::Full, 16),
        ] {
            for at in [(70, 70), (71, 70), (70, 71), (71, 71)] {
                assert!(p.fill(&red(from), at) && p.fill(&red(to), at));
                let plane = |k: usize, x: usize, y: usize| p.open()[k * PLANE + y * 32 + x / 8] >> (x % 8) & 1;
                let count =
                    |k, x0: usize, y0: usize| (0..16).map(|i| plane(k, x0 + i % 4, y0 + i / 4) as u32).sum::<u32>();
                assert_eq!(
                    (count(1, 64, 64), count(1, 52, 84), count(1, 200, 160)),
                    (dots, dots, 0),
                    "{from:?} {to:?} {at:?}"
                );
                assert!(count(0, 48, 64) > 0, "the frame is still there");
            }
        }
    }
    #[test]
    fn a_fill_stays_inside() {
        let mut p = Pad::new().unwrap();
        p.begin();
        let c = [(50.0, 50.0), (90.0, 50.0), (90.0, 90.0), (50.0, 90.0), (50.0, 50.0)];
        c.windows(2).for_each(|w| _ = p.line(&PEN, w[0], w[1]));
        assert!(p.fill(&Nib { ink: Some(1), tone: Tone::Half, wide: 1 }, (70, 70)));
        assert!(p.fill(&Nib { ink: Some(1), tone: Tone::Light, wide: 1 }, (10, 10)));
        assert!(!p.fill(&PEN, (-4, 900)));
        let red = |x: usize, y: usize| p.open()[PLANE + y * 32 + x / 8] >> (x % 8) & 1;
        let count = |x0: usize, y0: usize| (0..16).map(|i| red(x0 + i % 4, y0 + i / 4) as u32).sum::<u32>();
        assert_eq!((count(64, 64), count(8, 8), count(200, 160)), (8, 4, 4));
    }
    /// Whatever was done, the way back leads to the beginning, and forth again to the end.
    #[test]
    fn back_to_the_beginning() {
        let mut p = Pad::new().unwrap();
        (0..3).for_each(|i| {
            draw(&mut p, 1, 20.0 + i as f32 * 30.0);
            p.go(i + 1);
        });
        let begin = p.leaves();
        let mut p = Pad::of(begin.iter().map(|l| (**l).clone()).collect(), 80, false).unwrap();
        let mut rng = 5u32;
        let mut r = |n: u32| {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            (rng >> 16) % n
        };
        for _ in 0..900 {
            match r(12) {
                0 => _ = p.go(r(9) as usize),
                1 => _ = p.copy(),
                2 if r(2) == 0 => _ = p.remove(),
                3 => _ = p.add(),
                4 => {
                    p.begin();
                    p.set_dark(r(2) == 0);
                    p.end();
                }
                5 => {
                    p.begin();
                    p.paste(r(3) as u8, &[r(256) as u8; PLANE]);
                    p.end();
                }
                6 => {
                    p.begin();
                    if let Some(mut c) = p.cut(&[(10.0, 5.0), (200.0, 30.0), (90.0, 170.0)]) {
                        c.at = (r(300) as i32 - 60, r(260) as i32 - 60);
                        p.lay(&c);
                    }
                    p.end();
                }
                7 => {
                    p.undo();
                    p.redo();
                }
                _ => _ = draw(&mut p, r(3) as u8, r(200) as f32),
            }
            assert!(p.at() <= p.len() && p.len() <= MOST);
        }
        let end = p.leaves();
        assert_eq!(p.bytes, p.leaves.iter().map(|l| l.size()).sum::<usize>());
        let mut n = 0;
        while p.undo() {
            n += 1;
        }
        assert!(n > 400 && p.leaves() == begin);
        while p.redo() {}
        assert!(p.leaves() == end);
    }
    #[test]
    fn never_more_than_there_are() {
        let mut p = Pad::new().unwrap();
        for _ in 0..MOST + 20 {
            draw(&mut p, 0, 40.0);
            p.copy();
        }
        assert_eq!((p.len(), p.at()), (MOST, MOST - 1));
        assert!(!p.go(MOST) && !p.copy() && !p.add());
        assert!(p.remove() && p.undo() && p.len() == MOST);
    }
}
