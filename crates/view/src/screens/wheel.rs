// SPDX-License-Identifier: MIT
//! The way through the music of a theme with a wheel: the ring below, the list above. Turning moves the choice, the middle
//! opens, MENU goes back one level. A finger that has turned presses nothing when it is lifted, and one that presses turns
//! nothing. The ordinary lists stay one touch away.
use super::*;
use core::f32::consts::{FRAC_PI_4, PI, TAU};

/// Lines on the upper screen
pub const ROWS: u32 = 8;
/// Steps in a whole turn
const STEPS: f32 = 21.0;
/// So far (radians) a finger may slide while it presses
const REST: f32 = 0.14;
/// Radians a second: from here on a step is more than one row; from there on, letters; and until it is slower than that again
const QUICK: f32 = 6.0;
const LETTERS: (f32, f32) = (9.5, 5.0);
const QUICKEST: f32 = 30.0;
/// Steps for a letter, and how long a list has to be before letters are worth it
const PER_LETTER: i32 = 3;
const AT_LEAST: u32 = 250;
const LONG_LIST: u32 = 40;
/// What stands in front of the kinds of lists: something that is inside
const KINDS: [Kind; 8] = [
    Kind::Album(0),
    Kind::Artist(0),
    Kind::Artist(0),
    Kind::Genre(0),
    Kind::Folder(0),
    Kind::List(0),
    Kind::Stars,
    Kind::Recent,
];
/// Milliseconds: between two clicks, and the letter is still seen
const CLICK: u32 = 40;
const SEEN: u32 = 500;
/// Milliseconds in the song for a step
const SEEK: i32 = 5000;

pub const MENU: u8 = 0;
pub const NEXT: u8 = 1;
pub const PLAY: u8 = 2;
pub const PREV: u8 = 3;
pub const MIDDLE: u8 = 4;

/// What a finger does on the ring. Knows nothing of lists.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turn {
    /// Where it was, as an angle clockwise from the top. `None` near the middle, where an angle means nothing
    at: Option<f32>,
    /// What does not make a step yet
    rest: f32,
    /// All of its way in both directions, until it counts as turning
    way: f32,
    pub turns: bool,
    /// Radians a second, of the last tenth of a second or so
    pub speed: f32,
}
fn angle((x, y): (f32, f32)) -> Option<(f32, f32)> {
    let ((mx, my), _, _) = at::WHEEL;
    let (dx, dy) = (x - mx, y - my);
    let r = libm::hypotf(dx, dy);
    (r > 0.0).then(|| (libm::atan2f(dx, -dy), r))
}
impl Turn {
    /// The finger comes down: which key lies there, or `None` beside the wheel
    pub fn take(p: (f32, f32)) -> Option<(Turn, u8)> {
        let (_, radius, hub) = at::WHEEL;
        let Some((a, r)) = angle(p) else { return Some((Turn::default(), MIDDLE)) };
        match r {
            r if r <= hub => Some((Turn::default(), MIDDLE)),
            r if r <= radius + 5.0 => {
                let quarter = libm::floorf((a + FRAC_PI_4) / (PI / 2.0)) as i32;
                Some((Turn { at: Some(a), ..Turn::default() }, quarter.rem_euclid(4) as u8))
            }
            _ => None,
        }
    }
    /// Steps since the last time, clockwise is more
    pub fn go(&mut self, p: (f32, f32), dt: f32) -> i32 {
        let hub = at::WHEEL.2;
        // through the middle: it goes on where the finger comes out, without the way across
        let now = angle(p).filter(|a| a.1 > hub * 0.55).map(|a| a.0);
        let by = match (self.at, now) {
            (Some(was), Some(now)) => {
                let d = now - was;
                d - TAU * libm::roundf(d / TAU)
            }
            _ => 0.0,
        };
        self.at = now;
        // no hand is as quick as that: the glass has jumped
        let by = if by.abs() > QUICKEST * dt + REST { 0.0 } else { by };
        if dt > 0.0 {
            let k = (dt / 0.09).min(1.0);
            self.speed += (by.abs() / dt - self.speed) * k;
        }
        self.way += by;
        if !self.turns {
            if self.way.abs() < REST {
                return 0;
            }
            self.turns = true;
            self.rest = self.way - by;
        }
        self.rest += by;
        let n = (self.rest * STEPS / TAU) as i32;
        self.rest -= n as f32 * TAU / STEPS;
        n
    }
}

