// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use ft_base::{files::Mem, Date, Error, Files, Res, Rng};
use ft_draw::{Font, Type};
use ft_view::words::{ENGLISH, KOREAN};
use ft_view::{
    demo::Demo,
    work::{Bench, Go, Lens, Shot, Work},
};
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    Arc,
};

#[path = "../../../video/tests/made/mod.rs"]
mod made;

/// A decoder that shows a grey for every packet, as light as the number of the picture says, with a bright left half
struct Lamp {
    used: Arc<AtomicU32>,
    shot: Option<u32>,
    rows: Vec<u8>,
}
impl Lens for Lamp {
    fn open(&mut self, kind: u32, w: u16, h: u16, _: &[u8]) -> Res<()> {
        assert_eq!((kind & 255, w, h), (ft_video::Video::Mpeg4 as u32, 320, 240));
        Ok(())
    }
    fn send(&mut self, data: &[u8]) -> Res<()> {
        self.shot = data.get(6..10).map(|n| u32::from_le_bytes(n.try_into().unwrap()));
        Ok(())
    }
    fn next(&mut self) -> Res<Option<Shot>> {
        let Some(n) = self.shot.take() else { return Ok(None) };
        // the first two minutes are black
        let light = if n < 120 * made::FPS { 16 } else { 235 };
        self.rows = [vec![light; 160], vec![16; 160]].concat();
        Ok(Some(Shot { w: 320, h: 240, full: false, bt709: false }))
    }
    fn row(&self, plane: usize, _: usize) -> &[u8] {
        if plane == 0 {
            &self.rows
        } else {
            &[128; 160]
        }
    }
    fn flush(&mut self) {
        self.shot = None;
    }
}
impl Drop for Lamp {
    fn drop(&mut self) {
        self.used.fetch_sub(1, Relaxed);
    }
}

const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };

struct Hands {
    page: Films,
    demo: Demo,
    card: Mem,
    works: Vec<Work>,
    /// Something else is reading the card.
    busy: bool,
    /// There is a decoder, so many of it are out, and so many have been asked for
    lamp: bool,
    used: Arc<AtomicU32>,
    lent: u32,
    letters: Type,
    now: u64,
    /// Films that were opened, and the place
    opened: Vec<(String, u32, bool)>,
    told: Vec<Film>,
    drawn: usize,
    most: usize,
}
fn film() -> Screen {
    Screen {
        len_ms: 600_000,
        size: (400, 224),
        tex: (512, 256),
        shape: (1, 1),
        fps: 2400,
        pair: Pair::None,
        best: (400, 240, ""),
        sounds: vec!["ko".into(), String::new()],
        words: vec!["en".into(), "fr".into()],
        ..Screen::default()
    }
}
impl Hands {
    fn new(films: usize) -> Hands {
        let letters = crate::hands::letters(&crate::hands::FONTS);
        let mut demo = Demo::new();
        demo.films = (0..films).map(|i| (format!("/Movies/Film {i}.mp4"), 1000 + i as u32)).collect();
        demo.reel = film();
        let card = Mem::new();
        card.put("/Movies/Film 1.srt", b"1\n00:00:00,000 --> 00:10:00,000\nBeside\n".to_vec());
        let page = Films::default();
        let (works, opened, told) = (vec![], vec![], vec![]);
        let mut h = Hands {
            page,
            demo,
            card,
            works,
            busy: false,
            lamp: false,
            used: Arc::default(),
            lent: 0,
            letters,
            now: 0,
            opened,
            told,
            drawn: 0,
            most: 0,
        };
        h.wait(400);
        h
    }
    fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) {
        self.now += 16;
        let i = Input { now: self.now, dt: 16, keys, touch, ..Input::default() };
        let m = Moment { model: &self.demo, dt: 0.016, time: self.now as f64 / 1000.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut out = vec![];
        if self.page.step(&m, &i, &mut out) {
            self.drawn += 1;
            for low in [false, true] {
                let mut l = List::default();
                l.clear(Rgba::WHITE);
                match low {
                    false => self.page.top(&m, &mut l, &mut self.letters),
                    true => self.page.bottom(&m, &mut l, &mut self.letters),
                }
                self.most = self.most.max(l.cmds.len());
            }
        }
        self.obey(out);
        self.demo.pass(16);
        if self.busy {
            return;
        }
        let (used, asked) = (self.used.clone(), AtomicU32::new(0));
        let lens = || {
            asked.fetch_add(1, Relaxed);
            let free = self.lamp && used.compare_exchange(0, 1, Relaxed, Relaxed).is_ok();
            free.then(|| Box::new(Lamp { used: used.clone(), shot: None, rows: vec![] }) as Box<dyn Lens>)
        };
        let b = Bench::new(&self.card, (true, true), TODAY, self.now as u32, false).lending(&lens);
        self.works.retain(|w| !matches!(w.step(&b), Go::Over));
        self.lent += asked.into_inner();
    }
    fn obey(&mut self, out: Vec<Intent>) {
        for o in out {
            match o {
                Intent::Work(w) => self.works.push(w),
                Intent::Keep(n, bytes) => self.demo.kept = vec![(n, bytes)],
                o => {
                    if let Intent::Film(f) = &o {
                        self.told.push(f.clone());
                    }
                    if let Intent::Film(Film::Open { path, from_ms, force, .. }) = &o {
                        self.opened.push((path.clone(), *from_ms, *force));
                    }
                    self.demo.obey(&o)
                }
            }
        }
    }
    /// What the card would tell the next time about the film that was watched last
    fn kept(&self) -> Place {
        let all = self.demo.kept.iter().find(|k| k.0 == page::FILM).map(|k| Memo::read(&k.1));
        all.and_then(|m| m.0.first().copied()).unwrap_or_default()
    }
    /// What is said, and what stands on the key
    fn line(&self) -> (Option<String>, String) {
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let (w, s) = (self.page.show.as_ref().unwrap(), &self.demo.film.as_ref().unwrap().0);
        (w.line(&m, s).map(|l| l.0), w.name(s, w.chosen(s), &ENGLISH))
    }
    fn hold(&mut self, touch: Option<(f32, f32)>, keys: Keys, ms: u32) {
        (0..ms / 16).for_each(|_| self.frame(touch, keys));
    }
    fn wait(&mut self, ms: u32) {
        (0..ms / 16).for_each(|_| self.frame(None, Keys(0)));
    }
    fn tap(&mut self, p: (f32, f32)) {
        (0..4).for_each(|_| self.frame(Some(p), Keys(0)));
        self.wait(100);
    }
    fn press(&mut self, k: Keys) {
        (0..3).for_each(|_| self.frame(None, k));
        self.wait(100);
    }
    fn play(&mut self) {
        self.press(Keys::A);
        self.wait(1300);
        assert_eq!((self.page.at, self.state()), (At::Film, Reeling::Runs));
    }
    fn state(&self) -> Reeling {
        self.demo.film.as_ref().unwrap().0.state
    }
    fn ms(&self) -> u32 {
        self.demo.film.as_ref().unwrap().0.ms
    }
    fn key(&mut self, k: Key) {
        self.tap(k.place().middle());
    }
}

