// SPDX-License-Identifier: GPL-3.0-only
//! The pages of tools/pages, which hold everything that a list can hold, as the chip gets them. For the player itself see
//! `ft-desk --features chip`.
#[path = "../../soft/tests/common/mod.rs"]
mod common;
#[path = "../../pages/src/pages.rs"]
#[allow(dead_code)]
mod pages;

use ft_chip::{probe, Console, Report, BARE, FLAT};
use ft_draw::{Fill, Group, List, Rgba, Sprite, Tex, Upload};
use ft_view::Fresh;

const BOTH: Fresh = Fresh { top: true, bottom: true };

fn clean(what: &str, r: &Report) {
    println!("{what}: {} lists, {} draws, {} words at most", r.lists, r.draws, r.longest);
    let faults: Vec<String> = r.faults.iter().map(|(f, (n, at))| format!("{f} ({n} times, first at {at})")).collect();
    assert!(faults.is_empty(), "{what}:\n  {}", faults.join("\n  "));
}

/// What two consoles have drawn breaks no rule: if it does, the rule is wrong.
#[test]
fn the_diagnosis_app() {
    let r = probe();
    assert!(r.lists >= 12);
    clean("the diagnosis app", r);
}

#[test]
fn everything_a_list_can_hold() {
    let mut c = Console::open();
    all_pages(&mut c);
    clean("everything", &c.report());
}

/// What is drawn after the chip has stopped at more: no lamps, and at last no picture either.
#[test]
fn plainer_after_a_stop() {
    for (what, how) in [("flat", FLAT), ("bare", BARE)] {
        let mut c = Console::plain(how);
        all_pages(&mut c);
        let r = c.report();
        clean(what, &r);
        let values = |of: u16| r.settings.keys().filter(|(reg, _)| *reg == of).map(|(_, v)| *v).collect::<Vec<_>>();
        assert_eq!(values(0x8F), [0], "{what}: light");
        assert_eq!(values(0x115), [0], "{what}: depth");
        // of the first unit: the white one that stands there before the first, and letters
        assert_eq!(values(0x8E).iter().all(|kind| [3, 8].contains(kind)), how == BARE, "{what}: {:?}", values(0x8E));
    }
}
fn all_pages(c: &mut Console) {
    // the first picture of the app has nothing on it
    let mut black = List::default();
    black.clear(ft_draw::Rgba([0, 0, 0, 255]));
    assert!(c.frame("black", &black, &black, BOTH, 0.0).drawn);
    for (i, mut s) in pages::all().into_iter().enumerate() {
        c.groups(s.groups.into_iter().map(|(n, d)| (n, Group::parse(d).unwrap())).collect(), s.gone);
        c.uploads(s.uploads);
        if s.top.cameras.is_empty() {
            s.top.wide = true;
            let done = c.frame(&format!("wide {i}"), &s.top, &s.low, BOTH, 0.);
            assert!(done.drawn && !done.cut);
            s.top.wide = false;
        }
        for depth in [s.depth, 1.0, 0.0] {
            for k in 0..3 {
                let done = c.frame(&format!("page {i}, depth {depth}, {k}"), &s.top, &s.low, BOTH, depth);
                assert!(!done.cut);
            }
        }
        c.frame("upper", &s.top, &s.low, Fresh { top: true, bottom: false }, 0.5);
        c.frame("lower", &s.top, &s.low, Fresh { top: false, bottom: true }, 0.5);
        c.eyes(i % 2 == 0);
    }
}

