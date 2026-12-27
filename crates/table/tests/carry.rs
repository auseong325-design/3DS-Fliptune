// SPDX-License-Identifier: GPL-3.0-only
//! What the hand does between the drawer and the mat: the thing is its picture when it takes its place, the page is there when it
//! has been set down, and whatever somebody presses in between, it lies in the drawer or on the mat afterwards.
#[path = "../examples/common/mod.rs"]
mod common;
use common::player::{load, toys, Player};
use ft_draw::{Font, List, Rgba, Type};
use ft_soft::{Chip, Image};
use ft_table::drawer::Drawer;
use ft_view::{
    demo::Demo,
    model::Playing,
    scene::Moment,
    skin::Page,
    toy::{self, room, Chest, Pass, Toy},
    Input, Intent, Keys,
};

fn letters() -> Type {
    let mut t = Type::new();
    let of = [
        (Font::Small, "small"),
        (Font::Body, "body"),
        (Font::Bold, "bold"),
        (Font::Title, "title"),
        (Font::Pen, "pen"),
    ];
    of.into_iter().for_each(|(f, name)| t.add(f, common::letters_of(name)).unwrap());
    t
}
/// Black and white behind the same: its colour in every point, if it covers something, and how much of the point that is
type Cut = Vec<Option<([f32; 3], f32)>>;
fn cut([dark, light]: [Image; 2]) -> Cut {
    let of = dark.rgb.as_chunks::<3>().0.iter().zip(light.rgb.as_chunks::<3>().0).map(|(a, b)| {
        let solid = 1.0 - (0..3).map(|k| b[k] as f32 - a[k] as f32).sum::<f32>() / 765.0;
        (solid > 0.3).then(|| ([0, 1, 2].map(|k| a[k] as f32 / 255.0 / solid), solid))
    });
    of.collect()
}
/// How much of one lies more than two points beside the other. Shadows and glass are neither here nor there.
fn beside(a: &Cut, b: &Cut, w: usize) -> usize {
    let near = |i: usize| {
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        let is = |x: i32, y: i32| {
            (0..w as i32).contains(&x) && (0..240).contains(&y) && b[y as usize * w + x as usize].is_some()
        };
        (-2..=2).any(|v: i32| (-2..=2).any(|u: i32| u * u + v * v <= 5 && is(x + u, y + v)))
    };
    (0..a.len()).filter(|&i| a[i].is_some_and(|a| a.1 > 0.6) && !near(i)).count()
}
/// Its mean colour where both are
fn mean(a: &Cut, b: &Cut) -> [f32; 3] {
    let both = a.iter().zip(b).filter_map(|(a, b)| Some(a.filter(|a| a.1 > 0.6 && b.is_some_and(|b| b.1 > 0.6))?.0));
    let (sum, n) = both.fold(([0.0; 3], 0.0), |(s, n), c| ([s[0] + c[0], s[1] + c[1], s[2] + c[2]], n + 1.0));
    sum.map(|s| s / n)
}

/// How much of two outlines is not the same, and how large the first is
fn other(a: &Cut, b: &Cut, w: usize) -> (usize, usize) {
    (beside(a, b, w) + beside(b, a, w), a.iter().flatten().count())
}
/// The picture that the drawer holds up, and the thing itself in its place
fn in_hand(d: &mut Drawer, thing: &mut dyn Toy, chip: &Chip, m: &Moment, t: &mut Type, lower: bool) -> [Cut; 2] {
    let (from, wide) = (d.held(lower).unwrap(), if lower { 320 } else { 400 });
    let [mut l, mut mat, mut own] = [(); 3].map(|_| List::default());
    let mut both = [vec![], vec![]];
    for ground in [Rgba::BLACK, Rgba::WHITE] {
        l.clear(ground);
        d.picture(m, &mut l, t, lower, 1.0);
        both[0].push(chip.draw(&l, wide, 240, 0.0));
        l.clear(ground);
        own.clear(ground);
        t.begin();
        thing.passes(m, Pass { from, lower, there: 0.0, mat: &mut mat }, &mut own, t);
        l.lay(&own, 1.0);
        both[1].push(chip.draw(&l, wide, 240, 0.0));
    }
    both.map(|b| cut(b.try_into().ok().unwrap()))
}

