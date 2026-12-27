// SPDX-License-Identifier: GPL-3.0-only
//! The tapes that were made, a pile of cases with their backs towards the hand
use crate::{
    kit::{self, Finger, Pen},
    spread::Roll,
    work::{self, Asked},
};
use alloc::{format, string::String, vec::Vec};
use ft_base::{Error, Files, Res};
use ft_draw::{Align, Font, Rect, Rgba};
use ft_drawer::{
    store::Place,
    tape::{self, Kind, Tape},
};
use ft_view::{input::Phase, Intent};

/// The pile lies above this line
pub const DESK: f32 = 170.0;
const HIGH: f32 = 27.0;
const TOP: f32 = 8.0;
/// Tapes whose contents are kept: those that are seen and some around them
const NEAR: usize = 12;
/// The longest list that is read, and bytes in one step
const LONGEST: u64 = 1 << 20;
const PIECE: usize = 32 << 10;
/// What a tape is called that has never been on the card: no file can be called so.
const NAMELESS: char = '?';
/// Milliseconds
const RETRY: u32 = 2000;

/// A file with a tape
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub name: String,
    pub place: Place,
}
impl Case {
    pub fn nameless(n: u32) -> Case {
        Case { name: format!("{NAMELESS}{n}"), place: Place::Ctr }
    }
    fn is_nameless(&self) -> bool {
        self.name.starts_with(NAMELESS)
    }
    pub fn folder(&self) -> String {
        format!("{}/{}", self.place.root(), tape::DIR)
    }
}
struct Back {
    case: Case,
    tape: Option<Res<Tape>>,
    /// It is as it is in the hand, and the card does not have it yet, or did not take it.
    late: bool,
    failed: bool,
}
#[derive(Default)]
pub struct Shelf {
    backs: Vec<Back>,
    going: Option<Asked<Res<Vec<Case>>>>,
    /// Which one is being read
    reads: Option<(usize, Asked<Res<Tape>>)>,
    pub known: bool,
    pub failed: bool,
    /// Milliseconds until a card that did not answer is asked once more
    rest: u32,
    pub roll: Roll,
    pub chosen: Option<usize>,
    /// How far the chosen one and the one before it are drawn out
    out: [(Option<usize>, f32); 2],
}
/// Both drawers. One that was changed here lies in this one and hides the old one.
fn all(card: &dyn Files) -> Res<Vec<Case>> {
    let mut v: Vec<Case> = Vec::new();
    for place in [Place::Ctr, Place::Dsi] {
        for name in tape::list(card, place)? {
            if !v.iter().any(|c| c.name.eq_ignore_ascii_case(&name)) {
                v.push(Case { name, place });
            }
        }
    }
    v.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    Ok(v)
}
pub fn open(out: &mut Vec<Intent>, c: &Case) -> Asked<Res<Tape>> {
    let path = format!("{}/{}", c.folder(), c.name);
    let (mut text, mut long) = (Vec::new(), None);
    work::steps(out, move |card| {
        let mut f = card.open(&path)?;
        let n = *long.get_or_insert(f.len());
        if n > LONGEST {
            return Err(Error::TooBig);
        }
        let from = text.len();
        let piece = (n as usize - from).min(PIECE);
        text.try_reserve(piece).map_err(|_| Error::NoMemory)?;
        text.resize(from + piece, 0);
        f.read_full(from as u64, &mut text[from..])?;
        (text.len() as u64 == n).then(|| Tape::read(&text)).transpose()
    })
}
impl Shelf {
    pub fn look(&mut self, out: &mut Vec<Intent>) {
        self.going = Some(work::read(out, |card, _| all(card)));
    }
    pub fn count(&self) -> usize {
        self.backs.len()
    }
    /// The newest tape with this title. The second one of them is called `title 2.m3u8`.
    pub fn called(&self, title: &str) -> Option<&Case> {
        let number = |b: &Back| {
            let rest = ft_base::files::stem(&b.case.name).strip_prefix(title)?;
            if rest.is_empty() {
                Some(1)
            } else {
                rest.strip_prefix(' ')?.parse::<u16>().ok()
            }
        };
        self.backs.iter().filter(|b| number(b).is_some()).max_by_key(|b| number(b)).map(|b| &b.case)
    }
    pub fn case(&self) -> Option<&Case> {
        Some(&self.backs.get(self.chosen?)?.case)
    }
    /// The chosen tape, when it has been read
    pub fn tape(&self) -> Option<&Tape> {
        self.backs.get(self.chosen?)?.tape.as_ref()?.as_ref().ok()
    }
    /// The chosen one is not on the card.
    #[cfg(test)]
    pub fn is_off(&self) -> bool {
        self.chosen.is_some_and(|i| self.backs[i].failed)
    }
    /// It cannot be read.
    pub fn broken(&self) -> bool {
        self.chosen.and_then(|i| self.backs.get(i)).is_some_and(|b| matches!(b.tape, Some(Err(_))))
    }
    fn end(&self) -> f32 {
        (TOP + self.backs.len() as f32 * HIGH + 4.0 - DESK).max(0.0)
    }
    pub fn choose(&mut self, i: usize) {
        if self.chosen != Some(i) && i < self.backs.len() {
            self.chosen = Some(i);
            self.out = [(Some(i), 0.0), self.out[0]];
            let y = TOP + i as f32 * HIGH;
            self.roll.see(y - 4.0, y + HIGH + 4.0, DESK, self.end());
        }
    }
    /// Chooses the tape with this file name, or else the first one.
    pub fn choose_named(&mut self, name: &str) {
        let i = self.backs.iter().position(|b| b.case.name == name).unwrap_or(0);
        self.chosen = None;
        self.choose(i);
        self.out[0].1 = 1.0;
    }
    pub fn go(&mut self, by: isize) {
        let n = self.backs.len();
        if let Some(i) = self.chosen.filter(|_| n > 0) {
            self.choose(i.saturating_add_signed(by).min(n - 1));
        }
    }
    pub fn position(&self, c: &Case) -> Option<usize> {
        self.backs.iter().position(|b| b.case == *c)
    }
    /// It goes to the tin.
    pub fn remove(&mut self, c: &Case) {
        let Some(i) = self.position(c) else { return };
        self.backs.remove(i);
        self.reads = None;
        if self.chosen == Some(i) {
            (self.chosen, self.out) = (None, Default::default());
            if !self.backs.is_empty() {
                self.choose(i.min(self.backs.len() - 1));
            }
        } else {
            self.moved(|k| if k > i { k - 1 } else { k });
        }
    }
    /// The tapes behind one that has come or gone have other numbers.
    fn moved(&mut self, to: impl Fn(usize) -> usize) {
        self.chosen = self.chosen.map(&to);
        self.out.iter_mut().for_each(|o| o.0 = o.0.map(&to));
    }
    /// It lies in another file now.
    pub fn named(&mut self, was: &Case, is: Case) {
        if let Some(i) = self.position(was) {
            self.backs[i].case = is;
        }
    }
    /// A tape as it is in the hand, which the card may not have yet: in its place, or on top of the others.
    pub fn lay(&mut self, case: &Case, tape: Tape, failed: bool) {
        let i = self.position(case).unwrap_or_else(|| {
            self.reads = None;
            self.moved(|k| k + 1);
            self.backs.insert(0, Back { case: case.clone(), tape: None, late: true, failed });
            0
        });
        if self.reads.as_ref().is_some_and(|r| r.0 == i) {
            self.reads = None;
        }
        let b = &mut self.backs[i];
        (b.tape, b.late, b.failed) = (Some(Ok(tape)), true, failed);
        self.known = true;
        if self.chosen.is_none() {
            self.choose(i);
        }
    }
    /// What the card has to say. True when something has come.
    pub fn card(&mut self, ms: u32, wanted: &str, out: &mut Vec<Intent>) -> bool {
        let mut new = false;
        self.rest = self.rest.saturating_sub(ms);
        if self.failed && self.rest == 0 && self.going.is_none() {
            self.look(out);
        }
        if let Some(answer) = self.going.as_ref().and_then(|a| a.take()) {
            (self.going, self.reads, self.known, self.failed) = (None, None, true, answer.is_err());
            self.rest = if self.failed { RETRY } else { 0 };
            if let Ok(cases) = answer {
                // A pen may be on its way to a button that is meant for the chosen one: it stays the chosen one. And what was
                // read of the others is still right.
                let was = self.case().cloned();
                let new = cases.into_iter().map(|case| Back { case, tape: None, late: false, failed: false }).collect();
                for b in core::mem::replace(&mut self.backs, new).into_iter().filter(|b| matches!(b.tape, Some(Ok(_))))
                {
                    let at = self.backs.binary_search_by(|n| n.case.name.cmp(&b.case.name));
                    if let Some(n) = at.ok().map(|i| &mut self.backs[i]).filter(|n| n.case == b.case) {
                        n.tape = b.tape;
                    }
                }
                match was.and_then(|c| self.position(&c)) {
                    Some(i) => (self.chosen, self.out) = (Some(i), [(Some(i), 1.0), (None, 0.0)]),
                    None => self.choose_named(wanted),
                }
            }
            new = true;
        }
        if let Some((i, answer)) = self.reads.as_ref().and_then(|(i, a)| Some((*i, a.take()?))) {
            self.reads = None;
            match (self.backs.get_mut(i), answer) {
                // the card has stumbled, or it is out: that says nothing about the tape
                (_, Err(Error::Io(_) | Error::NoMemory | Error::Stopped)) => self.rest = RETRY,
                (Some(b), answer) => b.tape = Some(answer),
                _ => {}
            }
            new = true;
        }
        if self.reads.is_none() && self.going.is_none() && self.rest == 0 {
            let first = ((self.roll.at - TOP) / HIGH).max(0.0) as usize;
            for (i, b) in self.backs.iter_mut().enumerate() {
                let far = i + NEAR < first || i > first + 2 * NEAR;
                if b.tape.is_some() && far && self.chosen != Some(i) && !b.late {
                    b.tape = None;
                }
            }
            let next = self
                .chosen
                .into_iter()
                .chain(first..first + 8)
                .find(|&i| self.backs.get(i).is_some_and(|b| b.tape.is_none()));
            if let Some(i) = next {
                self.reads = Some((i, open(out, &self.backs[i].case)));
            }
        }
        new
    }
    /// Milliseconds until the card is asked once more
    pub fn rest(&self) -> u32 {
        if self.rest > 0 {
            self.rest
        } else {
            u32::MAX
        }
    }
    pub fn leave(&mut self) {
        self.going.take().iter().for_each(|a| a.stop());
        self.reads.take().iter().for_each(|r| r.1.stop());
    }
    pub fn hit(&self, (_, y): (f32, f32)) -> Option<usize> {
        let i = libm::floorf((y - TOP + self.roll.at) / HIGH);
        (y < DESK && i >= 0.0 && (i as usize) < self.backs.len()).then_some(i as usize)
    }
    /// The pen pushes the pile. True while something moves
    pub fn step(&mut self, dt: f32, f: &Finger) -> bool {
        match f.phase {
            Phase::Down if f.at.1 < DESK => self.roll.down(f.at.1),
            Phase::Held if f.far > 5.0 => self.roll.hold(f.at.1, self.end()),
            Phase::Up => {
                self.roll.let_go(if f.far > 5.0 { f.speed().1 } else { 0.0 });
            }
            _ => {}
        }
        let end = self.end();
        let a = kit::toward(&mut self.out[0].1, 1.0, dt, 0.14);
        let b = kit::toward(&mut self.out[1].1, 0.0, dt, 0.14);
        self.roll.step(dt, end) | (a && self.out[0].0.is_some()) | (b && self.out[1].0.is_some())
    }
    pub fn draw(&self, p: &mut Pen, held: Option<usize>) {
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, DESK + 2.0)));
        for (i, b) in self.backs.iter().enumerate() {
            let y = libm::roundf(TOP + i as f32 * HIGH - self.roll.at);
            if !(-HIGH..DESK + 2.0).contains(&y) {
                continue;
            }
            let out = self.out.iter().find(|o| o.0 == Some(i)).map_or(0.0, |o| kit::ease(o.1));
            // nobody lays them down one exactly on the other
            let by = (i.wrapping_mul(0x9E37_79B1) >> 7) % 7;
            let x = 13.0 + by as f32 - libm::roundf(9.0 * out);
            back(p, Rect::new(x, y, 292.0, HIGH - 1.0), b, held == Some(i));
        }
        p.l.clip(None);
    }
}
fn back(p: &mut Pen, r: Rect, b: &Back, down: bool) {
    let tape = b.tape.as_ref().and_then(|t| t.as_ref().ok());
    let name = ft_base::files::stem(&b.case.name);
    let title = match tape {
        Some(t) if !t.title.is_empty() => &t.title,
        // its file is called after the day, which stands there already
        Some(t) if !t.date.is_empty() || b.case.is_nameless() => "",
        _ => name,
    };
    let colour = tape.map_or(0, |t| t.color as usize % 4);
    super::art::back(p, r, colour, down);
    let kind = tape.map_or("", |t| match t.kind {
        Kind::C60 => "60",
        Kind::C90 => "90",
        Kind::Cd80 => "CD",
    });
    let inside = Rect::new(r.x + 34.0, r.y, r.w - 44.0, r.h);
    p.turn(2.0 * inside.x + inside.w);
    p.t.label(p.l, Font::Body, inside, Align::Right, kit::INK, kind);
    let top = p.t.centre(Font::Pen, inside).y;
    let (date, room) = match tape {
        _ if b.failed => (p.tr("카드에 쓸 수 없음", "Can't write to the card"), 170.0),
        Some(t) => (t.date.as_str(), 84.0),
        None => ("", 0.0),
    };
    let wide = (p.t.width(Font::Pen, date) as f32).min(room);
    let end = inside.x + inside.w - 28.0;
    p.hand((end - wide, top), 0.0, room, kit::RED, date);
    p.hand(
        (inside.x, top),
        0.0,
        end - wide - 10.0 - inside.x,
        if tape.is_some() { kit::BLUE } else { kit::FAINT },
        title,
    );
    if b.tape.as_ref().is_some_and(|t| t.is_err()) {
        // the paper is there, but nobody can read it
        kit::stroke(p, (inside.x, r.y + 15.0), (end, r.y + 13.0), 5, 1.0, Rgba([0x5A, 0x56, 0x50, 160]));
    }
    p.turn_back();
}
