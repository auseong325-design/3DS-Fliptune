// SPDX-License-Identifier: MIT
//! Days in fast time, everything that can change under a saver, and the sky against places reckoned by others.
use super::{sky::*, *};
use crate::{art, demo::Demo, skin, toy::drawer, Model, Setting};
use ft_draw::{Font, Group, Tex};
use ft_soft::{Chip, Image, Level, Pic};
use std::{path::Path, vec::Vec};

struct Desk {
    chip: Chip,
    letters: Type,
    list: List,
    demo: Demo,
    dress: Dress,
    time: f64,
    out: Vec<Intent>,
}
impl Desk {
    fn new() -> Desk {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut chip = Chip::new();
        let theme = skin::theme(skin::SHOP);
        for g in [art::SAVERS, drawer::GROUP, theme.group()] {
            let file = assets.join(art::GROUPS[g as usize]).with_extension("ftg");
            chip.load(g, &Group::parse(std::fs::read(file).unwrap()).unwrap());
        }
        let points = vec![[200, 80, 60, 255]; 4];
        for t in [Tex::COVER, Tex::COVER_OLD] {
            chip.set(t, Pic { levels: vec![Level { w: 2, h: 2, points: points.clone() }], ..Pic::default() });
        }
        let mut letters = Type::new();
        let fonts = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
        for (f, name) in fonts.into_iter().zip(["small", "body", "bold", "title", "pen"]) {
            letters.add(f, std::fs::read(assets.join(format!("fonts/{name}.ftf"))).unwrap()).unwrap();
        }
        let mut demo = Demo::new();
        (demo.cover, demo.status.sleep) = (true, Some(30));
        Desk { chip, letters, list: List::default(), demo, dress: *theme.dress(), time: 0.0, out: vec![] }
    }
    /// So much time goes by for the console and for everything in it.
    fn pass(&mut self, s: &mut Saver, ms: u32) -> bool {
        self.time += ms as f64 / 1000.0;
        // the tests set the clock
        let date = self.demo.status.date;
        self.demo.pass(ms);
        self.demo.status.date = date;
        let dt = (ms as f32 / 1000.0).min(0.1);
        let m = Moment { model: &self.demo, dt, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        s.step(&m, ms, &mut self.out)
    }
    fn clock(&mut self, seconds: i64) {
        self.demo.status.date = Date::from_seconds(self.demo.status.date.seconds() + seconds);
    }
    /// The clock stands for more than a second: whatever moved has come to rest.
    fn settle(&mut self, s: &mut Saver) {
        (0..90).for_each(|_| {
            self.pass(s, 16);
        });
    }
    fn draw(&mut self, s: &mut Saver) {
        let m = Moment { model: &self.demo, dt: 0.0, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        self.list.clear(Rgba::BLACK);
        s.draw(&m, &self.dress, self.demo.words(), &mut self.list, &mut self.letters);
        for u in self.letters.uploads() {
            self.chip.upload(&u);
        }
        let missing = self.chip.missing(&self.list);
        assert!(missing.is_empty(), "{missing:?}");
    }
    fn shot(&mut self, s: &mut Saver) -> Image {
        self.draw(s);
        self.chip.draw(&self.list, 400, 240, 0.0)
    }
    /// Within what the picture chip has time for
    fn check(&mut self, s: &mut Saver, what: &str) {
        self.draw(s);
        let n = self.chip.count(&self.list);
        assert!(n.points <= 3 * 96_000 && n.orders <= 60 && n.triangles <= 2500, "{:?} {what}: {n:?}", s.kind);
    }
    fn fresh(&mut self, kind: Kind) -> Saver {
        let mut s = Saver::shown(kind);
        self.settle(&mut s);
        s
    }
}
fn date(year: u16, month: u8, day: u8, hour: u8, min: u8) -> Date {
    Date { year, month, day, hour, min, sec: 0 }
}

/// A saver that has lived through something looks like one that has just been put up: nothing old stays on it.
fn like_new(d: &mut Desk, s: &mut Saver, what: &str) {
    d.settle(s);
    let mut other = d.fresh(s.kind);
    let (a, b) = (d.shot(s), d.shot(&mut other));
    let far = a.rgb.iter().zip(&b.rgb).filter(|(a, b)| a.abs_diff(**b) > 8).count();
    assert!(far < 60, "{:?} after {what}: {far} differ", s.kind);
}
#[test]
fn whatever_happens_the_picture_is_the_right_one() {
    let mut d = Desk::new();
    // the record and the reels stand still while the song does
    d.demo.state = Playing::Paused;
    for kind in Kind::ALL {
        // this one shows how far its disc has turned
        let turns = kind == Kind::Record;
        d.demo.status.date = date(2026, 12, 31, 22, 40);
        let mut s = d.fresh(kind);
        let mut event = |d: &mut Desk, what: &str, f: &mut dyn FnMut(&mut Desk)| {
            f(d);
            d.pass(&mut s, 16);
            d.check(&mut s, what);
            if !turns {
                like_new(d, &mut s, what);
            }
        };
        event(&mut d, "midnight of a new year", &mut |d| d.clock(80 * 60));
        event(&mut d, "a clock set back", &mut |d| d.clock(-30 * 86_400 - 4000));
        event(&mut d, "a clock set forward", &mut |d| d.demo.status.date = date(2099, 12, 31, 23, 59));
        event(&mut d, "a clock that never ran", &mut |d| d.demo.status.date = date(2000, 1, 1, 0, 0));
        event(&mut d, "another song", &mut |d| (d.demo.at, d.demo.ms) = (d.demo.at + 1, 90_000));
        event(&mut d, "no cover", &mut |d| d.demo.cover = false);
        event(&mut d, "a jump in the song", &mut |d| d.demo.ms = 3_000);
        event(&mut d, "another language", &mut |d| d.demo.settings[Setting::Language as usize] = 2);
        event(&mut d, "large letters", &mut |d| d.demo.settings[Setting::Letters as usize] = 1);
        event(&mut d, "the longest names", &mut |d| {
            let song = d.demo.queue[d.demo.at].song as usize;
            d.demo.songs[song].name = "긴 이름 ".repeat(40);
            d.demo.songs[song].artist = "Long Name ".repeat(40);
        });
        event(&mut d, "nothing to play", &mut |d| {
            let (date, stamp) = (d.demo.status.date, d.demo.stamp);
            d.demo = Demo::empty();
            (d.demo.status.date, d.demo.stamp) = (date, stamp + 1);
        });
        d.demo = Demo::new();
        (d.demo.cover, d.demo.status.sleep, d.demo.state) = (true, Some(30), Playing::Paused);
    }
}
/// The names of the song before go, then those of the new one come. Never do both lie on top of each other, or two pictures.
#[test]
fn one_song_gives_way_to_the_next() {
    let mut d = Desk::new();
    d.demo.status.date = date(2026, 12, 24, 21, 14);
    let count = |d: &Desk, from: Tex, to: Tex| -> u32 {
        let of = |c: &ft_draw::Cmd| match *c {
            ft_draw::Cmd::Tris { tex, count, .. } if (from..=to).contains(&tex) => count / 3,
            _ => 0,
        };
        d.list.cmds.iter().map(of).sum()
    };
    for kind in Kind::ALL {
        d.demo.state = Playing::Paused;
        let mut s = d.fresh(kind);
        let letters = |d: &mut Desk, s: &mut Saver| {
            d.draw(s);
            count(d, Tex::letters(0), Tex::letters(7))
        };
        let before = letters(&mut d, &mut s);
        let (album, mut seen, mut last, mut both) = (d.demo.now().album, vec![], 0, 0);
        while d.demo.now().album == album {
            d.demo.at += 1;
        }
        for frame in 0..40 {
            if d.pass(&mut s, 16) {
                seen.push(letters(&mut d, &mut s));
                both += (count(&d, Tex::COVER_OLD, Tex::COVER_OLD) > 0) as u32;
                last = frame;
            }
        }
        // it takes a third of a second, and then all of it rests
        assert!((15..30).contains(&last) && !s.changes(), "{kind:?}: {last}");
        let after = letters(&mut d, &mut s);
        assert!(seen.iter().all(|&n| n <= before.max(after)), "{kind:?}: {before} {after} {seen:?}");
        assert_eq!(both > 5, matches!(kind, Kind::Song | Kind::Record), "{kind:?}: the old cover");
        assert_eq!(count(&d, Tex::COVER_OLD, Tex::COVER_OLD), 0);
        d.demo.at = 0;
    }
}
/// The cover of the next song is read a little too late: the old one stays until then, and nothing flickers.
#[test]
fn a_late_cover_takes_the_place_of_the_old_one() {
    let mut d = Desk::new();
    d.demo.state = Playing::Paused;
    for (frames, comes) in [(1, true), (5, true), (30, true), (200, false)] {
        d.demo.at = 0;
        d.demo.cover = true;
        let mut s = d.fresh(Kind::Song);
        let album = d.demo.now().album;
        while d.demo.now().album == album {
            d.demo.at += 1;
        }
        d.demo.cover = false;
        for frame in 0..frames {
            d.pass(&mut s, 16);
            assert!(s.face.to == Some(Tex::COVER) || frame > 48, "frame {frame}");
        }
        assert_eq!((s.face.to, s.face.from), if comes { (Some(Tex::COVER), None) } else { (None, Some(Tex::COVER)) });
        d.demo.cover = true;
        // the picture on the chip is another one from now on: no old list may show it
        assert!(d.pass(&mut s, 16));
        assert_eq!((s.face.to, s.face.from), (Some(Tex::COVER), comes.then_some(Tex::COVER_OLD)));
        assert!(s.face.seen < 0.1);
        d.settle(&mut s);
        assert_eq!(s.face.seen, 1.0);
    }
}
/// Before the next song sounds the player loads it: no key springs up and no lamp goes out for that moment.
#[test]
fn nothing_twitches_between_two_songs() {
    let mut d = Desk::new();
    d.demo.status.date = date(2026, 12, 24, 21, 14);
    for kind in [Kind::Cassette, Kind::Night] {
        let mut shot = |state| {
            d.demo.state = state;
            let mut s = d.fresh(kind);
            d.shot(&mut s).rgb
        };
        let [plays, loads, rests] = [Playing::Yes, Playing::Loading, Playing::Paused].map(&mut shot);
        // the keys at the right, the houses below
        let far = |other: &[u8]| {
            let place = |i: usize| (i / 3 % 400, i / 1200);
            let here =
                |i: usize| if kind == Kind::Cassette { place(i).0 > 350 && place(i).1 < 60 } else { place(i).1 > 180 };
            (0..plays.len()).filter(|&i| here(i) && plays[i].abs_diff(other[i]) > 8).count()
        };
        assert!(far(&loads) == 0 && far(&rests) > 10, "{kind:?}: {} {}", far(&loads), far(&rests));
    }
}
#[test]
fn a_whole_day_minute_by_minute() {
    let mut d = Desk::new();
    let mut savers: Vec<Saver> = Kind::ALL.map(Saver::shown).into();
    d.demo.status.date = date(2028, 2, 28, 12, 0);
    for minute in 0..36 * 60 {
        d.clock(60);
        d.demo.status.sleep = (minute % 100 > 9).then_some(100 - minute as u16 % 100);
        for s in &mut savers {
            assert!(d.pass(s, 100), "{:?} at {:?}", s.kind, d.demo.status.date);
            if minute % 31 == 0 {
                d.check(s, "in the day");
            }
        }
    }
    assert_eq!(d.demo.status.date, date(2028, 3, 1, 0, 0));
}
#[test]
fn nothing_changed_nothing_drawn() {
    let mut d = Desk::new();
    d.demo.status.date = date(2026, 12, 24, 21, 14);
    // pictures in a minute of frames: with music, paused
    let most = |k: Kind| match k {
        Kind::Clock => [30, 30],
        Kind::Song => [62, 2],
        Kind::Analog => [61, 61],
        Kind::Record | Kind::Cassette => [1900, 25],
        Kind::Night => [45, 45],
        // the drop, its ring, and the next one
        Kind::Water => [1300, 1300],
    };
    for kind in Kind::ALL {
        for (i, state) in [Playing::Yes, Playing::Paused].into_iter().enumerate() {
            // Exercise both water modes under the same draw and wake budgets.
            if kind == Kind::Water {
                d.demo.status.sleep = (i == 0).then_some(37);
            }
            (d.demo.state, d.demo.ms) = (state, 10_000);
            let mut s = d.fresh(kind);
            let (mut drawn, mut ms) = (0, 0);
            for frame in 0..60 * 60 {
                let part = if frame % 3 == 0 { 16 } else { 17 };
                if ms / 1000 != (ms + part) / 1000 {
                    d.clock(1);
                }
                ms += part;
                let rest = s.rest();
                let new = d.pass(&mut s, part);
                drawn += new as u32;
                // nothing is late because the console was told to rest
                assert!(!new || rest < 60, "{kind:?} changed while it rested for {rest} ms");
            }
            assert!(drawn <= most(kind)[i], "{kind:?}: {drawn} pictures in a minute, {state:?}");
        }
    }
}
/// What moved is drawn once more where it comes to rest, or the last picture would be a step behind for minutes.
#[test]
fn the_last_picture_is_the_place_of_rest() {
    let mut d = Desk::new();
    d.demo.status.date = date(2026, 12, 24, 21, 14);
    for kind in Kind::ALL {
        let mut s = d.fresh(kind);
        for (state, ms) in
            [(Playing::Paused, 30_000), (Playing::Paused, 151_000), (Playing::Yes, 90_000), (Playing::Paused, 91_000)]
        {
            (d.demo.state, d.demo.ms) = (state, ms);
            let mut last = None;
            for n in 0..300 {
                if d.pass(&mut s, 16 + (n % 3 > 0) as u32) {
                    d.draw(&mut s);
                    last = Some(d.list.verts.clone());
                }
            }
            if let (Some(last), Playing::Paused) = (last, state) {
                d.draw(&mut s);
                assert!(last == d.list.verts, "{kind:?} {ms}");
            }
        }
        d.demo.state = Playing::Yes;
    }
}
#[test]
fn savers_are_quiet_at_night() {
    let mut d = Desk::new();
    for (hour, sounds) in [(23, 0), (6, 0), (7, 1), (21, 1)] {
        d.demo.status.date = date(2026, 5, 5, hour, 10);
        d.demo.state = Playing::Paused;
        let mut s = d.fresh(Kind::Clock);
        d.out.clear();
        d.clock(60);
        d.settle(&mut s);
        d.settle(&mut s);
        assert_eq!(d.out.len(), sounds, "at {hour}");
    }
}
#[test]
fn no_two_leaves_sound_alike() {
    let mut d = Desk::new();
    d.demo.status.date = date(2026, 5, 5, 8, 58);
    d.demo.state = Playing::Paused;
    let mut s = d.fresh(Kind::Clock);
    let mut heard = vec![];
    for minute in 0..4 {
        d.clock(60);
        // the full hour has two leaves, one after the other
        let (mut before, mut leaves) = (0, 0);
        for frame in 0..40 {
            d.out.clear();
            d.pass(&mut s, 16);
            for i in &d.out {
                let Intent::Sound(_, loud, _, speed) = *i else { panic!("{i:?}") };
                assert!(leaves == 0 || frame - before > 4, "two leaves at once");
                (before, leaves) = (frame, leaves + 1);
                assert!((0.9..1.1).contains(&speed) && (0.4..0.6).contains(&loud));
                assert!(heard.last() != Some(&(loud, speed)));
                heard.push((loud, speed));
            }
        }
        assert_eq!(leaves, [1, 2, 1, 1][minute]);
        assert!(!s.thing.moving());
    }
}

/// Places in a view to the south over Seoul: catalogue of Hipparcos and ephemeris of astropy 8.0, without the bending of light in
/// the air, put on the screen by a program of its own
#[test]
fn stars_stand_where_they_are() {
    // right ascension and height above the equator, year 2000; the place on the screen
    #[rustfmt::skip]
    let winter = [
        ("Sirius", 101.28716, -16.71612, 32.23, 113.52), ("Rigel", 78.63447, -8.20164, 99.0, 72.86),
        ("Betelgeuse", 88.79294, 7.40706, 63.18, 25.26), ("Aldebaran", 68.98016, 16.50930, 125.55, -3.81),
        ("Capella", 79.17233, 45.99799, 107.72, -108.31), ("Procyon", 114.82550, 5.22499, -34.21, 38.01),
        ("Pollux", 116.32896, 28.02620, -32.2, -65.27), ("Castor", 113.64943, 31.88828, -16.86, -80.24),
        ("Bellatrix", 81.28276, 6.34970, 87.7, 28.07), ("Mirfak", 51.08071, 49.86118, 180.61, -112.82),
    ];
    #[rustfmt::skip]
    let summer = [
        ("Vega", 279.23473, 38.78369, 163.65, -73.92), ("Altair", 297.69583, 8.86832, 105.7, 19.65),
        ("Antares", 247.35192, -26.43200, 245.91, 121.43), ("Arcturus", 213.91530, 19.18241, 355.68, -16.03),
    ];
    let (first, second) =
        (View::new(&date(2026, 12, 24, 21, 14), Place::SEOUL), View::new(&date(2031, 8, 10, 21, 0), Place::SEOUL));
    let near = |name: &str, at: Option<(f32, f32)>, x: f32, y: f32| {
        let at = at.unwrap();
        assert!((at.0 - x).abs() < 1.0 && (at.1 - y).abs() < 1.0, "{name} at {at:?}, not {x} {y}");
    };
    for (view, list) in [(&first, &winter[..]), (&second, &summer[..])] {
        for &(name, along, up, x, y) in list {
            let (a, d) = (f64::to_radians(along), f64::to_radians(up));
            let v = [d.cos() * a.cos(), d.cos() * a.sin(), d.sin()].map(|v| v as f32);
            near(name, view.place(v), x, y);
            // and it is in the table
            let close = |s: &&(i16, i16, i16, u8, u8)| {
                let s = [s.0, s.1, s.2].map(|n| n as f32 / 32767.0);
                s.iter().zip(v).all(|(s, v)| (s - v).abs() < 1e-4)
            };
            assert!(super::stars::STARS.iter().take(60).any(|s| close(&s)), "{name}");
        }
    }
    near("Saturn", first.place(first.planet(4).0), 302.11, 44.82);
    near("Jupiter", second.place(second.planet(3).0), 219.52, 108.67);
    near("Mars", second.place(second.planet(2).0), 300.03, 110.1);
    near("Moon", first.place(first.moon()), 26.61, -45.77);
    let height = |v: &View| v.high(v.sun()).asin().to_degrees();
    assert!((height(&first) + 45.69).abs() < 0.3 && (height(&second) + 16.37).abs() < 0.3);
}