/// Where one is on the way through the lists, and the finger on the ring
#[derive(Clone, Debug, Default)]
pub struct Wheel {
    /// The ordinary lists were wanted instead
    pub away: bool,
    /// The centre button reveals the wide scrubber and the three original keys.
    pub controls: bool,
    /// A turn on Now Playing belongs only to the track under the finger at touch-down.
    pub scrub: Option<(u32, Option<u32>)>,
    /// From the kinds of lists inwards; the first one is always `None`. With the row that is chosen in each
    path: Vec<(Option<Shelf>, u32)>,
    /// Before the library is ready, distinguish the index and main menu
    /// from the songs inside an album. Zero is the legacy behaviour.
    reopen: u8,
    /// The first line that is seen
    pub first: u32,
    turn: Turn,
    /// By letters, not by rows
    letters: bool,
    odd: i32,
    /// Milliseconds it has been as fast as that
    quick: u32,
    /// The letter one is at, how much of it is seen, and for how long still
    pub letter: (&'static str, f32),
    shown: u32,
    /// Milliseconds since the last click
    quiet: u32,
    /// Turning goes through the song; the place it has come to
    pub seeks: Option<u32>,
    pub ms: Option<u32>,
    /// Seconds since the chosen row was chosen, for a long name
    pub since: f32,
    /// Where the finger is, for the theme
    pub angle: f32,
}
impl Wheel {
    pub fn shelf(&self) -> Option<Shelf> {
        self.path.last().and_then(|p| p.0)
    }
    pub fn chosen(&self) -> u32 {
        self.path.last().map_or(0, |p| p.1)
    }
    pub fn turning(&self) -> bool {
        self.turn.turns
    }
    /// The shelves have got other numbers. Keep which level was open.
    pub fn forget(&mut self) {
        self.reopen = self.level();
        self.path.clear();
    }
    pub(crate) fn level(&self) -> u8 {
        match self.path.last() {
            None => self.reopen,
            Some((None, i)) => 2 + (*i).min(sheets::SHELVES.len() as u32) as u8,
            Some((Some(Shelf::Albums), _)) => 1,
            _ => 0,
        }
    }
    pub(crate) fn reopen(&mut self, level: u8) {
        self.path.clear();
        self.reopen = level;
    }
    /// Lines of the outermost list: the kinds of shelves, and the song that plays
    fn kinds(m: &dyn Model) -> u32 {
        sheets::SHELVES.len() as u32 + (m.now().state != Playing::Nothing) as u32
    }
    pub fn len(&self, m: &dyn Model) -> u32 {
        self.shelf().map_or_else(|| Self::kinds(m), |s| m.rows(s))
    }
    pub fn row<'a>(&self, m: &'a dyn Model, w: &'static Words, i: u32) -> Option<Row<'a>> {
        if let Some(s) = self.shelf() {
            return m.row(s, i).map(|r| named(r, w));
        }
        let name = w.kinds.get(i as usize).copied();
        match name {
            Some(name) => Some(Row { name, ..Row::new(KINDS[i as usize]) }),
            None if i < Self::kinds(m) => Some(Row { name: w.play, playing: true, ..Row::new(Kind::Recent) }),
            None => None,
        }
    }
    fn fit(&mut self, n: u32) {
        if let Some(p) = self.path.last_mut() {
            p.1 = p.1.min(n.saturating_sub(1));
        }
        let c = self.chosen();
        self.first = self.first.min(n.saturating_sub(ROWS)).clamp((c + 1).saturating_sub(ROWS), c);
    }
    /// What is seen above
    pub fn print(&self, p: &mut Print) {
        p.n(self.chosen()).n(self.first).n(self.face()).n(self.letter.1.to_bits());
        p.s(self.letter.0).n(self.seeks.is_some() as u32);
    }
    /// Milliseconds until the letter goes, 0: there is none
    pub fn shown(&self) -> u32 {
        self.shown
    }
    /// What the upper screen shows, for fading from one list to the next
    pub fn face(&self) -> u32 {
        self.path.len() as u32 * 8 + self.shelf().map_or(0, |s| sheets::shelf_kind(s) as u32)
    }
}
impl Screens {
    /// The page behind the second tab
    pub fn play_wheel(&self) -> bool {
        self.page == Page::Play
            && matches!(self.theme.group(), crate::art::WHEEL | crate::art::WHEELBLACK)
            && !self.wheel.controls
    }