#[test]
fn a_film_goes_on_where_it_was_left() {
    let mut h = Hands::new(3);
    h.play();
    h.tap((160.0, 20.0));
    let at = h.ms();
    assert!((290_000..310_000).contains(&at), "{at}");
    assert_eq!(h.state(), Reeling::Runs);
    h.press(Keys::B);
    h.wait(700);
    assert!(h.page.at == At::Shelf && h.demo.film.is_none() && !h.page.back);
    // somebody opens the page again another day
    h.page = Films::default();
    h.wait(300);
    assert_eq!(h.page.shelf.chosen, Some(0));
    h.play();
    let from = h.opened.last().unwrap().1;
    assert!(from + 1500 > at && from <= at + 1000, "{from} {at}");
    // seen to its end it begins at the beginning
    h.demo.film.as_mut().unwrap().0.ms = 599_000;
    h.wait(1500);
    assert_eq!(h.state(), Reeling::Over);
    h.press(Keys::B);
    h.wait(700);
    h.play();
    assert_eq!(h.opened.last().unwrap().1, 0);
}
#[test]
fn the_lower_screen_goes_dark_and_the_first_touch_only_wakes_it() {
    let mut h = Hands::new(2);
    h.play();
    h.wait(3600);
    assert_eq!(h.page.dark, 1.0);
    // nothing is drawn by the page while the film runs in the dark
    let was = h.drawn;
    h.wait(3000);
    assert_eq!(h.drawn, was);
    h.key(Key::Play);
    assert_eq!((h.state(), h.page.dark), (Reeling::Runs, 0.0));
    h.key(Key::Play);
    assert_eq!(h.state(), Reeling::Still);
    h.wait(5000);
    assert_eq!(h.page.dark, 0.0);
    h.press(Keys::A);
    h.press(Keys::X);
    h.wait(500);
    assert_eq!(h.page.dark, 1.0);
    h.press(Keys::X);
    h.wait(200);
    assert_eq!(h.page.dark, 0.0);
}
#[test]
fn a_heavy_film_comes_out_and_says_so() {
    let mut h = Hands::new(1);
    h.demo.reel = Screen { state: Reeling::Heavy, size: (1280, 720), ..film() };
    h.press(Keys::A);
    h.wait(1500);
    assert!(h.page.at == At::Shelf && h.demo.film.is_none());
    let key = h.page.shelf.mark().unwrap();
    assert_eq!(h.page.shelf.facts(key).unwrap().as_ref().unwrap().best, Some((400, 240, "")));
    // it is played if somebody insists
    h.press(Keys::A);
    h.wait(300);
    assert!(h.page.sheet.is_some() && h.opened.len() == 1);
    h.press(Keys::A);
    h.wait(1300);
    assert!(h.opened[1].2 && h.state() == Reeling::Runs);
    h.press(Keys::B);
    h.wait(700);
    // and offered no more if that was in vain
    h.demo.reel.state = Reeling::Failed(Error::TooBig);
    for _ in 0..2 {
        h.press(Keys::A);
        h.wait(300);
        h.press(Keys::A);
        h.wait(1600);
    }
    assert_eq!(h.opened.len(), 3);
    assert_eq!(h.page.shelf.facts(key).unwrap().as_ref().unwrap().best, Some((400, 240, "")));
}
#[test]
fn a_picture_that_cannot_fit_has_no_play_anyway() {
    for new in [false, true] {
        let mut h = Hands::new(1);
        h.demo.status.new = new;
        h.demo.reel = Screen { state: Reeling::Heavy, size: (1920, 1080), too_large: true, ..film() };
        h.press(Keys::A);
        h.wait(1500);
        let key = h.page.shelf.mark().unwrap();
        assert!(h.page.shelf.facts(key).unwrap().as_ref().unwrap().vain);
        h.press(Keys::A);
        h.wait(300);
        let (actions, sheet) = h.page.sheet.as_ref().unwrap();
        assert_eq!(actions, &[Act::Force, Act::Close]);
        assert!(sheet.choices[0].off && !sheet.choices[1].off);
        h.press(Keys::A);
        h.wait(1300);
        assert!(h.page.sheet.is_none());
        assert_eq!(h.opened.len(), 1);
        h.page.memo.0 = vec![Place { mark: key, at: 12, long: 30, ..Place::default() }];
        h.press(Keys::A);
        h.wait(300);
        assert_eq!(h.page.sheet.as_ref().unwrap().0, [Act::Force, Act::Close, Act::Rewind]);
        h.press(Keys::A);
        h.wait(300);
        assert!(h.page.sheet.is_none());
        assert_eq!(h.page.memo.of(key).unwrap().at, 12);
    }
}
#[test]
fn what_cannot_be_read_comes_out() {
    let mut h = Hands::new(1);
    h.demo.reel = Screen { state: Reeling::Failed(Error::Bad("avi")), ..film() };
    h.press(Keys::A);
    h.wait(1500);
    assert!(h.page.at == At::Shelf && h.demo.film.is_none());
    let key = h.page.shelf.mark().unwrap();
    assert!(h.page.shelf.facts(key).unwrap().is_err());
}
#[test]
fn words_beside_the_film_come_first_and_can_be_moved() {
    let mut h = Hands::new(3);
    h.press(Keys::DOWN);
    h.play();
    assert_eq!(h.line(), (Some("Beside".into()), "1".into()));
    (0..4).for_each(|_| h.key(Key::Later));
    assert_eq!(h.page.show.as_ref().unwrap().place.late, 4);
    // three of them are listed, with `Off`
    h.key(Key::Words);
    h.wait(300);
    assert!(h.page.sheet.is_some());
    h.press(Keys::B);
    h.wait(300);
    assert!(h.page.sheet.is_none() && h.page.at == At::Film);
    h.key(Key::Sound);
    assert_eq!(h.demo.film.as_ref().unwrap().0.sound, 1);
    h.key(Key::Full);
    h.press(Keys::B);
    h.wait(700);
    let p = h.page.memo.0[0];
    assert_eq!((p.sound, p.full, p.late), (1, true, 4));
}
#[test]
fn the_pen_trembles() {
    let mut h = Hands::new(3);
    let mut r = Rng::new(5);
    let mut near = |p: (f32, f32)| (p.0 + r.below(5) as f32 - 2.0, p.1 + r.below(5) as f32 - 2.0);
    h.play();
    for _ in 0..10 {
        let was = h.state();
        let p = Key::Play.place().middle();
        (0..6).for_each(|_| h.frame(Some(near(p)), Keys(0)));
        h.wait(100);
        assert_ne!(h.state(), was);
    }
    h.press(Keys::B);
    h.wait(700);
    let y = h.page.shelf.y(1) + 15.0;
    (0..6).for_each(|_| h.frame(Some(near((150.0, y))), Keys(0)));
    h.wait(100);
    assert_eq!(h.page.shelf.chosen, Some(1));
}
#[test]
fn the_card_is_taken_out() {
    let mut h = Hands::new(3);
    h.play();
    h.demo.film = None;
    h.demo.films.clear();
    h.wait(1500);
    assert!(h.page.at == At::Shelf && h.page.show.is_none() && h.page.shelf.chosen.is_none());
    h.press(Keys::A);
    h.press(Keys::Y);
    assert!(h.demo.film.is_none() && h.page.sheet.is_none());
}
#[test]
fn two_thousand_films() {
    let mut h = Hands::new(2000);
    let name = "아주긴이름".repeat(40);
    h.demo.films[1000].0 = format!("/Movies/{name}.mp4");
    h.press(Keys::DOWN);
    for _ in 0..300 {
        h.press(Keys::RIGHT);
    }
    assert_eq!(h.page.shelf.chosen, Some(1501));
    h.page.shelf.choose(&h.demo, 1000);
    h.wait(600);
    h.press(Keys::UP);
    h.press(Keys::DOWN);
    h.play();
    assert!(h.page.shelf.known() <= 96 && h.most < 100, "{}", h.most);
}
#[test]
fn ten_thousand_fingers() {
    let mut h = Hands::new(9);
    let mut r = Rng::new(11);
    let keys = [Keys::A, Keys::B, Keys::X, Keys::Y, Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN];
    let states = [Reeling::Opening, Reeling::Heavy, Reeling::Failed(Error::Short), Reeling::Opening];
    for n in 0..if cfg!(debug_assertions) { 1_500 } else { 10_000 } {
        match r.below(14) {
            0..=4 => h.press(keys[r.below(8) as usize]),
            5 => h.demo.reel.state = states[r.below(4) as usize],
            6 => {
                let to = (r.below(320) as f32, r.below(240) as f32);
                let from = (r.below(320) as f32, r.below(60) as f32);
                for i in 0..6 {
                    let k = i as f32 / 5.0;
                    h.frame(Some((from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k)), Keys(0));
                }
            }
            7 if n % 5 == 0 => h.wait(3600),
            8 if n % 9 == 0 => {
                let mut out = vec![];
                h.page.leave(&mut out);
                out.iter().for_each(|o| h.demo.obey(o));
                h.page = Films::default();
            }
            9 if n % 7 == 0 => h.demo.film = None,
            10 => h.hold(Some((r.below(320) as f32, r.below(240) as f32)), Keys(0), 300 + r.below(900)),
            11 => h.hold(None, keys[r.below(8) as usize], 300 + r.below(900)),
            _ => h.tap((r.below(320) as f32, r.below(240) as f32)),
        }
        // a film is on exactly as long as its tape is in the recorder
        let settled = matches!(h.page.at, At::Shelf);
        assert!(!settled || h.demo.film.is_none(), "{n}");
        // and nothing goes on by itself that a hand has let go
        h.wait(100);
        assert!(h.page.show.as_ref().is_none_or(|w| w.wind.is_none() && w.line.is_none()), "{n}");
        assert!(h.page.memo.0.iter().all(|p| p.at <= p.long && p.long > 0));
    }
    assert!(h.opened.len() > 20 && h.most <= 60, "{} {}", h.opened.len(), h.most);
}
#[test]
fn what_is_kept_can_be_anything() {
    let mut r = Rng::new(3);
    let all: Vec<Place> = (0..90)
        .map(|i| Place { mark: i, at: 5, long: 9, sound: 3, words: 4, late: -7, full: i % 2 == 0, deep: (i % 6) as u8 })
        .collect();
    let m = Memo(all);
    assert!(m.bytes().len() <= 1024 && Memo::read(&m.bytes()) == m);
    for n in 0..2000 {
        let bytes: Vec<u8> = (0..n % 1100).map(|i| if i == 0 { 1 } else { r.below(256) as u8 }).collect();
        assert!(Memo::read(&bytes).0.iter().all(|p| p.at <= p.long && (-120..=120).contains(&p.late)));
    }
}

