// SPDX-License-Identifier: MIT
//! The whole view under a made-up hand: what it asks for, what it draws, and that it draws nothing when nothing happens.
use crate::{
    demo::{Demo, HOME},
    model::{Clock, Head, Kind, Model, Note, Playing},
    plain::{Plain, SEEN},
    sheets::{Kind as Sheets, Line},
    skin::{at, Feel},
    words::KOREAN,
    *,
};
use ft_draw::{Font, Rect, Tex};

mod dial;
mod duty;
mod edit;
mod joins;
mod large;
mod leaf;
mod modes;
mod motion;
mod pocket;
mod right;
mod song;
mod stuck;
mod tone;
mod wheel;

fn fonts() -> Vec<Vec<u8>> {
    let name = |n: &str| format!("{}/../../assets/fonts/{n}.ftf", env!("CARGO_MANIFEST_DIR"));
    ["small", "body", "bold", "title", "pen"].iter().map(|n| std::fs::read(name(n)).unwrap()).collect()
}
struct Rig {
    view: View,
    demo: Demo,
    now: u64,
    /// Everything that was wished for since the last look, without sounds
    out: Vec<Intent>,
    sounds: usize,
    drawn: (u32, u32),
    keys: Keys,
    pad: (f32, f32),
    stick: (f32, f32),
    tilt: (f32, f32),
    /// When the next frame is due if nothing happens, and what the last one knew of the model and the hand
    due: u64,
    last: u64,
    known: (Print, Option<(f32, f32)>, Keys, (f32, f32), (f32, f32)),
}
impl Rig {
    fn new(demo: Demo) -> Rig {
        let view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
        let known = (Print::default(), None, Keys(0), (0.0, 0.0), (0.0, 0.0));
        let mut r = Rig {
            view,
            demo,
            now: 0,
            out: vec![],
            sounds: 0,
            drawn: (0, 0),
            keys: Keys(0),
            pad: (0.0, 0.0),
            stick: (0.0, 0.0),
            tilt: (0.0, 0.0),
            due: 0,
            last: 0,
            known,
        };
        r.demo.settings[Setting::Opening as usize] = 0;
        r.demo.settings[Setting::Dim as usize] = 0;
        r.demo.state = Playing::Paused;
        r.wait(400);
        r
    }
    /// A sixtieth of a second. Like the main loop of the console: nobody asks the view as long as it wants to rest and neither
    /// the hand nor the model has moved.
    fn frame(&mut self, touch: Option<(f32, f32)>) -> Fresh {
        self.now += 16;
        let mut model = print(&self.demo);
        let s = &self.demo.status;
        model.n(s.loud as u32).n(s.battery as u32 | (s.plug as u32) << 8).n(self.demo.note.borrow().is_some() as u32);
        model.n(self.demo.groups.as_ref().map_or(0, |g| g.len() as u32 + 1));
        let known = (model, touch, self.keys, self.pad, self.tilt);
        let hand = touch.is_some() || self.keys.0 != 0 || self.pad != (0.0, 0.0) || self.stick != (0.0, 0.0);
        if !hand && known == self.known && self.now < self.due {
            self.demo.pass(16);
            return Fresh::default();
        }
        self.known = known;
        let dt = (self.now - self.last) as u32;
        self.last = self.now;
        let i = Input {
            now: self.now,
            dt,
            keys: self.keys,
            touch,
            pad: self.pad,
            stick: self.stick,
            tilt: self.tilt,
            ground: Input::DOWN,
            shake: 0.0,
            depth: 1.0,
        };
        SEEN.with(|s| s.borrow_mut().clear());
        let mut out = vec![];
        let f = self.view.frame(&self.demo, &i, &mut out);
        for o in out {
            if matches!(o, Intent::Sound(..)) {
                self.sounds += 1;
                continue;
            }
            self.demo.obey(&o);
            self.out.push(o);
        }
        self.demo.pass(16);
        self.due = self.now + self.view.rest() as u64;
        self.drawn = (self.drawn.0 + f.top as u32, self.drawn.1 + f.bottom as u32);
        f
    }
    fn wait(&mut self, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| {
            self.frame(None);
        });
    }
    fn hold(&mut self, x: f32, y: f32, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| {
            self.frame(Some((x, y)));
        });
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.hold(x, y, 50);
        self.wait(300);
    }
    fn tap_on(&mut self, r: Rect) {
        let (x, y) = r.middle();
        self.tap(x, y);
    }
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), ms: u32) {
        let n = (ms / 16) as i32;
        (0..=n).for_each(|i| {
            let k = i as f32 / n as f32;
            self.frame(Some((from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k)));
        });
    }
    fn press(&mut self, k: Keys) {
        self.keep(k, 60);
        self.wait(300);
    }
    fn keep(&mut self, k: Keys, ms: u32) {
        self.keys = k;
        self.wait(ms);
        self.keys = Keys(0);
    }
    /// What is on the screens now, by kind: text, place, state
    fn seen(&mut self, what: &str) -> Vec<(String, Rect, Feel)> {
        self.view.again();
        self.due = 0;
        self.frame(None);
        let all = SEEN.with(|s| s.borrow().clone());
        let mut all: Vec<_> = all.into_iter().filter(|s| s.0 == what).map(|s| (s.1, s.2, s.3)).collect();
        if what == "row" {
            // the chosen one is drawn last
            all.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        }
        all
    }
    fn names(&mut self, what: &str) -> Vec<String> {
        self.seen(what).into_iter().map(|s| s.0).collect()
    }
    fn chosen(&mut self, what: &str) -> String {
        self.seen(what).into_iter().find(|s| s.2.chosen).map_or(String::new(), |s| s.0)
    }
    fn on(&mut self, what: &str) -> Vec<String> {
        self.seen(what).into_iter().filter(|s| s.2.on).map(|s| s.0).collect()
    }
    fn place(&mut self, what: &str, name: &str) -> Rect {
        let all = self.seen(what);
        all.iter().find(|s| s.0 == name).unwrap_or_else(|| panic!("no {what} {name} in {all:?}")).1
    }
    fn tap_name(&mut self, what: &str, name: &str) {
        let r = self.place(what, name);
        self.tap_on(r);
    }
    fn wishes(&mut self) -> Vec<Intent> {
        core::mem::take(&mut self.out)
    }
    /// Frames drawn above and below while the time goes on so long and nobody touches anything
    fn idle(&mut self, ms: u32) -> (u32, u32) {
        self.drawn = (0, 0);
        self.wait(ms);
        self.drawn
    }
    fn shelf(&mut self, kind: usize) {
        if self.view.screens.page != Page::Shelf {
            self.tap_on(at::TABS[1]);
        }
        self.tap_on(at::TABS[1]);
        self.tap_name("choice", words::KOREAN.kinds[kind]);
    }
}
fn rig() -> Rig {
    Rig::new(Demo::new())
}
fn moved(r: Rect, dx: f32, dy: f32) -> (f32, f32) {
    let (x, y) = r.middle();
    (x + dx, y + dy)
}

