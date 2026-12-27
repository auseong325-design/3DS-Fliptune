// SPDX-License-Identifier: GPL-3.0-only
//! Films: a shelf with video tapes. One goes into the recorder; then the upper screen is the film, and the remote lies below until
//! nobody has touched it for three seconds. The player's side of it is `Intent::Film`; what is remembered is in `memo`.
use crate::{
    art as groups,
    art::film_snd as snd,
    kit::{self, Bar, Choice, Did, Hand, Keys, Pen, Picked, Press, Sheet, LONG},
    page,
    work::{self, Asked},
};
use alloc::{boxed::Box, string::String, vec, vec::Vec};
use ft_draw::{List, Rect, Rgba, Type};
use ft_video::{tongue, Words};
use ft_view::{
    input::Phase,
    model::{Film, Pair, Reeling, Screen},
    scene::Moment,
    toy::{voices::Voices, Given, Toy},
    words, Input, Intent,
};

mod above;
mod memo;
mod print;
mod remote;
mod shelf;
#[cfg(test)]
mod tests;

use memo::{Memo, Place};
use print::{Prints, Tape};
use remote::{Key, Panel};
use shelf::{Facts, Shelf};

/// Width, height and the 5-6-5 points of a developed print.
pub type Still = (u16, u16, Vec<u16>);