/// HOME, the lid, another page, another film, a card that is pulled out: the place was a minute old at worst, or lost.
#[test]
fn the_place_is_written_down_however_it_ends() {
    let ends: [fn(&mut Hands); 5] = [
        |h| {
            let mut out = vec![];
            h.page.hand_in(&mut out);
            h.obey(out);
        },
        |h| {
            let mut out = vec![];
            h.page.leave(&mut out);
            h.obey(out);
        },
        |h| h.demo.film = None,
        |h| h.demo.film.as_mut().unwrap().0.state = Reeling::Failed(Error::Io(1)),
        |h| h.press(Keys::B),
    ];
    for (n, end) in ends.into_iter().enumerate() {
        let mut h = Hands::new(2);
        h.play();
        h.press(Keys::RIGHT);
        h.wait(20_000);
        let at = h.ms();
        end(&mut h);
        h.wait(100);
        let p = h.kept();
        assert!(at > 29_000 && (p.at as u32 * 1000).abs_diff(at) <= 1_000 && p.long == 600, "{n}: {at} {p:?}");
    }
    // settings: a moment after the last of them, once
    let mut h = Hands::new(2);
    h.play();
    h.key(Key::Full);
    h.key(Key::Later);
    assert!(h.kept() == Place::default());
    h.wait(2_100);
    assert_eq!((h.kept().full, h.kept().late), (true, 1));
    // and what was done while it stood still
    h.key(Key::Play);
    h.key(Key::On);
    let at = h.ms();
    h.press(Keys::B);
    assert_eq!(h.kept().at as u32, at / 1000);
}
#[test]
fn slow_fingers() {
    let mut h = Hands::new(3);
    h.play();
    // pressed for a second it does what it says, once
    h.hold(Some(Key::Play.place().middle()), Keys(0), 1000);
    h.wait(100);
    assert_eq!(h.state(), Reeling::Still);
    h.hold(Some(Key::Full.place().middle()), Keys(0), 1000);
    h.wait(100);
    assert!(h.page.show.as_ref().unwrap().place.full);
    // the time of the words goes on as long as the key is held
    h.hold(Some(Key::Later.place().middle()), Keys(0), 1480);
    h.wait(100);
    assert_eq!(h.page.show.as_ref().unwrap().place.late, 7);
    // and the tape runs, faster and faster, to where it is let go
    h.key(Key::Play);
    for (touch, keys) in
        [(Some(Key::On.place().middle()), Keys(0)), (Some((300.0, 30.0)), Keys(0)), (None, Keys::RIGHT)]
    {
        h.demo.film.as_mut().unwrap().0.ms = 1000;
        h.told.clear();
        h.hold(touch, keys, 3000);
        let far = h.ms();
        assert!((60_000..400_000).contains(&far), "{far}");
        assert!(h.told.iter().all(|f| matches!(f, Film::Look(_) | Film::Seek(11_000..12_000))), "{:?}", h.told);
        h.wait(1_100);
        assert!(h.state() == Reeling::Runs && (900..2_100).contains(&(h.ms() - far)), "{} {far}", h.ms());
    }
    // back at the beginning it stays there
    h.hold(None, Keys::LEFT, 6000);
    assert_eq!(h.ms(), 0);
    h.wait(100);
    h.press(Keys::B);
    h.wait(700);
    // on a tape: what can be done with it
    let y = h.page.shelf.y(2) + 15.0;
    h.hold(Some((150.0, y)), Keys(0), 700);
    h.wait(300);
    assert!(h.page.shelf.chosen == Some(2) && h.page.sheet.is_some() && h.opened.len() == 1);
}
#[test]
fn with_buttons_only() {
    let mut h = Hands::new(3);
    h.press(Keys::DOWN);
    h.play();
    h.wait(1_000);
    h.press(Keys::Y);
    h.wait(300);
    let value = |h: &Hands, n: usize| h.page.sheet.as_ref().unwrap().1.choices[n].value.clone();
    assert_eq!(["1", "0.0", "0.0", "KO", "전체"].map(String::from), [1, 2, 3, 4, 5].map(|n| value(&h, n)));
    // words: the two inside, none, the ones beside it again
    h.press(Keys::DOWN);
    for name in ["EN", "FR", "끔", "1"] {
        h.press(Keys::A);
        h.wait(300);
        assert_eq!(value(&h, 1), name);
    }
    h.press(Keys::DOWN);
    h.press(Keys::DOWN);
    (0..3).for_each(|_| h.press(Keys::A));
    assert_eq!(value(&h, 3), "+1.5");
    h.press(Keys::DOWN);
    h.press(Keys::A);
    h.press(Keys::DOWN);
    h.press(Keys::A);
    let p = h.page.show.as_ref().unwrap().place;
    assert_eq!((p.words, p.late, p.sound, p.full), (2, 3, 1, true));
    h.press(Keys::B);
    h.wait(300);
    assert!(h.page.sheet.is_none() && h.state() == Reeling::Runs);
}
/// While a tape comes out the hand goes on, and nothing of it is lost.
#[test]
fn nobody_waits_for_the_recorder() {
    let mut h = Hands::new(3);
    h.play();
    h.press(Keys::B);
    h.press(Keys::A);
    h.wait(1300);
    assert!(h.opened.len() == 2 && h.state() == Reeling::Runs);
    h.press(Keys::B);
    h.press(Keys::DOWN);
    h.press(Keys::A);
    h.wait(1300);
    assert!(h.opened[2].0 == "/Movies/Film 1.mp4" && h.state() == Reeling::Runs);
    // taken out before it was in
    h.press(Keys::B);
    h.press(Keys::A);
    h.press(Keys::B);
    h.press(Keys::B);
    assert!(h.page.back && h.demo.film.is_none());
}
#[test]
fn time_to_read_why_a_film_took_too_long() {
    let mut h = Hands::new(1);
    let key = h.page.shelf.mark().unwrap();
    h.page.shelf.learn(key, Facts { ms: 1000, size: (320, 240), half: false, best: None, vain: false });
    h.wait(8_100);
    h.page.shelf.fails(key, Error::TooHeavy);
    h.wait(4_000);
    assert_eq!(h.page.shelf.facts(key), Some(&Err(Error::TooHeavy)));
    h.wait(2_000);
    assert_eq!(h.page.shelf.facts(key), Some(&Err(Error::Missing)));
}
#[test]
fn a_card_that_does_not_answer_is_asked_again() {
    let mut h = Hands::new(2);
    let key = h.page.shelf.mark().unwrap();
    assert_eq!(h.page.shelf.facts(key), Some(&Err(Error::Missing)));
    h.card.put("/Movies/Film 0.mp4", b"nothing that is a film".to_vec());
    h.wait(4_000);
    assert_eq!(h.page.shelf.facts(key), Some(&Err(Error::Missing)), "not all the time");
    h.wait(6_000);
    assert!(h.page.shelf.facts(key).unwrap().as_ref().is_err_and(shelf::broken));
}
#[test]
fn it_stays_light_only_while_the_film_runs() {
    let mut h = Hands::new(2);
    assert!(h.page.may_dim());
    h.press(Keys::A);
    assert!(!h.page.may_dim());
    h.wait(1300);
    assert!(!h.page.may_dim());
    h.press(Keys::A);
    assert!(h.page.may_dim());
}
#[test]
fn the_pile_grows_under_the_pen() {
    let mut h = Hands::new(30);
    (0..12).for_each(|_| h.press(Keys::DOWN));
    h.wait(600);
    let (chosen, y) = (h.page.shelf.mark(), h.page.shelf.y(12));
    let other = memo::mark("/Movies/Film 11.mp4", 1011);
    let p = (150.0, y - 18.0);
    // the library finds others while the pen is on the one above
    (0..4).for_each(|_| h.frame(Some(p), Keys(0)));
    for n in 0..5 {
        h.demo.films.insert(n, (format!("/A/{n}.mp4"), 5));
        h.frame(Some(p), Keys(0));
        assert_eq!((h.page.shelf.mark(), h.page.shelf.y(13 + n)), (chosen, y));
    }
    h.wait(100);
    assert_eq!(h.page.shelf.mark(), Some(other));
    // the chosen one is deleted: the hand stays there
    let at = h.page.shelf.chosen.unwrap();
    h.demo.films.remove(at);
    h.wait(100);
    assert_eq!(h.page.shelf.chosen, Some(at));
    assert_ne!(h.page.shelf.mark(), Some(other));
}
#[test]
fn the_last_point_on_the_tape_is_the_jump_even_between_previews() {
    let mut h = Hands::new(1);
    h.demo.reel.len_ms = 10_600;
    h.play();
    h.press(Keys::A);
    for x in [55., 105., 159., 264., 178., 202., 75., 256., 54., 266., 160.] {
        h.told.clear();
        h.hold(Some((120., 24.)), Keys(0), 80);
        h.hold(Some((x, 24.)), Keys(0), 80);
        h.wait(100);
        let seeks: Vec<_> = h.told.iter().filter_map(|f| if let Film::Seek(n) = f { Some(*n) } else { None }).collect();
        assert_eq!(seeks.len(), 1);
        assert!(seeks[0].abs_diff((x as u32 - 54) * 50) <= 1, "{x}: {seeks:?}");
        assert_eq!(h.state(), Reeling::Still);
    }
}
#[test]
fn a_trembling_pen_finds_one_place() {
    let mut h = Hands::new(2);
    h.play();
    h.told.clear();
    let mut r = Rng::new(9);
    let mut near = |x: f32| Some((x + r.below(3) as f32 - 1.0, 24.0 + r.below(3) as f32 - 1.0));
    for _ in 0..60 {
        h.frame(near(160.0), Keys(0));
    }
    h.wait(100);
    let looks = h.told.iter().filter(|f| matches!(f, Film::Look(_))).count();
    assert!(looks == 1 && h.state() == Reeling::Runs && h.ms().abs_diff(300_000) < 6_000, "{looks} {}", h.ms());
    // pushed along it follows, and the ends can be reached
    for (to, ms) in [(290.0, 600_000), (30.0, 0)] {
        for i in 0..40 {
            let x = 160.0 + (to - 160.0) * i as f32 / 39.0;
            h.frame(near(x), Keys(0));
        }
        assert_eq!(h.ms(), ms);
        h.wait(100);
    }
}
#[test]
fn words_that_can_be_read() {
    let mut h = Hands::new(3);
    h.demo.reel.words = vec!["eng".into(), "kor".into()];
    h.play();
    assert_eq!((h.line().1, h.page.show.as_ref().unwrap().told), ("KO".into(), 2));
    h.press(Keys::B);
    h.wait(700);
    // the card is busy: the film does not wait for long, and the words come when they come
    h.busy = true;
    h.press(Keys::DOWN);
    h.press(Keys::A);
    h.wait(1_300);
    assert_eq!(h.state(), Reeling::Still);
    h.wait(1_600);
    assert_eq!((h.state(), h.line()), (Reeling::Runs, (None, "Off".into())));
    h.busy = false;
    h.wait(100);
    assert_eq!(h.line(), (Some("Beside".into()), "1".into()));
}

