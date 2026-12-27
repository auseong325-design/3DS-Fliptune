// SPDX-License-Identifier: MIT
//! Large pieces of memory may be refused at any moment (`app/src/heap.rs`). A list then loses a part of the picture, not more.
use ft_draw::{Blend, Camera, Cmd, List, Look, Mat, Rect, Rgba, Tex};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Larger pieces than this there are none.
static MOST: AtomicUsize = AtomicUsize::new(usize::MAX);
struct Scarce;
#[global_allocator]
static ALL: Scarce = Scarce;
unsafe impl GlobalAlloc for Scarce {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.size() > MOST.load(Relaxed) {
            return std::ptr::null_mut();
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
}

fn page(l: &mut List) {
    l.clear(Rgba::BLACK);
    for i in 0..600 {
        let clip = Rect::new(0., 0., 300. - (i % 7) as f32, 200.);
        l.clip(Some(clip));
        l.blend(if i % 3 == 0 { Blend::Solid } else { Blend::Alpha });
        l.rect(Rect::new((i % 300) as f32, 5., 4., 4.), Rgba::WHITE, 0.);
        l.camera(Camera { view: Mat::ONE, fov: 1., near: 1., far: 9., glass: 5., eyes: 0. });
        l.look(&Look { shine: i as f32, ..Look::PAINTED });
        let at = Mat::turn_x(i as f32 * 0.01);
        l.mesh(Tex(9), 0, Tex(9), &at, Rgba::WHITE);
    }
}
/// Every order means corners and places that are there.
fn whole(l: &List) {
    for c in &l.cmds {
        match *c {
            Cmd::Tris { first, count, .. } => assert!((first + count) as usize <= l.verts.len()),
            Cmd::Camera(i) => assert!((i as usize) < l.cameras.len()),
            Cmd::Mesh { look, at, .. } => assert!((look as usize) < l.looks.len() && (at as usize) < l.mats.len()),
            Cmd::Clip(_) => {}
        }
    }
}
#[test]
fn a_picture_without_memory() {
    let mut old = List::default();
    page(&mut old);
    let all = (old.verts.len(), old.cmds.len());
    let mut l = List::default();
    for most in [4095, 0, 9000, 20_000, 100_000] {
        l = List::default();
        MOST.store(most, Relaxed);
        page(&mut l);
        whole(&l);
        l.lay(&old, 0.5);
        whole(&l);
        MOST.store(usize::MAX, Relaxed);
        assert!(l.verts.len() < all.0 * 2);
    }
    // and the next one is whole again
    page(&mut l);
    assert_eq!((l.verts.len(), l.cmds.len()), all);
}