#[test]
fn closing_camera_and_film_keeps_the_drawer() {
    let mut c = Console::open();
    let mut l = List::default();
    let drawer = [0, 1, 2, 3].map(Tex::drawer);
    c.uploads(
        drawer
            .into_iter()
            .map(|tex| Upload { tex, what: Fill::Make { w: 8, h: 8, clear: false, smooth: false } })
            .collect(),
    );
    for tex in drawer.into_iter().chain([Tex::EYE, Tex::EYE_RIGHT, Tex::FILM]) {
        let s = Sprite { tex, x: 0, y: 0, w: 8, h: 8, scale: 1 };
        l.sprite(&s, 0.0, 0.0, Rgba::WHITE, 0.0);
    }
    c.eyes(true);
    let first = c.frame("camera, film and drawer", &l, &l, BOTH, 1.0);
    assert!(first.drawn && first.refused == 0);
    assert_eq!(c.report().draws, 3 * 7);
    c.eyes(false);
    let last = c.frame("drawer alone", &l, &l, Fresh::default(), 0.0);
    assert!(last.drawn && last.refused == 0);
    assert_eq!(c.report().draws, 3 * 7 + 2 * 4);
    clean("independent pictures", &c.report());
}

#[test]
fn each_eye_sees_through_its_own_lens() {
    let mut c = Console::open();
    c.eyes(true);
    let mut l = List::default();
    l.sprite(&Sprite { tex: Tex::EYE, x: 0, y: 0, w: 8, h: 8, scale: 1 }, 0.0, 0.0, Rgba::WHITE, 0.0);
    // the place of the picture, twice for each, in the order of drawing: left, right, below
    let mut seen = |depth: f32| {
        assert!(c.frame("lens", &l, &l, BOTH, depth).drawn);
        clean("lens", &c.report());
        let rows = orders(&c.words()).into_iter().filter(|o| o[1] & 0xFFFF == 0x81);
        rows.map(|o| o[5]).collect::<Vec<_>>()
    };
    let deep = seen(1.0);
    let [left, _, right, ..] = deep[..] else { panic!("{deep:?}") };
    assert!(left != right && deep == [left, left, right, right, left, left], "{deep:?}");
    let flat = seen(0.0);
    assert_eq!(flat, [left; 4]);
}

#[test]
fn a_strip_at_the_right_and_bottom_edges() {
    let mut c = Console::open();
    let tex = Tex::page(0);
    let make = Fill::Make { w: 16, h: 16, clear: false, smooth: false };
    let point = |x, y| (x + y * 8 + 1) as u16;
    let part = Fill::Part { x: 8, y: 0, w: 8, h: 16, tiles: ft_draw::tiled(8, 16, point) };
    c.uploads(vec![Upload { tex, what: make }, Upload { tex, what: part }]);
    let mut l = List::default();
    l.sprite(&Sprite { tex, x: 0, y: 0, w: 16, h: 16, scale: 1 }, 0.0, 0.0, Rgba::WHITE, 0.0);
    assert_eq!(c.frame("edge", &l, &l, BOTH, 0.0).refused, 0);
    clean("edge", &c.report());
    let row = orders(&c.words()).into_iter().find(|o| o[1] & 0xFFFF == 0x81).unwrap();
    let address = (row[5] << 3) + 0x1000_0000; // physical to linear in pc.c
    let expected = ft_draw::tiled(16, 16, |x, y| if x < 8 { 0 } else { point(x - 8, y) });
    extern "C" {
        fn chip_piece(at: u32) -> u32;
    }
    // SAFETY: pc.c maps linear memory here. The console holds it exclusively until the next frame.
    unsafe {
        assert!(chip_piece(address) >= expected.len() as u32);
        assert_eq!(std::slice::from_raw_parts(address as usize as *const u8, expected.len()), expected);
    }
}

#[test]
fn only_borrow_aligned_pictures_inside_the_flushed_heap() {
    extern "C" {
        fn gfx_borrow(tex: u32, w: u32, h: u32, tiles: *const u16) -> bool;
        static __ctru_linear_heap: u32;
        static __ctru_linear_heap_size: u32;
    }
    let _c = Console::open();
    // SAFETY: the test owns the renderer. Borrow records addresses only, and no draw can read them.
    unsafe {
        let borrow = |at: u32| gfx_borrow(Tex::FILM.0 as u32, 16, 16, at as usize as *const u16);
        let first = __ctru_linear_heap;
        let end = first + __ctru_linear_heap_size;
        assert!(!borrow(first - 128));
        assert!(!borrow(first + 2));
        assert!(!borrow(end - 128));
        assert!(borrow(0));
    }
}

