//! Large letters: they are seen where the eye goes first, the title of the song, in every theme and on both screens.
use super::*;
use ft_draw::{Cmd, List};

/// How high each letter on a page is, in sixteenths of a point
fn heights(l: &List) -> Vec<i16> {
    let mut all = vec![];
    for c in &l.cmds {
        let Cmd::Tris { tex, first, count, .. } = *c else { continue };
        if (Tex::letters(0)..=Tex::letters(7)).contains(&tex) {
            for letter in l.verts[first as usize..(first + count) as usize].chunks(6) {
                let ys = || letter.iter().map(|v| v.y);
                all.push(ys().max().unwrap() - ys().min().unwrap());
            }
        }
    }
    all
}
/// The highest letter that `name` as the title of the song brings to the upper and the lower play page
fn title(theme: i32, large: i32, name: &str, controls: bool) -> [i16; 2] {
    let pages = |name: &str| {
        let mut r = rig();
        r.view = View::with(fonts(), skin::theme).unwrap();
        for (s, v) in [(Setting::Theme, theme), (Setting::Letters, large), (Setting::Motion, 0)] {
            r.demo.settings[s as usize] = v;
        }
        r.demo.songs.iter_mut().for_each(|s| s.name = name.into());
        r.wait(2500);
        if controls && r.view.screens.play_wheel() {
            r.tap(160., 115.);
            r.wait(1000);
            assert!(r.view.screens.wheel.controls);
        }
        r.view.again();
        r.due = 0;
        r.frame(None);
        [heights(&r.view.top), heights(&r.view.bottom)]
    };
    let (with, without) = (pages(name), pages(""));
    let mut i = 0;
    with.map(|mut all| {
        for h in &without[i] {
            if let Some(k) = all.iter().position(|a| a == h) {
                all.swap_remove(k);
            }
        }
        i += 1;
        all.into_iter().max().unwrap_or(0)
    })
}
#[test]
fn the_title_is_larger_in_every_theme() {
    for (theme, _) in skin::offers() {
        let name = "HHHHHHH HHHHHHH";
        let (small, large) = (title(theme, 0, name, true), title(theme, 1, name, true));
        for (side, i) in [("above", 0), ("below", 1)] {
            assert!(small[i] > 0, "theme {theme}, {side}: no title");
            assert!(large[i] > small[i], "theme {theme}, {side}: {} against {}", large[i], small[i]);
        }
    }
}

#[test]
fn a_full_size_dial_keeps_the_title_on_the_upper_display() {
    for id in [3, 26] {
        let (small, large) = (title(id, 0, "Wheel", false), title(id, 1, "Wheel", false));
        assert!(small[0] > 0 && large[0] > small[0]);
        assert_eq!((small[1], large[1]), (0, 0), "no lettering on top of the dial");
    }
}
