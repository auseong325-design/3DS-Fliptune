// SPDX-License-Identifier: MIT
use super::*;
use crate::{
    demo::Demo,
    keys, kit,
    model::{Kind, Model, Shelf},
    scene::Moment,
    skin::at,
    words::{self, Words},
};
use alloc::{vec, vec::Vec};
use ft_draw::{Cmd, Font, List, Nine, Sprite, Tex, Type, Vtx};

pub fn letters() -> Type {
    let mut t = Type::new();
    let all = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
    for (f, n) in all.into_iter().zip(["small", "body", "bold", "title", "pen"]) {
        let name = format!("{}/../../assets/fonts/{n}.ftf", env!("CARGO_MANIFEST_DIR"));
        t.add(f, std::fs::read(name).unwrap()).unwrap();
    }
    t
}
fn korean() -> &'static Words {
    words::words(1)
}
pub fn moment(d: &Demo, dt: f32) -> Moment<'_> {
    Moment { model: d, dt, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 }
}
/// What `f` draws, and whether a name is still moving
fn drawn(d: &Demo, page: Page, shelf: Shelf, run: f32, f: impl FnOnce(&mut Lagoon, &mut Pen)) -> (List, bool) {
    let (mut l, mut t, m) = (List::default(), letters(), moment(d, 0.0));
    l.clear(Rgba::BLACK);
    t.begin();
    let mut p = Pen {
        list: &mut l,
        letters: &mut t,
        words: korean(),
        m: &m,
        large: false,
        page,
        shelf,
        index: 0,
        run,
        clip: None,
        end: None,
        naming: false,
        keys: crate::keys::Face::LATIN,
        twin: ("", 0),
        wait: crate::kit::STILL,
    };
    f(&mut Lagoon::default(), &mut p);
    let busy = p.wait < crate::kit::STILL;
    (l, busy)
}
fn play(f: impl FnOnce(&mut Lagoon, &mut Pen)) -> List {
    drawn(&Demo::new(), Page::Play, Shelf::Albums, 0.0, f).0
}
/// The quads of a texture: their six corners each
pub fn quads(l: &List, tex: Tex) -> impl Iterator<Item = &[Vtx]> {
    let of = move |c: &Cmd| match *c {
        Cmd::Tris { tex: t, first, count, .. } if t == tex => Some((first as usize, count as usize)),
        _ => None,
    };
    l.cmds.iter().filter_map(of).flat_map(|(first, count)| l.verts[first..first + count].chunks(6))
}
/// How often a part of this picture is drawn
fn times(l: &List, s: &Sprite) -> usize {
    let inside = |v: &Vtx| {
        let (u, v) = (v.u as f32 / 16.0 - s.x as f32, v.v as f32 / 16.0 - s.y as f32);
        (0.0..=s.w as f32).contains(&u) && (0.0..=s.h as f32).contains(&v)
    };
    quads(l, s.tex).filter(|q| q.iter().all(inside)).count()
}
/// Left, top, right, bottom of all that is drawn
fn extent(l: &List) -> [f32; 4] {
    l.verts.iter().fold([999.0, 999.0, -999.0, -999.0], |e, v| {
        let (x, y) = (v.x as f32 / 16.0, v.y as f32 / 16.0);
        [e[0].min(x), e[1].min(y), e[2].max(x), e[3].max(y)]
    })
}
const UP: Feel = Feel { down: false, on: false, chosen: false, off: false, t: 0.0 };
const OFF: Feel = Feel { off: true, ..UP };

#[test]
fn a_pulled_button_shows_its_whole_word_or_none_of_it() {
    let d = Demo::new();
    for id in [crate::skin::SHOP, crate::skin::LAGOON, crate::skin::BOOK] {
        let mut th = crate::skin::theme(id);
        drawn(&d, Page::Shelf, Shelf::Lists, 0.0, |_, p| {
            let at = Rect::new(210.0, 60.0, 78.0, 24.0);
            for words in [korean(), words::words(2)] {
                p.words = words;
                for dx in 0..=84 {
                    let edge = 291.0 - dx as f32;
                    p.list.clear(Rgba::BLACK);
                    p.clip = Some(Rect::new(edge, 55.0, 320.0 - edge, 145.0));
                    p.list.clip(p.clip);
                    th.button(p, at, words.throw, UP);
                    let letters = (0..8).flat_map(|i| quads(p.list, Tex::letters(i)));
                    let mut n = 0;
                    for q in letters {
                        assert!(q.iter().all(|v| v.x as f32 >= edge * 16.0), "{id} {dx}");
                        n += 1;
                    }
                    assert!(n == words.throw.chars().filter(|&c| c != ' ').count() || n == 0 && dx < 84);
                }
            }
        });
    }
}

