// SPDX-License-Identifier: GPL-3.0-only
//! The console asks the view for a frame only when something is touched, when the player has news, or when the view itself has
//! asked for one (`View::rest`). A page that waits for a moment without asking for it answers late, or only with the next touch.
//! Here two views get the same hands: one is asked sixty times a second, the other one as seldom as it says.
use ft_base::{files::Mem, Date, Rng};
use ft_draw::{List, Type};
use ft_table::{art, drawer, page};
use ft_view::{
    demo::Demo,
    model::Playing,
    scene::Moment,
    toy::{toy, Chest, Given},
    work::{Bench, Go, Work},
    Input, Intent, Keys, Setting, View,
};
use std::fmt::Write;

const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };
const FRAME: u64 = 16;

/// A drawer with one thing in it, which lies in the hand as soon as it is open
struct Lap(u8);
impl Chest for Lap {
    fn group(&self) -> u16 {
        art::THINGS
    }
    fn step(&mut self, _: &Moment, _: &Input, _: &mut Vec<Intent>) -> (bool, Option<(u8, Given)>) {
        (true, Some((self.0, Given::Nothing)))
    }
    fn put(&mut self, _: u8) {}
    fn top(&mut self, _: &Moment, _: &mut List, _: &mut Type) {}
    fn bottom(&mut self, _: &Moment, _: &mut List, _: &mut Type) {}
    fn over(&mut self, _: &Moment, _: &mut List, _: &mut Type) {}
}

struct Console {
    view: View,
    demo: Demo,
    card: Mem,
    works: Vec<(Work, u64)>,
    lazy: bool,
    last: u64,
    due: u64,
    before: Input,
    /// What was wished, each with its time
    wishes: Vec<(u64, String)>,
    /// How often one of the screens was drawn
    pictures: u32,
}
impl Console {
    fn new(lazy: bool, theme: i32, playing: bool, thing: Option<u8>) -> Console {
        let fonts = ["small", "body", "bold", "title", "pen"]
            .map(|n| std::fs::read(format!("{}/../../assets/fonts/{n}.ftf", env!("CARGO_MANIFEST_DIR"))).unwrap());
        let mut view = View::new(fonts.into()).unwrap();
        view.furnish(page, Some(thing.map_or_else(drawer::new, |n| Box::new(Lap(n)))));
        let mut demo = Demo::new();
        demo.settings[Setting::Opening as usize] = 0;
        demo.settings[Setting::Dim as usize] = 0;
        demo.settings[Setting::Theme as usize] = theme;
        demo.state = if playing { Playing::Yes } else { Playing::Paused };
        let (card, before) = (Mem::new(), Input::default());
        Console { view, demo, card, works: vec![], lazy, last: 0, due: 0, before, wishes: vec![], pictures: 0 }
    }
    fn frame(&mut self, i: Input) {
        // like the worker: one step of each, and the page hears of it
        let mut news = false;
        for (w, at) in std::mem::take(&mut self.works) {
            if at > i.now {
                self.works.push((w, at));
                continue;
            }
            news = true;
            match w.step(&Bench::new(&self.card, (true, true), TODAY, i.now as u32, false)) {
                Go::Wait(ms) => self.works.push((w, i.now + ms as u64)),
                Go::On => self.works.push((w, i.now)),
                Go::Over => {}
            }
        }
        let hand = i.any() || Input { now: 0, dt: 0, ..i } != Input { now: 0, dt: 0, ..self.before };
        self.before = i;
        if !self.lazy || hand || news || i.now >= self.due {
            let mut out = vec![];
            let fresh = self.view.frame(&self.demo, &Input { dt: (i.now - self.last) as u32, ..i }, &mut out);
            self.pictures += (fresh.top || fresh.bottom) as u32;
            self.view.uploads();
            self.last = i.now;
            self.due = i.now + self.view.rest() as u64;
            for o in out {
                match &o {
                    Intent::Work(w) => self.works.push((w.clone(), i.now)),
                    // these come when a toy has settled, and one that has slept settles some pictures sooner or later
                    Intent::Sound(..) | Intent::Hush | Intent::Keep(..) | Intent::Sensors(_) => {}
                    _ => {
                        let mut s = String::new();
                        _ = write!(s, "{o:?}");
                        s.truncate(60);
                        self.wishes.push((i.now, s));
                        self.due = 0;
                    }
                }
                self.demo.obey(&o);
            }
        }
        let was = (self.demo.state, self.demo.at);
        self.demo.pass(FRAME as u32);
        if was != (self.demo.state, self.demo.at) {
            self.due = 0;
        }
    }
}
/// What two hands do to both of them
struct Hands {
    both: [Console; 2],
    now: u64,
    done: Vec<String>,
}
impl Hands {
    fn go(&mut self, i: Input, ms: u32) {
        for _ in 0..(ms as u64).div_ceil(FRAME) {
            self.now += FRAME;
            for c in &mut self.both {
                c.frame(Input { now: self.now, depth: 1.0, ..i });
            }
        }
    }
    fn tap(&mut self, p: (f32, f32), ms: u32) {
        self.done.push(format!("{} touch {p:?} for {ms}", self.now));
        self.go(Input { touch: Some(p), ..Input::default() }, ms);
    }
    fn press(&mut self, keys: Keys, ms: u32) {
        self.done.push(format!("{} press {keys:?} for {ms}", self.now));
        self.go(Input { keys, ..Input::default() }, ms);
    }
    fn wait(&mut self, ms: u32) {
        self.go(Input::default(), ms);
    }
    /// Both have wished the same, at nearly the same time.
    fn same(&self) -> Result<(), String> {
        let [a, b] = [&self.both[0].wishes, &self.both[1].wishes];
        let far = |(a, b): (&(u64, String), &(u64, String))| a.1 != b.1 || a.0.abs_diff(b.0) > 60;
        let n = a.iter().zip(b).position(far).or((a.len() != b.len()).then_some(a.len().min(b.len())));
        n.map_or(Ok(()), |n| Err(format!("{:?}\n{:?}\nafter {:#?}", a.get(n), b.get(n), self.done)))
    }
}