pub fn new() -> Box<dyn Toy> {
    Box::new(Films::default())
}
/// The picture for the print on a tape, by itself: the job, and what it has found (its size, the points as 5-6-5). For
/// `codec/video/stills.sh`
pub fn still(path: &str, new: bool) -> (crate::work::Work, impl Fn() -> Option<Still>) {
    print::still(path, new)
}
/// Seconds: the tape goes in, comes out, the screen becomes dark
const IN: f32 = 0.95;
const OUT: f32 = 0.55;
const DARK: f32 = 0.4;
/// Without a picture for so long, the name of the film is shown.
const WAIT: f32 = 0.6;
/// Milliseconds without a touch until the lower screen goes dark, and how often the place is written down
const CALM: u32 = 3_000;
const NOTE: u32 = 60_000;
/// Seconds a film waits for the words beside it: something else may be reading the card.
const PATIENCE: f32 = 2.5;
/// Milliseconds until a new setting is written down
const SOON: u32 = 2_000;
/// Keep the first point until the pen has moved farther than a tremble.
const PUSH: f32 = 4.0;
/// Milliseconds from one step to the next of a key that is held
const AGAIN: u32 = 150;
/// Milliseconds before the end that count as seen
const CREDITS: u32 = 15_000;
const STEP: u32 = 10_000;
/// Words and sounds that are offered
const MANY: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    /// By its mark: the pile may move under the pen.
    Tape(u32),
    Key(Key),
    Line,
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum At {
    #[default]
    Shelf,
    /// 0 to 1
    In(f32),
    Film,
    Out(f32),
}
/// What a sheet offers
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Other(String),
    First,
    Rewind,
    Force,
    Close,
    Out,
    /// As in `Place`
    Words(u8),
    Sound(u8),
    Deep(u8),
    /// What this key does. The sheet stays: these are stepped through.
    Step(Key),
}
/// The tape runs fast to one side as long as a key is held.
struct Wind {
    key: Key,
    /// Which button; otherwise it is the pen.
    by: Option<Keys>,
    seconds: f32,
    ms: f32,
}
/// The tape in the recorder
struct Show {
    path: String,
    title: String,
    place: Place,
    /// Words that lie beside the film
    beside: Vec<Words>,
    asks: Option<Asked<ft_base::Res<Vec<Words>>>>,
    /// The language of the console
    tongue: &'static str,
    /// Which of the words inside the player was told to read
    told: u8,
    /// Whether it was told that nobody wants to see the right eye
    flat: bool,
    /// The place that the pen has pushed to
    line: Option<f32>,
    wind: Option<Wind>,
    /// Seconds since it was put in, until it was told to begin
    waited: Option<f32>,
    stops: u32,
    shown: (u32, Reeling),
    /// Where it was seen last, how long it is, whether that was its end: known also when the player has closed it
    last: Option<(u32, u32, bool)>,
    /// Milliseconds since something was written down, and whether there is something new
    noted: u32,
    new: bool,
    /// What is said now: a number out of its letters
    says: u32,
    /// Seconds without a picture
    waits: f32,
}
#[derive(Default)]
struct Films {
    hand: Hand,
    bar: Bar,
    press: Press<Thing>,
    sheet: Option<(Vec<Act>, Sheet)>,
    voices: Voices,
    shelf: Shelf,
    prints: Prints,
    memo: Memo,
    at: At,
    show: Option<Show>,
    /// Milliseconds since the last touch, and how dark the lower screen is
    calm: u32,
    dark: f32,
    begun: bool,
    back: bool,
    /// A film that another page wants to have shown
    given: Option<String>,
}
/// A language as it stands on a key: two letters, or what the file calls it, unless it says that it does not know
fn short(l: &str) -> String {
    match tongue(l) {
        "" if l.eq_ignore_ascii_case("und") => String::new(),
        "" => l.to_uppercase(),
        known => known.to_uppercase(),
    }
}
/// There may be films that are not known yet.
fn scans(m: &Moment) -> bool {
    !m.model.remembers() || m.model.status().scan.is_some()
}
/// `Place::deep` from 1 on
const PAIRS: [Pair; 5] = [Pair::None, Pair::Side, Pair::SideCrossed, Pair::Stack, Pair::StackCrossed];
/// `Place::words` for one of those that can be chosen, or for none
fn as_kept(n: Option<usize>) -> u8 {
    n.map_or(1, |n| n.min(200) as u8 + 2)
}
impl Show {
    /// The words that were chosen: none, beside the film (from 2 on), or inside it
    fn count(&self, s: &Screen) -> usize {
        self.beside.len() + s.words.len()
    }
    fn language<'a>(&'a self, s: &'a Screen, n: usize) -> &'a str {
        match n.checked_sub(self.beside.len()) {
            None => &self.beside[n].language,
            Some(i) => &s.words[i],
        }
    }
    fn chosen(&self, s: &Screen) -> Option<usize> {
        let n = self.count(s);
        match self.place.words {
            // there may be others
            _ if self.asks.is_some() => None,
            // what somebody can read who reads this console; what was laid beside the film without a word about it is that, too
            0 => {
                let first = |t: &str, n: usize| (0..n).find(|&i| tongue(self.language(s, i)) == t);
                let beside = self.beside.len();
                let own = first(self.tongue, beside).or_else(|| first("", beside)).or_else(|| first(self.tongue, n));
                own.or((n > 0).then_some(0))
            }
            w => (w as usize).checked_sub(2).filter(|&w| w < n),
        }
    }
    fn inside(&self, s: &Screen) -> u8 {
        self.chosen(s).and_then(|n| n.checked_sub(self.beside.len())).map_or(0, |n| n as u8 + 1)
    }
    fn name(&self, s: &Screen, n: Option<usize>, w: &words::Words) -> String {
        let Some(n) = n else { return w.off.into() };
        match short(self.language(s, n)) {
            l if !l.is_empty() => l,
            _ if self.count(s) == 1 => w.on.into(),
            _ => alloc::format!("{}", n + 1),
        }
    }
    fn pair(&self, s: &Screen) -> Pair {
        self.place.deep.checked_sub(1).and_then(|n| PAIRS.get(n as usize).copied()).unwrap_or(s.pair)
    }
    fn sound(s: &Screen, n: usize, w: &words::Words) -> String {
        match s.sounds.get(n) {
            _ if s.mute || s.sounds.is_empty() => w.off.into(),
            l => l.map(|l| short(l)).filter(|l| !l.is_empty()).unwrap_or_else(|| alloc::format!("{}", n + 1)),
        }
    }
    /// What is said at the present place
    fn line(&self, m: &Moment, s: &Screen) -> Option<(String, bool)> {
        let n = self.chosen(s)?;
        let ms = s.ms as i64 - self.place.late as i64 * 500;
        let ms = u32::try_from(ms).ok()?;
        let mut text = String::new();
        let up = match self.beside.get(n) {
            Some(w) => {
                let cue = w.at(ms)?;
                text.push_str(&cue.text);
                cue.top
            }
            None => m.model.film_line(ms, &mut text)?,
        };
        (!text.trim().is_empty()).then_some((text, up))
    }
    /// Something was set: it is written down soon.
    fn sets(&mut self) {
        (self.new, self.noted) = (true, self.noted.max(NOTE - SOON));
    }
}
impl Films {
    fn sound(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, takes: &[u16], loud: f32) {
        if let Some(id) = self.voices.pick(takes) {
            self.voices.once(m, i, out, id, loud, 0.0);
        }
    }
    fn key(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        self.sound(m, i, out, &[snd::KEY0, snd::KEY1, snd::KEY2, snd::KEY3, snd::KEY4], 0.8);
    }
    fn clack(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        self.sound(m, i, out, &[snd::TAPE0, snd::TAPE1, snd::TAPE2, snd::TAPE3, snd::TAPE4], 0.7);
    }
    /// Puts the chosen tape in.
    fn start(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, first: bool, force: bool) {
        let Some((path, size)) = self.shelf.chosen.and_then(|n| m.model.film_file(n)) else { return };
        let mark = memo::mark(path, size);
        let path = String::from(path);
        self.open(m, out, path, mark, first, force);
        self.sound(m, i, out, &[snd::IN0, snd::IN1, snd::IN2], 1.0);
    }
    fn open(&mut self, m: &Moment, out: &mut Vec<Intent>, path: String, mark: u32, first: bool, force: bool) {
        let mut place = self.memo.of(mark).copied().unwrap_or(Place { mark, ..Place::default() });
        if first || !place.begun() {
            place.at = 0;
        }
        let from_ms = place.at as u32 * 1000;
        out.push(Intent::Film(Film::Open { path: path.clone(), from_ms, sound: place.sound, words: 0, force }));
        let (from, tongue) = (path.clone(), m.model.words().tongue.code);
        let asks = work::read(out, move |card, _| Words::beside(card, &from, tongue));
        let title = shelf::title(&path);
        // it was on its way out: it turns round where it is
        let at = match self.at {
            At::Out(t) if self.show.as_ref().is_some_and(|w| w.path == path) => 1.0 - t,
            _ => 0.0,
        };
        self.show = Some(Show {
            path,
            title,
            place,
            beside: Vec::new(),
            asks: Some(asks),
            tongue,
            told: 0,
            flat: false,
            line: None,
            wind: None,
            waited: Some(0.0),
            stops: m.model.stops(),
            shown: (0, Reeling::Opening),
            last: None,
            noted: 0,
            new: false,
            says: 0,
            waits: 0.0,
        });
        self.prints.stop();
        (self.at, self.calm, self.dark, self.sheet) = (At::In(at), 0, 0.0, None);
    }
    /// Writes down where it is.
    fn note(&mut self, out: &mut Vec<Intent>) {
        let Some(w) = self.show.as_mut().filter(|w| w.new) else { return };
        let Some((ms, len, over)) = w.last else { return };
        let long = (len / 1000).min(u16::MAX as u32) as u16;
        w.place.long = long.max(1);
        w.place.at = match over || ms.saturating_add(CREDITS) >= len {
            true => w.place.long,
            false => ((ms / 1000) as u16).min(long.saturating_sub(1)),
        };
        (w.noted, w.new) = (0, false);
        self.memo.set(w.place);
        out.push(Intent::Keep(page::FILM, self.memo.bytes()));
    }
    fn stop(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        self.note(out);
        out.push(Intent::Film(Film::Close));
        self.sheet = None;
        self.press.forget();
        // it may not have been all the way in
        self.at = At::Out(if let At::In(t) = self.at { 1.0 - t } else { 0.0 });
        self.sound(m, i, out, &[snd::OUT0, snd::OUT1], 0.9);
    }
    fn press_key(&mut self, k: Key, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let (Some(w), Some(s)) = (&mut self.show, m.model.film()) else { return };
        let go = |ms: u32| Intent::Film(Film::Seek(ms));
        match k {
            Key::Play => {
                let run = s.state != Reeling::Runs;
                w.waited = None;
                out.push(Intent::Film(Film::Run(run)));
                if !run {
                    self.note(out);
                }
            }
            Key::Back => out.push(go(s.ms.saturating_sub(STEP))),
            Key::On => out.push(go(s.ms.saturating_add(STEP))),
            // on and off, or the other one; from three on they are listed
            Key::Words => match w.count(s) {
                0 => {}
                1 => {
                    let n = if w.chosen(s).is_some() { 1 } else { 2 };
                    self.choose(Act::Words(n), m, i, out);
                }
                n => {
                    let now = w.chosen(s);
                    let one = |k: Option<usize>| {
                        let a = Act::Words(as_kept(k));
                        (a, Choice::new(&w.name(s, k, m.model.words())).on(k == now))
                    };
                    let all = [None].into_iter().chain((0..n.min(MANY)).map(Some)).map(one).collect();
                    self.ask(k.place(), all);
                }
            },
            Key::Sound => match s.sounds.len() {
                0 | 1 => {}
                2 => self.choose(Act::Sound(1 - s.sound.min(1)), m, i, out),
                n => {
                    let one = |k: usize| {
                        let c = Choice::new(&Show::sound(s, k, m.model.words())).on(k == s.sound as usize);
                        (Act::Sound(k as u8), c)
                    };
                    let all = (0..n.min(MANY)).map(one).collect();
                    self.ask(k.place(), all);
                }
            },
            Key::Full => {
                w.place.full = !w.place.full;
                w.sets();
            }
            Key::Deep => {
                let now = w.pair(s);
                let one = |(i, &pair): (usize, &Pair)| {
                    let c = Choice::new(remote::deep(pair, m.model.words(), true)).on(pair == now);
                    (Act::Deep(i as u8 + 1), c)
                };
                let all = PAIRS.iter().enumerate().map(one).collect();
                self.ask(k.place(), all);
            }
            Key::Sooner | Key::Later => {
                if w.chosen(s).is_some() {
                    w.place.late = (w.place.late + if k == Key::Later { 1 } else { -1 }).clamp(-120, 120);
                    w.sets();
                }
            }
        }
        self.key(m, i, out);
    }
    fn ask(&mut self, from: Rect, all: Vec<(Act, Choice)>) {
        let (acts, choices) = all.into_iter().unzip();
        self.sheet = Some((acts, Sheet::new(from, choices)));
    }
    /// Everything about the film that is on, for hands that have only buttons
    fn settings(w: &Show, s: &Screen, t: &words::Words) -> Vec<(Act, Choice)> {
        let tr = |a, b| t.tr(a, b);
        let some = w.count(s) > 0;
        let step = |k: Key, name: &str, value: &str, on: bool| (Act::Step(k), Choice::new(name).value(value).off(!on));
        let late = remote::late(w.place.late, t);
        vec![
            (Act::First, Choice::new(tr("처음부터", "From the start")).off(s.ms < 1000)),
            step(Key::Words, tr("자막", "Subtitles"), &w.name(s, w.chosen(s), t), some),
            step(Key::Sooner, tr("자막 시간 −0.5", "Subtitle time −0.5"), &late, some),
            step(Key::Later, tr("자막 시간 +0.5", "Subtitle time +0.5"), &late, some),
            step(Key::Sound, tr("소리", "Sound"), &Show::sound(s, s.sound as usize, t), s.sounds.len() > 1),
            // tr: key and row: how the film fills the screen
            step(Key::Full, tr("화면", "Picture"), remote::fit(w.place.full, t), true),
            // tr: key and row: films in 3D
            step(Key::Deep, tr("입체", "3D"), remote::deep(w.pair(s), t, true), true),
            // tr: the video tape goes back onto the shelf
            (Act::Out, Choice::new(tr("꺼내기", "Eject"))),
        ]
    }
    /// Compare the complete path before its last dot. Shelf titles lose punctuation and directories.
    fn other<'a>(&self, m: &Moment<'a>, chosen: Option<&str>) -> Option<(usize, &'a str)> {
        let (path, size) = m.model.film_file(self.shelf.chosen?)?;
        if self.shelf.mark() != Some(memo::mark(path, size)) {
            return None;
        }
        let (stem, ending) = path.rsplit_once('.')?;
        if ft_base::files::name(stem).is_empty() || ending.contains('/') {
            return None;
        }
        (0..m.model.films())
            .filter_map(|i| {
                let (p, bytes) = m.model.film_file(i)?;
                if chosen.is_some_and(|wanted| wanted != p) {
                    return None;
                }
                let ext = p.strip_prefix(stem)?.strip_prefix('.')?;
                if ext.is_empty() || ext.contains(['/', '.']) || ext.eq_ignore_ascii_case(ending) {
                    return None;
                }
                let unknown = match self.shelf.facts(memo::mark(p, bytes)) {
                    Some(Ok(f)) if f.best.is_none() && !f.vain => false,
                    None => true,
                    _ => return None,
                };
                Some(((unknown, !ext.eq_ignore_ascii_case("dpg"), bytes), (i, p)))
            })
            .min_by_key(|x| x.0)
            .map(|x| x.1)
    }
    fn choices(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        self.menu(m, i, out, false);
    }
    /// On failure only open the menu if there is another version to offer.
    fn menu(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, only_other: bool) -> bool {
        let words = m.model.words();
        let tr = |a, b| words.tr(a, b);
        if self.at == At::Film {
            let (Some(w), Some(s)) = (&self.show, m.model.film()) else { return false };
            let all = Films::settings(w, s, words);
            self.ask(Rect::new(210.0, 150.0, 80.0, 28.0), all);
        } else {
            let Some(key) = self.shelf.mark() else { return false };
            let facts = self.shelf.facts(key).and_then(|f| f.as_ref().ok());
            let heavy = facts.is_some_and(|f| f.best.is_some());
            let vain = facts.is_some_and(|f| f.vain);
            let seen = self.memo.of(key).is_some_and(|p| p.at > 0);
            let first = match (heavy, seen) {
                (true, _) => (Act::Force, Choice::new(tr("그래도 틀기", "Play anyway")).off(vain)),
                (_, true) => (Act::First, Choice::new(tr("처음부터", "From the start"))),
                // tr: key: runs the film, the tape
                _ => (Act::First, Choice::new(tr("틀기", "Play"))),
            };
            // A second press must not erase a saved place when the film cannot be played.
            let rewind = (Act::Rewind, Choice::new(tr("되감기", "Rewind")).off(!seen));
            let close = || (Act::Close, Choice::new(tr("닫기", "Close")));
            let mut choices = match (vain, seen) {
                (true, true) => vec![first, close(), rewind],
                (true, false) => vec![first, close()],
                _ => vec![first, rewind],
            };
            let failed = heavy || matches!(self.shelf.facts(key), Some(Err(e)) if shelf::broken(e));
            if let Some((_, p)) = failed.then(|| self.other(m, None)).flatten() {
                let name = ft_base::files::ext(p).to_ascii_uppercase();
                // tr: key: runs the film, the tape
                choices.insert(0, (Act::Other(p.into()), Choice::new(tr("틀기", "Play")).value(&name)));
            } else if only_other {
                return false;
            }
            self.ask(self.shelf.place(), choices);
        }
        self.clack(m, i, out);
        true
    }
    /// One step further with something on the sheet that stays
    fn next(&mut self, k: Key, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let (Some(w), Some(s)) = (&self.show, m.model.film()) else { return };
        match k {
            Key::Words => {
                let next = w.chosen(s).map_or(0, |n| n + 1);
                self.choose(Act::Words(as_kept((next < w.count(s)).then_some(next))), m, i, out);
                self.key(m, i, out);
            }
            Key::Sound => {
                let next = (s.sound as usize + 1) % s.sounds.len().max(1);
                self.choose(Act::Sound(next as u8), m, i, out);
                self.key(m, i, out);
            }
            Key::Deep => {
                let now = PAIRS.iter().position(|&p| p == w.pair(s)).unwrap_or(0);
                self.choose(Act::Deep(((now + 1) % PAIRS.len()) as u8 + 1), m, i, out);
                self.key(m, i, out);
            }
            k => self.press_key(k, m, i, out),
        }
    }
    fn choose(&mut self, act: Act, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        match act {
            Act::First if self.at == At::Film => {
                out.push(Intent::Film(Film::Seek(0)));
                out.push(Intent::Film(Film::Run(true)));
            }
            Act::First => self.start(m, i, out, true, false),
            Act::Other(path) => {
                // The index can change while the sheet is open. Never play the new occupant of a row.
                if let Some((n, _)) = self.other(m, Some(&path)) {
                    self.shelf.choose(m.model, n);
                    self.start(m, i, out, false, false);
                }
            }
            Act::Force => self.start(m, i, out, false, true),
            Act::Close => {}
            Act::Out => self.stop(m, i, out),
            Act::Rewind => {
                if let Some(mut p) = self.shelf.mark().and_then(|k| self.memo.of(k).copied()) {
                    p.at = 0;
                    self.memo.set(p);
                    out.push(Intent::Keep(page::FILM, self.memo.bytes()));
                    self.sound(m, i, out, &[snd::OUT0, snd::OUT1], 0.5);
                }
            }
            Act::Words(n) => {
                if let Some(w) = &mut self.show {
                    w.place.words = n;
                    w.sets();
                }
            }
            Act::Deep(n) => {
                if let Some(w) = &mut self.show {
                    w.place.deep = n;
                    w.sets();
                }
            }
            Act::Sound(n) => {
                if let Some(w) = &mut self.show {
                    w.place.sound = n;
                    w.sets();
                    out.push(Intent::Film(Film::Sound(n)));
                }
            }
            Act::Step(k) => self.next(k, m, i, out),
        }
    }
    fn on_shelf(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let shelf = &self.shelf;
        let tape = |p| shelf.hit(p).and_then(|n| m.model.film_file(n)).map(|f| Thing::Tape(memo::mark(f.0, f.1)));
        let mut act = self.press.step(&self.hand.finger, tape);
        if self.hand.finger.far > 5.0 {
            self.press.forget();
            act = Did::Nothing;
        }
        let moves = self.shelf.step(m.dt, &self.hand.finger);
        let k = self.hand.keys;
        let before = self.shelf.chosen;
        if k.again.has(Keys::DOWN | Keys::UP) {
            self.shelf.go(m.model, if k.again.has(Keys::DOWN) { 1 } else { -1 });
        } else if k.again.has(Keys::LEFT | Keys::RIGHT) {
            self.shelf.go(m.model, if k.again.has(Keys::RIGHT) { 5 } else { -5 });
        }
        let mut takes = k.down.has(Keys::A);
        if let Did::Tap(Thing::Tape(key)) | Did::Long(Thing::Tape(key)) = act {
            takes |= matches!(act, Did::Tap(_)) && self.shelf.mark() == Some(key);
            if let Some(n) = self.shelf.find(m.model, key) {
                self.shelf.choose(m.model, n);
            }
        }
        if self.shelf.chosen != before {
            self.clack(m, i, out);
            // the hand has gone on: the one that is still coming out lies there already
            (self.at, self.show) = (At::Shelf, None);
        }
        if takes {
            let facts = self.shelf.mark().and_then(|k| self.shelf.facts(k));
            match facts {
                Some(Err(e)) if shelf::broken(e) => {
                    if !self.menu(m, i, out, true) {
                        self.start(m, i, out, false, false);
                    }
                }
                Some(Ok(f)) if f.best.is_some() => self.choices(m, i, out),
                _ => self.start(m, i, out, false, false),
            }
        } else if k.down.has(Keys::Y | Keys::X) || matches!(act, Did::Long(_)) {
            self.choices(m, i, out);
        }
        self.back |= k.down.has(Keys::B) || core::mem::take(&mut self.bar.back);
        moves
    }
    /// The tape runs fast while `Back` or `On` is held, the longer the faster. True while it does
    fn winds(&mut self, m: &Moment, s: &Screen, did: Did<Thing>, touched: bool, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys;
        let Some(w) = self.show.as_mut().filter(|_| s.len_ms > 0) else { return false };
        let Some(q) = &mut w.wind else {
            let begins = match did {
                Did::Long(Thing::Key(key @ (Key::Back | Key::On))) => Some((key, None)),
                _ => [(Keys::LEFT, Key::Back), (Keys::RIGHT, Key::On)]
                    .into_iter()
                    .find(|(b, _)| k.again.has(*b) && !k.down.has(*b))
                    .map(|(b, key)| (key, Some(b))),
            };
            w.wind =
                begins.filter(|_| w.line.is_none()).map(|(key, by)| Wind { key, by, seconds: 0.0, ms: s.ms as f32 });
            return w.wind.is_some();
        };
        if q.by.is_none() && !touched {
            // the pen may have left already
            return self.hand.finger.is_down() || self.lets_go(s, out);
        }
        q.seconds += m.dt;
        let speed = (20.0 + 30.0 * q.seconds * q.seconds).min(400.0) * 1000.0;
        let by = if q.key == Key::On { speed } else { -speed };
        q.ms = (q.ms + by * m.dt).clamp(0.0, s.len_ms as f32);
        let (to, thing) = (q.ms as u32, Thing::Key(q.key));
        if q.by.map_or(self.press.held() == Some(thing), |b| k.held.has(b)) {
            if q.by.is_some() {
                self.press.push(thing);
            }
            if to / 500 != s.ms / 500 {
                out.push(Intent::Film(Film::Look(to)));
            }
            return true;
        }
        self.lets_go(s, out)
    }
    /// The tape stops where it is, and the film goes on from there.
    fn lets_go(&mut self, s: &Screen, out: &mut Vec<Intent>) -> bool {
        // Look leaves the play decision with the shell. An interruption can change it during a seek.
        if self.show.as_mut().and_then(|w| w.wind.take()).is_some() {
            out.push(Intent::Film(Film::Seek(s.ms)));
        }
        true
    }
    /// The pen looks for a place on the tape. True while it does
    fn on_line(&mut self, s: &Screen, did: Did<Thing>, out: &mut Vec<Intent>) -> bool {
        let f = self.hand.finger;
        let Some(w) = self.show.as_mut().filter(|w| w.wind.is_none()) else { return false };
        let ms = |x: f32| (remote::share(x) as f64 * s.len_ms as f64) as u32;
        let Some(x) = &mut w.line else {
            if did == Did::Down(Thing::Line) && s.len_ms > 0 {
                w.line = Some(f.at.0);
                out.push(Intent::Film(Film::Look(ms(f.at.0))));
            }
            return w.line.is_some();
        };
        if !f.is_down() {
            // The last movement can be shorter than the interval between previews.
            out.push(Intent::Film(Film::Seek(ms(*x))));
            w.line = None;
        } else if f.far > PUSH {
            *x = f.at.0;
            if ms(*x) / 250 != s.ms / 250 {
                out.push(Intent::Film(Film::Look(ms(*x))));
            }
        }
        true
    }
    fn with_remote(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(s) = m.model.film() else { return false };
        let touched = i.touch.is_some() || self.hand.keys.held.without(Keys::X) != Keys(0);
        if self.dark >= 0.5 && self.hand.finger.phase == Phase::Down {
            // this touch only makes light
            self.calm = 0;
            self.hand.ignore(i.now);
            return true;
        }
        self.calm = if touched || s.state != Reeling::Runs { 0 } else { self.calm.saturating_add(i.dt) };
        let on = |p: (f32, f32)| {
            remote::hit(p).map(Thing::Key).or_else(|| remote::LINE.has(p.0, p.1).then_some(Thing::Line))
        };
        let did = self.press.step(&self.hand.finger, on);
        let mut draw = self.on_line(s, did, out) | self.winds(m, s, did, i.touch.is_some(), out);
        let (k, f) = (self.hand.keys, self.hand.finger);
        let winds = self.show.as_ref().is_some_and(|w| w.wind.is_some());
        let mut key = match did {
            Did::Tap(Thing::Key(k)) => Some(k),
            // whoever presses slowly has pressed all the same
            Did::Long(Thing::Key(k)) if !winds => Some(k),
            _ => match self.press.held() {
                Some(Thing::Key(k @ (Key::Sooner | Key::Later))) if f.phase == Phase::Held => {
                    let n = |ms: u32| ms.saturating_sub(LONG) / AGAIN;
                    (n(f.ms) != n(f.ms.saturating_sub(i.dt))).then_some(k)
                }
                _ => None,
            },
        };
        for (b, t) in [(Keys::A, Key::Play), (Keys::LEFT, Key::Back), (Keys::RIGHT, Key::On)] {
            if key.is_none() && k.down.has(b) {
                self.press.push(Thing::Key(t));
                key = Some(t);
            }
        }
        if let Some(k) = key {
            self.press_key(k, m, i, out);
            draw = true;
        }
        if k.down.has(Keys::X) {
            // light or dark, as somebody likes it
            self.calm = if self.dark > 0.5 { 0 } else { CALM };
        } else if k.down.has(Keys::Y) {
            self.choices(m, i, out);
        }
        if k.down.has(Keys::B) || core::mem::take(&mut self.bar.back) {
            self.stop(m, i, out);
        }
        draw
    }
    /// What the player says about the film
    fn listen(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(w) = &mut self.show else { return false };
        let mut draw = false;
        if let Some(words) = w.asks.as_ref().and_then(|a| a.take()) {
            w.asks = None;
            w.beside = words.unwrap_or_default();
            draw = true;
        }
        let Some(s) = m.model.film() else {
            // the card, or another film
            if !matches!(self.at, At::Out(_)) {
                // somebody else has closed it
                self.note(out);
                (self.at, self.sheet) = (At::Out(0.0), None);
            }
            return draw;
        };
        if s.seen && s.len_ms > 0 {
            let now = Some((s.ms, s.len_ms, s.state == Reeling::Over));
            w.new |= core::mem::replace(&mut w.last, now) != now;
        }
        if s.state == Reeling::Runs || w.stops != m.model.stops() {
            w.waited = None;
        }
        if s.state != Reeling::Opening && w.asks.is_none() && w.inside(s) != w.told {
            w.told = w.inside(s);
            out.push(Intent::Film(Film::Words(w.told)));
        }
        let flat = s.other.is_some() && w.pair(s) == Pair::None;
        if core::mem::replace(&mut w.flat, flat) != flat {
            out.push(Intent::Film(Film::Flat(flat)));
        }
        let seconds = (s.ms / 1000, s.state);
        draw |= core::mem::replace(&mut w.shown, seconds) != seconds && (self.dark < 1.0 || s.state != Reeling::Runs);
        w.waited.iter_mut().for_each(|t| *t += m.dt);
        w.noted = w.noted.saturating_add(i.dt);
        if s.seen {
            w.waits = 0.0;
        } else {
            let was = w.waits;
            w.waits += m.dt;
            draw |= (was < WAIT) != (w.waits < WAIT);
        }
        let says = w.line(m, s).map_or(0, |l| memo::mark(&l.0, l.1 as u32));
        draw |= core::mem::replace(&mut w.says, says) != says;
        if s.seen && !matches!(self.shelf.facts(w.place.mark), Some(Ok(_))) {
            self.shelf.learn(w.place.mark, Facts { ms: s.len_ms, size: s.size, half: false, best: None, vain: false });
        }
        match s.state {
            Reeling::Heavy | Reeling::Failed(_) if !matches!(self.at, At::Out(_)) => {
                let key = w.place.mark;
                let offer = self.shelf.chosen.and_then(|n| m.model.film_file(n)).is_some_and(|(p, _)| p == w.path)
                    && !matches!(s.state, Reeling::Failed(e) if !shelf::broken(&e));
                self.note(out);
                match s.state {
                    Reeling::Failed(e) => self.shelf.fails(key, e),
                    _ => {
                        let best = Some(s.best);
                        self.shelf
                            .learn(key, Facts { ms: s.len_ms, size: s.size, half: false, best, vain: s.too_large });
                    }
                }
                self.stop(m, i, out);
                if offer {
                    self.menu(m, i, out, true);
                }
            }
            Reeling::Still
                if (self.at, s.seen, w.line.is_none(), w.wind.is_none()) == (At::Film, true, true, true)
                    && m.model.ringing().is_none()
                    && w.waited.is_some_and(|t| t > PATIENCE || w.asks.is_none()) =>
            {
                w.waited = None;
                out.push(Intent::Film(Film::Run(true)));
            }
            _ => {}
        }
        if self.show.as_ref().is_some_and(|w| w.new && (w.noted >= NOTE || w.shown.1 == Reeling::Over)) {
            self.note(out);
        }
        draw
    }
}
impl Films {
    /// The print on the chosen tape: only for a film that can be read, and not while a tape is on its way
    fn print(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let film = self.shelf.chosen.filter(|_| self.at == At::Shelf).and_then(|n| m.model.film_file(n));
        let film = film.map(|(path, size)| (path, memo::mark(path, size)));
        let film = film.filter(|f| matches!(self.shelf.facts(f.1), Some(Ok(f)) if !f.vain));
        let tape = film.map(|(path, mark)| Tape { path, mark, place: self.memo.of(mark).copied() });
        self.prints.step(tape, i.dt, m.model.status().new, out)
    }
}
impl Toy for Films {
    fn group(&self) -> u16 {
        groups::FILM
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = !self.begun;
        if !core::mem::replace(&mut self.begun, true) {
            self.hand.ignore(i.now);
            self.memo = Memo::read(m.model.kept(page::FILM));
        }
        self.hand.step(i);
        if let Some(path) = self.given.take() {
            let at = (0..m.model.films()).find_map(|n| m.model.film_file(n).filter(|f| f.0 == path).map(|f| (n, f.1)));
            self.shelf.look(m.model, &self.memo, i.dt, out);
            self.shelf.choose(m.model, at.map_or(usize::MAX, |a| a.0));
            let mark = memo::mark(&path, at.map_or(0, |a| a.1));
            self.open(m, out, path, mark, false, false);
        } else {
            // A film opened above cannot report back until the next frame.
            draw |= self.shelf.look(m.model, &self.memo, i.dt, out);
            draw |= self.listen(m, i, out);
        }
        if let Some((acts, s)) = &mut self.sheet {
            let did = s.step(m.dt, &self.hand);
            draw |= s.moves() | self.bar.waits(m);
            self.calm = 0;
            match did {
                Picked::Gone => (self.sheet, draw) = (None, true),
                Picked::One(n) => {
                    let act = acts.get(n).cloned();
                    match act {
                        Some(Act::Step(_)) => s.stay(),
                        _ => s.close(),
                    }
                    act.into_iter().for_each(|a| self.choose(a, m, i, out));
                    draw = true;
                }
                Picked::Nothing => {}
            }
            // what is stepped through stands there as it is now
            if let (Some((acts, sheet)), Some(w), Some(s)) = (&mut self.sheet, &self.show, m.model.film()) {
                if acts.iter().any(|a| matches!(a, Act::Step(_))) {
                    let all = Films::settings(w, s, m.model.words()).into_iter().map(|a| a.1).collect();
                    draw |= sheet.choices != all;
                    sheet.choices = all;
                }
            }
        } else {
            let dark = self.at == At::Film && self.dark > 0.5;
            draw |= match self.at {
                At::Shelf | At::Out(_) => self.bar.step(m, &self.hand, out),
                _ => !dark && self.bar.step_back(m, &self.hand),
            };
            draw |= match self.at {
                // the hand does not wait until the tape lies there again
                At::Shelf | At::Out(_) => self.on_shelf(m, i, out),
                At::Film => self.with_remote(m, i, out),
                At::In(_) if self.hand.keys.down.has(Keys::B) || core::mem::take(&mut self.bar.back) => {
                    self.stop(m, i, out);
                    true
                }
                _ => false,
            };
            draw |= self.hand.finger.phase == Phase::Down || self.hand.keys.down != Keys(0);
        }
        match &mut self.at {
            At::In(t) => {
                *t += m.dt / IN;
                if *t >= 1.0 {
                    self.at = At::Film;
                }
                draw = true;
            }
            At::Out(t) => {
                *t += m.dt / OUT;
                if *t >= 1.0 {
                    self.at = At::Shelf;
                    self.show = None;
                }
                draw = true;
            }
            _ => {}
        }
        draw |= self.print(m, i, out);
        let dark = (self.at == At::Film && self.calm >= CALM && self.sheet.is_none()) as u8 as f32;
        draw |= kit::toward(&mut self.dark, dark, m.dt, if dark > 0.0 { DARK } else { 0.12 });
        draw | self.press.moves(m.dt)
    }
    fn rest(&self) -> u32 {
        self.bar.rest()
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        let black = |p: &mut Pen, a: f32| {
            p.l.rect(Rect::new(0.0, 0.0, 400.0, 240.0), Rgba([0, 0, 0, (a.clamp(0.0, 1.0) * 255.0) as u8]), 0.0)
        };
        if let (At::Film, Some(w)) = (self.at, &self.show) {
            let s = m.model.film().cloned().unwrap_or_default();
            let line = w.line(m, &s);
            let waits = (w.waits >= WAIT).then_some(w.title.as_str());
            above::film(p, &s, (w.pair(&s), m.depth), w.place.full, line.as_ref().map(|l| (l.0.as_str(), l.1)), waits);
            return;
        }
        let into = match self.at {
            At::In(t) => t,
            At::Out(t) => 1.0 - t,
            _ => 0.0,
        };
        let (path, key) = match &self.show {
            Some(w) => (w.path.as_str(), w.place.mark),
            None => {
                let Some((path, size)) = self.shelf.chosen.and_then(|n| m.model.film_file(n)) else {
                    return above::nothing(p, scans(m));
                };
                (path, memo::mark(path, size))
            }
        };
        let facts = self.shelf.facts(key);
        let label = above::Label {
            title: &self.show.as_ref().map_or_else(|| shelf::title(path), |w| w.title.clone()),
            mark: key,
            facts: facts.and_then(|f| f.as_ref().ok().copied()),
            place: self.memo.of(key).copied(),
            why: facts.and_then(|f| f.as_ref().err()),
        };
        above::tape(p, &label, (into * 1.25).min(1.0));
        self.prints.draw(p);
        black(p, (into - 0.8) * 5.0);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        if self.dark >= 1.0 {
            p.l.rect(Rect::new(0.0, 0.0, 320.0, 240.0), Rgba::BLACK, 0.0);
            return;
        }
        if let (At::Film, Some(w)) = (self.at, &self.show) {
            let s = m.model.film().cloned().unwrap_or_default();
            let panel = Panel {
                runs: s.state == Reeling::Runs,
                at: s.ms,
                long: s.len_ms,
                words: w.name(&s, w.chosen(&s), p.words),
                sound: Show::sound(&s, s.sound as usize, p.words),
                full: w.place.full,
                pair: w.pair(&s),
                late: w.place.late,
                some_words: w.count(&s) > 0,
                some_sound: s.sounds.len() > 1,
                looks: w.line.is_some() || w.wind.is_some(),
            };
            let press = &self.press;
            remote::draw(p, &panel, |k| press.feel(Thing::Key(k)));
        } else {
            let held = self.press.held().and_then(|t| if let Thing::Tape(n) = t { Some(n) } else { None });
            self.shelf.draw(p, &self.memo, held, self.at != At::Shelf);
            if m.model.films() == 0 && self.show.is_none() {
                let s = if scans(m) { p.tr("찾는 중", "Searching") } else { p.tr("동영상 없음", "No films") };
                kit::label(p, (160.0, 100.0), 200.0, s, -0.015);
            }
        }
        match self.at {
            At::Shelf | At::Out(_) => self.bar.draw(p),
            _ => self.bar.draw_back(p, p.tr("꺼내기", "Eject")),
        }
        if let Some((_, s)) = &mut self.sheet {
            s.draw(p);
        }
        if self.dark > 0.0 {
            let a = (self.dark * 255.0) as u8;
            p.l.rect(Rect::new(0.0, 0.0, 320.0, 240.0), Rgba([0, 0, 0, a]), 0.0);
        }
    }
    fn uploads(&mut self, out: &mut Vec<ft_draw::Upload>) {
        self.prints.uploads(out);
    }
    fn given(&mut self, g: Given) {
        if let Given::File(path) = g {
            self.given = Some(path);
        }
    }
    fn back(&self) -> bool {
        self.back
    }
    fn may_dim(&self) -> bool {
        // it is looked at as long as it runs, or is about to
        self.show.as_ref().is_none_or(|w| w.shown.1 != Reeling::Runs && w.waited.is_none())
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.note(out);
        if let Some(w) = &mut self.show {
            w.waited = None;
        }
        out.push(Intent::Film(Film::Run(false)));
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.shelf.leave();
        self.prints.leave();
        self.note(out);
        if let Some(w) = self.show.take() {
            w.asks.iter().for_each(|a| a.stop());
            out.push(Intent::Film(Film::Close));
        }
    }
}