#[test]
fn nothing_happens_nothing_is_drawn() {
    let mut r = rig();
    for tab in 0..5 {
        r.tap_on(at::TABS[tab]);
        r.wait(6000);
        // up to the next minute of the clock
        r.demo.status.date.sec = 0;
        assert_eq!(r.idle(20_000), (0, 0), "tab {tab}");
        assert!(r.view.rest() > 1000, "{}", r.view.rest());
    }
    // a finger that rests on a button: down, then nothing for a minute
    r.tap_on(at::TABS[0]);
    let (x, y, _) = at::BIG[1];
    r.hold(x, y, 200);
    r.drawn = (0, 0);
    r.demo.status.date.sec = 0;
    r.hold(x, y, 50_000);
    assert_eq!(r.drawn, (0, 0));
    r.wait(300);
    assert_eq!(r.wishes(), [Intent::Toggle]);
    // one picture for every second of the song
    r.wait(1500);
    let (_, below) = r.idle(10_000);
    assert!((9..=11).contains(&below), "{below}");
    assert!(r.view.rest() <= 1000);
}
/// A name that is too long runs once and comes back. Whatever is drawn meanwhile looks different from the picture before, and
/// nothing at all is drawn while the name stands still.
#[test]
fn a_long_name_is_drawn_only_when_it_has_moved() {
    let long =
        "두 번째 정거장에서 내리면 보이는 바다와 오래된 등대 이야기, 그리고 마지막 버스를 기다리던 사람들의 노래";
    crate::themes::show_drafts();
    for theme in [0, 1, 2, 18] {
        for tab in 0..3 {
            let mut demo = Demo::new();
            demo.settings[Setting::Opening as usize] = 0;
            demo.settings[Setting::Theme as usize] = theme;
            demo.state = Playing::Paused;
            demo.songs.iter_mut().for_each(|s| s.name = long.into());
            let mut r = Rig { view: View::new(fonts()).unwrap(), ..Rig::new(Demo::new()) };
            r.demo = demo;
            r.now += 1000;
            r.wait(1000);
            r.tap_on(at::TABS[tab]);
            r.press(Keys::DOWN);
            let (mut old, mut drawn) = ([vec![], vec![]], [0; 2]);
            for _ in 0..12 * 60 {
                r.demo.status.date.sec = 0;
                let f = r.frame(None);
                drawn = [drawn[0] + f.top as u32, drawn[1] + f.bottom as u32];
                for (old, (l, fresh)) in old.iter_mut().zip([(&r.view.top, f.top), (&r.view.bottom, f.bottom)]) {
                    if fresh {
                        assert!(l.verts != *old, "theme {theme}, tab {tab}: drawn for nothing");
                        old.clone_from(&l.verts);
                    }
                }
            }
            // it does run: above on the page of the song, below in the lists
            let runs = drawn[if tab == 0 && theme > 0 { 0 } else { 1 }];
            assert!((60..500).contains(&runs), "theme {theme}, tab {tab}: {drawn:?}");
        }
    }
}
#[test]
fn eleven_taps_are_eleven() {
    let mut r = rig();
    let (x, y, _) = at::BIG[1];
    for _ in 0..11 {
        r.hold(x, y, 48);
        r.wait(48);
    }
    assert_eq!(r.wishes(), vec![Intent::Toggle; 11]);
    // let go beside it
    r.drag((x, y), (x + 90.0, y - 80.0), 200);
    r.wait(100);
    assert_eq!(r.wishes(), []);
}
#[test]
fn the_play_page() {
    let mut r = rig();
    assert_eq!(r.names("tab"), ["재생", "목록", "대기열", "서랍", "설정"]);
    assert_eq!(r.on("tab"), ["재생"]);
    assert_eq!(r.names("small"), ["반복 끔", "셔플 끔", "가사", "메뉴"]);
    let song = r.demo.now().id;
    r.tap_on(at::SMALL[0]);
    r.tap_on(at::SMALL[1]);
    assert_eq!(r.wishes(), [Intent::Repeat(1), Intent::Shuffle(true)]);
    assert_eq!(r.names("small")[..2], ["반복 전체", "셔플 켬"]);
    r.tap(at::STAR.0, at::STAR.1);
    r.press(Keys::SELECT);
    let was = r.demo.now().starred;
    assert_eq!(r.wishes(), [Intent::Star(song, !was), Intent::Star(song, was)]);
    for (k, i) in
        [(Keys::A, Intent::Toggle), (Keys::R, Intent::Next), (Keys::L, Intent::Prev), (Keys::RIGHT, Intent::Next)]
    {
        r.press(k);
        assert_eq!(r.wishes(), [i]);
    }
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Shelf);
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Play);
}
#[test]
fn through_the_song() {
    let mut r = rig();
    let len = r.demo.now().len_ms;
    // to the middle of the line, let go there
    let line = at::LINE;
    r.drag((line.x + 20.0, line.y), (line.x + line.w / 2.0, line.y + 20.0), 300);
    assert_eq!(r.names("time")[0], format!("{} / {}", &*words::time(len / 2), &*words::time(len)));
    r.wait(100);
    let w = r.wishes();
    assert!(matches!(w[..], [Intent::Seek(ms)] if ms.abs_diff(len / 2) < 1000), "{w:?}");
    // too far away from it: stays
    r.drag((line.x + 20.0, line.y), (line.x + 200.0, line.y + 70.0), 300);
    r.wait(100);
    assert_eq!(r.wishes(), []);
    // a long press goes through the song, further and further, and is not `next` as well
    let (x, y, _) = at::BIG[2];
    r.hold(x, y, 4000);
    r.wait(100);
    let w = r.wishes();
    assert!(w.len() > 8 && w[0] == Intent::SeekBy(5000) && w[w.len() - 1] == Intent::SeekBy(30_000), "{w:?}");
    r.keep(Keys::L, 700);
    r.wait(100);
    assert_eq!(r.wishes(), [Intent::SeekBy(-5000)]);
}
#[test]
fn lists_follow_the_hand() {
    let mut r = rig();
    r.shelf(1);
    assert_eq!(r.names("tab")[1], "곡 ▾");
    let rows = r.names("row");
    assert_eq!(rows.len(), 6);
    // the song that plays is chosen, and the finger moves the list, not the choice
    let first = r.view.screens.list.first();
    let chosen = r.view.screens.list.chosen;
    let y = r.view.screens.field(&r.demo).0.y;
    r.drag((100.0, y + 100.0), (100.0, y + 52.0), 400);
    r.hold(100.0, y + 52.0, 200);
    let way = r.view.screens.list.top() - first as f32 * 24.0;
    assert!((40.0..=42.0).contains(&way), "{way}");
    r.wait(600);
    assert_eq!((r.view.screens.list.first(), r.view.screens.list.chosen), (first + 2, chosen));
    assert_eq!(r.wishes(), []);
    // the first touch chooses, the second plays
    r.tap(100.0, y + 60.0);
    assert_eq!(r.wishes(), []);
    let row = r.view.screens.list.chosen;
    assert_eq!(row, first + 4);
    r.tap(100.0, y + 60.0);
    assert_eq!(r.wishes(), [Intent::Play(Shelf::Songs, row)]);
    // pushed in, and out again
    r.tap(100.0, y + 84.0);
    let id = |r: &Rig, row| match r.demo.row(Shelf::Songs, row).unwrap().kind {
        Kind::Song(i) => i,
        _ => panic!(),
    };
    let song = id(&r, row + 1);
    let was = r.demo.row(Shelf::Songs, row + 1).unwrap().pushed;
    r.tap_name("push", if was { "넣음" } else { "다음에" });
    r.tap_name("push", if was { "다음에" } else { "넣음" });
    assert_eq!(r.wishes(), [Intent::Push(song, !was), Intent::Push(song, was)]);
    // a flick goes far, a touch stops it and does nothing else
    r.drag((100.0, y + 130.0), (100.0, y + 20.0), 64);
    r.wait(100);
    assert!(r.view.screens.list.moving());
    r.tap(100.0, y + 60.0);
    assert!(!r.view.screens.list.moving());
    assert_eq!((r.wishes(), r.view.screens.list.chosen), (vec![], row + 1));
    // the buttons bring the chosen one back
    r.press(Keys::DOWN);
    assert_eq!(r.view.screens.list.chosen, row + 2);
    assert!(r.seen("row").iter().any(|s| s.2.chosen));
}
#[test]
fn shelves_open_and_b_goes_back() {
    let mut r = rig();
    r.shelf(4);
    let folders = r.names("row");
    r.press(Keys::DOWN);
    let inside = r.chosen("row");
    r.press(Keys::A);
    assert_eq!(r.names("head")[0], inside);
    assert_eq!(r.names("row")[0], "↑ 위로");
    r.press(Keys::B);
    assert_eq!((r.names("row"), r.chosen("row")), (folders, inside));
    // the first row goes up as well
    r.press(Keys::A);
    r.tap_name("row", "↑ 위로");
    assert_eq!(r.view.screens.shelf, Shelf::Folder(0));
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Play);
    // artists: one touch opens, the place in the list is kept
    r.shelf(2);
    r.keep(Keys::DOWN, 1500);
    r.wait(400);
    let artist = r.chosen("row");
    let rows = r.names("row");
    r.press(Keys::A);
    assert_eq!(r.names("head")[0], artist);
    r.press(Keys::B);
    assert_eq!((r.names("row"), r.chosen("row")), (rows, artist));
    r.shelf(6);
    r.shelf(2);
    assert!(r.view.screens.list.chosen > 5);
    assert_eq!(r.wishes(), []);
}
#[test]
fn genres_open_like_artists() {
    let mut r = rig();
    r.shelf(3);
    assert!(!r.view.screens.mixes(&r.demo), "nothing plays all genres at once");
    let genres = r.names("row");
    r.keep(Keys::DOWN, 1500);
    r.wait(400);
    // the songs that say nothing are the last ones
    assert_eq!((r.chosen("row"), r.view.screens.list.chosen + 1), ("장르 없음".into(), r.demo.rows(Shelf::Genres)));
    r.press(Keys::A);
    assert_eq!(r.names("head")[0], "장르 없음");
    let saved = r.view.save();
    let (shelf, songs) = (r.view.screens.shelf, r.names("row"));
    assert!(matches!(shelf, Shelf::Genre(_)) && songs.len() > 1);
    r.tap_on(r.view.screens.theme.places().all);
    assert!(matches!(r.wishes()[..], [Intent::PlayAll(s, false)] if s == shelf));
    r.press(Keys::B);
    assert_eq!(r.chosen("row"), "장르 없음");
    r.keep(Keys::UP, 1500);
    r.wait(400);
    assert_eq!(r.names("row"), genres);
    let mut again = Rig::new(Demo::new());
    again.view.restore(&saved);
    again.wait(500);
    assert_eq!((again.view.screens.shelf, again.names("row")), (shelf, songs));
}
#[test]
fn albums() {
    let mut r = rig();
    r.shelf(0);
    // go to the album of the song that plays
    r.press(Keys::B);
    r.press(Keys::X);
    assert_eq!(r.names("choice")[0], "앨범으로 가기");
    r.press(Keys::A);
    r.wait(1500);
    assert_eq!(r.view.screens.crates.front(), HOME);
    assert_eq!(r.names("head"), ["퇴근길 모음"]);
    assert_eq!(r.chosen("row"), "여름 끝의 버스");
    r.press(Keys::RIGHT);
    r.wait(500);
    assert_eq!(r.view.screens.crates.front(), HOME + 1);
    // a stroke to the side turns to the next record, once
    let (f, ..) = r.view.screens.field(&r.demo);
    r.drag((f.x + 200.0, f.y + 40.0), (f.x + 60.0, f.y + 44.0), 200);
    r.wait(600);
    assert_eq!(r.view.screens.crates.front(), HOME + 2);
    r.press(Keys::A);
    r.tap_name("all", "모두");
    r.tap_name("mix", "셔플");
    let a = Shelf::Album(HOME + 2);
    assert_eq!(r.wishes(), [Intent::Play(a, 0), Intent::PlayAll(a, false), Intent::PlayAll(a, true)]);
    // the pad lets them run, and the songs below keep up with it, also while no music plays
    r.pad = (1.0, 0.0);
    for _ in 0..75 {
        let before = r.view.screens.crates.front();
        let fresh = r.frame(None);
        assert!(fresh.bottom || r.view.screens.crates.front() == before);
    }
    r.pad = (0.0, 0.0);
    r.wait(800);
    assert!(r.view.screens.crates.front() > HOME + 6);
    // the strip flies to a letter
    let strip = r.view.screens.theme.places().letters;
    r.drag((strip.x + 8.0, strip.y + 80.0), (strip.x + 8.0, strip.y + 2.0), 300);
    assert_eq!(r.names("bubble").len(), 1);
    r.wait(1500);
    assert_eq!(r.view.screens.crates.front(), 0);
    let mut covers = vec![];
    r.view.covers(&mut covers);
    assert!(covers.contains(&0) && covers.contains(&1), "{covers:?}");
}
/// A pad pushed askew trembles between two directions. It does one thing, and once.
#[test]
fn a_pad_pushed_askew() {
    let mut r = rig();
    r.shelf(0);
    r.press(Keys::B);
    r.press(Keys::X);
    r.press(Keys::A);
    r.wait(1500);
    let rows = |r: &Rig| r.view.screens.roll().chosen;
    let (album, row) = (r.view.screens.crates.front(), rows(&r));
    for i in 0..18 {
        r.pad = [(0.40, 0.37), (0.37, 0.40), (0.385, 0.385)][i % 3];
        r.frame(None);
    }
    r.pad = (0.0, 0.0);
    r.wait(500);
    assert_eq!((r.view.screens.crates.front(), rows(&r)), (album + 1, row));
    // down, at the edge of what counts
    for i in 0..18 {
        r.pad = (0.40, -0.45 - [0.01, -0.01][i % 2]);
        r.frame(None);
    }
    r.pad = (0.0, 0.0);
    r.wait(500);
    assert_eq!((r.view.screens.crates.front(), rows(&r)), (album + 1, row + 1));
}
/// Records that run are not a hum: never more than one sound in three frames
#[test]
fn the_sound_of_many_records() {
    let mut r = rig();
    r.shelf(0);
    r.wait(500);
    let before = r.sounds;
    r.view.screens.crates.go(r.demo.rows(Shelf::Albums) - 5);
    r.due = 0;
    r.wait(1000);
    let n = r.sounds - before;
    assert!((3..=7).contains(&n), "{n}");
    // at the end one sound says so, and then it is still
    r.view.screens.crates.go(u32::MAX);
    r.due = 0;
    r.wait(1500);
    let before = r.sounds;
    r.keep(Keys::RIGHT, 2000);
    assert_eq!(r.sounds - before, 1);
}
#[test]
fn the_queue() {
    let mut r = rig();
    r.press(Keys::DOWN);
    assert_eq!((r.view.screens.page, r.view.screens.queue.chosen), (Page::Queue, r.demo.at as u32 + 1));
    let names = r.names("row");
    let place = |r: &mut Rig, i: usize| r.place("row", &names[i]);
    // the handle carries a song two rows down
    let from = place(&mut r, 3);
    let first = r.view.screens.queue.first();
    let handle = (from.x + from.w - 10.0, from.y + 12.0);
    r.drag(handle, (handle.0, handle.1 + 50.0), 400);
    r.wait(400);
    assert_eq!(r.wishes(), [Intent::Move(first + 3, first + 5)]);
    assert_eq!(r.names("row")[5], names[3]);
    // a stroke to the left takes one out, a short one does not; the row goes with the finger
    let to = place(&mut r, 4);
    r.hold(to.x + 90.0, to.y + 12.0, 50);
    for x in (40..=80).rev().step_by(4) {
        let fresh = r.frame(Some((to.x + x as f32, to.y + 12.0)));
        assert!(x > 72 || fresh.bottom, "{x}");
    }
    let row = place(&mut r, 4).x;
    assert!((-44.0..-30.0).contains(&(row - to.x)), "{row} {}", to.x);
    r.wait(400);
    assert_eq!((r.wishes(), place(&mut r, 4).x), (vec![], to.x));
    r.drag(moved(to, 60.0, 0.0), moved(to, 20.0, 2.0), 200);
    r.wait(400);
    assert_eq!(r.wishes(), []);
    r.drag(moved(to, 60.0, 0.0), moved(to, -80.0, 2.0), 200);
    r.wait(600);
    assert_eq!(r.wishes(), [Intent::Remove(first + 3)]);
    assert!(!r.names("row").contains(&names[4]));
    // clearing asks once more, for three seconds
    r.tap_name("small", "비우기");
    r.wait(3200);
    r.tap_name("small", "비우기");
    assert_eq!(r.wishes(), []);
    r.tap_name("small", "비울까요?");
    assert_eq!(r.wishes(), [Intent::ClearQueue]);
}
#[test]
fn searching() {
    let mut r = rig();
    r.press(Keys::Y);
    let key = |r: &mut Rig, k: &str| r.tap_name("key", k);
    assert_eq!(r.idle(3000), (0, 0));
    ["ㅇ", "ㅕ", "ㄹ", "ㅡ", "ㅁ"].iter().for_each(|k| key(&mut r, k));
    assert_eq!(r.names("typed"), ["여름"]);
    let w = r.wishes();
    assert_eq!((w.len(), w.last()), (5, Some(&Intent::Search("여름".into()))));
    let found = r.names("answer");
    assert!(found.iter().any(|n| n == "여름 끝의 버스"), "{found:?}");
    // held: a digit, once
    let q = r.place("key", "ㅂ").middle();
    r.hold(q.0, q.1, 1500);
    r.wait(100);
    assert_eq!(r.wishes(), [Intent::Search("여름1".into())]);
    // held delete goes on until all is gone
    let back = r.place("key", "<").middle();
    r.hold(back.0, back.1, 2500);
    r.wait(200);
    assert_eq!(r.names("typed"), [""]);
    key(&mut r, "ABC");
    ["⇧", "S", "u"].iter().for_each(|k| key(&mut r, k));
    assert_eq!(r.names("typed"), ["Su"]);
    r.wishes();
    // chosen and played without the keyboard
    r.press(Keys::DOWN);
    r.press(Keys::X);
    r.press(Keys::A);
    let w = r.wishes();
    assert!(matches!(w[..], [Intent::Push(..), Intent::Play(Shelf::Found, 1)]), "{w:?}");
    // one layer after the other
    let typing = |r: &Rig| (r.view.screens.page, r.view.screens.typing);
    assert_eq!(typing(&r), (Page::Search, true));
    r.press(Keys::B);
    assert_eq!(typing(&r), (Page::Search, false));
    assert!(!r.names("row").is_empty());
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Shelf);
    r.press(Keys::Y);
    assert_eq!(r.names("typed"), ["Su"]);
}
#[test]
fn settings() {
    let mut r = rig();
    r.tap_on(at::TABS[4]);
    assert_eq!(r.names("small")[..4], ["화면", "소리", "조작", "카드"]);
    assert_eq!(r.on("small"), ["화면"]);
    // present values are there from the beginning
    assert_eq!(r.on("value")[1..3], ["본체 언어", "보통"]);
    r.tap_name("value", "크게");
    assert_eq!(r.wishes(), [Intent::Set(Setting::Letters, 1)]);
    assert_eq!(r.on("value")[2], "크게");
    // the theme opens a sheet that stays
    r.tap_name("value", "없음");
    r.tap_name("choice", "라군 CD");
    assert_eq!(r.wishes(), [Intent::Set(Setting::Theme, 1)]);
    assert_eq!(r.on("choice"), ["라군 CD"]);
    r.tap(4.0, 230.0);
    assert!(r.names("sheet").is_empty());
    assert_eq!(r.wishes(), []);
    // with the buttons
    r.press(Keys::X);
    assert_eq!(r.on("small"), ["소리"]);
    r.press(Keys::RIGHT);
    r.press(Keys::LEFT);
    let w = r.wishes();
    assert!(matches!(w[..], [Intent::Set(Setting::Clicks, a), Intent::Set(Setting::Clicks, b)] if a != b), "{w:?}");
    r.press(Keys::DOWN);
    r.press(Keys::A);
    assert_eq!(r.view.screens.page, Page::Equalizer);
    r.press(Keys::B);
    for _ in 0..4 {
        r.press(Keys::DOWN);
    }
    r.wait(500);
    r.tap_name("value", "무작위");
    assert_eq!(r.wishes(), [Intent::Credit(None)]);
    r.press(Keys::X);
    r.press(Keys::X);
    r.tap_name("value", "다시 읽기");
    assert_eq!(r.wishes(), [Intent::Rescan]);
    r.demo.credits.unlocked = true;
    let rows = sheets::lines(1, &r.demo, crate::words::words(1), "");
    let choices: Vec<_> = rows
        .iter()
        .filter_map(|l| match l {
            Line::Credit(_, _, choice) => Some(*choice),
            _ => None,
        })
        .collect();
    assert_eq!(choices, [None, Some(4), Some(0), Some(1), Some(2), Some(3), Some(5)]);
}
/// A very long title is cut everywhere: the particulars of the song are the place to read it to its end.
#[test]
fn long_particulars_run_once() {
    let mut r = rig();
    r.tap_on(at::SMALL[3]);
    r.tap_name("choice", "곡 정보");
    r.wait(500);
    let still = r.idle(3_000).1;
    let song = r.demo.now().id as usize;
    r.demo.songs[song].name =
        "A Very Long Name That Nobody Can Read in Its Place, Not Even Here, Live at the Harbour".into();
    r.press(Keys::B);
    r.wait(500);
    r.tap_name("choice", "곡 정보");
    r.wait(500);
    let (_, below) = r.idle(3_000);
    assert!(still < 10 && below > 60, "{still} {below}");
    r.wait(20_000);
    assert!(r.idle(3_000).1 < 10);
}
#[test]
fn the_menu_and_its_sheets() {
    let mut r = rig();
    r.tap_on(at::SMALL[3]);
    r.tap_name("choice", "자동 멈춤");
    assert_eq!(r.names("choice"), ["끔", "15분", "30분", "60분", "90분", "이 곡까지"]);
    assert_eq!(r.on("choice"), ["끔"]);
    r.tap_name("choice", "30분");
    assert_eq!(r.wishes(), [Intent::Sleep(Some(30))]);
    // back at the menu, which shows the value
    r.tap_name("choice", "자동 멈춤");
    assert_eq!(r.on("choice"), ["30분"]);
    r.press(Keys::B);
    r.tap_name("choice", "곡 정보");
    assert!(r.names("fact").iter().any(|f| f == "여름 끝의 버스"));
    r.press(Keys::B);
    assert_eq!(r.names("choice").len(), 9);
    r.press(Keys::B);
    assert!(r.names("sheet").is_empty());
    assert_eq!(r.view.screens.page, Page::Play);
}
#[test]
fn lyrics_from_the_upper_picture_list_leave_the_saved_picture_alone() {
    let mut r = rig();
    let w = r.demo.words();
    r.demo.settings[Setting::Upper as usize] = 2;
    r.press(Keys::X);
    r.tap_name("choice", w.upper);
    assert_eq!(r.names("choice"), [w.uppers[0], w.uppers[1], w.uppers[2], "스펙트로그램", w.lyrics]);
    assert_eq!(r.on("choice"), [w.uppers[2]]);
    r.press(Keys::DOWN);
    r.press(Keys::DOWN);
    r.press(Keys::A);
    r.wait(300);
    assert_eq!(r.view.screens.page, Page::Lyrics);
    assert!(!r.names("sung").is_empty());
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Play);
    assert_eq!(r.demo.setting(Setting::Upper), 2);
    assert!(r.wishes().is_empty());
    r.demo.lyrics = false;
    r.tap_on(at::SMALL[3]);
    r.tap_name("choice", w.upper);
    r.tap_name("choice", w.lyrics);
    assert_eq!(r.view.screens.page, Page::Play);
    assert!(r.wishes().is_empty());
    r.tap_name("choice", w.uppers[1]);
    assert_eq!(r.wishes(), [Intent::Set(Setting::Upper, 1)]);
    r.press(Keys::B);
    assert_eq!(r.chosen("choice"), w.upper);
}
#[test]
fn words_of_a_song() {
    let mut r = rig();
    r.demo.state = Playing::Yes;
    r.tap_on(at::SMALL[2]);
    r.wait(500);
    let sung = r.on("line");
    assert_eq!(sung.len(), 1);
    assert_eq!(r.names("sung")[1], sung[0]);
    r.wait(12_000);
    assert_ne!(r.on("line"), sung);
    // a touch on a line goes there
    let line = r.seen("line")[1].clone();
    r.wishes();
    r.tap_on(line.1);
    let w = r.wishes();
    assert!(matches!(w[..], [Intent::Seek(_)]), "{w:?}");
    assert_eq!(r.on("line"), [line.0]);
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Play);
    r.demo.lyrics = false;
    r.tap_on(at::SMALL[2]);
    assert_eq!(r.view.screens.page, Page::Play);
}
#[test]
fn dark_and_awake() {
    let mut r = rig();
    r.press(Keys::START);
    assert!(!r.view.lights());
    assert_eq!(r.idle(3000), (0, 0));
    assert_eq!(r.view.rest(), u32::MAX);
    // the touch that switches them on does nothing else
    r.tap_on(at::SMALL[1]);
    assert!(r.view.lights());
    assert_eq!(r.wishes(), []);
    r.tap_on(at::SMALL[1]);
    assert_eq!(r.wishes().len(), 1);
    r.demo.settings[Setting::Dim as usize] = 30;
    r.wait(29_000);
    assert!(r.view.lights());
    r.wait(2000);
    assert!(!r.view.lights());
    r.press(Keys::A);
    assert!(r.view.lights());
    assert_eq!(r.wishes(), []);
    // the lid was opened, or the HOME menu left: the owner looks at it, and the first button counts
    r.wait(31_000);
    assert!(!r.view.lights());
    r.view.again();
    r.due = 0;
    assert_eq!(r.idle(100), (1, 1));
    assert!(r.view.lights());
    r.press(Keys::A);
    assert_eq!(r.wishes(), [Intent::Toggle]);
}
/// The drawer reads the hand directly, without the player's button and pen filters.
#[test]
fn waking_does_not_toggle_the_song_in_a_toy() {
    for saver in [0, 1] {
        let mut r = rig();
        r.view.furnish(toy::toy, None);
        r.demo.settings[Setting::Dim as usize] = 30;
        r.demo.settings[Setting::Saver as usize] = saver;
        r.tap_on(at::TABS[3]);
        r.view.screens.take_out(toy::GLOBE, toy::Given::Nothing);
        r.due = 0;
        r.wait(37_000);
        assert_eq!((r.view.lights(), r.view.lower()), (saver != 0, false));
        r.wishes();
        r.hold(294.0, 226.0, 110);
        r.wait(150);
        assert!(r.view.lights() && r.view.lower());
        assert_eq!(r.wishes(), [], "saver {saver}");
        r.tap(294.0, 226.0);
        assert_eq!(r.wishes(), [Intent::Toggle]);
    }
}
#[test]
fn waking_does_not_close_a_page() {
    let mut r = desk();
    r.demo.settings[Setting::Dim as usize] = 30;
    r.demo.settings[Setting::Saver as usize] = 1;
    r.due = 0;
    r.wait(37_000);
    assert!(r.view.lights() && !r.view.lower());
    r.press(Keys::B);
    assert!(r.view.lower());
    assert_eq!(r.view.toy(), Some(100));
    r.press(Keys::B);
    assert_eq!(r.view.toy(), None);
}
#[test]
fn waking_does_not_move_the_selection() {
    let mut r = rig();
    r.shelf(1);
    let row = r.view.screens.roll().chosen;
    r.press(Keys::START);
    assert!(!r.view.lights());
    for (held, wanted) in [(160, row), (48, row + 1)] {
        r.pad = (0.0, -1.0);
        r.wait(held);
        r.pad = (0.0, 0.0);
        r.wait(160);
        assert!(r.view.lights());
        assert_eq!(r.view.screens.roll().chosen, wanted);
    }
}
#[test]
fn waking_does_not_seek_with_the_c_stick() {
    let mut r = rig();
    r.demo.status.new = true;
    r.press(Keys::START);
    assert!(!r.view.lights());
    for expected in [vec![], vec![Intent::SeekBy(5000)]] {
        r.stick = (1.0, 0.0);
        r.wait(160);
        r.stick = (0.0, 0.0);
        r.wait(160);
        assert!(r.view.lights());
        assert_eq!(r.wishes(), expected);
    }
}
/// The picture chip has stopped, and the processor paints what is left to say. It can do letters, one by one, and nothing else.
#[test]
fn the_last_words_are_letters_only() {
    let mut r = rig();
    for language in [1, 2] {
        r.demo.settings[Setting::Language as usize] = language;
        let (top, low) = r.view.stopped(&r.demo);
        for (l, wide) in [(top, 400), (low, 320)] {
            assert!(l.cmds.iter().all(|c| matches!(c, ft_draw::Cmd::Tris { tex: Tex(1..=8), .. })) && l.cmds.len() < 5);
            assert!(l.verts.len() > 6 * 20 && l.verts.len() % 6 == 0);
            // a line that had been cut would reach the edge
            assert!(l.verts.iter().all(|v| (16 * 8..16 * (wide - 8)).contains(&v.x) && (0..16 * 240).contains(&v.y)));
        }
        assert!(!r.view.uploads().is_empty(), "the letters have to be handed over");
    }
}
/// A tilted console shows it, and then rests again although no hand is quite still: every picture costs battery.
#[test]
fn a_tilted_console_comes_to_rest() {
    use crate::themes::{ALL, FIRST};
    for number in (0..3).chain(FIRST..FIRST + ALL.len() as i32) {
        for state in [Playing::Nothing, Playing::Paused] {
            let mut r = rig();
            r.view = View::new(fonts()).unwrap();
            r.demo.settings[Setting::Theme as usize] = number;
            r.demo.state = state;
            // whatever has to do with the song has come to rest
            r.wait(20_000);
            r.drawn = (0, 0);
            for n in 0..200 {
                let noise = |n: u32| (n % 3) as f32 * 0.007 - 0.007;
                r.tilt = (0.6 + noise(n), -0.6 - noise(n / 3));
                r.frame(None);
            }
            assert!(r.drawn.0 < 60, "theme {number}, {state:?}: {} pictures of 200", r.drawn.0);
        }
    }
}
/// The console calls only as often as the view wants it, or while something is touched.
#[test]
fn a_tap_counts_when_the_finger_goes() {
    for ms in [32, 48, 64, 160, 400] {
        let mut r = rig();
        r.wait(2000);
        let (x, y) = (at::BIG[1].0, at::BIG[1].1);
        r.hold(x, y, ms);
        let gone = r.now;
        r.frame(None);
        while r.view.rest() <= 16 && r.now < gone + 300 {
            r.frame(None);
        }
        assert_eq!(r.wishes(), [Intent::Toggle], "held for {ms} ms, {} ms later", r.now - gone);
    }
}
#[test]
fn notes_and_the_volume_come_and_go() {
    let mut r = rig();
    *r.demo.note.borrow_mut() = Some(Note::PlugOut);
    r.wait(400);
    assert_eq!(r.names("note"), ["이어폰이 빠져서 멈춤"]);
    r.wait(3000);
    assert!(r.names("note").is_empty());
    r.wait(300);
    assert_eq!(r.idle(2000), (0, 0));
    r.demo.status.loud = 50;
    let drawn = r.idle(3000);
    assert!(drawn.0 >= 10 && drawn.0 < 30 && drawn.1 == 0, "{drawn:?}");
}
/// Whatever page is open: a bell that nobody can place is a riddle.
#[test]
fn what_rings_is_said_as_long_as_it_rings() {
    let mut r = rig();
    *r.demo.note.borrow_mut() = Some(Note::Lid);
    r.wait(400);
    r.demo.ringing = Some(Clock::Timer);
    r.wait(400);
    let text = ["타이머 · 아무 버튼이나 누르면 멈춤"];
    assert_eq!(r.names("note"), text);
    r.wait(20_000);
    assert_eq!(r.names("note"), text);
    assert_eq!(r.idle(3_000), (0, 0));
    r.demo.ringing = None;
    r.wait(300);
    assert!(r.names("note").is_empty());
    // the same for a jump that takes its time, whose number goes on
    r.demo.way = Some((7, Some(80_000)));
    r.wait(6_000);
    assert_eq!(r.names("note"), ["1:20까지 가는 중 · 7%"]);
    r.demo.way = Some((8, Some(80_000)));
    let drawn = r.idle(1_000);
    assert!((1..3).contains(&drawn.1), "{drawn:?}");
    assert_eq!(r.names("note"), ["1:20까지 가는 중 · 8%"]);
    r.demo.way = None;
    r.wait(300);
    assert!(r.names("note").is_empty());
    // and over an open page of the drawer
    let mut r = desk();
    r.demo.ringing = Some(Clock::Alarm);
    r.wait(400);
    assert_eq!(r.names("note"), ["알람 · Y는 5분 뒤에 다시, 다른 버튼은 멈춤"]);
}
#[test]
fn it_comes_back_where_it_was() {
    let mut r = rig();
    r.shelf(2);
    r.keep(Keys::DOWN, 1200);
    r.wait(400);
    let (rows, chosen) = (r.names("row"), r.chosen("row"));
    let saved = r.view.save();
    let mut again = rig();
    again.view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
    again.view.restore(&saved);
    // the library is not there yet
    let full = std::mem::replace(&mut again.demo, Demo::empty());
    again.demo.settings = full.settings;
    again.wait(300);
    again.demo = full;
    again.demo.stamp = 77;
    again.wait(500);
    assert_eq!((again.names("row"), again.chosen("row")), (rows, chosen));
    // damaged data
    for n in 0..saved.len() {
        let mut bad = saved.clone();
        bad[n] ^= 0x5A;
        again.view.restore(&bad);
        again.view.restore(&saved[..n]);
        again.wait(50);
    }
}
#[test]
fn an_empty_card_and_a_huge_one() {
    let mut r = Rig::new(Demo::empty());
    assert_eq!(r.names("title"), ["재생 중인 곡 없음"]);
    r.press(Keys::A);
    assert_eq!((r.view.screens.page, r.names("empty")), (Page::Shelf, vec!["등록된 음악 없음".to_string()]));
    for k in 0..8 {
        r.shelf(k);
        for key in [Keys::DOWN, Keys::RIGHT, Keys::A, Keys::SELECT, Keys::X, Keys::B] {
            r.press(key);
        }
    }
    let mut r = Rig::new(Demo::large(20_000));
    r.shelf(1);
    r.keep(Keys::DOWN, 3000);
    let heads: Vec<Head> = r.demo.heads(Shelf::Songs).to_vec();
    let strip = r.view.screens.theme.places().letters;
    r.drag((strip.x + 8.0, strip.y + 2.0), (strip.x + 8.0, strip.y + strip.h - 2.0), 500);
    r.wait(300);
    assert_eq!(r.view.screens.list.chosen, heads[heads.len() - 1].row);
}
#[test]
fn any_hand_at_all() {
    // whatever is done: no panic, and always back to the play page
    let mut rng = ft_base::Rng::new(1);
    let mut r = rig();
    for _ in 0..6000 {
        match rng.below(6) {
            0 | 1 => r.hold(rng.range(0.0, 320.0), rng.range(0.0, 240.0), 16 * (1 + rng.below(6))),
            2 => {
                let mut p = || (rng.range(0.0, 320.0), rng.range(0.0, 240.0));
                let (a, b) = (p(), p());
                r.drag(a, b, 160);
            }
            3 => r.keep(Keys(1 << rng.below(12)), 16 * (1 + rng.below(40))),
            4 => {
                r.pad = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                r.wait(100);
                r.pad = (0.0, 0.0);
            }
            _ => r.wait(16 * rng.below(20)),
        }
        r.wait(16 * rng.below(8));
    }
    r.wait(40);
    if !r.view.lights() {
        r.press(Keys::A);
    }
    r.wait(400);
    (0..8).for_each(|_| {
        if r.view.screens.page != Page::Play || r.view.screens.sheet.is_some() {
            r.press(Keys::B);
        }
    });
    assert_eq!(r.view.screens.page, Page::Play);
    r.demo.state = Playing::Paused;
    r.wait(6000);
    r.demo.status.date.sec = 0;
    assert_eq!(r.idle(10_000), (0, 0));
}
#[test]
fn the_opening_gives_way_to_the_last_page() {
    let mut r = rig();
    r.demo.settings[Setting::Opening as usize] = 2;
    r.view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
    r.demo.groups = Some(vec![art::FACE]);
    // it waits for the pictures of the theme, and a touch in between does nothing
    r.wait(500);
    r.tap_on(at::SMALL[0]);
    r.wait(3000);
    assert!(r.view.opening.is_some());
    // the screens are black meanwhile, and are again after the HOME menu
    r.idle(1000);
    r.view.again();
    assert_eq!(r.idle(1000), (1, 1));
    r.demo.groups = None;
    r.wait(700);
    assert!(r.view.opening.is_none());
    assert_eq!((r.wishes(), r.sounds), (vec![], 1));
    assert_eq!(r.names("tab").len(), 5);
}
#[test]
fn the_opening_begins_with_its_own_pictures() {
    let mut r = rig();
    r.demo.settings[Setting::Opening as usize] = 2;
    r.view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
    r.demo.groups = Some(vec![]);
    assert_eq!((r.idle(3000), r.sounds), ((1, 1), 0));
    r.demo.groups = None;
    r.wait(1000);
    assert!(r.sounds == 1 && r.view.opening.is_some());
    // nobody has to wait for it
    r.view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
    r.demo.groups = Some(vec![art::UI]);
    r.wait(100);
    r.tap(160.0, 120.0);
    assert!(r.view.opening.is_none());
}
/// The player begins with the last song by itself, if that is wished: the opening has no music of its own then.
#[test]
fn the_opening_is_silent_over_a_song() {
    for (state, sounds) in [(Playing::Nothing, 1), (Playing::Paused, 1), (Playing::Loading, 0), (Playing::Yes, 0)] {
        let mut r = rig();
        r.demo.settings[Setting::Opening as usize] = 2;
        r.demo.state = state;
        r.view = View::with(fonts(), |_| Box::<Plain>::default()).unwrap();
        r.wait(1000);
        assert_eq!((r.sounds, r.view.opening.is_some()), (sounds, true), "{state:?}");
    }
}
#[test]
fn a_saved_black_wheel_opens_beside_classic_and_keeps_its_id() {
    let mut r = rig();
    r.demo.settings[Setting::Theme as usize] = 26;
    r.wait(400);
    r.tap_on(at::TABS[4]);
    r.press(Keys::DOWN);
    r.press(Keys::UP);
    r.press(Keys::A);
    r.wait(400);
    r.wishes();
    assert_eq!(r.on("choice"), ["휠 블랙"]);
    assert_eq!(r.chosen("choice"), "휠 블랙");
    r.press(Keys::LEFT);
    assert_eq!(r.chosen("choice"), "휠 클래식");
    r.press(Keys::A);
    r.tap_name("choice", "휠 블랙");
    r.press(Keys::RIGHT);
    assert_eq!(r.chosen("choice"), "다이너 45");
    r.press(Keys::A);
    assert_eq!(
        r.wishes(),
        [Intent::Set(Setting::Theme, 3), Intent::Set(Setting::Theme, 26), Intent::Set(Setting::Theme, 4)]
    );
}
#[test]
fn a_theme_changes_over_when_its_pictures_are_there() {
    let mut r = rig();
    fn make(n: i32) -> Box<dyn skin::Theme> {
        Box::new(Plain::of(if n == 1 { art::LAGOON } else { art::UI }))
    }
    r.view = View::with(fonts(), make).unwrap();
    r.demo.groups = Some(vec![art::UI]);
    r.wait(300);
    r.demo.settings[Setting::Theme as usize] = 1;
    r.wait(300);
    assert_eq!((r.view.groups().0[0], r.view.screens.theme.group()), (art::LAGOON, art::UI));
    let before = r.view.top.verts.as_ptr();
    r.demo.groups = None;
    let first = r.frame(None);
    assert!(first.bottom && !first.top);
    assert_eq!(r.view.top.verts.as_ptr(), before);
    assert_eq!(r.view.screens.theme.group(), art::LAGOON);
    let next = r.frame(None);
    assert!(next.top && !next.bottom);
    let drawn = r.idle(1000);
    assert!((6..=9).contains(&drawn.0) && (6..=9).contains(&drawn.1), "{drawn:?}");
    assert!(r.view.glass.iter().all(|g| g.old.is_none()));
    r.tap_on(at::TABS[1]);
    let drawn = r.idle(1000);
    assert_eq!(drawn, (0, 0));
}
/// A hand that is quicker than what it has set going
#[test]
fn a_quick_hand_loses_nothing() {
    let mut r = rig();
    // the second B counts while the sheet of the first one still closes
    r.press(Keys::X);
    r.keep(Keys::B, 48);
    r.wait(32);
    assert!(r.view.screens.sheet.as_ref().is_some_and(|s| s.closing));
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Shelf);
    // a song that is on its way out of the queue leaves although the finger is back already, and that one keeps its song
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    let names = r.names("row");
    let (out, next) = (r.place("row", &names[3]), r.place("row", &names[5]));
    let first = r.view.screens.queue.first();
    r.drag(moved(out, 60.0, 0.0), moved(out, -80.0, 2.0), 200);
    r.wait(48);
    assert!(r.view.screens.swiped.is_some());
    let mut last = 0.0;
    for _ in 0..30 {
        r.frame(Some(moved(next, 0.0, 0.0)));
        let dx = r.view.screens.swiped.map_or(-400.0, |s| s.dx);
        assert!(dx <= last, "it comes back from {last} to {dx}");
        last = dx;
    }
    r.wait(300);
    assert_eq!(r.wishes(), [Intent::Remove(first + 3)]);
    assert_eq!(r.chosen("row"), names[5]);
    // two strokes close behind each other are two songs
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    for name in &names[3..5] {
        let at = r.place("row", name);
        r.drag(moved(at, 80.0, 0.0), moved(at, -80.0, 2.0), 160);
        r.wait(64);
    }
    r.wait(500);
    assert_eq!(r.wishes(), [Intent::Remove(first + 3), Intent::Remove(first + 3)]);
    assert!(names[3..5].iter().all(|n| !r.names("row").contains(n)));
}
#[test]
fn what_was_held_when_it_went_dark_is_let_go() {
    let mut r = rig();
    r.tap_on(at::TABS[2]);
    let names = r.names("row");
    let at = r.place("row", &names[3]);
    let handle = (at.x + at.w - 10.0, at.y + 12.0);
    r.drag(handle, (handle.0, handle.1 + 34.0), 200);
    assert!(r.view.screens.carried.is_some());
    // START under the finger, and the light comes on again
    r.keys = Keys::START;
    r.hold(handle.0, handle.1 + 34.0, 48);
    r.keys = Keys(0);
    r.hold(handle.0, handle.1 + 34.0, 48);
    r.wait(200);
    r.press(Keys::A);
    assert!(r.view.lights() && r.view.screens.carried.is_none());
    assert_eq!((r.wishes(), r.names("row")), (vec![], names));
    // a button of the play page does not stay down, the place in the song is not held
    r.tap_on(at::TABS[0]);
    let line = at::LINE.middle();
    for (x, y) in [(at::BIG[1].0, at::BIG[1].1), line] {
        r.hold(x, y, 100);
        r.keys = Keys::START;
        r.hold(x, y, 48);
        r.keys = Keys(0);
        r.wait(200);
        r.press(Keys::B);
        assert!(r.view.lights() && r.view.screens.grab.is_none());
        assert!(!r.seen("big").iter().any(|b| b.2.down || b.2.t > 0.0));
    }
    assert_eq!(r.wishes(), []);
}
/// What lies under the finger is replaced: the finger does nothing with what comes.
#[test]
fn a_finger_acts_only_on_what_it_touched() {
    // another sheet
    let mut r = rig();
    r.press(Keys::X);
    let (x, y) = r.seen("choice")[2].1.middle();
    r.hold(x, y, 100);
    r.keys = Keys::B;
    r.hold(x, y, 48);
    r.keys = Keys(0);
    r.hold(x, y, 100);
    r.wait(400);
    assert!(r.view.screens.sheet.is_none());
    assert_eq!(r.wishes(), []);
    // the songs of another record
    let mut r = rig();
    r.shelf(0);
    let names = r.names("row");
    let at = r.place("row", &names[1]);
    r.press(Keys::DOWN);
    let was = r.view.screens.list.chosen;
    r.keys = Keys::RIGHT;
    r.hold(at.x + 40.0, at.y + 8.0, 48);
    r.keys = Keys(0);
    r.hold(at.x + 40.0, at.y + 8.0, 700);
    assert_ne!(r.names("row"), names);
    let now = r.view.screens.list.chosen;
    r.wait(300);
    assert_eq!((r.view.screens.list.chosen, r.wishes()), (now, vec![]), "{was}");
}
#[test]
fn the_strip_says_where_one_is() {
    // more letters than there is room for
    let mut r = Rig::new(Demo::large(3000));
    r.shelf(1);
    let strip = r.view.screens.theme.places().letters;
    let n = r.demo.heads(Shelf::Songs).len();
    assert!(n > r.names("letter").len());
    for k in 0..n {
        let y = strip.y + strip.h * (k as f32 + 0.5) / n as f32;
        r.hold(strip.x + 6.0, y, 60);
        let bubble = r.names("bubble");
        assert_eq!(r.chosen("letter"), bubble[0], "{k}");
        r.wait(600);
        let last = r.view.screens.list.seen().end == 3000;
        assert!(last || r.chosen("letter") == bubble[0], "{k}, let go");
    }
}
#[test]
fn a_folder_without_songs_says_so() {
    let mut r = rig();
    r.demo.songs.iter_mut().filter(|s| s.folder == 3).for_each(|s| s.folder = 0);
    r.shelf(4);
    r.tap_name("row", "녹음");
    assert_eq!((r.names("row"), r.names("empty")), (vec![KOREAN.up.to_string()], vec![KOREAN.bare.to_string()]));
    // below the way up, not over it
    let up = r.place("row", KOREAN.up);
    assert!(r.place("empty", KOREAN.bare).y >= up.y + up.h);
    r.tap_name("row", KOREAN.up);
    assert!(r.names("row").len() > 2);
}
#[test]
fn chosen_songs_keep_their_numbers_when_the_library_grows() {
    let mut r = desk();
    r.frame(Some((10.0, 50.0)));
    r.wait(400);
    r.view.screens.asked = Some(vec![4, 7, 9]);
    r.view.moved(&|k| match k {
        Kind::Song(7) => None,
        Kind::Song(i) => Some(Kind::Song(i + 100)),
        k => Some(k),
    });
    assert_eq!(r.view.screens.asked.as_deref(), Some(&[104, 109][..]));
}
/// A folder opened from its second row has its second row chosen: the same number, another record above
#[test]
fn the_record_above_is_another_one_in_another_folder() {
    let mut r = rig();
    r.shelf(4);
    r.press(Keys::DOWN);
    r.wait(2000);
    r.demo.status.date.sec = 0;
    let (chosen, shelf) = (r.view.screens.list.chosen, r.view.screens.shelf);
    r.press(Keys::A);
    r.wait(1000);
    assert_ne!(r.view.screens.shelf, shelf);
    assert_eq!(r.view.screens.list.chosen, chosen);
    let name = |r: &mut Rig| r.view.screens.crates.held().to_string();
    let before = name(&mut r);
    r.seen("row");
    r.wait(500);
    assert_eq!(before, name(&mut r));
}
#[test]
fn a_larger_library_leaves_the_list_where_it_was() {
    let mut r = rig();
    r.shelf(1);
    r.drag((100.0, 180.0), (100.0, 60.0), 200);
    r.wait(2000);
    let row = r.seen("row")[2].1;
    r.tap_on(row);
    let chosen = r.chosen("row");
    let (front, settings) = (r.view.screens.list.first(), r.demo.settings);
    assert!(front > 4 && !chosen.is_empty());
    r.demo = Demo::large(3000);
    (r.demo.settings, r.demo.state, r.demo.stamp) = (settings, Playing::Paused, 2);
    r.view.moved(&Some);
    r.wait(100);
    assert!(r.view.screens.list.first() > front);
    assert_eq!(r.chosen("row"), chosen);
    // everything it knew is gone
    r.demo = Demo::empty();
    (r.demo.settings, r.demo.stamp) = (settings, 3);
    r.view.moved(&|_| None);
    r.wait(100);
    assert_eq!((r.names("row").len(), r.names("empty").len()), (0, 1));
}
/// The shell reads the library before pictures that nobody sees yet
#[test]
fn the_pictures_of_the_drawer_can_wait_until_it_is_open() {
    let mut r = rig();
    let drawer = r.view.screens.drawer.group();
    let seen = |r: &Rig| {
        let (all, now) = r.view.groups();
        (all.contains(&drawer), all[..now].contains(&drawer), all[..now].contains(&r.view.screens.theme.group()))
    };
    assert_eq!(seen(&r), (true, false, true));
    r.tap_on(at::TABS[3]);
    r.wait(1_000);
    assert_eq!(seen(&r), (true, true, true));
}
#[test]
fn a_saver_comes_and_goes() {
    let mut r = rig();
    r.demo.settings[Setting::Dim as usize] = 30;
    r.demo.settings[Setting::Saver as usize] = 1;
    r.tap_on(at::TABS[4]);
    r.wishes();
    // its pictures are asked for in time
    r.wait(10_000);
    assert!(!r.view.groups().0.contains(&art::SAVERS));
    r.wait(10_000);
    assert!(r.view.groups().0.contains(&art::SAVERS));
    r.wait(9_800);
    assert!(r.view.lower() && r.view.lights());
    r.wait(1_000);
    assert!(r.view.lights() && r.view.lower());
    // the line below goes, then the light
    r.wait(6_000);
    assert!(r.view.lights() && !r.view.lower());
    assert_eq!(r.idle(3_000).1, 0);
    // a button brings back the page and does nothing else
    r.press(Keys::A);
    assert!(r.view.lower());
    assert_eq!((r.view.screens.page, r.wishes()), (Page::Settings, vec![]));
    assert_eq!(r.idle(2_000), (0, 0));
    // so does a finger on a tab
    r.wait(32_000);
    r.tap_on(at::TABS[0]);
    assert_eq!(r.view.screens.page, Page::Settings);
    // X also switches it off and says so
    r.wait(32_000);
    r.press(Keys::X);
    assert_eq!(r.wishes(), [Intent::Set(Setting::Saver, 0)]);
    assert_eq!((r.view.screens.page, r.view.screens.part), (Page::Settings, 0));
    assert_eq!(r.names("note"), [KOREAN.saver_off]);
    r.wait(32_000);
    assert!(!r.view.lights());
}
/// Another song begins while a saver stands, and its name needs letters from a second font file: they come a moment later, and
/// the saver is drawn again although nothing else on it changes.
#[test]
fn a_saver_gets_its_letters() {
    let mut r = rig();
    let second = |f: Font| {
        let name = ["more-small", "more-body", "", "more-title", "more-pen"][f as usize];
        std::fs::read(format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"))).unwrap()
    };
    for f in [Font::Small, Font::Body, Font::Title] {
        let file = second(f);
        r.view.more(f, &file[..ft_draw::Type::head(*file.first_chunk().unwrap()).unwrap()]).unwrap();
    }
    r.demo.settings[Setting::Dim as usize] = 30;
    for saver in 1..=6 {
        r.demo.settings[Setting::Saver as usize] = saver;
        r.press(Keys::A);
        r.demo.songs.iter_mut().for_each(|s| s.name = "봄날".into());
        r.wait(32_000);
        assert!(r.view.guard.is_some());
        r.demo.songs.iter_mut().for_each(|s| s.name = ["\u{905}\u{915}", "\u{995}\u{996}"][saver as usize % 2].into());
        r.demo.stamp += 1;
        r.wait(900);
        let (needs, points) = (r.view.missing(), r.view.top.verts.len());
        for n in &needs {
            let file = second(n.font);
            r.view.found(*n, file[n.at as usize..][..n.len as usize].to_vec());
        }
        r.due = 0;
        let fresh = r.frame(None);
        assert_eq!(r.view.missing(), [], "saver {saver}");
        assert!(needs.is_empty() || fresh.top && r.view.top.verts.len() > points, "saver {saver}");
        assert!(saver != 2 || !needs.is_empty(), "the card tells the name");
    }
}
/// The pictures of a theme may come late, when a saver is already up. It keeps its screens, and the theme is there after it.
#[test]
fn a_theme_waits_for_the_end_of_a_saver() {
    fn make(n: i32) -> Box<dyn skin::Theme> {
        Box::new(Plain::of(if n == 1 { art::LAGOON } else { art::UI }))
    }
    let mut r = rig();
    r.view = View::with(fonts(), make).unwrap();
    r.demo.settings[Setting::Dim as usize] = 30;
    r.demo.settings[Setting::Saver as usize] = 1;
    r.wait(31_000);
    assert!(r.view.guard.is_some() && r.view.lower());
    r.demo.settings[Setting::Theme as usize] = 1;
    r.wait(100);
    assert!(!r.view.top.verts.is_empty() && !r.view.bottom.verts.is_empty());
    r.press(Keys::A);
    r.wait(100);
    assert!(r.view.guard.is_none() && r.view.screens.theme.group() == art::LAGOON);
}
/// The leaves of the clock are heard in a silent room, never in the middle of a song.
#[test]
fn a_saver_keeps_quiet_while_music_plays() {
    for (state, heard) in [(Playing::Paused, true), (Playing::Yes, false)] {
        let mut r = rig();
        r.demo.settings[Setting::Dim as usize] = 30;
        r.demo.settings[Setting::Saver as usize] = 1;
        r.demo.state = state;
        r.wait(35_000);
        r.sounds = 0;
        for min in 1..4 {
            r.demo.status.date.min = min;
            r.wait(1_000);
        }
        assert_eq!(r.sounds > 0, heard, "{state:?}: {} sounds", r.sounds);
    }
}
#[test]
fn how_long_a_saver_stays() {
    let mut r = rig();
    let long = 31 * 60_000;
    r.demo.settings[Setting::Saver as usize] = 1;
    // never dark
    r.wait(59_000);
    assert!(r.view.lower());
    r.wait(10_000);
    assert!(!r.view.lower() && r.view.lights());
    r.wait(long);
    assert!(r.view.lights());
    r.press(Keys::B);
    r.demo.settings[Setting::Dim as usize] = 30;
    r.wait(long);
    assert!(!r.view.lights());
    // on after the dark comes the page
    r.press(Keys::B);
    assert!(r.view.lower());
    r.demo.status.charging = true;
    r.wait(long);
    assert!(r.view.lights() && !r.view.lower());
    // Charging only prevents automatic darkness. START still turns off both screens.
    r.wishes();
    r.press(Keys::START);
    assert!(!r.view.lights() && !r.view.lower());
    r.press(Keys::A);
    assert!(r.view.lights() && r.view.lower());
    assert_eq!(r.wishes(), []);
}
#[test]
fn a_water_clock_without_a_timer_matches_the_selection() {
    use scene::saver::Kind as Saver;
    for charging in [false, true] {
        let mut r = rig();
        r.demo.settings[Setting::Saver as usize] = 7;
        r.demo.settings[Setting::Dim as usize] = if charging { 30 } else { 0 };
        r.demo.status.sleep = None;
        r.demo.status.after_song = false;
        r.demo.status.charging = charging;
        let wait = if charging { 30_000 } else { 60_000 };
        r.wait(wait - 2000);
        assert!(r.view.guard.is_none());
        r.wait(10_000);
        assert_eq!(r.view.guard.as_ref().unwrap().kind(), Saver::Water);
        assert!(r.view.lights() && !r.view.lower());
        r.press(Keys::B);
        assert!(r.view.guard.is_none() && r.view.lower());
        r.wait(wait + 1000);
        assert_eq!(r.view.guard.as_ref().unwrap().kind(), Saver::Water);
        assert_eq!(r.demo.settings[Setting::Saver as usize], 7);
    }
}

/// When the timer runs out its last drop sounds once and the water keeps telling wall time.
#[test]
fn the_water_clock_stays_after_the_timer_runs_out() {
    use scene::saver::Kind as Saver;
    let mut r = rig();
    r.demo.settings[Setting::Saver as usize] = 7;
    (r.demo.status.sleep, r.demo.state) = (Some(2), Playing::Yes);
    let kind = |r: &Rig| r.view.guard.as_ref().map(|g| g.kind());
    r.wait(70_000);
    assert_eq!(kind(&r), Some(Saver::Water));
    r.demo.status.sleep = Some(1);
    r.wait(10_000);
    (r.demo.status.sleep, r.demo.state) = (None, Playing::Paused);
    r.wait(2_000);
    assert_eq!(kind(&r), Some(Saver::Water));
    r.wait(6_000);
    assert_eq!(kind(&r), Some(Saver::Water));
    // and the light below stayed out meanwhile
    assert!(!r.view.lower());
    r.demo.status.date.sec = 0;
    r.wait(2_000);
    assert_eq!(r.idle(20_000), (0, 0));
}
/// The next song comes over the one before, together with its cover, and then nothing moves any more.
#[test]
fn another_song_comes_over_the_one_before() {
    let mut r = rig();
    r.demo.settings[Setting::Saver as usize] = 2;
    r.demo.cover = true;
    r.wait(70_000);
    let covers = |r: &Rig, t: Tex| {
        r.view.top.cmds.iter().filter(|c| matches!(c, ft_draw::Cmd::Tris { tex, .. } if *tex == t)).count()
    };
    assert_eq!((covers(&r, Tex::COVER), covers(&r, Tex::COVER_OLD)), (1, 0));
    r.demo.status.date.sec = 0;
    let album = r.demo.now().album;
    r.demo.at = (0..r.demo.queue.len())
        .find(|&i| {
            r.demo.at = i;
            r.demo.now().album != album
        })
        .unwrap();
    r.wait(100);
    assert_eq!((covers(&r, Tex::COVER), covers(&r, Tex::COVER_OLD)), (1, 1));
    r.wait(100);
    let half = r.idle(600).0;
    assert!((5..20).contains(&half), "{half}");
    assert_eq!((covers(&r, Tex::COVER), covers(&r, Tex::COVER_OLD)), (1, 0));
    assert_eq!(r.idle(20_000), (0, 0));
}
#[test]
fn savers_are_chosen_by_sight() {
    let mut r = rig();
    r.tap_on(at::TABS[4]);
    let i = r.view.screens.lines.iter().position(|l| matches!(l, Line::Open(Sheets::Saver, ..))).unwrap() as u32;
    r.view.screens.set.choose(i, true);
    r.press(Keys::RIGHT);
    assert_eq!(r.on("choice"), ["끔"]);
    assert_ne!(r.view.screens.above(), Above::Saver);
    let all = r.seen("choice");
    assert!(all.len() == 8 && all.iter().all(|c| c.1.h >= 28.0 && at::PAPER.inset(-3.0).has(c.1.x, c.1.y + c.1.h)));
    r.tap_name("choice", KOREAN.savers[3]);
    assert_eq!(r.wishes(), [Intent::Set(Setting::Saver, 3)]);
    assert_eq!(r.view.screens.above(), Above::Saver);
    let shown = |r: &Rig| r.view.screens.saver.as_ref().map(|s| s.kind());
    r.press(Keys::RIGHT);
    assert_eq!((shown(&r), r.wishes()), (Some(scene::saver::Kind::Water), vec![]));
    r.press(Keys::A);
    assert_eq!(r.wishes(), [Intent::Set(Setting::Saver, 7)]);
    r.press(Keys::DOWN);
    assert_eq!((shown(&r), r.view.screens.above() == Above::Saver), (None, false));
    r.press(Keys::B);
    assert_ne!(r.view.screens.above(), Above::Saver);
}

/// A page that does what its number and the pen say, and writes down what happens to it
struct Leaf {
    number: u8,
    back: bool,
    want: Option<toy::Want>,
}
thread_local!(static LOG: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) });
fn log(s: String) {
    LOG.with(|l| l.borrow_mut().push(s));
}
fn logged() -> String {
    LOG.with(|l| core::mem::take(&mut *l.borrow_mut())).join(", ")
}
fn leaf(number: u8) -> Option<Box<dyn toy::Toy>> {
    (number < 200).then(|| Box::new(Leaf { number, back: false, want: None }) as Box<dyn toy::Toy>)
}
impl toy::Toy for Leaf {
    fn group(&self) -> u16 {
        0
    }
    fn step(&mut self, _: &scene::Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        use toy::{Given, Want};
        self.back = i.keys.has(Keys::B);
        self.want = i.touch.filter(|_| i.now % 16 == 0).and_then(|(x, _)| {
            Some(match x as i32 / 40 {
                0 => Want::Songs,
                1 => Want::Picture,
                2 => Want::Page(self.number + 1, Given::Text("hello".into())),
                3 => Want::Page(255, Given::Nothing),
                _ => return None,
            })
        });
        if i.keys.has(Keys::A) {
            out.push(Intent::Toggle);
        }
        i.touch.is_some()
    }
    fn top(&mut self, _: &scene::Moment, l: &mut List, _: &mut Type) {
        l.sprite(
            &ft_draw::Sprite { tex: ft_draw::Tex::page(3), x: 0, y: 0, w: 8, h: 8, scale: 1 },
            0.0,
            0.0,
            ft_draw::Rgba::WHITE,
            0.0,
        );
    }
    fn bottom(&mut self, _: &scene::Moment, _: &mut List, _: &mut Type) {}
    fn back(&self) -> bool {
        self.back
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        log(format!("{} leaves", self.number));
    }
    fn uploads(&mut self, out: &mut Vec<ft_draw::Upload>) {
        let what = if self.back {
            ft_draw::Fill::Drop
        } else {
            ft_draw::Fill::Make { w: 8, h: 8, clear: true, smooth: false }
        };
        out.push(ft_draw::Upload { tex: ft_draw::Tex::page(3), what });
    }
    fn wants(&mut self) -> Option<toy::Want> {
        self.want.take()
    }
    fn given(&mut self, g: toy::Given) {
        log(format!("{} gets {g:?}", self.number));
    }
    fn answer(&mut self) -> toy::Given {
        toy::Given::File(format!("/{}.png", self.number))
    }
    fn may_dim(&self) -> bool {
        self.number != 101
    }
}
/// The drawer is open and page 100 lies on it.
fn desk() -> Rig {
    let mut r = rig();
    r.view.furnish(leaf, None);
    r.tap_on(at::TABS[3]);
    assert_eq!(r.view.screens.page, Page::Drawer);
    r.view.screens.take_out(100, toy::Given::Nothing);
    r.due = 0;
    r.wait(400);
    r.view.uploads();
    logged();
    r
}
#[test]
fn picked_photos_go_back_to_the_original_song_or_album() {
    for album in [false, true] {
        let mut r = rig();
        r.view.furnish(leaf, None);
        let id = r.demo.jacket(album).unwrap().0;
        r.tap_on(at::SMALL[3]);
        r.tap_name("choice", "표지");
        assert_eq!(r.names("choice"), ["곡 표지", "앨범 표지", "곡 표지", "앨범 표지"]);
        r.press(Keys::B);
        assert_eq!(r.chosen("choice"), "표지");
        r.press(Keys::A);
        r.wait(400);
        r.tap_name("choice", if album { "앨범 표지" } else { "곡 표지" });
        r.wait(400);
        assert!(logged().contains("gets Choose"));
        assert_eq!(r.view.screens.page, Page::Drawer);
        r.press(Keys::B);
        r.wait(400);
        assert_eq!(r.view.screens.page, Page::Play);
        assert!(r.wishes().contains(&Intent::Jacket(album, id, Some(format!("/{}.png", toy::PICTURES)))));
        logged();
    }
}
#[test]
fn lyrics_are_timed_from_the_player() {
    let mut r = rig();
    r.view.furnish(leaf, None);
    r.tap_on(at::SMALL[3]);
    r.tap_name("choice", "가사 맞추기");
    r.wait(400);
    assert_eq!((r.view.screens.page, r.view.screens.out.len()), (Page::Drawer, 1));
    r.press(Keys::B);
    r.wait(100);
    // back where one was, and nothing lies about in the drawer
    assert_eq!((r.view.screens.page, r.view.screens.out.len()), (Page::Play, 0));
}
/// Music that is paused and a toy that lies still: nothing else asks for the pictures in which the button is let go.
#[test]
fn the_bar_of_a_toy_at_rest_answers_at_once() {
    for number in 0..32 {
        if toy::toy(number).is_none() {
            continue;
        }
        let mut r = rig();
        r.view.furnish(toy::toy, None);
        r.tap_on(at::TABS[3]);
        r.view.screens.take_out(number, toy::Given::Nothing);
        r.due = 0;
        r.wait(20_000);
        r.wishes();
        r.hold(294.0, 226.0, 110);
        r.wait(100);
        assert_eq!(r.wishes(), [Intent::Toggle], "thing {number}");
    }
}
#[test]
fn pages_open_pages() {
    let mut r = desk();
    let tex = |r: &mut Rig| {
        r.frame(None);
        r.view
            .uploads()
            .iter()
            .filter(|u| u.tex.0 & 0xFF >= 96)
            .map(|u| (u.tex, matches!(u.what, ft_draw::Fill::Drop)))
            .collect::<Vec<_>>()
    };
    r.frame(Some((100.0, 50.0)));
    r.frame(None);
    assert_eq!(logged(), "101 gets Text(\"hello\")");
    // each has pictures of its own
    r.frame(Some((200.0, 200.0)));
    let own = tex(&mut r);
    assert!(own.contains(&(ft_draw::Tex::page(3).raised(1), false)), "{own:?}");
    // a page that does not exist
    r.frame(Some((150.0, 50.0)));
    r.frame(None);
    assert_eq!(logged(), "101 gets Nothing");
    // not deeper than the pictures reach
    for _ in 0..4 {
        r.frame(Some((100.0, 50.0)));
        r.frame(None);
    }
    assert!(logged().ends_with("103 gets Text(\"hello\"), 103 gets Nothing, 103 gets Nothing"));
    assert_eq!(r.view.screens.out.len(), 4);
    // and back, one after the other; its pictures go only when the last trace of it has gone
    r.keys = Keys::B;
    r.frame(None);
    r.keys = Keys(0);
    assert_eq!(logged(), "103 leaves, 102 gets File(\"/103.png\")");
    let gone = (ft_draw::Tex::page(3).raised(3), true);
    assert!(!tex(&mut r).contains(&gone));
    let later: Vec<_> = (0..40).flat_map(|_| tex(&mut r)).collect();
    assert!(later.contains(&gone), "{later:?}");
    r.press(Keys::B);
    r.press(Keys::B);
    r.press(Keys::B);
    assert_eq!(r.view.screens.out.len(), 0);
    assert_eq!(r.view.screens.page, Page::Drawer);
}
#[test]
fn a_page_asks_for_songs() {
    let mut r = desk();
    r.frame(Some((10.0, 50.0)));
    r.wait(400);
    assert_eq!(r.view.screens.page, Page::Shelf);
    r.shelf(0);
    r.wishes();
    let rows = r.names("row");
    r.tap_name("row", &rows[1]);
    r.press(Keys::A);
    assert_eq!(r.view.screens.asked.as_deref().map(<[u32]>::len), Some(1), "pushed once, the second touch chose it");
    // nothing of that reaches the player
    assert_eq!(r.wishes(), []);
    r.press(Keys::B);
    r.wait(400);
    assert_eq!(r.view.screens.page, Page::Drawer);
    let l = logged();
    assert!(l.starts_with("100 gets Songs([") && !l.contains(", 100"), "{l}");
    // none
    r.frame(Some((10.0, 50.0)));
    r.wait(400);
    r.tap_on(at::TABS[3]);
    assert_eq!(logged(), "100 gets Nothing");
    assert_eq!(r.wishes(), []);
}
#[test]
fn a_page_keeps_the_light_on() {
    let mut r = desk();
    r.demo.settings[Setting::Dim as usize] = 30;
    r.wait(200);
    r.frame(Some((100.0, 50.0)));
    r.wait(35_000);
    assert!(r.view.lights(), "101 may not dim");
    r.press(Keys::B);
    r.wait(35_000);
    assert!(!r.view.lights());
}
#[test]
fn a_page_comes_back_after_a_restart() {
    let r = desk();
    let place = r.view.save();
    let mut new = rig();
    new.view.furnish(leaf, None);
    new.view.restore(&place);
    new.wait(400);
    assert_eq!(logged(), "100 gets Nothing");
    assert_eq!(new.view.screens.out.len(), 1);
}
#[test]
fn the_hand_pours_the_sleep_timer() {
    use crate::screens::{LEVEL, MINUTES};
    let mut r = rig();
    r.press(Keys::X);
    r.tap_name("choice", KOREAN.sleep);
    assert_eq!((r.view.screens.above(), r.on("choice")), (Above::Saver, vec!["끔".into()]));
    let (x, y) = (LEVEL.middle().0, |min: f32| MINUTES.0 + (MINUTES.1 - MINUTES.0) * min / 90.0);
    // while it is held only the water moves
    r.drag((x, y(0.0)), (x, y(42.0)), 300);
    r.hold(x, y(42.0), 100);
    assert_eq!((r.view.screens.level, r.wishes()), (Some(42), vec![]));
    r.wait(100);
    assert_eq!((r.view.screens.level, r.wishes()), (None, vec![Intent::Sleep(Some(42))]));
    assert_eq!(r.on("choice").len(), 0);
    // beyond both ends
    r.drag((x, y(42.0)), (x, 239.0), 200);
    r.wait(50);
    assert_eq!((r.wishes(), r.on("choice")), (vec![Intent::Sleep(None)], vec!["끔".into()]));
    r.drag((x, y(42.0)), (x, 0.0), 200);
    r.wait(50);
    assert_eq!((r.wishes(), r.on("choice")), (vec![Intent::Sleep(Some(90))], vec!["90분".into()]));
    // the pad goes to the next five minutes
    r.demo.status.sleep = Some(37);
    r.press(Keys::RIGHT);
    r.press(Keys::LEFT);
    r.press(Keys::LEFT);
    assert_eq!(r.wishes(), [40, 35, 30].map(|m| Intent::Sleep(Some(m))));
    r.demo.status.sleep = Some(4);
    r.press(Keys::LEFT);
    r.press(Keys::LEFT);
    assert_eq!(r.wishes(), [Intent::Sleep(None), Intent::Sleep(None)]);
    // nobody moves, the timer is off: nothing is drawn
    r.wait(1000);
    assert_eq!(r.idle(3000), (0, 0));
}
/// A strip is at most 300 points wide, 30 of them are its ends
#[test]
fn what_the_player_says_fits_its_strip() {
    let r = rig();
    for (w, n) in [1, 2].iter().flat_map(|l| crate::demo::notes().into_iter().map(|n| (words::words(*l), n))) {
        let text = w.note(&n);
        let wide = r.view.letters.width(Font::Body, &text);
        assert!(wide <= 270, "{text} takes {wide} points");
    }
}
/// Supply the packed language folder to exercise every translation, including right-to-left text.
#[test]
fn headset_settings_and_player_notifications_fit() {
    use std::{env, fs, path::Path};
    let r = rig();
    let words_dir = env::var_os("FT_ROOM_WORDS");
    let row = Rect::new(10.0, 0.0, 300.0, 28.0);
    for (id, lang) in ft_text::tongue::ALL.iter().enumerate() {
        let w = if id < 2 {
            words::words(id as i32 + 1)
        } else {
            let Some(path) = &words_dir else { break };
            let bytes = fs::read(Path::new(path).join(format!("{}.ftw", lang.code))).unwrap();
            words::Words::load(lang, &bytes).unwrap()
        };
        for kind in [Note::RemoteMic, Note::RemoteUnavailable, Note::Scanned(0, 0)] {
            let note = w.note(&kind);
            assert!(!note.trim().is_empty(), "empty notification in {}", lang.code);
            let width = r.view.letters.width(Font::Body, &note);
            assert!(width <= 270, "{} {note} takes {width} points", lang.code);
        }
        for (large, font) in [(false, Font::Body), (true, Font::Title)] {
            for name in [w.pause_on_unplug, w.headset_remote] {
                let width = r.view.letters.width(font, name) as f32;
                let cells = |names: &[&str]| crate::kit::cells(&r.view.letters, large, row, names)[0].x - row.x;
                // The screen can open a sheet if both choices cannot be shown next to the label.
                if width + 14.0 > cells(&[w.off, w.on]) {
                    for value in [w.off, w.on] {
                        assert!(width + 28.0 <= cells(&[value]), "{} {name} {value} large={large}", lang.code);
                    }
                }
            }
        }
    }
}
/// The name of a setting stands whole beside its values, in both languages and sizes
#[test]
fn settings_have_room() {
    let mut r = rig();
    r.demo.credits.unlocked = true;
    r.demo.status.wide = true;
    let mut bad = vec![];
    for (language, large) in [(1, false), (1, true), (2, false), (2, true)] {
        r.demo.settings[Setting::Language as usize] = language;
        r.demo.settings[Setting::Letters as usize] = large as i32;
        let w = crate::words::words(language);
        let font = if large { Font::Title } else { Font::Body };
        for part in 0..4 {
            for line in sheets::lines(part, &r.demo, w, "") {
                let (name, mut sets) = match line {
                    Line::Pick(_, name, values, _) => (name, vec![values]),
                    Line::Few(..) => unreachable!("only for languages that need more room"),
                    Line::Open(Sheets::Saver, name, _) => (name, w.savers.iter().map(|v| vec![*v]).collect()),
                    Line::Open(Sheets::Guise, name, _) => (name, w.guises.iter().map(|v| vec![*v]).collect()),
                    Line::Open(Sheets::Eq, name, _) => (name, w.eqs.iter().map(|v| vec![*v]).collect()),
                    Line::Button(_, name, _) => {
                        (name, (0..crate::model::DUTIES).map(|d| vec![crate::screens::duty::name(w, d)]).collect())
                    }
                    Line::Open(Sheets::Language, name, _) => {
                        (name, ft_text::tongue::ALL.iter().map(|t| vec![t.name]).chain([vec![w.system]]).collect())
                    }
                    Line::Open(_, name, _) => {
                        (name, skin::offers().iter().map(|o| vec![o.1[(language == 2) as usize]]).collect())
                    }
                    Line::Rescan(name) => (w.music, vec![vec![name]]),
                    Line::Again(name, what) | Line::Credit(name, what, _) => (name, vec![vec![what]]),
                    Line::Fact(name, value) => {
                        // Lagoon reserves 88 points even for a row without a heading.
                        let width = r.view.letters.width(font, &value);
                        assert!(width <= 212, "{name} {value} takes {width} points");
                        continue;
                    }
                };
                let at = Rect::new(10.0, 0.0, 300.0, 28.0);
                let wide = r.view.letters.width(font, name) as f32;
                // 14 more for the arrow of a value that opens a sheet
                sets.retain(|v| {
                    let more = if v.len() == 1 { 14.0 } else { 0.0 };
                    crate::kit::cells(&r.view.letters, large, at, v)[0].x - at.x - 14.0 - more < wide
                });
                bad.extend(sets.into_iter().map(|v| (name, v)));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
/// The pages of letters as the picture chip has them
#[derive(Default)]
struct Letters(Vec<Vec<u8>>);
impl Letters {
    fn take(&mut self, uploads: Vec<Upload>) {
        for u in uploads {
            let ft_draw::Fill::Letters { x, y, w, h, rows } = u.what else { continue };
            let page = u.tex.0 as usize;
            if self.0.len() <= page {
                self.0.resize(page + 1, vec![0; 256 * 256]);
            }
            for (i, row) in rows.chunks(w as usize).enumerate().take(h as usize) {
                let at = (y as usize + i) * 256 + x as usize;
                self.0[page][at..][..row.len()].copy_from_slice(row);
            }
        }
    }
    /// The sum of all letters that a list shows
    fn sum(&self, l: &List) -> u32 {
        l.cmds.iter().fold(0, |mut sum, c| {
            let ft_draw::Cmd::Tris { tex, first, count, .. } = *c else { return sum };
            let Some(page) = self.0.get(tex.0 as usize).filter(|p| !p.is_empty() && tex.0 > 0) else { return sum };
            for v in l.verts[first as usize..][..count as usize].chunks(6) {
                let [a, b] = [&v[0], &v[5]].map(|v| (v.u as usize / 16, v.v as usize / 16));
                (a.1..b.1).for_each(|y| sum = ft_base::crc32(sum, &page[y * 256 + a.0..y * 256 + b.0]));
            }
            sum
        })
    }
}
#[test]
fn letters_that_give_way_take_no_picture_with_them() {
    let mut demo = Demo::large(600);
    let mut all = (0..11172).cycle().step_by(37).filter_map(|i| char::from_u32(0xAC00 + i));
    demo.songs.iter_mut().for_each(|s| s.name = all.by_ref().take(12).collect());
    let mut r = Rig::new(demo);
    let mut chip = Letters::default();
    r.shelf(1);
    let y = r.view.screens.field(&r.demo).0.y + 6.0;
    chip.take(r.view.uploads());
    let mut sums = [chip.sum(&r.view.top), chip.sum(&r.view.bottom)];
    let (mut still, mut begun) = (0, 0);
    for i in 0..1200 {
        // the finger pulls the list down again and again
        let fresh = r.frame((i % 20 < 14).then_some((100.0, y + (i % 20) as f32 * 9.0)));
        chip.take(r.view.uploads());
        let now = [chip.sum(&r.view.top), chip.sum(&r.view.bottom)];
        for (s, fresh) in [fresh.top, fresh.bottom].into_iter().enumerate() {
            assert!(fresh || now[s] == sums[s], "screen {s}, frame {i}: other letters in a picture that stands");
        }
        still += !fresh.top as u32;
        begun += (fresh.top && fresh.bottom) as u32;
        sums = now;
    }
    assert!(still > 100 && begun > 0, "{still} {begun}");
}
/// Letters gave way in the last picture that was made: that alone is no reason to make another one.
#[test]
fn letters_gave_way_and_then_all_is_quiet() {
    let mut r = Rig::new(Demo::large(600));
    r.shelf(1);
    r.idle(3_000);
    let mut all = (0..11172).cycle().step_by(37).filter_map(|i| char::from_u32(0xAC00 + i));
    let mut lost = 0;
    for i in 0..200 {
        r.demo.songs.iter_mut().for_each(|s| s.name = all.by_ref().take(6).collect());
        r.view.again();
        r.due = 0;
        r.frame(None);
        lost += r.view.letters.lost() as u32;
        r.wait(60);
        assert_eq!(r.idle(100), (0, 0), "{i}, {lost}");
    }
    assert!(lost > 0);
}
/// Another language is chosen while a page stands there: after that no word of the old one is left, neither below nor on the
/// signs, labels and cards above. The letters are the same as if the page had been opened in the new language.
#[test]
fn a_change_of_language_leaves_no_word_behind() {
    crate::themes::show_drafts();
    let mut left = vec![];
    for theme in 0..crate::themes::FIRST + crate::themes::ALL.len() as i32 {
        let sums = [2, 1].map(|before| {
            let mut demo = Demo::new();
            demo.settings[Setting::Opening as usize] = 0;
            demo.settings[Setting::Theme as usize] = theme;
            demo.settings[Setting::Language as usize] = before;
            demo.state = Playing::Paused;
            let mut r = Rig { view: View::new(fonts()).unwrap(), ..Rig::new(Demo::new()) };
            (r.demo, r.now) = (demo, r.now + 1000);
            let mut chip = Letters::default();
            let mut rest = |r: &mut Rig, n: usize| {
                for _ in 0..n {
                    r.frame(None);
                    chip.take(r.view.uploads());
                }
                [chip.sum(&r.view.top), chip.sum(&r.view.bottom)]
            };
            rest(&mut r, 60);
            [0, 1, 2, 4].map(|tab| {
                r.tap_on(at::TABS[tab]);
                r.demo.settings[Setting::Language as usize] = before;
                let first = rest(&mut r, 90);
                r.demo.settings[Setting::Language as usize] = 2;
                (first, rest(&mut r, 90))
            })
        });
        for tab in 0..4 {
            let [english, korean] = [sums[0][tab], sums[1][tab]];
            assert!(english.0[1] != korean.0[1], "theme {theme}, tab {tab}: no words at all");
            for screen in 0..2 {
                if english.1[screen] != korean.1[screen] {
                    left.push((theme, tab, ["above", "below"][screen]));
                }
            }
        }
    }
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn page_fades_take_turns_and_release_the_previous_lists() {
    // No third list or additional state to keep a screen standing until its turn.
    assert_eq!(core::mem::size_of::<Option<Old>>(), core::mem::size_of::<List>() + 8);
    let mut r = rig();
    r.wait(500);
    let before = (r.view.top.verts.len(), r.view.top.verts.as_ptr());
    assert_ne!(before.0, 0);
    r.view.screens.page = Page::Shelf;
    r.due = 0;
    let first = r.frame(None);
    assert!(first.bottom && !first.top);
    assert_eq!((r.view.top.verts.len(), r.view.top.verts.as_ptr()), before);
    let second = r.frame(None);
    assert!(second.top && !second.bottom);
    // Both screens start at the same opacity even though the top waited one turn.
    let [top, bottom] = &r.view.glass;
    assert_eq!(top.old.as_ref().unwrap().t, bottom.old.as_ref().unwrap().t);
    for _ in 0..8 {
        let f = r.frame(None);
        assert_ne!(f.top, f.bottom);
    }
    r.wait(64);
    assert!(r.view.glass.iter().all(|g| g.old.is_none()));

    r.view.screens.page = Page::Queue;
    r.due = 0;
    assert!(r.frame(None).bottom);
    assert!(r.frame(Some((100.0, 80.0))).bottom);
    r.view.again();
    assert!(r.view.glass.iter().all(|g| g.old.is_none()));
    let f = r.frame(None);
    assert!(f.top && f.bottom);
}

#[test]
fn list_preparation_restarts_after_a_redraw_and_stops_at_rest() {
    let mut r = rig();
    r.wait(2000);
    assert_eq!(r.view.ahead, screens::AHEAD);
    r.view.again();
    r.due = 0;
    r.frame(None);
    assert!(r.view.ahead <= 1);
    r.wait(2000);
    assert_eq!(r.view.ahead, screens::AHEAD);
    r.tap_on(at::TABS[1]);
    r.wait(1000);
    r.view.letters.uploads();
    r.tap_on(at::TABS[2]);
    assert_eq!(r.view.screens.page, Page::Queue);
    assert!(r.view.letters.uploads().len() <= 36);
    r.wait(2000);
    assert_eq!(r.idle(3000), (0, 0));
}

#[test]
fn a_flight_takes_turns_but_the_lower_screen_follows_the_pen() {
    for number in [toy::PHONE, toy::LYING, toy::KEYS, toy::KALEIDO] {
        let mut r = rig();
        r.tap_on(at::TABS[3]);
        r.wait(500);
        r.view.screens.take_out(number, toy::Given::Nothing);
        // The small test drawer has no 3D hand. Supply just the flight as the full drawer does.
        r.view.screens.carry = Some(screens::carry::Carry::new(0.0, None));
        r.view.screens.out[0].carried = true;
        r.due = 0;
        let f = r.frame(None);
        let g = r.frame(None);
        assert_ne!(f.top, f.bottom);
        assert_eq!((f.top, f.bottom), (g.bottom, g.top));
        for x in 0..3 {
            assert!(r.frame(Some((120.0 + x as f32, 150.0))).bottom);
        }
        r.wait(400);
        assert!(r.view.screens.carry.is_none());
    }
}