/// Both screens when the thing takes the place of its picture, and when it has been set down
#[test]
fn it_is_its_picture_in_the_hand_and_the_page_on_the_mat() {
    let mut demo = Demo::new();
    demo.state = Playing::Paused;
    let mut t = letters();
    for (n, mut drawer, name) in toys() {
        let mut thing = toy::toy(n).unwrap();
        let mut chip = Chip::new();
        load(&mut chip, n, vec![]);
        let mut now = 1000;
        let mut go = |drawer: &mut Drawer, keys: Keys| {
            now += 16;
            let i = Input { now, dt: 16, keys, ..Input::default() };
            let m = Moment { model: &demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            // the drawer writes on what lies in it when it is painted
            drawer.bottom(&m, &mut List::default(), &mut t);
            thing.step(&m, &Input { keys: Keys(0), ..i }, &mut vec![]);
            drawer.step(&m, &i, &mut vec![]).1
        };
        (0..60).for_each(|_| _ = go(&mut drawer, Keys(0)));
        go(&mut drawer, Keys::A);
        (0..12).for_each(|_| _ = go(&mut drawer, Keys(0)));
        let mut out = go(&mut drawer, Keys::A);
        for _ in 0..60 {
            out = out.or_else(|| go(&mut drawer, Keys(0)));
        }
        assert_eq!(out.map(|o| o.0), Some(n), "{name}");
        drawer.lend(true);
        let m = Moment { model: &demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        for lower in [false, true] {
            let wide = if lower { 320 } else { 400 };
            let (from, to) = (drawer.held(lower).unwrap(), thing.hold(lower).unwrap());
            let mut l = List::default();
            let (mut mat, mut own) = (List::default(), List::default());
            let [flat, solid] = in_hand(&mut drawer, &mut *thing, &chip, &m, &mut t, lower);
            let (other, size) = other(&flat, &solid, wide);
            assert!(size > 4000 && other <= size / 400, "{name}, lower {lower}: {other} of {size}");
            let (a, b) = (mean(&flat, &solid), mean(&solid, &flat));
            // the tilting picture wears the cover of the song, which its picture in the drawer cannot know
            let near = if n == toy::TILT { 0.2 } else { 0.06 };
            assert!((0..3).all(|k| (a[k] - b[k]).abs() < near), "{name}, lower {lower}: {a:?} {b:?}");

            // the finger counts from some moment on, and from then on for good
            if lower {
                let mut on = (0..=20).map(|k| from.covers(&to, k as f32 / 20.0));
                assert!(on.by_ref().any(|c| c) && on.all(|c| c), "{name}");
            }
            // and at the end
            mat.clear(room::GROUND);
            own.clear(room::GROUND);
            t.begin();
            thing.passes(&m, Pass { from, lower, there: 1.0, mat: &mut mat }, &mut own, &mut t);
            l.clear(room::GROUND);
            l.lay(&mat, 1.0);
            l.lay(&own, 1.0);
            if lower {
                thing.bar(&m, &mut l, &mut t);
            }
            let mut page = List::default();
            if lower {
                thing.bottom(&m, &mut page, &mut t);
            } else {
                thing.top(&m, &mut page, &mut t);
            }
            let mut ups = vec![];
            thing.uploads(&mut ups);
            ups.append(&mut t.uploads());
            ups.iter().for_each(|u| chip.upload(u));
            for eye in if lower { vec![0.0] } else { vec![-1.0, 1.0] } {
                let [a, b] = [&l, &page].map(|l| chip.draw(l, wide, 240, eye).rgb);
                // the last of the 255 steps is a matter of rounding
                let other = a.iter().zip(&b).filter(|(a, b)| a.abs_diff(**b) > 1).count();
                let place =
                    a.iter().zip(&b).position(|(a, b)| a.abs_diff(*b) > 1).map(|i| (i / 3 % wide, i / 3 / wide));
                let what = "colours that are not those of the page, the first at";
                assert_eq!(other, 0, "{name}, lower {lower}, eye {eye}: {what} {place:?}");
            }
        }
    }
}

/// Presses B until it is in the drawer: some do something else with it first, and all wait a moment whether it stays down.
fn back(p: &mut Player) {
    for _ in 0..5 {
        if p.view.toy().is_some() {
            p.press(Keys::B);
            (0..40).for_each(|_| _ = p.view.toy().is_some() && p.frame(None, Keys(0)));
        }
    }
    assert_eq!(p.view.toy(), None);
}
/// Everything has come to rest.
fn rests(p: &mut Player) -> Image {
    p.wait(1200);
    p.image()
}
fn same(a: &Image, b: &Image) -> bool {
    a.rgb == b.rgb
}

#[test]
fn b_at_any_moment_lays_it_back() {
    for (n, drawer, name) in toys() {
        let mut p = Player::new(n, drawer);
        // once there and back: now it is the one that is chosen
        p.take();
        p.wait(1500);
        assert_eq!(p.view.toy(), Some(n), "{name}");
        back(&mut p);
        let (was, kept) = (rests(&mut p), p.view.save());
        for at in 0..34 {
            p.press(Keys::A);
            (0..at).for_each(|_| _ = p.frame(None, Keys(0)));
            if p.view.toy().is_some() {
                // on the way at once, on the mat when the page is ready to be left
                if at < 24 {
                    p.press(Keys::B);
                    assert_eq!(p.view.toy(), None, "{name}, {at}: B did not put it back");
                }
                back(&mut p);
            } else {
                // still on its way up as a picture: B lets it fall
                p.press(Keys::B);
            }
            p.wait(1000);
            assert_eq!(p.view.toy(), None, "{name}, {at}");
            if at % 5 == 0 {
                assert!(same(&was, &p.image()), "{name}, {at}: the drawer is not as it was");
            }
        }
        assert!(p.view.save() == kept, "{name}: something else is kept");
    }
}

/// Somebody plays with it, it may be open, at the eye or in another place: the hand takes it up as it is, soon after B, and what lies
/// around it goes slowly.
#[test]
fn it_goes_back_from_where_it_is() {
    for (n, drawer, name) in toys() {
        let mut p = Player::new(n, drawer);
        for key in [Keys::A, Keys::X] {
            p.take();
            p.wait(1500);
            p.press(key);
            p.wait(1500);
            let mut was = p.image();
            let mut gone = 0;
            for f in 0.. {
                p.frame(None, if f % 20 < 4 || n == toy::KEYS { Keys::B } else { Keys(0) });
                let is = p.image();
                gone += p.view.toy().is_none() as u32;
                let far = |(a, b): (&u8, &u8)| a.abs_diff(*b) > 48;
                let other = was.rgb.iter().zip(&is.rgb).filter(|p| far(*p)).count() * 100 / is.rgb.len();
                assert!(
                    gone == 0 || other < if gone == 1 { 6 } else { 25 },
                    "{name}, {key:?}: {other} of 100 points jump"
                );
                if gone > 12 {
                    break;
                }
                assert!(f < 60, "{name}: B is not answered");
                was = is;
            }
            p.wait(1000);
        }
    }
}

#[test]
fn a_hundred_times_in_and_out() {
    for (n, drawer, name) in toys() {
        let mut p = Player::new(n, drawer);
        let mut was = None;
        for round in 0..100 {
            if round == 0 {
                p.press(Keys::A);
                p.wait(200);
            }
            p.press(Keys::A);
            p.wait(500);
            assert_eq!(p.view.toy(), Some(n), "{name}, {round}");
            back(&mut p);
            p.wait(700);
            if round == 0 {
                was = Some((rests(&mut p), p.view.save()));
            }
        }
        let (image, kept) = was.unwrap();
        assert!(same(&image, &rests(&mut p)) && kept == p.view.save(), "{name}");
    }
}

/// The card is slow, or pulled: the picture waits in the hand and breathes, and can be laid back.
#[test]
fn without_its_pictures_it_waits_in_the_hand() {
    for (n, drawer, name) in toys() {
        let group = toy::toy(n).unwrap().group();
        let mut p = Player::new(n, drawer);
        p.press(Keys::A);
        p.wait(200);
        let there: Vec<u16> = (0..256).filter(|g| *g != group).collect();
        p.demo.groups = Some(there.clone());
        p.press(Keys::A);
        p.wait(1000);
        assert_eq!(p.view.toy(), Some(n), "{name}");
        let first = p.image();
        p.wait(400);
        assert!(!same(&first, &p.image()), "{name}: it does not breathe");
        p.press(Keys::B);
        p.wait(1000);
        assert_eq!(p.view.toy(), None, "{name}");
        let was = rests(&mut p);
        // they come while it is up, they go while it is set down, they go while it is taken up, and the lid is closed all the time
        for gone in 0..40 {
            p.demo.groups = Some(there.clone());
            p.press(Keys::A);
            p.wait(400);
            p.demo.groups = None;
            (0..gone % 20).for_each(|_| _ = p.frame(None, Keys(0)));
            if gone >= 20 {
                p.press(Keys::B);
            }
            p.demo.groups = Some(there.clone());
            p.wait(48);
            p.view.lid_shut();
            p.view.hand_in(&mut p.out);
            p.view.again();
            p.wait(100);
            p.image();
            p.demo.groups = None;
            p.wait(1000);
            back(&mut p);
            p.wait(600);
            assert_eq!(p.view.toy(), None, "{name}, {gone}");
        }
        assert!(same(&was, &rests(&mut p)), "{name}: the drawer is not as it was");
    }
}

/// The first picture after the lid or HOME takes no time. Whenever that is, the thing is not gone in it and there again in the
/// next one.
#[test]
fn the_lid_closes_on_the_way() {
    let far = |a: &Image, b: &Image| a.rgb.iter().zip(&b.rgb).filter(|(a, b)| a.abs_diff(**b) > 40).count();
    for (n, drawer, name) in toys() {
        let mut p = Player::new(n, drawer);
        p.take();
        // as long as it is on its way: a telephone that lies there already flips open again with the console, and is meant to
        for k in 0..8 {
            let mut one = |hand_in: bool| {
                if hand_in {
                    p.view.lid_shut();
                    p.view.hand_in(&mut vec![]);
                }
                p.frame(None, Keys(0));
                p.draw(&p.view.bottom, 320, 0.0)
            };
            let [a, b, c] = [false, true, false].map(&mut one);
            let (away, again, whole) = (far(&a, &b), far(&b, &c), far(&a, &c));
            assert!(
                away.min(again) < 3000 || whole * 2 > away,
                "{name}, picture {k}: {away} other, then {again}, {whole}"
            );
        }
    }
}
#[test]
fn the_music_is_played_on_the_way() {
    for (n, drawer, name) in toys() {
        let mut p = Player::new(n, drawer);
        for at in [14, 18, 22, 26] {
            p.press(Keys::A);
            p.wait(200);
            if p.view.toy().is_none() {
                p.press(Keys::A);
            }
            (0..at).for_each(|_| _ = p.frame(None, Keys(0)));
            for (k, is) in [(Keys::R, Intent::Next), (Keys::L, Intent::Prev)] {
                p.out.clear();
                p.press(k);
                assert!(p.out.contains(&is), "{name}, {at}: {is:?} is not in {:?}", p.out);
            }
            // the screens go off in the middle, and on again
            p.press(Keys::START);
            p.wait(200);
            assert!(!p.view.lights());
            p.press(Keys::START);
            p.wait(100);
            assert!(p.view.lights());
            p.wait(600);
            back(&mut p);
            p.wait(600);
        }
    }
}

/// The drawer is hidden for the first moment of the way back. A tap that short is a tap all the same.
#[test]
fn a_tap_before_the_drawer_is_seen_counts() {
    let (n, drawer, name) = toys().swap_remove(0);
    let mut p = Player::new(n, drawer);
    let mut taps = (0..8).flat_map(|y| (0..10).map(move |x| (40.0 + 25.0 * x as f32, 60.0 + 18.0 * y as f32)));
    let place = taps.find(|&(x, y)| {
        p.hold(x, y, 50);
        p.wait(700);
        p.view.toy().is_some()
    });
    let (x, y) = place.expect("nothing in the drawer can be tapped");
    p.wait(1500);
    for late in [0, 2, 5, 12] {
        p.press(Keys::B);
        (0..12).for_each(|_| _ = p.view.toy().is_some() && p.frame(None, Keys(0)));
        assert!(p.view.toy().is_none());
        (0..late).for_each(|_| _ = p.frame(None, Keys(0)));
        p.hold(x, y, 34);
        p.wait(1200);
        assert!(p.view.toy().is_some(), "{name}: a tap {late} pictures after it was put back does nothing");
    }
}

/// The mat ends before the screen does. When its page comes in over another one, that goes there as slowly as everywhere else.
#[test]
fn the_page_before_goes_everywhere_at_once() {
    let (n, drawer, _) = toys().into_iter().find(|t| t.0 == toy::GLOBE).unwrap();
    let mut p = Player::new(n, drawer);
    p.demo.duties[8] = 9;
    p.take();
    p.wait(1500);
    p.press(Keys::L);
    p.wait(1000);
    p.frame(Some((224.0, 12.0)), Keys(0));
    // the corner behind the mat, and a place on it
    let points = |p: &Player| [(3, 3), (30, 200)].map(|(x, y)| p.draw(&p.view.top, 400, 0.0).at(x, y).map(i32::from));
    let mut film = vec![points(&p)];
    for _ in 0..40 {
        p.frame(None, Keys(0));
        film.push(points(&p));
    }
    for k in 0..2 {
        let far = |a: [i32; 3], b: [i32; 3]| (0..3).map(|c| (a[c] - b[c]).abs()).sum::<i32>();
        let all = far(film[0][k], film[40][k]);
        let most = film.windows(2).map(|w| far(w[0][k], w[1][k])).max().unwrap();
        assert!(all > 30 && most * 2 < all, "place {k}: {most} of {all} in one picture");
    }
}

/// A button on the shoulder can be told to search: it does so on the way, too. When one comes back the thing waits where it was, goes
/// on from there and listens to B.
#[test]
fn another_page_on_the_way() {
    // the tab of the drawer
    let tab = (224.0, 12.0);
    // the cassette has its own way, the others share one
    for (n, drawer, name) in toys().into_iter().take(2) {
        let group = toy::toy(n).unwrap().group();
        let mut p = Player::new(n, drawer);
        p.demo.duties[8] = 9;
        p.take();
        p.wait(1500);
        back(&mut p);
        let was = rests(&mut p);
        for at in [None, Some((3, 0)), Some((9, 0)), Some((40, 3)), Some((40, 8))] {
            // waiting for its pictures, on its way down, on its way back
            p.demo.groups = at.is_none().then(|| (0..256).filter(|g| *g != group).collect());
            p.press(Keys::A);
            (0..60).for_each(|_| _ = p.view.toy().is_none() && p.frame(None, Keys(0)));
            p.wait(16 * at.map_or(20, |a| a.0));
            if let Some((_, up @ 1..)) = at {
                p.press(Keys::B);
                (0..12).for_each(|_| _ = p.view.toy().is_some() && p.frame(None, Keys(0)));
                p.wait(16 * up);
            }
            let out = p.view.toy().is_some();
            p.press(Keys::L);
            p.wait(400);
            assert_eq!(p.view.page(), Page::Search, "{name}, {at:?}");
            p.demo.groups = None;
            p.hold(tab.0, tab.1, 50);
            for frame in 0..60 {
                p.frame(None, if frame == 30 && out { Keys::B } else { Keys(0) });
                if frame % 3 == 0 || (30..42).contains(&frame) {
                    let is = p.image();
                    let black = is.rgb.iter().filter(|&&c| c < 4).count() * 100 / is.rgb.len();
                    assert!(black < 30, "{name}, {at:?}, {frame}: a black page");
                }
            }
            back(&mut p);
            assert!(same(&was, &rests(&mut p)), "{name}, {at:?}: the drawer is not as it was");
        }
    }
}

/// Somebody has played with it, and wants to put it back: in the hand it is its picture again.
#[test]
fn whatever_was_done_to_it_it_goes_back_as_its_picture() {
    let mut demo = Demo::new();
    demo.state = Playing::Paused;
    let mut t = letters();
    for (n, mut drawer, name) in toys() {
        let mut chip = Chip::new();
        load(&mut chip, n, vec![]);
        let mut now = 1000;
        let mut input = |keys: Keys, touch: Option<(f32, f32)>| {
            now += 16;
            Input { now, dt: 16, keys, touch, ..Input::default() }
        };
        let m = Moment { model: &demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut lift = |d: &mut Drawer, t: &mut Type, keys: Keys| {
            d.bottom(&m, &mut List::default(), t);
            d.step(&m, &input(keys, None), &mut vec![])
        };
        for keys in [Keys(0), Keys::A, Keys(0), Keys::A] {
            (0..if keys == Keys(0) { 40 } else { 1 }).for_each(|_| _ = lift(&mut drawer, &mut t, keys));
        }
        (0..60).for_each(|_| _ = lift(&mut drawer, &mut t, Keys(0)));
        for first in [Keys::A, Keys::X, Keys::Y, Keys::UP, Keys::RIGHT] {
            for again in [Keys(0), first] {
                let mut thing = toy::toy(n).unwrap();
                let mut go = |thing: &mut dyn Toy, keys: Keys, frames: u32| {
                    for _ in 0..frames {
                        thing.step(&m, &input(keys, None), &mut vec![]);
                    }
                };
                for (keys, frames) in [(Keys(0), 40), (first, 12), (Keys(0), 60), (again, 12), (Keys(0), 60)] {
                    go(&mut *thing, keys, frames);
                }
                let most = if n == toy::KEYS { 60 } else { 40 };
                let tries = (0..most).take_while(|k| {
                    go(&mut *thing, if k % 20 == 0 || n == toy::KEYS { Keys::B } else { Keys(0) }, 1);
                    !thing.back()
                });
                assert!(tries.count() < most, "{name}, {first:?}: B is not answered");
                // what it writes down when it is put back the drawer reads
                let (mut out, mut after) = (vec![], Demo::new());
                thing.leave(&mut out);
                after.state = Playing::Paused;
                after.kept = out
                    .into_iter()
                    .filter_map(|o| if let Intent::Keep(n, b) = o { Some((n, b)) } else { None })
                    .collect();
                let m = Moment { model: &after, ..m };
                for lower in [false, true] {
                    let [flat, solid] = in_hand(&mut drawer, &mut *thing, &chip, &m, &mut t, lower);
                    let (other, size) = other(&flat, &solid, if lower { 320 } else { 400 });
                    let (a, b) = (mean(&flat, &solid), mean(&solid, &flat));
                    let far = (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max);
                    let what = format!("{name}, {first:?}, twice {}, lower {lower}", again.0 != 0);
                    assert!(other <= size / 300, "{what}: {other} of {size}");
                    assert!(far < if n == toy::TILT { 0.2 } else { 0.06 }, "{what}: {a:?} {b:?}");
                }
            }
        }
    }
}