/// Both pictures of a film for two eyes: each reaches one eye alone, and nothing of the other's is in it.
#[test]
fn a_film_with_depth() {
    use ft_draw::{Cmd, Tex, Vtx};
    let mut h = Hands::new(3);
    h.demo.reel = Screen { size: (800, 240), tex: (1024, 256), pair: Pair::Side, ..film() };
    h.play();
    // where the quads of the film lie for an eye, and from where to where they show it
    let quads = |h: &mut Hands, depth: f32| {
        let m = Moment { model: &h.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth };
        let mut l = List::default();
        l.clear(Rgba::WHITE);
        h.page.top(&m, &mut l, &mut h.letters);
        let mut all = vec![];
        for c in &l.cmds {
            let &Cmd::Tris { tex: Tex::FILM, first, count, .. } = c else { continue };
            for v in l.verts[first as usize..(first + count) as usize].chunks(6) {
                let far = |f: fn(&Vtx) -> i16| {
                    let all = v.iter().map(|v| f(v) as f32 / 16.0);
                    all.fold((f32::MAX, f32::MIN), |a, x| (a.0.min(x), a.1.max(x)))
                };
                all.push((far(|v| v.x), v[0].z as f32 / 16.0, far(|v| v.u)));
            }
        }
        all
    };
    for depth in [0.2, 0.55, 1.0] {
        let all = quads(&mut h, depth);
        for (eye, half) in [(-1.0, (0.0, 400.0)), (1.0, (400.0, 800.0))] {
            // what lies behind the glass the left eye sees further to the left, the right one further to the right
            let at = |q: &((f32, f32), f32, (f32, f32))| q.0 .0 + eye * q.1 * depth / 2.0;
            let seen: Vec<_> = all.iter().filter(|q| at(q).abs() < 399.0).collect();
            assert_eq!(seen.len(), 1);
            assert!(at(seen[0]).abs() < 0.1 && seen[0].2 .0 > half.0 && seen[0].2 .1 < half.1, "{seen:?}");
        }
    }
    let flat = quads(&mut h, 0.0);
    assert!(flat.len() == 1 && flat[0].0 == (0.0, 400.0) && flat[0].1 == 0.0 && flat[0].2 .1 < 400.0);
    // somebody knows better than the name of the file
    h.key(Key::Deep);
    h.wait(400);
    let sheet = &h.page.sheet.as_ref().unwrap().1;
    assert!(sheet.choices.len() == 5 && sheet.choices[1].on);
    // the first press shows where the hand is
    h.press(Keys::DOWN);
    h.press(Keys::DOWN);
    h.press(Keys::A);
    h.wait(3000);
    assert_eq!((h.kept().deep, quads(&mut h, 1.0)[0].2 .0 > 400.0), (3, true));
    h.press(Keys::B);
    h.wait(1000);
    h.play();
    assert_eq!(h.page.show.as_ref().unwrap().place.deep, 3);
}
#[test]
fn the_shape_of_films_for_two_eyes() {
    let of = |w: u16, h: u16, pair| {
        let (to, from) = above::place(&Screen { size: (w, h), ..film() }, pair, true, false);
        ((to.w, to.h), (from.x, from.y, from.w, from.h))
    };
    // two whole pictures beside each other, two that were pressed together, and the same above each other
    assert_eq!(of(800, 240, Pair::Side), ((400.0, 240.0), (400.0, 0.0, 400.0, 240.0)));
    assert_eq!(of(400, 240, Pair::Side), ((400.0, 240.0), (200.0, 0.0, 200.0, 240.0)));
    assert_eq!(of(400, 240, Pair::SideCrossed), ((400.0, 240.0), (0.0, 0.0, 200.0, 240.0)));
    assert_eq!(of(400, 480, Pair::Stack), ((400.0, 240.0), (0.0, 240.0, 400.0, 240.0)));
    assert_eq!(of(400, 240, Pair::Stack), ((400.0, 240.0), (0.0, 120.0, 400.0, 120.0)));
    assert_eq!(of(400, 240, Pair::StackCrossed), ((400.0, 240.0), (0.0, 0.0, 400.0, 120.0)));
    // the console's own: the other eye has a whole picture below, as soon as it is there
    let own = |other, pair, right| {
        let s = Screen { size: (480, 240), shape: (5, 6), other: Some(other), ..film() };
        let (to, from) = above::place(&s, pair, right, false);
        (to.w, from.y, from.h)
    };
    assert_eq!(own(true, Pair::Side, true), (400.0, 240.0, 240.0));
    assert_eq!(own(true, Pair::Side, false), (400.0, 0.0, 240.0));
    assert_eq!(own(true, Pair::SideCrossed, true), (400.0, 0.0, 240.0));
    assert_eq!(own(false, Pair::Side, true), (400.0, 0.0, 240.0));
}
/// Without depth nobody sees the pictures of the right eye, so the player need not work them out.
#[test]
fn a_stream_for_each_eye_seen_flat() {
    let mut h = Hands::new(1);
    h.demo.reel = Screen { other: Some(true), pair: Pair::Side, ..film() };
    h.play();
    let told = |h: &Hands| h.told.iter().filter(|f| matches!(f, Film::Flat(_))).cloned().collect::<Vec<_>>();
    assert_eq!(told(&h), []);
    h.key(Key::Deep);
    h.wait(400);
    h.press(Keys::UP);
    h.press(Keys::UP);
    h.press(Keys::A);
    h.wait(400);
    assert_eq!(told(&h), [Film::Flat(true)]);
}
#[test]
fn the_label_has_room_for_what_would_do() {
    let h = Hands::new(1);
    let line = |size, best, w| above::heavier(&h.letters, 268.0, size, best, w);
    for what in ft_video::can::changes() {
        for (size, best) in [((1920, 1080), (854, 480, what)), ((800, 240), (800, 240, what))] {
            for w in [&ENGLISH, &KOREAN] {
                let s = line(size, best, w);
                assert!(h.letters.width(Font::Body, &s) <= 268 && s.contains(what), "{s}");
            }
        }
    }
    assert_eq!(line((800, 240), (800, 240, "MPEG-4"), &ENGLISH), "800×240 · needs MPEG-4");
    assert_eq!(line((854, 480), (854, 480, "30 fps"), &KOREAN), "854×480 · 30 fps로 바꾸면 됨");
    assert_eq!(line((1920, 1080), (854, 480, "MPEG-4 30 fps"), &ENGLISH), "up to 854×480 MPEG-4 30 fps");
}