#[test]
fn a_sheet_is_open_as_far_as_its_choices_are_seen() {
    let at = Rect::new(64.0, 40.0, 150.0, 150.0);
    for from in [at::TABS[1], at::SMALL[3]] {
        for t in 0..=20 {
            let t = t as f32 / 20.0;
            let l = play(|th, p| th.sheet(p, at, from, t));
            let open = kit::unfold(at, from, t);
            // the shadow reaches further: 4, 1, 4 and 5 points
            assert_eq!(extent(&l), [open.x - 4.0, open.y - 1.0, open.x + open.w + 4.0, open.y + open.h + 5.0]);
        }
    }
}
#[test]
fn an_arrow_means_that_there_is_a_choice() {
    let more = |l: &List| times(l, &a::MARK_MORE);
    let tab = |name| play(|th, p| th.tabs(p, ["재생", name, "대기열", "서랍", "설정"], 1, [UP; 5]));
    assert_eq!((more(&tab("앨범 ▾")), more(&tab("목록"))), (1, 0));
    let line = Rect::new(10.0, 60.0, 300.0, 28.0);
    let value = |now| play(|th, p| th.setting(p, line, "음악", &["다시 읽기"], now, &[UP]));
    assert_eq!((more(&value(0)), more(&value(1))), (1, 0), "a button that does something opens nothing");
}
#[test]
fn names_in_the_tabs_stay_clear_of_its_edges() {
    let mut t = letters();
    for names in [korean(), words::words(2)] {
        for name in names.kinds {
            t.begin();
            let l = play(|th, p| th.tabs(p, ["", &format!("{name} ▾"), "", "", ""], 1, [UP; 5]));
            let letters: Vec<_> = (0..8).flat_map(|i| quads(&l, Tex::letters(i))).collect();
            assert_eq!(letters.len(), name.chars().count(), "{name} is cut");
            let ends = letters.into_iter().flatten().fold((i16::MAX, i16::MIN), |e, v| (v.x.min(e.0), v.x.max(e.1)));
            let tab = at::TABS[1];
            assert!(ends.0 as f32 / 16.0 >= tab.x + 1.0 && ends.1 as f32 / 16.0 <= tab.x + tab.w - 9.0, "{name}");
        }
    }
}
#[test]
fn what_can_not_be_pressed_looks_different() {
    let keys = |feel| play(|th, p| th.key(p, keys::Face::LATIN.places().last().unwrap().1, "보기", KeyKind::Go, feel));
    let seen = |l: &List, n: &Nine| times(l, &n.sprite) > 0;
    assert!(seen(&keys(OFF), &a::KEY_OFF) && !seen(&keys(UP), &a::KEY_OFF));
    // under a finger it does not go down either
    assert!(!seen(&keys(Feel { down: true, ..OFF }), &a::KEY_GREEN_DOWN));
    let big = |feel| play(|th, p| th.transport(p, Sign::Play, [feel, UP, feel]));
    assert_eq!((times(&big(OFF), &a::SIDE_OFF), times(&big(UP), &a::SIDE_OFF)), (2, 0));
    assert_eq!(times(&big(Feel { down: true, ..OFF }), &a::SIDE_DOWN), 0);
}
#[test]
fn a_line_of_the_settings_costs_two_orders() {
    let line = Rect::new(10.0, 60.0, 300.0, 28.0);
    for values in [&["라군 CD"][..], &["끔", "1", "2", "3", "4"]] {
        let l = play(|th, p| th.setting(p, line, "입체 깊이", values, 0, &[Feel { chosen: true, ..UP }; 5]));
        assert_eq!(l.cmds.len(), 2, "pictures, then letters");
    }
}
#[test]
fn a_page_of_songs_costs_no_more_orders_than_one() {
    let d = Demo::new();
    let page = |n: u32| {
        let l = drawn(&d, Page::Shelf, Shelf::Songs, 0.0, |th, p| {
            for i in 0..n {
                let at = Rect::new(24.0, 56.0 + 24.0 * i as f32, 266.0, 24.0);
                th.row(p, at, &d.row(Shelf::Songs, i).unwrap(), UP, None);
            }
        });
        l.0.cmds.len()
    };
    // pictures, two sheets of letters; a sheet more where a letter is only on that one
    assert!(page(6) <= page(1) + 2, "{} {}", page(6), page(1));
}
#[test]
fn only_the_chosen_answer_runs() {
    let mut d = Demo::new();
    d.search("ㅇㄹ");
    let long = "아주 길게 적어 넣은 이름이라서 칸보다 훨씬 더 긴 글자들로 된 노래의 제목";
    let row = |name| {
        let mut r = d.row(Shelf::Songs, 0).unwrap();
        r.name = name;
        (r, None)
    };
    for n in [2, 3, 6] {
        // the first one is short, the others are too long
        let rows: Vec<_> = (0..n).map(|i| row(if i == 0 { "짧은" } else { long })).collect();
        for (chosen, runs) in [(0, false), (1, true)] {
            let (l, busy) = drawn(&d, Page::Search, Shelf::Found, 1.5, |th, p| {
                th.answers(p, &rows, 0, n, Some(chosen));
            });
            // letters that come and go at the ends of their window are seen only where a name runs
            let soft = (0..8).flat_map(|i| quads(&l, Tex::letters(i))).any(|q| q[0].rgba[3] != q[2].rgba[3]);
            assert_eq!((busy, soft), (runs, runs), "{n} answers, {chosen} chosen");
        }
    }
}
#[test]
fn what_was_typed_is_underlined_wherever_it_stands() {
    let mut d = Demo::new();
    d.search("ㅇㄹ");
    let name = "그날 우리가 놓친 버스는 어디로";
    let gold = |part: core::ops::Range<usize>, n: u32| {
        let mut r = d.row(Shelf::Songs, 0).unwrap();
        r.name = name;
        let rows = vec![(r, Some(part)); n as usize];
        let (l, _) = drawn(&d, Page::Search, Shelf::Found, 0.0, |th, p| th.answers(p, &rows, 0, n, None));
        let lines = quads(&l, Tex::NONE).filter(|q| q[0].rgba == ink::GOLD.0).count();
        lines / n as usize
    };
    let part = |s: &str| name.find(s).map(|i| i..i + s.len()).unwrap();
    for n in [1, 2, 3, 6] {
        assert_eq!(gold(part("우리"), n), 1, "{n} answers");
        assert_eq!(gold(part("버스"), n), 1, "{n} answers");
        assert_eq!(gold(0..0, n), 0);
    }
    // over the end of the first line
    assert_eq!(gold(part("놓친 버스"), 1), 2);
}
#[test]
fn no_word_is_left_alone() {
    let t = letters();
    for (s, w) in [("No music on the card", 118.0), (words::FORMATS, 114.0), ("Empty queue", 60.0)] {
        let lines = page::even(&t, Font::Body, s, w, 4);
        let wide: Vec<_> = lines.iter().map(|r| t.width(Font::Body, &s[r.clone()])).collect();
        let (least, most) = (*wide.iter().min().unwrap(), *wide.iter().max().unwrap());
        assert!(lines.len() > 1 && most as f32 <= w && least * 5 >= most * 2, "{s}: {wide:?}");
        assert_eq!(lines.last().unwrap().end, s.len());
    }
    // too much for two lines: the first one is full, the second takes the rest
    let s = "one two three four five six seven eight nine ten";
    let lines = page::even(&t, Font::Body, s, 80.0, 2);
    assert_eq!((lines.len(), lines[1].end), (2, s.len()));
}
#[test]
fn the_foot_of_the_paper_is_free_or_printed() {
    let d = Demo::new();
    let code = |shelf| times(&drawn(&d, Page::Shelf, shelf, 0.0, |th, p| th.ground(p, Page::Shelf)).0, &a::CODE);
    assert!(d.rows(Shelf::Lists) == 4 && d.rows(Shelf::Songs) > 6);
    assert_eq!((code(Shelf::Lists), code(Shelf::Songs)), (1, 0));
}
#[test]
fn a_slider_is_as_long_as_what_it_shows() {
    let field = Rect::new(291.0, 56.0, 3.0, 144.0);
    for page in [Page::Shelf, Page::Queue, Page::Settings] {
        for (from, to) in [(0.0, 0.5), (0.5, 1.0), (0.999, 1.0), (0.0, 0.001)] {
            let (l, _) = drawn(&Demo::new(), page, Shelf::Stars, 0.0, |th, p| th.scroll(p, field, from, to));
            let e = extent(&l);
            assert!(e[1] >= field.y && e[3] <= field.y + field.h, "{e:?}");
            assert!(times(&l, &a::SLIDER.sprite) > 0);
        }
    }
}
#[test]
fn the_song_as_water() {
    let d = Demo::new();
    let draw = |v: u8, wave: &[u8]| {
        let (l, _) = drawn(&d, Page::Play, Shelf::Albums, 0.0, |th, p| {
            th.spectrum(p, at::SPECTRUM, wave, wave, &[v; 24], &[v; 24], [v; 2]);
        });
        l
    };
    let foam = |l: &List| times(l, &a::CREST);
    // silence: the water is calm. Waves of any length, none included
    assert_eq!(foam(&draw(0, &[128; 96])), 0);
    assert!(foam(&draw(200, &[60; 96])) > 200);
    for n in [0, 1, 2] {
        draw(255, &vec![255; n]);
    }
    let l = draw(255, &[0; 96]);
    let e = extent(&l);
    assert!(l.cmds.len() < 12 && l.verts.len() / 3 < 2000, "{} orders, {} corners", l.cmds.len(), l.verts.len());
    assert!(e[1] >= -20.0 && e[3] <= 260.0, "{e:?}");
}
#[test]
fn sliders_stand_on_their_values() {
    for (gain, y) in [(24, 10.0), (0, 58.0), (-24, 106.0)] {
        let l = play(|th, p| th.equalizer(p, &at::EQ, &[gain; 10], &["1k"; 10], &[UP; 10], true));
        let s = &a::FADER;
        let tops: Vec<f32> = quads(&l, s.tex)
            .filter(|q| q[0].u as f32 / 16.0 == s.x as f32 && q[0].v as f32 / 16.0 == s.y as f32)
            .map(|q| q[0].y as f32 / 16.0)
            .collect();
        // the line that is read is the tenth row of the picture
        assert_eq!(tops, [at::EQ[0].y + y - 9.0; 10]);
    }
    let off = play(|th, p| th.equalizer(p, &at::EQ, &[6; 10], &["1k"; 10], &[UP; 10], false));
    assert_eq!((times(&off, &a::FADER_OFF), times(&off, &a::FADER)), (10, 0));
}
#[test]
fn a_song_of_hours_without_a_name() {
    let d = Demo::new();
    let mut song = d.row(Shelf::Songs, 0).unwrap();
    assert!(matches!(song.kind, Kind::Song(_)));
    (song.ms, song.name) = (11 * 3_600_000, "");
    drawn(&d, Page::Search, Shelf::Found, 0.0, |th, p| th.answers(p, &[(song, None)], 0, 1, Some(0)));
}
#[test]
fn one_glass_lies_over_the_whole_verse() {
    let mut d = Demo::new();
    (d.lyrics, d.lines) = (true, vec![crate::model::Line { ms: Some(0), text: "la la la la la la ".into() }]);
    let on = Feel { on: true, ..UP };
    let high = 20.0;
    let parts = |cuts: &[Range<usize>]| -> Vec<[f32; 2]> {
        let row = |i: usize| {
            let l = drawn(&d, Page::Lyrics, Shelf::Songs, 0.0, |th, p| {
                p.index = i as u32;
                let text = &p.m.model.lyrics().unwrap()[0].text[cuts[i].clone()];
                th.line(p, Rect::new(10.0, 40.0 + high * i as f32, 300.0, high), text, on);
            });
            let glass = quads(&l.0, a::DROP.sprite.tex).flatten().map(|v| v.y as f32 / 16.0);
            glass.fold([f32::MAX, f32::MIN], |e, y| [e[0].min(y), e[1].max(y)])
        };
        (0..cuts.len()).map(row).collect()
    };
    assert_eq!(parts(std::slice::from_ref(&(0..17))), [[40.0, 60.0]]);
    assert_eq!(parts(&[0..5, 6..11, 12..17]), [[40.0, 60.0], [60.0, 80.0], [80.0, 100.0]]);
    // only its two ends are round
    let ends = |i: u32, cut: Range<usize>| {
        let l = drawn(&d, Page::Lyrics, Shelf::Songs, 0.0, |th, p| {
            p.index = i;
            let text = &p.m.model.lyrics().unwrap()[0].text[cut];
            th.line(p, Rect::new(10.0, 40.0, 300.0, high), text, on);
        });
        let v = |v: &Vtx| v.v as f32 / 16.0;
        let s = a::DROP.sprite;
        let seen: Vec<_> = quads(&l.0, s.tex).flatten().map(v).collect();
        let near = |y: u16| seen.iter().any(|v| (v - y as f32).abs() < 0.1);
        (near(s.y), near(s.y + s.h))
    };
    assert_eq!((ends(0, 0..5), ends(1, 6..11), ends(2, 12..17)), ((true, false), (false, false), (false, true)));
    assert_eq!(ends(0, 0..17), (true, true));
}
