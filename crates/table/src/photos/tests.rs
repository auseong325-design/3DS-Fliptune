// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use ft_base::{Date, Files};
use ft_view::work::{Bench, Go};

/// Does everything that was given away, up to its end.
pub fn run(card: &dyn Files, out: &mut Vec<Intent>) {
    for o in out.drain(..) {
        let Intent::Work(w) = o else { continue };
        while w.step(&Bench::new(card, (true, true), Date::default(), 0, false)) != Go::Over {}
    }
}

#[test]
fn a_slow_print_is_marked_on_both_screens_and_b_still_leaves() {
    use crate::hands::Hands;
    use ft_base::Mem;
    use ft_photo::Photo;

    let card = Mem::new();
    let path = "/Pictures/one.jpg";
    let waiting = || {
        let path = String::from(path);
        let v = Viewer::new(vec![Photo { path: path.clone(), date: None, bytes: 1 }], 0, look::LIMIT).unwrap();
        let mut h = Hands::new(Photos {
            begun: true,
            direct: Some(path),
            open: Some(Open::new("Pictures".into(), v, true)),
            ..Photos::default()
        });
        h.may = (false, false);
        h.wait(&card, 448);
        h
    };
    let mut h = waiting();
    // Count the paper labels without letters or the moving song title.
    let paper = |h: &mut Hands<Photos>| {
        let m = Moment { model: &h.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut t = Type::new();
        let mut l = List::default();
        h.page.top(&m, &mut l, &mut t);
        let top = l.verts.len();
        l.clear(Rgba::WHITE);
        h.page.bottom(&m, &mut l, &mut t);
        (top, l.verts.len())
    };
    let before = paper(&mut h);
    h.wait(&card, 112);
    let after = paper(&mut h);
    assert!(after.0 > before.0 && after.1 > before.1, "{before:?} -> {after:?}");
    h.frame(&card, None, Keys::B);
    assert!(h.page.back());

    // The small print is drawn below as soon as it is sent for upload.
    let mut h = waiting();
    h.wait(&card, 112);
    let dot = ft_image::Picture { w: 1, h: 1, rgb: vec![0; 3] };
    h.page.prints().put(path, prints::rimmed(dot));
    h.frame(&card, None, Keys(0));
    assert!(!h.page.open.as_ref().unwrap().look.waiting.shown());

    // A missing file gets its own label instead.
    let mut h = waiting();
    h.wait(&card, 112);
    h.may = (true, true);
    for _ in 0..20 {
        h.frame(&card, None, Keys(0));
        let look = &h.page.open.as_ref().unwrap().look;
        if look.error().is_some() {
            assert!(!look.waiting.shown());
            return;
        }
    }
    panic!("the missing file was not refused");
}
