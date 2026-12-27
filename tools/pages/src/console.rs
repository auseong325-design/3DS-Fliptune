// SPDX-License-Identifier: GPL-3.0-only
//! The console's half: takes the steps from the card one after the other through the renderer of the app.
use crate::Step;
use alloc::{format, vec::Vec};
use core::alloc::{GlobalAlloc, Layout};
use ft_draw::{asset::Texture, Cmd, Fill, Group, List, Tex, Upload};
use ft_view::Fresh;

#[path = "../../../app/src/gfx.rs"]
mod gfx;

extern "C" {
    fn memalign(align: usize, size: usize) -> *mut u8;
    fn free(p: *mut u8);
    /// The size of step `n`, or -1; then its contents
    fn pages_size(n: u32) -> i32;
    fn pages_read(n: u32, to: *mut u8, len: u32) -> bool;
    /// Waits until the screens show the last frame, then writes them down.
    fn pages_save(n: u32);
    fn pages_say(s: *const u8, n: u32);
    fn pages_wait();
    /// Bytes left in both memories of the picture chip
    fn pages_free() -> u32;
    fn pages_stop() -> !;
}
struct Heap;
#[global_allocator]
static HEAP: Heap = Heap;
// SAFETY: memalign and free of the C library keep what GlobalAlloc promises
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        memalign(l.align().max(8), l.size())
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        free(p)
    }
}
fn say(s: &str) {
    // SAFETY: both ends of the text are given
    unsafe { pages_say(s.as_ptr(), s.len() as u32) }
}
#[panic_handler]
fn panic(i: &core::panic::PanicInfo) -> ! {
    say(&format!("{i}"));
    // SAFETY: ends the program
    unsafe { pages_stop() }
}
fn file(n: u32) -> Option<Vec<u8>> {
    // SAFETY: the C side writes at most the length it is given
    unsafe {
        let len = pages_size(n);
        let mut d = alloc::vec![0; usize::try_from(len).ok()?];
        pages_read(n, d.as_mut_ptr(), d.len() as u32).then_some(d)
    }
}
#[no_mangle]
extern "C" fn pages_run() {
    // SAFETY: only asks
    let free = || unsafe { pages_free() };
    let Some(mut gfx) = gfx::Gfx::open(0) else { return say("the screens do not open") };
    let mut n = 0;
    let mut first = None;
    let mut cover: Option<alloc::sync::Arc<Vec<u8>>> = None;
    while let Some(d) = file(n) {
        let mut s = match Step::read(&d) {
            Ok(s) => s,
            Err(e) => return say(&format!("step {n}: {e:?}")),
        };
        first = first.or_else(|| s.groups.first().map(|g| g.1.clone()));
        let groups = s.groups.into_iter().filter_map(|(i, d)| match Group::parse(d) {
            Ok(g) => Some((i, g)),
            Err(e) => {
                say(&format!("step {n}, group {i}: {e:?}"));
                None
            }
        });
        gfx.groups(groups.collect(), s.gone);
        // as the shell does it: one and the same picture for both places
        for u in &mut s.uploads {
            let Fill::Tiles(d) = &mut u.what else { continue };
            match (&cover, u.tex) {
                (Some(c), Tex::COVER_OLD) if c == d => *d = c.clone(),
                (_, Tex::COVER) => cover = Some(d.clone()),
                _ => (),
            }
        }
        gfx.uploads(s.uploads);
        // both pictures of each screen have to be the new one, because which of them is read is left open
        let mut last = 2;
        while last > 0 {
            let done = gfx.frame(&s.top, &s.low, Fresh { top: true, bottom: true }, s.depth);
            say(&format!("step {n}: {done:?}"));
            last -= !done.again as i32;
            // SAFETY: waits for the next VBlank
            unsafe { pages_wait() }
        }
        // nothing new: nothing may be drawn
        assert!(gfx.frame(&s.top, &s.low, Fresh::default(), s.depth) == gfx::Done::default());
        // SAFETY: reads only the screens
        unsafe { pages_save(n) }
        n += 1;
    }
    corners(&mut gfx, &first.expect("a group in the first step"), &free);
    drop(gfx);
    let left = free();
    // a second time from the start, with the same picture chip
    let mut again = gfx::Gfx::open(0).expect("the screens open again");
    let (mut list, open) = (List::default(), free());
    list.rect(ft_draw::Rect::new(0., 0., 9., 9.), ft_draw::Rgba::WHITE, 0.);
    assert!(
        again.frame(&list, &list, Fresh::default(), 1.0).drawn && free() < open,
        "corners need memory of their own"
    );
    drop(again);
    assert!(free() == left, "opening and closing takes memory: {left} {}", free());
    say("corners: good");
}
/// What a file, a list or a hand on the slider must not be able to do
fn corners(gfx: &mut gfx::Gfx, file: &[u8], free: &dyn Fn() -> u32) {
    let mut list = List::default();
    let frame = |gfx: &mut gfx::Gfx, l: &List, depth: f32| {
        let done = gfx.frame(l, l, Fresh { top: true, bottom: true }, depth);
        // SAFETY: waits for the next VBlank
        unsafe { pages_wait() }
        done
    };
    let load = |gfx: &mut gfx::Gfx, harm: &dyn Fn(&mut Vec<Texture>)| {
        let mut g = Group::parse(file.to_vec()).expect("the group");
        harm(&mut g.entries);
        gfx.groups(alloc::vec![(9, g)], Vec::new());
    };
    let all = |what: &dyn Fn() -> Fill| (0..Tex::PAGES).map(|i| Upload { tex: Tex::page(i), what: what() }).collect();
    gfx.uploads(all(&|| Fill::Drop));
    // entries 0 to 16 are pictures, 17 and 18 meshes
    let harms: [&dyn Fn(&mut Vec<Texture>); 13] = [
        &|e| e[0].at += 4,
        &|e| e[1].at = usize::MAX & !127,
        &|e| e[1].len = usize::MAX,
        &|e| e[2].len -= 2,
        &|e| e[0].w = 12,
        &|e| e[0].w = 0,
        &|e| (e[0].w, e[0].h) = (2048, 16),
        &|e| e[3].kind = 6,
        &|e| e[3].kind = 14,
        &|e| e[14].flags = 0,
        &|e| e[17].w -= 1,
        &|e| e[18].len -= 2,
        &|e| (0..300).for_each(|_| e.push(e[0])),
    ];
    load(gfx, &|_| ());
    assert!(frame(gfx, &list, 0.0).refused == 0);
    let with_it = free();
    for (i, harm) in harms.iter().enumerate() {
        load(gfx, harm);
        assert!(frame(gfx, &list, 0.0).refused == 1, "harm {i}");
    }
    let without = free();
    for _ in 0..10 {
        load(gfx, &|_| ());
        assert!(frame(gfx, &list, 0.0).refused == 0 && free() == with_it, "a group leaves something behind");
    }
    gfx.groups(Vec::new(), alloc::vec![9, 9, 200]);
    frame(gfx, &list, 0.0);
    assert!(free() == without, "a group leaves something behind");
    // pictures of the pages: refused is what does not fit, everything comes back, and other shapes in the same place are safe
    let make = |w, h| Fill::Make { w, h, clear: false, smooth: true };
    let part = |x, y, w, h| Fill::Part { x, y, w, h, tiles: alloc::vec![0; 2 * w as usize * h as usize] };
    let bad = [make(0, 8), make(24, 8), make(8, 2048), make(4, 8), part(0, 0, 8, 8)];
    let beyond = [part(8, 0, 64, 8), part(64, 0, 8, 8), part(0, 32, 8, 8), part(65528, 0, 8, 8), part(4, 0, 8, 8)];
    let send = |gfx: &mut gfx::Gfx, what: Vec<Fill>| {
        gfx.uploads(what.into_iter().map(|what| Upload { tex: Tex::page(5), what }).collect());
        frame(gfx, &List::default(), 0.0).refused
    };
    assert!(send(gfx, bad.into()) == 5 && free() == without);
    assert!(send(gfx, alloc::vec![make(64, 32)]) == 0 && free() < without);
    assert!(send(gfx, beyond.into()) == 5 && send(gfx, alloc::vec![part(56, 24, 8, 8), part(0, 0, 0, 0)]) == 0);
    for _ in 0..3 {
        // the same size, but one of them has smaller copies behind it
        send(gfx, alloc::vec![make(64, 64), part(0, 0, 64, 64)]);
        assert!(send(gfx, alloc::vec![Fill::Tiles(alloc::sync::Arc::new(alloc::vec![9; 8192]))]) == 0);
    }
    // more than there is: refused, and the rest goes on
    gfx.uploads(all(&|| make(1024, 1024)));
    assert!(frame(gfx, &list, 1.0).refused > 0);
    gfx.uploads(all(&|| Fill::Drop));
    assert!(frame(gfx, &list, 0.0).refused == 0 && free() == without, "a picture leaves something behind");
    // too long: the end is missing, and it says so; the slider goes up and down
    for i in 0..2000 {
        let tex = Tex::asset(0, i % 13);
        list.stretch(
            &ft_draw::Sprite { tex, x: 0, y: 0, w: 32, h: 32, scale: 1 },
            ft_draw::Rect::new(0., 0., 9., 9.),
            ft_draw::Rgba::WHITE,
            0.,
        );
    }
    for i in 0..6 {
        assert!(frame(gfx, &list, (i % 2) as f32).cut);
    }
    // nothing at all, and places that no list has: only orders nobody can carry out are left out in a release build
    if cfg!(not(debug_assertions)) {
        list.cmds = alloc::vec![
            Cmd::Tris { tex: Tex::NONE, blend: ft_draw::Blend::Alpha, first: 5, count: u32::MAX },
            Cmd::Tris { tex: Tex::NONE, blend: ft_draw::Blend::Alpha, first: u32::MAX, count: 3 },
            Cmd::Camera(3),
            Cmd::Mesh { mesh: Tex::asset(0, 17), part: 0, tex: Tex::NONE, look: 0, at: 9, tint: [255; 4] },
            Cmd::Mesh { mesh: Tex::asset(0, 0), part: 7, tex: Tex::asset(77, 1), look: 3, at: 0, tint: [255; 4] },
        ];
    }
    list.cmds.push(Cmd::Tris { tex: Tex::NONE, blend: ft_draw::Blend::Alpha, first: 0, count: 0 });
    assert!(frame(gfx, &list, 0.0).drawn && frame(gfx, &List::default(), 0.0).drawn);
}
