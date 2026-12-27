// SPDX-License-Identifier: GPL-3.0-only
//! Feed broken GX entries to the same reader as the library uses in pc.c.
use ft_chip::Console;

extern "C" {
    fn chip_order(words: *const u32);
    static mut chip_busy: bool;
    static mut chip_no_vblank: bool;
}

#[test]
fn timeouts_do_not_return_live_memory() {
    use ft_draw::List;
    use ft_view::Fresh;
    let mut c = Console::open();
    let l = List::default();
    let both = Fresh { top: true, bottom: true };
    assert!(c.frame("first", &l, &l, both, 1.0).drawn);
    // SAFETY: the C side is held for this console and these calls are synchronous.
    unsafe {
        chip_no_vblank = true;
        let late = c.frame("missed beat", &l, &l, both, 0.0);
        chip_no_vblank = false;
        assert!(!late.drawn && late.again);
        assert!(c.frame("same again", &l, &l, Fresh::default(), 0.0).drawn);
        chip_busy = true;
        let stopped = c.frame("no completion", &l, &l, both, 0.0);
        chip_busy = false;
        assert!(!stopped.drawn && stopped.again);
    }
    assert!(c.news().is_empty());
}

/// A list at which the chip stands for ever, as the first one of rc2 did on both consoles, and gsp with it, and even the screens take
/// no new picture. The orders have to be there for the card, and the words of the note in every picture that could be on.
#[test]
fn a_chip_that_never_comes_back() {
    use ft_draw::{List, Rect, Rgba};
    use ft_view::Fresh;
    let both = Fresh { top: true, bottom: true };
    for beats in [true, false] {
        let mut c = Console::open();
        let l = List::default();
        let mut note = List::default();
        note.rect(Rect::new(8.0, 16.0, 24.0, 4.0), Rgba::WHITE, 0.0);
        assert!(c.frame("first", &l, &l, both, 1.0).drawn);
        // SAFETY: the C side is held for this console and these calls are synchronous.
        unsafe { (chip_busy, chip_no_vblank) = (true, !beats) };
        for over in [false, true] {
            assert!(!c.frame("away", &l, &l, both, 1.0).drawn);
            assert_eq!(c.lost(), Some(over));
        }
        assert!(!c.words().is_empty());
        c.by_hand(&note, &note);
        assert!(!c.frame("still away", &l, &l, both, 1.0).drawn && c.lost().is_none());
        for (i, p) in c.pictures().into_iter().enumerate() {
            let p = p.unwrap_or_else(|| panic!("picture {i} was not painted, or is still in the cache"));
            let light = |x: usize, y: usize| p[3 * (x * 240 + 239 - y)] == 255;
            assert!(light(8, 16) && light(31, 19) && !light(7, 16) && !light(32, 19) && !light(8, 20), "picture {i}");
            assert_eq!(p.iter().filter(|v| **v == 255).count(), 3 * 24 * 4);
        }
        assert_eq!(c.news(), Vec::<String>::new());
        // SAFETY: as above
        unsafe { (chip_busy, chip_no_vblank) = (false, false) };
        assert!(c.frame("back by itself", &l, &l, Fresh::default(), 1.0).drawn);
        assert_eq!(c.news(), Vec::<String>::new());
    }
}

#[test]
fn only_the_owner_may_submit() {
    let mut c = Console::open();
    std::thread::spawn(|| {
        // SAFETY: only the reader is called. It holds its own lock, and the words live until the call returns.
        unsafe { chip_order([0; 8].as_ptr()) };
    })
    .join()
    .unwrap();
    assert!(c.news().iter().any(|e| e.contains("another thread")));
}

#[test]
fn incomplete_fills_and_bad_copies() {
    let mut c = Console::open();
    let mut rejected = |w: [u32; 8], why: &str| {
        // SAFETY: same synchronous eight-word call as work_off, with the console held exclusively.
        unsafe { chip_order(w.as_ptr()) };
        let errors = c.news();
        assert!(errors.iter().any(|e| e.contains(why)), "{why}: {errors:?}");
    };
    let (a, b, n) = (0x1F00_0000, 0x1F30_0000, 240 * 400 * 4);
    rejected([0x0100_0102, a, 0, a + n, 0, 0, 0, 0x201], "cleared together");
    rejected([0x0100_0102, a, 0, a + n, b + 16, 0, b + n + 16, 0x0201_0201], "aligned video memory");
    rejected([0x0100_0103, a, b, 400 << 16 | 240, 400 << 16 | 240, 0x1000, 0, 0], "copy: screen");
    rejected([0x0100_0103, a, b, u32::MAX, u32::MAX, 0x1000, 0, 0], "65535 x 65535");
    rejected([0x0100_0104, a, b, n, 0, 0, 8, 0], "queue: order 4");
    rejected([0x0100_0101, a, n, 0, 0, 0, 0, 1], "command-only flush");
}

#[test]
fn a_wide_page_between_the_two_eyes() {
    use ft_draw::{List, Rect, Rgba};
    use ft_view::Fresh;
    extern "C" {
        fn gfxIsWide() -> bool;
        fn gfxIs3D() -> bool;
        fn gfx_pause();
        static mut chip_right: bool;
    }
    let mut c = Console::open();
    let low = List::default();
    let mut top = List::default();
    let both = Fresh { top: true, bottom: true };
    top.clip(Some(Rect::new(3., 5., 394., 233.)));
    top.rect(Rect::new(0., 0., 400., 240.), Rgba::WHITE, 0.);
    // SAFETY: Console owns the C state exclusively. The queue and presentation are simulated independently.
    unsafe {
        for _ in 0..60 {
            for (wide, depth) in [(false, 1.), (true, 1.), (true, 0.), (false, 0.)] {
                top.wide = wide;
                let done = c.frame("page", &top, &low, both, depth);
                assert!(done.drawn && !done.cut);
                assert_eq!((gfxIsWide(), gfxIs3D()), (wide, !wide && depth > 0.));
                let n = if wide { 2 } else { 1 };
                assert!(c.words().windows(2).any(|w| w == [(3 * n) << 16 | 2, (397 * n - 1) << 16 | 234]));
                assert_eq!(c.news(), Vec::<String>::new());
                assert!(!c.frame("still", &top, &low, Fresh::default(), depth).drawn);
            }
        }
        top.wide = true;
        chip_no_vblank = true;
        assert!(!c.frame("no blank", &top, &low, both, 0.).drawn);
        chip_no_vblank = false;
        assert!(!gfxIsWide());
        assert!(c.frame("ready", &top, &low, Fresh::default(), 0.).drawn);
        assert!(gfxIsWide());
        gfx_pause();
        assert!(!gfxIsWide());
        chip_right = false;
        assert!(!c.frame("away", &top, &low, both, 0.).drawn);
        chip_right = true;
        assert!(c.frame("wake", &top, &low, both, 0.).drawn);
        assert!(gfxIsWide());
        top.clear(Rgba::BLACK);
        chip_busy = true;
        assert!(!c.frame("late", &top, &low, both, 1.).drawn);
        gfx_pause();
        chip_busy = false;
        assert!(gfxIsWide());
        assert_eq!(c.lost(), Some(false));
        assert!(c.frame("again", &top, &low, both, 1.).drawn);
        assert!(gfxIs3D());
        assert!(c.news().is_empty());
        drop(c);
        let mut c = Console::plain(ft_chip::FLAT);
        top.wide = true;
        assert!(c.frame("safe", &top, &low, both, 1.).drawn);
        assert!(!gfxIsWide() && !gfxIs3D());
        assert!(c.news().is_empty());
    }
}