/// Numbers that are none come from a division by nothing somewhere in a page. They may cost a mesh, not the console.
#[test]
fn numbers_without_end() {
    for bad in [f32::NAN, f32::INFINITY, -f32::INFINITY, 1e30] {
        let mut c = Console::open();
        for mut s in pages::all() {
            c.groups(s.groups.into_iter().map(|(n, d)| (n, Group::parse(d).unwrap())).collect(), s.gone);
            c.uploads(s.uploads);
            if bad.is_nan() {
                let looks = s.top.looks.clone();
                for k in &mut s.top.looks {
                    k.key[1] = bad;
                }
                c.frame("bad light", &s.top, &s.low, BOTH, 1.0);
                s.top.looks = looks;
            }
            for l in [&mut s.top, &mut s.low] {
                for m in &mut l.mats {
                    m.0[1][2] = bad;
                }
            }
            c.frame("bad place", &s.top, &s.low, BOTH, 1.0);
            for l in [&mut s.top, &mut s.low] {
                for k in &mut l.cameras {
                    k.near = bad;
                }
            }
            c.frame("bad camera", &s.top, &s.low, BOTH, 1.0);
        }
        clean("numbers without end", &c.report());
    }
}

/// One value of a real list is another one, wherever it is written.
fn with(words: &[u32], reg: u32, new: impl Fn(u32) -> u32) -> Vec<u32> {
    let mut w = words.to_vec();
    let mut i = 0;
    while i + 1 < w.len() {
        let (head, more) = (w[i + 1], (w[i + 1] >> 20 & 0xFF) as usize);
        for k in 0..=more {
            if (head & 0xFFFF) + if head >> 31 == 1 { k as u32 } else { 0 } == reg {
                let at = if k == 0 { i } else { i + 1 + k };
                w[at] = new(w[at]);
            }
        }
        i += (2 + more + 1) & !1;
    }
    w
}
/// The orders of a list, each with its value first and its head second
fn orders(words: &[u32]) -> Vec<Vec<u32>> {
    let (mut all, mut i) = (vec![], 0);
    while i + 1 < words.len() {
        let n = (2 + (words[i + 1] >> 20 & 0xFF) as usize + 1) & !1;
        all.push(words[i..i + n].to_vec());
        i += n;
    }
    all
}
/// The rules are worth something only if they find what they are for.
#[test]
fn what_is_broken_is_found() {
    let mut c = Console::open();
    let s = pages::all().swap_remove(0);
    c.groups(s.groups.into_iter().map(|(n, d)| (n, Group::parse(d).unwrap())).collect(), s.gone);
    c.frame("good", &s.top, &s.low, BOTH, 1.0);
    let good = c.words();
    // solid things go by a list of corners
    let solid = pages::all().into_iter().find_map(|s| {
        c.groups(s.groups.into_iter().map(|(n, d)| (n, Group::parse(d).unwrap())).collect(), s.gone);
        c.uploads(s.uploads);
        c.frame("solid", &s.top, &s.low, BOTH, 1.0);
        Some(orders(&c.words())).filter(|all| all.iter().any(|o| o[1] == 0x0008_025E))
    });
    drop(c); // `read` wants the chip for itself
    let faults = |w: &[u32]| ft_chip::read(w).1.faults.into_keys().collect::<Vec<_>>().join("; ");
    assert_eq!(faults(&good), "");
    let nan = f32::NAN.to_bits();
    type Broken = (u32, fn(u32) -> u32, &'static str);
    let ways: &[Broken] = &[
        (0x205, |v| v + 0x4_0000, "bytes apart"),
        (0x228, |_| 0, "0 for triangles"),
        (0x228, |v| v + 1, "for triangles"),
        (0x242, |v| v + 1, "do not agree"),
        (0x4F, |v| v - 1, "the registers say"),
        (0x2BD, |v| v | 0x40, "promised are"),
        (0x80, |v| v & !0x1_0000, "is not forgotten"),
        (0x82, |v| v + 1, "kind"),
        (0x11E, |v| v + 0x1000, "picture: size"),
        (0x101, |_| 0x0123_0000, "never seen on a console: BLEND_FUNC"),
        (0x245, |_| 0, "set to draw"),
        (0x203, |v| v | 0x1000_0000, "farther than 28 bits"),
        (0x227, |v| v | 0x1000_0000, "farther than 28 bits"),
        (0x2C1, |_| (127 + 60) << 23, "without end or none"),
        (0x2CC, |v| v ^ 1, "code differs"),
        (0x2D6, |v| v ^ 1, "operands differ"),
        (0x2BA, |_| 0x7FFF_FFFF, "unknown entry"),
        (0x22E, |_| 0, "unexpected write"),
        (0x245, |_| 1, "set to listen"),
        (0x244, |_| 1, "fourth unit is not ready"),
        (0x85, |_| 0, "lies outside of our memory"),
        (0x11C, |_| 0, "no memory for its depth"),
        (0x24A, |_| u32::MAX, "the registers say"),
        (0x228, |_| u32::MAX, "outside of our memory"),
        (0x202, |v| v | 0xF000_0000, "do not agree"),
    ];
    for &(reg, new, what) in ways {
        let said = faults(&with(&good, reg, new));
        assert!(said.contains(what), "{reg:03x}: {said:?} says nothing of {what:?}");
    }
    // orders that are right by themselves, in a place where a console would trip over them
    let all = orders(&good);
    let raw: Vec<_> = all.iter().take_while(|o| o[1] != 0x000F_0010).flatten().copied().collect();
    assert_eq!(faults(&raw), "");
    let mut extra = good.clone();
    extra.extend([0x1234_5678, 0x000F_0010, 0x1234_5678, 0x000F_0010]);
    assert!(faults(&extra).contains("strange end"));
    let at = |reg: u32| all.iter().position(|o| o[1] & 0xFFFF == reg).unwrap();
    let last = all.iter().rposition(|o| o[1] & 0xFFFF == 0x227).unwrap();
    for (place, order, what) in [
        (at(0x227), [0, 0x000F_02FE], "unexpected write"),
        (at(0x227), [0, 0x0001_0101], "byte mask"),
        (at(0x227), [0, 0x000F_02C1], "incomplete number"),
        (at(0x227), [0xA000_0000, 0x000F_0289], "the fourth unit"),
        (last, [0x1001, 0x0001_0080], "switched off between two draws"),
        (at(0x231) + 1, [0x0104_0000, 0x000F_0101], "mixed like the next one"),
        (last, [0x0001_0001, 0x000F_0066], "said only once"),
    ] {
        let mut w = all.clone();
        w.insert(place, order.to_vec());
        let said = faults(&w.concat());
        assert!(said.contains(what), "{said:?} says nothing of {what:?}");
    }
    let mut w = solid.expect("a page with something solid");
    assert_eq!(faults(&w.concat()), "");
    w.remove(w.iter().position(|o| o[1] == 0x0008_025E).unwrap());
    let said = faults(&w.concat());
    assert!(said.contains("not said twice"), "{said:?}");
    let said = faults(&with(&good, 0x2C1, |_| nan));
    assert!(said.contains("without end or none"), "{said}");
}

/// What a console leaves on its card may be cut anywhere, or be anything.
#[test]
fn words_from_a_card() {
    let mut n = 0x1234_5678u32;
    let any: Vec<u32> = (0..50_000)
        .map(|_| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            n.rotate_left(9)
        })
        .collect();
    for len in [0, 1, 2, 3, 1000, any.len()] {
        ft_chip::read(&any[..len]);
    }
    // a head and its value, as a part of a real list
    let (draws, r) = ft_chip::read(&[1, 0x000F_022E]);
    assert_eq!(draws.len(), 1);
    assert!(r.faults.keys().any(|f| f.contains("never set")));
}
