// SPDX-License-Identifier: MIT
//! The switches themselves must tell the modes apart, even without colour or the marks on the time line.
use super::*;
use ft_draw::{Cmd, List};

/// Keep the position and the part of the picture or letter page shown there. Ignore ink and batching.
fn shape(list: &List, r: Rect) -> Vec<(Tex, i16, i16, i16, i16)> {
    let mut points = vec![];
    for c in &list.cmds {
        let Cmd::Tris { tex, first, count, .. } = *c else { continue };
        for v in &list.verts[first as usize..(first + count) as usize] {
            if r.has(v.x as f32 / 16., v.y as f32 / 16.) {
                points.push((tex, v.x, v.y, v.u, v.v));
            }
        }
    }
    points.sort_unstable();
    points
}

#[test]
fn shuffle_and_each_kind_of_repeat_show_on_the_keys() {
    let fonts = fonts();
    let mut demo = Demo::new();
    demo.state = Playing::Paused;
    demo.settings[Setting::Opening as usize] = 0;
    demo.settings[Setting::Motion as usize] = 0;
    let clear = (None, None);
    let ab = (Some(42_000), Some(111_000));
    for (theme, [name, _]) in skin::offers() {
        demo.settings[Setting::Theme as usize] = theme;
        let tube = skin::theme(theme).group() == art::TUBE;
        for (language, large) in [(1, 0), (1, 1), (2, 0), (2, 1)] {
            demo.settings[Setting::Language as usize] = language;
            demo.settings[Setting::Letters as usize] = large;
            let case = format!("{name}, language {language}, large {large}");
            // One clock and one letter atlas for all five pictures.
            let mut view = View::new(fonts.clone()).unwrap();
            let mut draw = |shuffle, repeat, marks| {
                demo.shuffle = shuffle;
                demo.repeat = repeat;
                demo.ab = marks;
                view.frame(&demo, &Input::default(), &mut vec![]);
                let keys = [0, 1].map(|i| shape(&view.bottom, at::SMALL[i].inset(-2.)));
                let above = tube.then(|| shape(&view.top, Rect::new(166., 190., 216., 31.)));
                (keys, above)
            };
            let modes = [
                draw(false, 0, clear),
                draw(true, 0, clear),
                draw(false, 1, clear),
                draw(false, 2, clear),
                draw(false, 0, ab),
            ];
            for (i, (keys, above)) in modes.iter().enumerate() {
                for (j, (other, top)) in modes[..i].iter().enumerate() {
                    let key = usize::from(i == 1);
                    assert!(keys[key] != other[key], "{case}, same lower key for {i} and {j}");
                    assert!(!tube || above != top, "{case}, same upper signs for {i} and {j}");
                }
            }
            assert!(draw(false, 2, ab) == modes[4], "{case}, queue hides A-B");
            assert!(draw(false, 2, (ab.0, None)) == modes[3], "{case}, A alone hides repeat one");
        }
    }
}
