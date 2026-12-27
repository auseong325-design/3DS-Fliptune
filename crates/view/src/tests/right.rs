//! Languages that are read from the right: the same hand on the same thing does the same, and what is drawn is the English page
//! with left and right changed, field by field.
use super::*;
use crate::{
    keys::Key,
    screens::{Thing, GLASS},
    words::Words,
};
use ft_draw::{Cmd, List};
use ft_text::tongue;
use std::collections::HashSet;

/// The number in the settings of a language with English words. Only their direction is another one, so everything is as wide.
fn from_right(code: &str) -> i32 {
    let i = tongue::by_code(code).unwrap();
    words::keep(Words::load(&tongue::ALL[i], &ft_text::words::file(&[])).unwrap());
    i as i32 + 1
}
/// Two players in the same hand: English, and one with everything on the other side
struct Both {
    en: Rig,
    he: Rig,
    held: bool,
    sum: Option<f32>,
}
impl Both {
    fn new(code: &str, theme: i32, large: i32) -> Both {
        let one = |language| {
            let mut r = rig();
            r.view = View::with(fonts(), if theme < 0 { |_| Box::<Plain>::default() } else { skin::theme }).unwrap();
            for (s, v) in [(Setting::Language, language), (Setting::Letters, large), (Setting::Theme, theme.max(0))] {
                r.demo.settings[s as usize] = v;
            }
            r.demo.sort();
            r.wait(400);
            r.wishes();
            r
        };
        Both { en: one(2), he: one(from_right(code)), held: false, sum: None }
    }
    fn frame(&mut self, touch: Option<(f32, f32)>) {
        self.en.frame(touch);
        if !self.held {
            self.sum = touch.and_then(|at| self.he.view.turned_at(&self.he.demo, at));
        }
        self.held = touch.is_some();
        self.he.frame(touch.map(|(x, y)| (self.sum.map_or(x, |sum| sum - x), y)));
    }
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), ms: u32) {
        let n = (ms / 16) as i32;
        for i in 0..=n {
            let k = i as f32 / n as f32;
            self.frame(Some((from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k)));
        }
        self.wait(400);
    }
    fn wait(&mut self, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| self.frame(None));
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.drag((x, y), (x, y), 50);
    }
    fn tap_on(&mut self, r: Rect) {
        let (x, y) = r.middle();
        self.tap(x, y);
    }
    /// The same button, or for the second one the button on the other side
    fn press(&mut self, k: Keys, other: Keys) {
        self.en.press(k);
        self.he.press(other);
    }
    /// Everything that can be touched, and everything that was wished for
    fn same(&mut self, what: &str) {
        let things = |r: &Rig| {
            let mut all = vec![];
            r.view.screens.things(&r.demo, &r.view.letters, &mut |t, r| all.push((t, r)));
            all
        };
        let (en, he) = (things(&self.en), things(&self.he));
        assert_eq!(en.len(), he.len(), "{what}");
        for (a, b) in en.iter().zip(&he) {
            assert_eq!(a.0, b.0, "{what}");
            let (x, y) = (a.1.x, a.1.y + a.1.h / 2.0);
            // the nearest thing at the middle of it is the same one on both sides
            let sum = self.he.view.screens.sum(&self.he.demo, a.0);
            let there = sum.map_or(a.1, |sum| a.1.turned(sum));
            assert_eq!(there, b.1, "{what}: {:?} at {x} {y}", a.0);
        }
        assert_eq!(self.en.wishes(), self.he.wishes(), "{what}");
    }
    /// Every corner of the English page is there in the other one, in its place or on the other side of its field.
    fn drawn(&mut self, what: &str) {
        for r in [&mut self.en, &mut self.he] {
            r.view.again();
            r.due = 0;
            r.frame(None);
        }
        let (field, rows) = (self.en.view.screens.field(&self.en.demo).0, self.en.view.screens.theme.places().rows[0]);
        let of = |r: Rect| 2.0 * r.x + r.w;
        let sums = [GLASS, of(field), of(rows)].map(|sum| (sum * 16.0) as i16);
        let there: HashSet<_> = corners(&self.he.view.bottom).into_iter().collect();
        // the two say different names for their language, on a chip with a shadow
        let first = what.ends_with("part 0");
        let mut named = Rect::new(0.0, 0.0, 0.0, 0.0);
        self.en.view.screens.things(&self.en.demo, &self.en.view.letters, &mut |t, r| {
            if t == Thing::Cell(1, 0) && first {
                named = r;
            }
        });
        for (x, y, c) in corners(&self.en.view.bottom) {
            let found = there.contains(&(x, y, c)) || sums.iter().any(|sum| there.contains(&(sum - x, y, c)));
            let (x, y) = (x as f32 / 16.0, y as f32 / 16.0);
            assert!(found || (named.y - 4.0..=named.y + named.h + 4.0).contains(&y), "{what}: nothing at {x} {y}");
        }
    }
}
/// Without letters: a word comes to its place as a whole
fn corners(l: &List) -> Vec<(i16, i16, [u8; 4])> {
    let mut all = vec![];
    for c in &l.cmds {
        if let Cmd::Tris { tex, first, count, .. } = *c {
            if !(Tex::letters(0)..=Tex::letters(7)).contains(&tex) {
                all.extend(l.verts[first as usize..(first + count) as usize].iter().map(|v| (v.x, v.y, v.rgba)));
            }
        }
    }
    all
}
/// Through the pages, with a look at each
fn walk(b: &mut Both, look: &mut dyn FnMut(&mut Both, &str)) {
    look(b, "play");
    b.tap_on(at::SMALL[0]);
    b.tap(at::STAR.0, at::STAR.1);
    look(b, "repeat and star");
    b.drag((60.0, 62.0), (200.0, 62.0), 200);
    look(b, "another place in the song");
    b.tap_on(at::SMALL[3]);
    look(b, "menu");
    b.tap_on(at::TABS[0]);
    b.tap_on(at::TABS[1]);
    b.tap_on(at::TABS[1]);
    look(b, "kinds of lists");
    let songs = b.en.view.screens.sheet.as_ref().unwrap().line(1);
    b.tap_on(songs);
    look(b, "songs");
    let r = b.en.view.screens.row_place(&b.en.demo, 2);
    b.tap(r.x + 60.0, r.y + 8.0);
    look(b, "a song chosen");
    let r = b.en.view.screens.row_place(&b.en.demo, 1);
    let push = b.en.view.screens.push_place(&b.en.demo, &b.en.view.letters, r);
    b.press(Keys::UP, Keys::UP);
    b.tap_on(push);
    look(b, "a song put in");
    b.tap_on(at::TABS[2]);
    look(b, "queue");
    let r = b.en.view.screens.row_place(&b.en.demo, 4);
    b.drag((r.x + 200.0, r.y + 9.0), (r.x + 90.0, r.y + 9.0), 200);
    b.wait(700);
    look(b, "a song taken out");
    let r = b.en.view.screens.row_place(&b.en.demo, 3);
    b.drag((r.x + r.w - 14.0, r.y + 9.0), (r.x + r.w - 14.0, r.y + 40.0), 300);
    b.wait(700);
    look(b, "a song moved");
    b.tap_on(at::TABS[4]);
    for part in 0..4 {
        b.tap_on(screens::PARTS[part]);
        look(b, &format!("settings, part {part}"));
    }
    b.tap_on(at::MINI);
    look(b, "back to the song");
}
#[test]
fn a_thing_is_touched_where_it_is_seen() {
    for (code, large) in [("he", 0), ("ar", 1), ("fa", 0)] {
        let mut b = Both::new(code, -1, large);
        let mut n = 0;
        walk(&mut b, &mut |b, what| {
            b.same(what);
            n += 1;
        });
        assert_eq!(n, 16);
    }
}
#[test]
fn turned_round_again_it_is_the_english_page() {
    for (theme, _) in skin::offers() {
        let mut b = Both::new("he", theme, 0);
        walk(&mut b, &mut |b, what| b.drawn(&format!("theme {theme}, {what}")));
    }
}
/// LEFT and RIGHT go to the value that lies there, L and R to the page of a sheet on their side.
#[test]
fn buttons_go_to_their_side() {
    let mut b = Both::new("fa", -1, 0);
    b.tap_on(at::TABS[4]);
    b.press(Keys::DOWN, Keys::DOWN);
    b.press(Keys::DOWN, Keys::DOWN);
    b.same("size of the letters");
    b.press(Keys::RIGHT, Keys::LEFT);
    assert_eq!(b.he.demo.settings[Setting::Letters as usize], 1);
    b.same("large");
    b.press(Keys::LEFT, Keys::RIGHT);
    b.same("ordinary again");
    for r in [&mut b.en, &mut b.he] {
        r.view.screens.offers = || (0..20).map(|n| (n, ["Theme"; 2])).collect();
    }
    b.press(Keys::UP, Keys::UP);
    b.press(Keys::UP, Keys::UP);
    b.press(Keys::A, Keys::A);
    b.press(Keys::RIGHT, Keys::LEFT);
    b.press(Keys::DOWN, Keys::DOWN);
    b.wait(500);
    b.same("themes");
    b.press(Keys::R, Keys::L);
    b.wait(500);
    b.same("the next nine");
    b.drag((60.0, 110.0), (200.0, 110.0), 120);
    b.same("back with a finger");
    b.press(Keys::A, Keys::A);
    b.same("the fifth");
    assert_eq!(b.he.demo.settings[Setting::Theme as usize], 4);
}
/// The keys, the ring, the strip of letters and the line in the song belong to the hand and stay.
#[test]
fn what_stays() {
    let mut b = Both::new("ar", -1, 0);
    let sum = |b: &Both, t| b.he.view.screens.sum(&b.he.demo, t);
    for t in [Thing::Line, Thing::Big(0), Thing::Key(Key::Go), Thing::Letters, Thing::Ring(1), Thing::Band(3)] {
        assert_eq!(sum(&b, t), None, "{t:?}");
    }
    b.he.hold(at::BIG[2].0, at::BIG[2].1, 50);
    b.he.wait(100);
    assert_eq!(b.he.wishes(), [Intent::Next]);
}

#[test]
fn removing_with_select_follows_the_swipe_even_for_the_left_hand() {
    let mut b = Both::new("ar", -1, 1);
    for r in [&mut b.en, &mut b.he] {
        r.demo.settings[Setting::LeftHand as usize] = 1;
        r.press(Keys::DOWN);
        r.keep(Keys::SELECT, 80);
    }
    b.press(Keys::SELECT | Keys::LEFT, Keys::SELECT | Keys::RIGHT);
    for r in [&mut b.en, &mut b.he] {
        assert!(matches!(r.wishes().as_slice(), [Intent::Remove(_)]));
    }
}
