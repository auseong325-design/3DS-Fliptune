// SPDX-License-Identifier: MIT
//! The listening corner and the papers of the lower screen, drawn by the picture chip of the tests.
use super::*;
use crate::{art, demo::Demo, model::Model, scene::Moment, words::KOREAN};
use ft_draw::{Group, Type};
use ft_soft::{Chip, Image};
use std::{format, fs, path::Path};

/// All letters of the player
pub fn letters() -> Type {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    let mut t = Type::new();
    let fonts = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
    for (f, name) in fonts.into_iter().zip(["small", "body", "bold", "title", "pen"]) {
        t.add(f, fs::read(assets.join(format!("{name}.ftf"))).unwrap()).unwrap();
    }
    t
}

struct Desk {
    shop: Shop,
    demo: Demo,
    chip: Chip,
    letters: Type,
    list: List,
}
impl Desk {
    fn new(demo: Demo) -> Desk {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let read = |name: &str| fs::read(assets.join(name)).unwrap();
        let mut chip = Chip::new();
        for g in [art::SHOP, art::DEMO] {
            chip.load(g, &Group::parse(read(&format!("{}.ftg", art::GROUPS[g as usize]))).unwrap());
        }
        Desk { shop: Shop::new(), demo, chip, letters: letters(), list: List::default() }
    }
    /// What `f` draws on a page, as a picture `w` points wide
    fn seen(&mut self, page: Page, shelf: Shelf, w: usize, f: impl FnOnce(&mut Shop, &mut Pen)) -> Image {
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        self.list.clear(Rgba::BLACK);
        self.letters.begin();
        let mut p = Pen {
            list: &mut self.list,
            letters: &mut self.letters,
            words: &KOREAN,
            m: &m,
            large: false,
            page,
            shelf,
            index: 0,
            run: 0.0,
            clip: None,
            end: None,
            naming: false,
            keys: crate::keys::Face::LATIN,
            twin: ("", 0),
            wait: crate::kit::STILL,
        };
        f(&mut self.shop, &mut p);
        for u in self.letters.uploads() {
            self.chip.upload(&u);
        }
        self.chip.draw(&self.list, w, 240, 0.0)
    }
}
fn same(a: &Image, b: &Image, r: Rect) -> bool {
    let (x, y) = (r.x as usize, r.y as usize);
    (y..y + r.h as usize).all(|y| (x..x + r.w as usize).all(|x| a.at(x, y) == b.at(x, y)))
}

/// Without a song there is no star to touch, no knob on the line and no sleeve in the small player, but it is said.
#[test]
fn nothing_plays() {
    let mut d = Desk::new(Demo::empty());
    let none = Demo::empty();
    // as the page gives it
    let now = crate::Now { title: KOREAN.not_playing, ..none.now() };
    let bare = d.seen(Page::Play, Shelf::Albums, 320, |s, p| s.ground(p, Page::Play));
    let play = d.seen(Page::Play, Shelf::Albums, 320, |s, p| {
        s.ground(p, Page::Play);
        s.track(p, &now, None, Feel::default());
    });
    let (x, y) = at::STAR;
    // the words begin where the star was; left of them and above the slot is only the card
    assert!(same(&bare, &play, Rect::new(x - 12.0, y - 12.0, 6.0, 24.0)), "a star");
    assert!(same(&bare, &play, Rect::new(at::LINE.x - 2.0, at::LINE.y - 6.0, at::LINE.w, 4.0)), "a knob");
    assert!(!same(&bare, &play, Rect::new(22.0, 36.0, 150.0, 18.0)), "no words");
    let shelf = |d: &mut Desk, now: &Now| {
        d.seen(Page::Shelf, Shelf::Songs, 320, |s, p| {
            s.ground(p, Page::Shelf);
            s.mini(p, now, Feel::default());
        })
    };
    let empty = shelf(&mut d, &now);
    // where the sleeve belongs lies the wood beside it, turned over
    let wood = |y| (10..39).all(|x| empty.at(x, y) == empty.at(77 - x, y));
    assert!((204..212).all(wood), "something lies where the sleeve belongs");
}
/// What leads somewhere else stands among songs on the paper they are printed on, and as a board only among its own kind.
#[test]
fn folders_among_songs_lie_on_paper() {
    let mut d = Desk::new(Demo::new());
    let mut stuff = |shelf| {
        let mut out = (false, None);
        d.seen(Page::Shelf, shelf, 320, |s, p| {
            s.ground(p, Page::Shelf);
            let row = p.m.model.row(shelf, 0).unwrap();
            out = (s.boxed, Some((row.kind, s.stuff(p, &row))));
        });
        out
    };
    // the folder of the card has only folders in it, the first of them has one folder and songs
    let mut kinds = [Shelf::Folder(0), Shelf::Folder(1), Shelf::Album(0), Shelf::Albums].map(&mut stuff).into_iter();
    assert!(matches!(kinds.next(), Some((true, Some((Kind::Folder(_), Stuff::Divider))))));
    assert!(matches!(kinds.next(), Some((false, Some((Kind::Folder(_), Stuff::Print))))));
    assert!(matches!(kinds.next(), Some((false, Some((Kind::Song(_), Stuff::Print))))));
    assert!(matches!(kinds.next(), Some((true, Some((Kind::Album(_), Stuff::Divider))))));
}
/// A long line of the words is broken, not cut, and another one is broken anew.
#[test]
fn a_long_line_that_is_sung_is_whole() {
    let mut d = Desk::new(Demo::new());
    let long = "창문을 열면 바다가 보이던 그 방에서 우리는 밤새 라디오를 들으며 돌아오지 않을 여름을 이야기했지";
    let other = "And all the way home we were singing the song that nobody but the two of us had ever heard before";
    for s in [long, other] {
        d.seen(Page::Lyrics, Shelf::Albums, 400, |shop, p| shop.lyrics(p, ["", s, ""], 1.0));
        let parts = &d.shop.sung.1;
        assert_eq!((parts.len(), parts[0].start, parts[1].end), (2, 0, s.len()));
        assert!(s[parts[0].end..parts[1].start].trim().is_empty());
        assert!(parts.iter().all(|r| d.letters.width(Font::Bold, &s[r.clone()]) <= 360));
    }
}