    pub(super) fn lists_page(&self) -> Page {
        if self.theme.way() == Way::Wheel && !self.wheel.away && self.asked.is_none() {
            Page::Wheel
        } else {
            Page::Shelf
        }
    }
    /// Puts the wheel into this shelf, with all levels above it.
    pub(super) fn wheel_to(&mut self, m: &dyn Model, shelf: Option<Shelf>) {
        let mut path = Vec::new();
        let mut at = shelf;
        while let Some(s) = at {
            path.push(s);
            at = m.up(s).filter(|_| path.len() < 32);
        }
        path.reverse();
        let kind = path.first().map_or(0, |&s| sheets::shelf_kind(s) as u32);
        self.wheel.path.clear();
        self.wheel.path.push((None, kind));
        for (i, &s) in path.iter().enumerate() {
            let inner = path.get(i + 1).and_then(|&s| m.find(path[i], kind_of(s)?));
            self.wheel.path.push((Some(s), inner.unwrap_or_else(|| self.stood(m, s))));
        }
        self.settle_wheel(m);
    }
    /// The row that was chosen there before, or the song that plays
    fn stood(&self, m: &dyn Model, s: Shelf) -> u32 {
        let now = m.now();
        match s {
            Shelf::Albums => self.crates.front(),
            s => self.kept.iter().find(|k| k.0 == s).map(|k| k.1.saturating_sub(Rows::new(m, s).ups())).unwrap_or_else(
                || {
                    let playing = now.state != Playing::Nothing;
                    m.find(s, Kind::Song(now.id)).filter(|_| playing).unwrap_or(0)
                },
            ),
        }
    }
    /// The list has changed: the choice is seen again, a little above the middle.
    fn settle_wheel(&mut self, m: &dyn Model) {
        let w = &mut self.wheel;
        (w.since, w.letters, w.odd, w.seeks, w.ms) = (0.0, false, 0, None, None);
        w.first = w.chosen().saturating_sub(ROWS / 2 - 1);
        w.fit(w.len(m));
        self.note_wheel(m);
    }
    /// The ordinary lists and the next start find the same place.
    fn note_wheel(&mut self, m: &dyn Model) {
        // they count the way up, and they show fewer rows
        let ups = self.wheel.shelf().map_or(0, |s| Rows::new(m, s).ups());
        let (chosen, first) = (self.wheel.chosen() + ups, self.wheel.chosen().saturating_sub(1));
        match self.wheel.shelf() {
            Some(Shelf::Albums) => {
                self.shelf = Shelf::Albums;
                self.crates.go(chosen);
            }
            Some(s @ Shelf::Album(i)) => {
                self.shelf = Shelf::Albums;
                self.crates.go(i);
                self.put((s, chosen, first));
            }
            Some(s) => {
                self.shelf = s;
                self.put((s, chosen, first));
            }
            None => {}
        }
    }
    /// Every frame: the list may have become shorter.
    pub(super) fn fit_wheel(&mut self, m: &dyn Model) {
        if self.wheel.path.is_empty() {
            let level = core::mem::take(&mut self.wheel.reopen);
            if level >= 2 {
                self.wheel.path.push((None, u32::from(level - 2)));
                self.settle_wheel(m);
            } else {
                let shelf = match self.shelf {
                    Shelf::Albums if level == 1 => Shelf::Albums,
                    // the songs of the record in front
                    Shelf::Albums if self.kept.iter().any(|k| k.0 == Shelf::Album(self.crates.front())) => {
                        Shelf::Album(self.crates.front())
                    }
                    s => s,
                };
                self.wheel_to(m, Some(shelf));
            }
        }
        let n = self.wheel.len(m);
        self.wheel.fit(n);
        let now = m.now();
        if self.wheel.seeks.is_some_and(|id| id != now.id || now.state == Playing::Nothing) {
            // another song has begun
            (self.wheel.seeks, self.wheel.ms) = (None, None);
        }
    }
    pub(super) fn wheel_things(&self, f: &mut dyn FnMut(Thing, Rect)) {
        let ((x, y), r, _) = at::WHEEL;
        f(Thing::Wheel, Rect::new(x - r - 5.0, y - r - 5.0, 2.0 * r + 10.0, 2.0 * r + 10.0));
        if self.page == Page::Wheel {
            f(Thing::Show, at::SHOW);
        }
    }
    /// The finger comes down on the wheel, or beside it.
    pub(super) fn take_wheel(&mut self, m: &dyn Model, p: (f32, f32)) -> Thing {
        let Some((turn, key)) = Turn::take(p) else { return Thing::Nothing };
        self.wheel.scrub = None;
        if self.play_wheel() && key != MIDDLE {
            let now = m.now();
            if now.len_ms > 0 && matches!(now.state, Playing::Yes | Playing::Paused) {
                self.wheel.scrub = Some((now.id, None));
            }
        }
        (self.wheel.turn, self.wheel.angle) = (turn, turn.at.unwrap_or(self.wheel.angle));
        Thing::Ring(key)
    }
    pub(super) fn turn_wheel(&mut self, m: &dyn Model, h: &mut Held, up: bool, dt: u32, out: &mut Vec<Intent>) {
        let f = self.hand.finger;
        if let Thing::Ring(key) = h.thing {
            // it is still on what it has pressed, or not far beside it
            h.inside = f.far <= 2.0 * SLIDE || Turn::take(f.at).is_some_and(|t| t.1 == key);
            if key == MIDDLE {
                return;
            }
        }
        if up {
            if self.page == Page::Play {
                if let Some((id, Some(ms))) = self.wheel.scrub.take() {
                    let now = m.now();
                    if id == now.id && ms < now.len_ms && matches!(now.state, Playing::Yes | Playing::Paused) {
                        self.seek(m, ms, out);
                    }
                }
            } else if let Some(ms) = self.wheel.ms.take() {
                self.seek(m, ms, out);
            }
            (self.wheel.turn, self.wheel.quick) = (Turn::default(), 0);
            return;
        }
        let steps = self.wheel.turn.go(f.at, dt as f32 / 1000.0);
        self.wheel.angle = self.wheel.turn.at.unwrap_or(self.wheel.angle);
        if self.wheel.turn.turns {
            h.thing = Thing::Wheel;
        }
        if let (Thing::Ring(key @ (NEXT | PREV)), true) = (h.thing, h.inside && f.ms >= LONG) {
            self.seeking(f.ms, dt, key == NEXT, out);
        }
        if self.page == Page::Play {
            self.wheel.quiet = self.wheel.quiet.saturating_add(dt);
            if let Some((id, preview)) = self.wheel.scrub {
                let now = self.now(m);
                if id != now.id || now.len_ms == 0 || !matches!(now.state, Playing::Yes | Playing::Paused) {
                    self.wheel.scrub = None;
                } else if steps != 0 {
                    let ms = preview.unwrap_or(now.ms).saturating_add_signed(steps * SEEK);
                    self.wheel.scrub = Some((id, Some(ms.min(now.len_ms.saturating_sub(1000)))));
                    self.click();
                }
            }
            return;
        }
        let fast = self.wheel.turn.speed > LETTERS.0;
        self.wheel.quick = if fast { self.wheel.quick.saturating_add(dt) } else { 0 };
        if steps != 0 {
            self.step_wheel(m, steps);
        }
    }
    /// Goes on by steps of the wheel: rows, more of them when it turns quickly, then letters.
    fn step_wheel(&mut self, m: &dyn Model, steps: i32) {
        let (speed, n) = (self.wheel.turn.speed, self.wheel.len(m));
        if self.wheel.seeks.is_some() {
            let now = self.now(m);
            let by = steps * SEEK * (1 + ((speed - QUICK) / 3.0).max(0.0) as i32);
            let to = self.wheel.ms.unwrap_or(now.ms).saturating_add_signed(by).min(now.len_ms.saturating_sub(1000));
            self.wheel.ms = Some(to);
            return self.click();
        }
        let heads = self.wheel.shelf().map_or(&[][..], |s| m.heads(s));
        let long = n >= LONG_LIST && heads.len() > 2;
        let w = &self.wheel;
        self.wheel.letters = long && if w.letters { speed > LETTERS.1 } else { w.quick >= AT_LEAST };
        if self.wheel.letters {
            self.wheel.odd += steps;
            let by = self.wheel.odd / PER_LETTER;
            self.wheel.odd %= PER_LETTER;
            let here = kit::letter_of(self.wheel.chosen(), heads).unwrap_or(0) as i32;
            let to = (here + by).clamp(0, heads.len() as i32 - 1) as usize;
            (self.wheel.letter, self.wheel.shown) = ((heads[to].letter, 1.0), SEEN);
            if by != 0 {
                // what begins with it is seen below it
                self.wheel.first = heads[to].row;
                self.choose_wheel(m, heads[to].row as i64);
            }
            return self.click();
        }
        self.wheel.odd = 0;
        let more = if long { 1 } else { 1 + (((speed - QUICK) / 2.0).max(0.0) as i32).min(n as i32 / 40) };
        self.move_wheel(m, steps as i64 * more as i64);
    }
    /// Chooses so many rows further on, with a click if there was one.
    fn move_wheel(&mut self, m: &dyn Model, by: i64) {
        let (was, at_end) = (self.wheel.chosen(), self.hand.keys.down.0 != 0);
        self.choose_wheel(m, was as i64 + by);
        if self.wheel.chosen() != was {
            self.click();
        } else if at_end {
            self.sound(Touch::Stop);
        }
    }
    fn choose_wheel(&mut self, m: &dyn Model, to: i64) {
        let n = self.wheel.len(m);
        let to = to.clamp(0, (n as i64 - 1).max(0)) as u32;
        if let Some(p) = self.wheel.path.last_mut().filter(|p| p.1 != to) {
            p.1 = to;
            self.wheel.since = 0.0;
        }
        self.wheel.fit(n);
        self.note_wheel(m);
    }
    /// As many clicks as steps, but never so many that they become a noise
    fn click(&mut self) {
        if self.wheel.quiet >= CLICK {
            self.wheel.quiet = 0;
            self.sound(Touch::Row);
        }
    }
    pub(super) fn press_wheel(&mut self, m: &dyn Model, key: u8, out: &mut Vec<Intent>) {
        match key {
            MIDDLE if self.play_wheel() => {
                self.wheel.controls = true;
                self.sound(Touch::Open);
            }
            MENU => self.back(m),
            NEXT => self.skip(Intent::Next, out),
            PREV => self.skip(Intent::Prev, out),
            // it is on the list already
            PLAY if self.page == Page::Wheel && m.now().state == Playing::Nothing => self.sound(Touch::Stop),
            PLAY => self.toggle(m, out),
            _ => self.enter_level(m, out),
        }
    }
    pub(super) fn leave_level(&mut self, m: &dyn Model) {
        if self.wheel.seeks.is_some() {
            (self.wheel.seeks, self.wheel.ms) = (None, None);
        } else if self.wheel.path.len() > 1 {
            self.wheel.path.pop();
            self.settle_wheel(m);
        } else {
            self.go(m, Page::Play);
        }
    }
    fn enter_level(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        if self.wheel.seeks.take().is_some() {
            return self.sound(Touch::Off);
        }
        let chosen = self.wheel.chosen();
        let Some(shelf) = self.wheel.shelf() else {
            self.sound(Touch::Open);
            match sheets::SHELVES.get(chosen as usize) {
                Some(&s) => self.wheel_in(m, s),
                None => self.go(m, Page::Play),
            }
            return;
        };
        let Some(row) = m.row(shelf, chosen) else { return self.sound(Touch::Stop) };
        let to = match row.kind {
            Kind::Song(id) => {
                let now = m.now();
                if now.id == id && now.state != Playing::Nothing && now.len_ms > 0 {
                    // the song that plays: from now on the wheel goes through it
                    self.wheel.seeks = Some(id);
                    self.sound(Touch::On);
                } else if row.broken {
                    self.sound(Touch::Stop);
                    out.push(Intent::Why(id));
                } else {
                    self.sound(Touch::Open);
                    out.push(Intent::Play(shelf, chosen));
                }
                return;
            }
            Kind::Album(i) => Shelf::Album(i),
            Kind::Artist(i) => Shelf::Artist(i),
            Kind::Genre(i) => Shelf::Genre(i),
            Kind::Folder(i) => Shelf::Folder(i),
            Kind::List(i) => Shelf::List(i),
            Kind::Stars => Shelf::Stars,
            Kind::Recent => Shelf::Recent,
        };
        self.sound(Touch::Open);
        self.wheel_in(m, to);
    }
    fn wheel_in(&mut self, m: &dyn Model, s: Shelf) {
        self.wheel.path.push((Some(s), self.stood(m, s)));
        self.settle_wheel(m);
    }
    /// The same list, to be touched
    pub(super) fn show_rows(&mut self, m: &dyn Model) {
        self.sound(Touch::Open);
        self.wheel.away = true;
        let shelf = match self.wheel.shelf() {
            Some(Shelf::Albums) => Shelf::Album(self.wheel.chosen()),
            Some(s) => s,
            None => self.shelf,
        };
        self.show(m, shelf);
    }
    pub(super) fn keys_on_wheel(&mut self, m: &dyn Model, i: &Input, out: &mut Vec<Intent>) {
        let k = self.hand.keys;
        if k.down.has(Keys::A | Keys::RIGHT) {
            return self.enter_level(m, out);
        }
        if k.down.has(Keys::LEFT) {
            return self.back(m);
        }
        if k.down.has(Keys::X) {
            return self.shelves(m);
        }
        if k.down.has(Keys::SELECT) {
            if let Some(Row { kind: Kind::Song(id), pushed, broken: false, .. }) =
                self.wheel.shelf().and_then(|s| m.row(s, self.wheel.chosen()))
            {
                self.sound(if pushed { Touch::Unpush } else { Touch::Push });
                out.push(Intent::Push(id, !pushed));
            }
        }
        let by = self.way() + self.by_pad(i);
        if by != 0 && self.wheel.seeks.is_some() {
            self.step_wheel(m, by);
            if let Some(ms) = self.wheel.ms.take() {
                self.seek(m, ms, out);
            }
        } else if by != 0 {
            self.move_wheel(m, by as i64);
        }
    }
    /// What goes on by itself. True while something changes.
    pub(super) fn wheel_goes_on(&mut self, ms: u32, dt: f32) -> bool {
        let w = &mut self.wheel;
        w.quiet = w.quiet.saturating_add(ms);
        w.since += dt;
        w.shown = w.shown.saturating_sub(ms);
        w.shown == 0 && kit::toward(&mut w.letter.1, 0.0, dt, 0.2)
    }
}
/// The row that stands for this shelf in the one above it
pub fn kind_of(s: Shelf) -> Option<Kind> {
    Some(match s {
        Shelf::Album(i) => Kind::Album(i),
        Shelf::Artist(i) => Kind::Artist(i),
        Shelf::Genre(i) => Kind::Genre(i),
        Shelf::Folder(i) => Kind::Folder(i),
        Shelf::List(i) => Kind::List(i),
        _ => return None,
    })
}