/// The print on the tape: from a place with something to see, another one for another tape or another place, and none of it in
/// the way of a film.
#[test]
fn a_print_lies_on_the_tape() {
    let mut h = Hands::new(3);
    h.lamp = true;
    for i in 0..3 {
        h.card.put(&format!("/Movies/Film {i}.mp4"), made::avi(600, 320));
    }
    h.page = Films::default();
    h.wait(1_500);
    let lies = |h: &Hands| h.page.prints.seen();
    // 60 seconds are black, 150 are not
    let (_, size, worth) = lies(&h).unwrap();
    assert!(size == (112.0, 84.0) && worth > 50, "{size:?} {worth}");
    assert_eq!((h.used.load(Relaxed), h.lent), (0, 1), "the decoder is free again");
    let mut up = vec![];
    h.page.uploads(&mut up);
    assert_eq!(up.len(), 2);
    // quick hands: only where they rest a film is looked into
    let first = lies(&h).unwrap().0;
    h.press(Keys::DOWN);
    h.press(Keys::DOWN);
    h.wait(1_000);
    assert!(h.lent == 2 && lies(&h).unwrap().0 != first);
    // back to the first: it is still known
    h.press(Keys::UP);
    h.press(Keys::UP);
    h.wait(500);
    assert_eq!((h.lent, lies(&h).unwrap().0), (2, first));
    // the film has the decoder for itself, and afterwards the print is from where it was left
    h.press(Keys::DOWN);
    h.wait(280);
    h.press(Keys::A);
    assert!(matches!(h.page.at, At::In(_)));
    h.wait(1_300);
    assert_eq!((h.used.load(Relaxed), lies(&h)), (0, None));
    h.wait(3_000);
    h.press(Keys::B);
    h.wait(2_500);
    let now = lies(&h).unwrap().0;
    assert_eq!(now.1, h.kept().at);
    assert!(now.1 > 0);
    h.page.leave(&mut vec![]);
    up.clear();
    h.page.uploads(&mut up);
    assert!(matches!(up.last().unwrap().what, ft_draw::Fill::Drop));
}
/// No decoder, or a file that is none any more: the tape lies there without a print, and nobody asks for ever.
#[test]
fn no_print() {
    let mut h = Hands::new(1);
    h.card.put("/Movies/Film 0.mp4", made::avi(600, 320));
    h.page = Films::default();
    h.wait(12_000);
    assert_eq!((h.page.prints.seen(), h.works.len(), h.lent), (None, 0, 25));
    h.lamp = true;
    h.page = Films::default();
    h.wait(100);
    h.card.remove("/Movies/Film 0.mp4").unwrap();
    h.wait(1_500);
    assert!(h.page.prints.seen().is_none() && h.works.is_empty());
    assert_eq!(h.used.load(Relaxed), 0);
}
#[test]
fn another_tape_requires_the_same_directory_stem_and_a_fresh_choice() {
    for failure in [Reeling::Heavy, Reeling::Failed(Error::Unsupported("codec"))] {
        let mut h = Hands::new(0);
        h.demo.films =
            ["/Movies/A.b.mkv", "/Movies/A b.mp4", "/Else/A.b.mp4", "/Movies/A.b.extra.mp4", "/Movies/A.b.DPG"]
                .into_iter()
                .enumerate()
                .map(|(n, p)| (p.into(), 500 + n as u32))
                .collect();
        h.wait(400);
        let first = memo::mark("/Movies/A.b.mkv", 500);
        let copy = memo::mark("/Movies/A.b.DPG", 504);
        h.page.shelf.learn(first, Facts::default());
        h.page.shelf.learn(copy, Facts::default());
        h.demo.reel = Screen { state: failure, size: (1920, 1080), ..film() };
        h.press(Keys::A);
        h.wait(1200);
        let (_, sheet) = h.page.sheet.as_ref().unwrap();
        assert_eq!(sheet.choices[0].value, "DPG");
        assert_eq!(h.opened.len(), 1);
        h.demo.films[4].0 = "/Movies/B.DPG".into();
        h.press(Keys::A);
        h.wait(400);
        assert_eq!(h.opened.len(), 1);
        h.demo.films[4].0 = "/Movies/A.b.DPG".into();
        h.demo.reel = film();
        h.press(Keys::A);
        h.wait(400);
        h.press(Keys::A);
        h.wait(1500);
        assert_eq!(h.opened[1], ("/Movies/A.b.DPG".into(), 0, false));
        assert_eq!(h.page.shelf.mark(), Some(copy));
    }
}

