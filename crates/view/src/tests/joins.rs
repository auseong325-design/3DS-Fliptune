// SPDX-License-Identifier: MIT
//! Where one thing gives way to another: what was there before is there at once.
use super::*;
use ft_draw::Vtx;

/// How many corners of the upper picture lie elsewhere, look otherwise or are only in one of two lists
fn other(a: &[Vtx], b: &[Vtx]) -> usize {
    let far = |a: &Vtx, b: &Vtx| {
        let place = a.x.abs_diff(b.x).max(a.y.abs_diff(b.y)).max(a.z.abs_diff(b.z)) > 10;
        place || (0..4).any(|i| a.rgba[i].abs_diff(b.rgba[i]) > 12)
    };
    a.len().abs_diff(b.len()) + a.iter().zip(b).filter(|(a, b)| far(a, b)).count()
}
/// A theme that is put on over another one, with a song that waits, looks from the first moment on as it does afterwards.
#[test]
fn a_new_theme_is_whole_at_once() {
    let mut late = vec![];
    for (n, [name, _]) in skin::offers() {
        let mut r = rig();
        let (first, _) = skin::offers()[0];
        r.demo.settings[Setting::Theme as usize] = if n == first { first + 1 } else { first };
        r.view = View::new(fonts()).unwrap();
        r.wait(2_000);
        r.demo.settings[Setting::Theme as usize] = n;
        r.wait(32);
        while r.view.glass[0].old.is_some() {
            r.wait(16);
        }
        let first = r.view.top.verts.clone();
        r.wait(3_000);
        let n = other(&first, &r.view.top.verts);
        if n > 0 {
            late.push((name, n, first.len()));
        }
    }
    assert!(late.is_empty(), "{late:?}");
}