/// Nothing plays, a song is put onto a tape or something is painted, and nobody touches anything any more: it is on the card all
/// the same, not only when the clock goes on.
#[test]
fn it_is_saved_in_time() {
    for thing in [page::MIX, page::PAINT] {
        let mut c = Console::new(true, 0, false, Some(thing));
        let mut now = 0;
        let mut go = |c: &mut Console, i: Input, ms: u64| {
            for _ in 0..ms / FRAME {
                now += FRAME;
                c.frame(Input { now, depth: 1.0, ..i });
            }
        };
        go(&mut c, Input::default(), 1500);
        go(&mut c, Input { touch: Some((224.0, 14.0)), ..Input::default() }, 60);
        go(&mut c, Input::default(), 1500);
        if thing == page::MIX {
            // `more`, and there the song that is on
            for k in [Keys::Y, Keys::A] {
                go(&mut c, Input { keys: k, ..Input::default() }, 60);
                go(&mut c, Input::default(), 400);
            }
        } else {
            for i in 0..20 {
                let at = (100.0 + 4.0 * i as f32, 100.0 + (i % 5) as f32 * 6.0);
                go(&mut c, Input { touch: Some(at), ..Input::default() }, 16);
            }
        }
        assert!(c.card.paths().is_empty());
        go(&mut c, Input::default(), 5000);
        assert!(!c.card.paths().is_empty(), "{thing}");
    }
}
#[test]
fn nothing_waits_without_saying_so() {
    // `REST=4000` for more. Every thing of the drawer in turn, and as often the drawer itself and the other pages
    let things: Vec<u8> = (0..64).filter(|&n| page(n).or_else(|| toy(n)).is_some()).collect();
    let most = std::env::var("REST").ok().and_then(|n| n.parse().ok()).unwrap_or(2 * things.len());
    let (mut wrong, mut heard) = (0, 0);
    for seed in 0..most {
        let mut r = Rng::new(seed as u32 * 7919 + 1);
        let (theme, playing) = (r.below(3) as i32, r.below(3) == 0);
        let thing = (seed % 2 == 0).then(|| things[seed / 2 % things.len()]);
        let both = [false, true].map(|lazy| Console::new(lazy, theme, playing, thing));
        let mut h =
            Hands { both, now: 0, done: vec![format!("seed {seed}, theme {theme}, {playing}, thing {thing:?}")] };
        h.wait(1500);
        let tab = if thing.is_some() || r.below(3) > 0 { 3 } else { r.below(5) };
        h.tap((32.0 + 64.0 * tab as f32, 14.0), 60);
        h.wait(1200);
        for _ in 0..12 {
            let ms = 40 + r.below(120);
            match r.below(6) {
                0..=2 => h.tap((r.below(320) as f32, r.below(240) as f32), ms),
                3 => h.tap((r.below(320) as f32, 206.0 + r.below(34) as f32), ms),
                4 => h.press([Keys::A, Keys::A, Keys::X, Keys::Y][r.below(4) as usize], ms),
                _ => h.press(Keys(1 << r.below(12)), ms),
            }
            // now and then so long that everything has come to rest
            h.wait(100 + r.below(1500) + (r.below(4) == 0) as u32 * 12_000);
            if let Err(e) = h.same() {
                eprintln!("{e}");
                wrong += 1;
                break;
            }
        }
        heard += h.both[1].wishes.len();
    }
    assert!(wrong == 0 && heard > most, "{wrong} of {most}, {heard} wishes");
}
/// A song on pause, and nobody touches anything any more: after a while no page and no toy is drawn again and again. A picture that
/// is the same as the one before costs as much of the battery as any other.
#[test]
fn what_lies_still_is_not_drawn() {
    let things: Vec<u8> = (0..64).filter(|&n| page(n).or_else(|| toy(n)).is_some()).collect();
    let most = std::env::var("REST").ok().and_then(|n| n.parse().ok()).unwrap_or(4 * things.len());
    let mut wrong = vec![];
    for seed in 0..most {
        let mut r = Rng::new(seed as u32 * 104_729 + 3);
        let thing = things[seed % things.len()];
        let one = Console::new(true, r.below(3) as i32, false, Some(thing));
        let two = Console::new(true, 0, false, None);
        let mut h = Hands { both: [one, two], now: 0, done: vec![] };
        h.wait(1500);
        h.tap((224.0, 14.0), 60);
        h.wait(1200);
        // a stopwatch or a timer that somebody has started goes on: the things with a clock lie there as they are
        let clock = (page::CALENDAR..=page::CLOCK).contains(&thing);
        for _ in 0..if clock { 0 } else { r.below(8) } {
            let ms = 40 + r.below(120);
            match r.below(5) {
                0..=2 => h.tap((r.below(320) as f32, r.below(200) as f32), ms),
                3 => h.press([Keys::A, Keys::X, Keys::Y][r.below(3) as usize], ms),
                _ => h.press(Keys(1 << r.below(8)), ms),
            }
            h.wait(100 + r.below(900));
        }
        h.both[0].demo.state = Playing::Paused;
        h.wait(20_000);
        let before = h.both[0].pictures;
        h.wait(4000);
        let n = h.both[0].pictures - before;
        // a cursor may blink
        if n > 10 {
            wrong.push((n, seed, thing, h.done));
        }
    }
    for w in &wrong {
        eprintln!("{w:?}");
    }
    assert!(wrong.is_empty(), "{} of {most}", wrong.len());
}