#[test]
fn the_offer_ignores_other_directories_and_unplayable_copies() {
    let mut h = Hands::new(0);
    h.demo.films =
        ["/Movies/A.mkv", "/Movies/A.mp4", "/Movies/A.DPG", "/Movies/A.2.mp4", "/Else/A.avi", "/Movies/B.mp4"]
            .into_iter()
            .enumerate()
            .map(|(i, p)| (p.into(), i as u32 + 50))
            .collect();
    h.wait(400);
    let key = memo::mark("/Movies/A.mkv", 50);
    let copy = memo::mark("/Movies/A.mp4", 51);
    h.page.shelf.learn(key, Facts { best: Some((400, 240, "")), vain: true, ..Facts::default() });
    h.page.shelf.learn(copy, Facts::default());
    h.page.shelf.fails(memo::mark("/Movies/A.DPG", 52), Error::TooBig);
    for n in 3..6 {
        let (p, bytes) = &h.demo.films[n];
        h.page.shelf.learn(memo::mark(p, *bytes), Facts::default());
    }
    h.press(Keys::A);
    h.wait(400);
    assert_eq!(h.page.sheet.as_ref().unwrap().1.choices[0].value, "MP4");
    assert!(h.opened.is_empty());
    h.press(Keys::B);
    h.wait(500);
    h.page.shelf.fails(copy, Error::Short);
    h.press(Keys::A);
    h.wait(400);
    assert!(h.page.sheet.as_ref().unwrap().1.choices.iter().all(|c| c.value.is_empty()));
    assert!(h.opened.is_empty());
}
