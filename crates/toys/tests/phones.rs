// SPDX-License-Identifier: MIT
use ft_toys::{
    handset::{Glyph, Handset, PIXELS},
    lie::Lie,
    phone::{self, Phone},
    *,
};
fn wait<const L: bool>(p: &mut Handset<L>, n: usize) {
    for _ in 0..n {
        p.step(&Tune::default());
    }
}
/// It lies folded at first.
fn opened() -> Phone {
    let mut p = Phone::new();
    assert_eq!(p.view().lid.a, 0.);
    p.fold(false);
    wait(&mut p, 60);
    assert_eq!(p.view().lid.a, 155.);
    p
}
fn button<const L: bool>(p: &mut Handset<L>, key: u16) {
    p.keys(key);
    wait(p, 1);
    p.keys(0);
    wait(p, 1);
}
fn hit<const L: bool>(p: &mut Handset<L>, k: usize) {
    let [x, y, ..] = if L { lie::KEYS[k] } else { phone::KEYS[k] };
    p.touch(Touch::Down(x, y));
    wait(p, 1);
    p.touch(Touch::Move(x + 0.07, y - 0.06));
    wait(p, 1);
    p.touch(Touch::Up);
    wait(p, 1);
}
#[test]
fn one_finger_one_digit_even_on_the_way_out() {
    let mut p = opened();
    for _ in 0..11 {
        hit(&mut p, 0);
    }
    assert_eq!(p.view().display.number(), "11111111111");
    hit(&mut p, 14);
    p.touch(Touch::Down(-1.38, -4.62));
    wait(&mut p, 1);
    p.touch(Touch::Move(1.38, -4.62));
    wait(&mut p, 1);
    p.touch(Touch::Cancel);
    wait(&mut p, 1);
    assert_eq!(p.view().display.number(), "1");
    assert_eq!(p.view().pressed, None);
}
#[test]
fn shut_ringing_answers_once_and_sleep_hangs_up() {
    let mut p = opened();
    button(&mut p, A);
    wait(&mut p, 45);
    assert_eq!(p.view().lid.a, 0.);
    p.incoming();
    wait(&mut p, 5);
    assert_eq!(p.view().display.screen, 4);
    button(&mut p, A);
    wait(&mut p, 48);
    assert_eq!(p.view().display.screen, 3);
    p.console_shut();
    wait(&mut p, 45);
    assert_eq!(p.view().display.screen, 0);
    assert_eq!(p.view().lid.a, 155.);
}
/// HOME is not the lid of the console: the phone stays open as it was left, only the pen and the call are gone.
#[test]
fn the_home_menu_leaves_the_phone_open() {
    let mut p = opened();
    wait(&mut p, 60);
    let lid = p.view().lid.a;
    assert_eq!(lid, 155.);
    p.console_away();
    for _ in 0..60 {
        wait(&mut p, 1);
        assert_eq!(p.view().lid.a, lid);
    }
    p.console_shut();
    wait(&mut p, 1);
    assert!(p.view().lid.a < 100.);
}
#[test]
fn original_phone_states_and_moving_editor() {
    let mut p = opened();
    for k in [0, 0, 8, 12] {
        hit(&mut p, k)
    }
    assert_eq!(p.view().display.screen, 8);
    wait(&mut p, 110);
    for k in [0, 0, 5, 12] {
        hit(&mut p, k)
    }
    assert_eq!(p.view().display.screen, 2);
    wait(&mut p, 120);
    assert_eq!(p.view().display.screen, 3);
    hit(&mut p, 14);
    hit(&mut p, 16);
    assert_eq!(p.view().display.screen, 6);
    hit(&mut p, 3);
    let mut p = Box::new(p);
    hit(&mut p, 0);
    hit(&mut p, 1);
    assert_eq!(p.view().display.memo(), "가");
    hit(&mut p, 12);
    assert_eq!(p.view().display.screen, 7);
    wait(&mut p, 210);
    assert_eq!(p.view().display.screen, 0);
    hit(&mut p, 17);
    assert_eq!(p.view().display.screen, 9);
    p.keys(RIGHT);
    p.step(&Tune { title: "A", ..Tune::default() });
    assert!(p.events().iter().any(|e| e.action == Action::Next));
    p.keys(0);
    wait(&mut p, 1);
    hit(&mut p, 14);
    hit(&mut p, 15);
    assert_eq!(p.view().display.screen, 5);
    hit(&mut p, 5);
    assert_eq!(p.view().display.screen, 10);
    hit(&mut p, 14);
    assert_eq!(p.view().display.screen, 0);
}
#[test]
fn hinges_have_exact_stops_after_two_thousand_cycles() {
    let mut p = Lie::new();
    for _ in 0..2000 {
        p.sideways(true);
        wait(&mut p, 35);
        assert_eq!(p.view().roll.a, 90.);
        p.fold(true);
        wait(&mut p, 60);
        assert_eq!((p.view().lid.a, p.view().roll.a), (0., 0.));
        p.fold(false);
        wait(&mut p, 35);
        assert_eq!(p.view().lid.a, 155.);
    }
    wait(&mut p, 620);
    assert!(p.rest());
}
#[test]
fn bill_plane_sleep_and_records() {
    let mut p = Lie::new();
    p.clock([2026, 12, 25, 5, 9, 55, 6]);
    button(&mut p, A | X | B);
    assert_eq!(p.view().display.screen, 3);
    wait(&mut p, 200);
    assert_eq!(p.view().display.screen, 5);
    button(&mut p, A);
    assert_eq!(p.view().display.screen, 6);
    button(&mut p, A);
    assert_eq!(p.view().display.screen, 7);
    wait(&mut p, 300);
    assert_eq!(p.view().display.owned, 1);
    assert!(p.view().display.money > 14630);
    let save = p.save();
    assert!(p.load(&save));
    assert_eq!(save, p.save());
    assert!(!p.load(&save[..271]));
    p.service(false);
    wait(&mut p, 1);
    button(&mut p, A);
    assert_eq!(p.view().display.screen, 11);
    button(&mut p, A);
    wait(&mut p, 50);
    assert_eq!(p.view().roll.a, 90.);
    assert_eq!(p.view().display.screen, 12);
    button(&mut p, B);
    assert_eq!(p.view().display.plane, 1);
    p.console_shut();
    wait(&mut p, 1);
    assert_eq!(p.view().display.paused, 1);
    button(&mut p, B);
    assert_eq!(p.view().display.paused, 0);
    button(&mut p, X);
    wait(&mut p, 50);
    assert_eq!(p.view().display.screen, 0);
    assert_eq!(p.view().roll.a, 0.);
}
/// The display is painted by one thread at a time, and other tests may be at it.
fn painted(mut lcd: impl FnMut() -> Option<(usize, usize)>) -> (usize, usize) {
    loop {
        match lcd() {
            Some(size) => return size,
            None => std::thread::yield_now(),
        }
    }
}
#[test]
fn both_glass_buffers_have_clipped_letters_and_opaque_pixels() {
    let mut p = opened();
    let mut l = Lie::new();
    let mut buf = vec![0u16; PIXELS].into_boxed_slice();
    let out: &mut [u16; PIXELS] = (&mut *buf).try_into().unwrap();
    let glyph = |_: char, _: u8| Glyph { width: 8, left: 0, rows: [0xff; 16] };
    let song = "가나다라🛩".repeat(200);
    let t = Tune { title: &song, artist: &song, playing: true, ..Tune::default() };
    p.step(&t);
    assert_eq!(painted(|| p.lcd(out, None, glyph)), (128, 128));
    for y in 0..128 {
        assert!(out[y * 256..y * 256 + 128].iter().all(|x| x & 0x8000 != 0));
    }
    assert!(out[128..176].iter().all(|x| x & 0x8000 != 0));
    hit(&mut p, 17);
    p.step(&t);
    painted(|| p.lcd(out, Some(&[0x8123; 48 * 48]), glyph));
    assert_eq!(out[20 * 256 + 6], 0x8123);
    l.step(&t);
    out.fill(0);
    assert_eq!(painted(|| l.lcd(out, None, glyph)), (110, 146));
    assert!((0..146).all(|y| out[y * 256..y * 256 + 110].iter().all(|x| x & 0x8000 != 0)));
    button(&mut l, X);
    wait(&mut l, 45);
    assert_eq!(painted(|| l.lcd(out, None, glyph)), (195, 146));
    assert!(out[194] != 0);
}
#[test]
fn holds_and_untrusted_records() {
    let mut p = opened();
    let mut b = [255; 63];
    b[..4].copy_from_slice(b"FLP1");
    assert!(p.load(&b));
    assert!(!p.load(&b[..62]));
    assert_eq!(p.save()[9], 0);
    p.antenna(true);
    p.charm_kind(1);
    wait(&mut p, 60);
    assert_eq!(p.view().whip, 3.2);
    let save = p.save();
    assert!(p.load(&save));
    assert_eq!(p.save(), save);
    p.fold(false);
    wait(&mut p, 60);
    for _ in 0..2 {
        p.touch(Touch::Down(1.38, -7.74));
        wait(&mut p, 60);
        p.touch(Touch::Up);
        wait(&mut p, 125);
    }
    assert_eq!(p.view().display.locked, 0);
    wait(&mut p, 1000);
    assert!(p.rest());
}

#[test]
fn tena_dial_cut_bill_notice_rest_and_back() {
    let mut p = Lie::new();
    p.clock([2026, 12, 25, 5, 20, 0, 0]);
    hit(&mut p, 0);
    assert_eq!(p.view().display.screen, 1);
    hit(&mut p, 12);
    assert_eq!(p.view().display.screen, 2);
    wait(&mut p, 40);
    assert_eq!(p.view().display.tone, 1);
    button(&mut p, X);
    assert_eq!(p.view().display.screen, 0);
    button(&mut p, A);
    button(&mut p, X);
    assert_eq!(p.view().display.screen, 4);
    wait(&mut p, 110);
    assert_eq!(p.view().display.screen, 0);
    assert!(p.view().display.escape > 0);
    button(&mut p, A);
    wait(&mut p, 200);
    button(&mut p, DOWN);
    button(&mut p, A);
    assert_eq!(p.view().display.screen, 8);
    button(&mut p, X);
    assert_eq!(p.view().display.screen, 0);
    let mut b = p.save();
    // Re-enter the same month at the first notification, then at the cap.
    b[12..16].copy_from_slice(&40000i32.to_le_bytes());
    assert!(p.load(&b));
    wait(&mut p, 90);
    assert_eq!(p.view().display.screen, 9);
    hit(&mut p, 16);
    assert_eq!(p.view().display.screen, 8);
    button(&mut p, X);
    wait(&mut p, 90);
    assert_eq!(p.view().display.screen, 0);
    let mut b = p.save();
    b[12..16].copy_from_slice(&60000i32.to_le_bytes());
    assert!(p.load(&b));
    button(&mut p, A);
    assert_eq!(p.view().display.screen, 10);
    p.clock([2027, 1, 1, 5, 0, 0, 0]);
    wait(&mut p, 1);
    assert_eq!((p.view().display.screen, p.view().display.money), (0, 14630));
}
#[test]
fn folding_phone_language_and_two_independent_editors() {
    let mut en = opened();
    let mut ko = opened();
    en.english(true);
    hit(&mut en, 16);
    hit(&mut ko, 16);
    hit(&mut en, 1);
    hit(&mut ko, 3);
    hit(&mut en, 1);
    hit(&mut ko, 0);
    hit(&mut ko, 1);
    assert_eq!(en.view().display.memo(), "B");
    assert_eq!(ko.view().display.memo(), "가");
}
#[test]
fn a_push_on_the_way_turns_the_lid_round() {
    for gap in 1..24 {
        let mut p = opened();
        button(&mut p, A);
        wait(&mut p, gap);
        button(&mut p, A);
        wait(&mut p, 60);
        assert_eq!(p.view().lid.a, 155., "shut, and after {gap} steps open again");
        button(&mut p, A);
        wait(&mut p, 60);
        button(&mut p, A);
        wait(&mut p, gap);
        button(&mut p, A);
        wait(&mut p, 60);
        assert_eq!(p.view().lid.a, 0., "opened, and after {gap} steps shut again");
    }
}
#[test]
fn a_thrown_lid_goes_on_and_a_slow_one_springs_back() {
    thrown(opened);
    thrown(Lie::new);
}
fn thrown<const L: bool>(open: fn() -> Handset<L>) {
    // for three steps more nobody knows that the pen is gone
    for (by, shut) in [(-0.4, true), (-0.1, false)] {
        let mut p = open();
        let mut y = 5.;
        p.touch(Touch::Down(0., y));
        wait(&mut p, 1);
        while p.view().lid.a > 125. {
            y += by;
            p.touch(Touch::Move(0., y));
            wait(&mut p, 1);
        }
        wait(&mut p, 3);
        p.touch(Touch::Up);
        wait(&mut p, 60);
        assert_eq!(p.view().lid.a == 0., shut);
    }
}
#[test]
fn buttons_work_while_a_pen_rests_on_a_key() {
    let mut p = opened();
    p.touch(Touch::Down(0., -5.66));
    wait(&mut p, 5);
    assert_eq!(p.view().pressed, Some(4));
    button(&mut p, A);
    assert_eq!(p.view().pressed, None);
    wait(&mut p, 60);
    assert_eq!(p.view().lid.a, 0.);
    p.touch(Touch::Up);
    wait(&mut p, 60);
    assert_eq!(p.view().lid.a, 0., "that pen has nothing to say any more");
}
#[test]
fn the_pendant_follows_a_roll_while_its_eyelet_stays_fixed() {
    let mut p = opened();
    let at = p.view().beads.p[0];
    for (g, k, sign) in [([-1., 0., 0.], 0, -1), ([0., 1., 0.], 1, 1), ([0., -1., 0.], 1, -1)] {
        p.ground(g);
        wait(&mut p, 360);
        let b = &p.view().beads.p;
        assert_eq!(b[0], at);
        assert!(p.feels(b[10][0] as f32 / 65536. - Phone::bead_offset(10), b[10][1] as f32 / 65536.));
        assert!(sign * (b[10][k] - at[k]) > 3 * 65536, "{g:?} {:?}", b[10]);
    }
}
#[test]
fn the_edge_of_the_lid_is_the_lid_and_the_strap_rattles() {
    let mut p = opened();
    p.touch(Touch::Down(2.1, 4.));
    wait(&mut p, 1);
    p.touch(Touch::Up);
    wait(&mut p, 60);
    assert_eq!((p.view().lid.a, p.view().whip), (0., 0.));
    wait(&mut p, 1000);
    assert!(p.feels(-3.2, -2.) && !p.feels(-6., -2.));
    let was = p.view().beads.p[4][0];
    p.touch(Touch::Down(-3.2, -2.));
    p.step(&Tune::default());
    assert!(p.events().iter().any(|e| e.sound == Sound::Clack));
    assert!(p.view().beads.p[4][0] < was);
    p.touch(Touch::Up);
    wait(&mut p, 1500);
    assert!((p.view().beads.p[4][0] - was).abs() < 1300, "hangs where it hung, to a fiftieth of a centimetre");
}
#[test]
fn a_title_begins_at_its_beginning() {
    let glyph = |c: char, _: u8| Glyph { width: 11, left: 0, rows: [(c as u16 | 1) & 0x7ff; 16] };
    let song = |id, title| Tune { id, title, playing: true, length: 1, ..Tune::default() };
    let outside = |p: &Phone| {
        let mut buf = vec![0u16; PIXELS].into_boxed_slice();
        // another test may paint just now
        while p.lcd((&mut *buf).try_into().unwrap(), None, glyph).is_none() {}
        (0..27).flat_map(|y| buf[y * 256 + 128..y * 256 + 176].to_vec()).collect::<Vec<_>>()
    };
    let (mut p, mut fresh) = (Phone::new(), Phone::new());
    for _ in 0..90 {
        p.step(&song(1, "a title that is long"));
    }
    let runs = outside(&p);
    p.step(&song(2, "another one that is long"));
    fresh.step(&song(2, "another one that is long"));
    assert!(outside(&p) == outside(&fresh) && runs != outside(&p));
    for _ in 0..60 {
        p.step(&song(2, "another one that is long"));
    }
    assert!(outside(&p) == outside(&fresh), "and stands there for a second");
}
#[test]
fn the_light_stays_while_it_rings_and_comes_for_an_answer() {
    let mut p = opened();
    p.incoming();
    for _ in 0..22 {
        wait(&mut p, 60);
        assert!(p.view().display.screen == 4 && p.view().display.lamp > 0);
    }
    wait(&mut p, 180);
    assert!(p.view().display.screen != 4 && p.view().display.lamp > 0, "a missed call is to be read");
    button(&mut p, B);
    for k in [0, 1, 2, 12] {
        hit(&mut p, k);
    }
    for _ in 0..16 * 60 {
        wait(&mut p, 1);
        assert!(p.view().display.lamp > 0, "nor does it go out before a call has ended");
    }
}
#[test]
fn letters_keep_their_tails() {
    let shown = |g: fn(char, u8) -> Glyph| {
        let mut buf = vec![0u16; PIXELS].into_boxed_slice();
        opened().lcd((&mut *buf).try_into().unwrap(), None, g);
        buf
    };
    let none = shown(|_, _| Glyph { width: 6, left: 0, rows: [0; 16] });
    let tail = shown(|_, _| Glyph { width: 6, left: 0, rows: core::array::from_fn(|i| if i == 13 { 14 } else { 0 }) });
    assert!(none != tail, "g and y hang below the size of their font");
}
/// Two letters of Thai with a mark over the first, and a title from the right that is longer than its line
#[test]
fn marks_and_titles_from_the_right() {
    let line = |title: &str| {
        let mut p = opened();
        let t = Tune { id: 7, title, playing: true, length: 200_000, ..Tune::default() };
        (0..3).for_each(|_| p.step(&t));
        let mut buf = vec![0u16; PIXELS].into_boxed_slice();
        let glyph = |c: char, _: u8| match c {
            '\u{E31}' => Glyph { width: 0, left: -3, rows: [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
            'x' => Glyph { width: 6, left: 0, rows: [0x1f; 16] },
            'e' => Glyph { width: 6, left: 0, rows: [0x15; 16] },
            '\u{200F}' => Glyph::default(),
            _ => Glyph { width: 6, left: 0, rows: [0; 16] },
        };
        p.lcd((&mut *buf).try_into().unwrap(), None, glyph);
        buf
    };
    // where two displays differ: the one inside is 128 dots wide and high, the one outside lies to the right of it
    let differ = |a: &[u16], b: &[u16]| -> Vec<(usize, usize)> {
        (0..128 * 256).filter(|&i| a[i] != b[i]).map(|i| (i % 256, i / 256)).collect()
    };
    let (plain, marked) = (line("aa"), line("a\u{E31}a"));
    // one dot on each of them: over the first letter, which begins at 146 outside and at 22 inside
    assert_eq!(differ(&plain, &marked), [(146 + 4, 13), (22 + 4, 69)]);
    // the line as it is seen from left to right: the end on the left, the beginning on the right
    let long = "e".repeat(20) + &"x".repeat(20);
    for (mark, first) in [("", "e"), ("\u{200F}", "x")] {
        let line = |title: &str| line(&[mark, title].concat());
        assert_eq!(differ(&line(&long), &line(&first.repeat(40))), []);
    }
}
#[test]
fn the_key_on_the_edge_lights_the_clock() {
    let mut p = Phone::new();
    wait(&mut p, 1200);
    assert!(p.rest() && p.view().display.lamp == 0);
    p.touch(Touch::Down(-2.4, -3.4));
    p.step(&Tune::default());
    assert!(p.events().iter().filter(|e| e.sound == Sound::Button).count() == 1);
    wait(&mut p, 10);
    assert!(p.view().side == 1. && p.view().display.lamp > 0 && p.view().lid.a == 0.);
    p.touch(Touch::Up);
    p.step(&Tune::default());
    assert!(p.events().iter().filter(|e| e.sound == Sound::Release).count() == 1);
    wait(&mut p, 1200);
    assert!(p.rest() && p.view().side == 0.);
}
#[test]
fn left_alone_it_sleeps_on_every_screen() {
    // a memo, a melody, and the speaking clock, which hangs up after a minute
    let lines: [(&[usize], i32); 3] = [(&[16, 4], 6), (&[15, 5, 4], 10), (&[0, 0, 5, 12], 3)];
    for (keys, screen) in lines {
        let mut p = opened();
        for &k in keys {
            hit(&mut p, k);
            wait(&mut p, 20);
        }
        wait(&mut p, 600);
        assert_eq!(p.view().display.screen, screen);
        wait(&mut p, 90 * 60);
        assert!(p.rest() && p.view().display.lamp == 0, "{screen}");
        assert_eq!(p.view().display.screen, if screen == 3 { 0 } else { screen });
    }
}
/// What its display says, and its dots
fn says(p: &Lie) -> (String, Box<[u16]>) {
    let mut buf = vec![0u16; PIXELS].into_boxed_slice();
    let mut said = String::new();
    painted(|| {
        said.clear();
        p.lcd((&mut *buf).try_into().unwrap(), None, |c, _| {
            said.push(c);
            Glyph { width: 7, left: 0, rows: core::array::from_fn(|i| if i == 13 { c as u16 | 1 } else { 0 }) }
        })
    });
    (said, buf)
}
fn song(id: u32, title: &str) -> Tune<'_> {
    Tune { id, title, playing: true, length: 1, ..Tune::default() }
}
/// The game is there and waits for the first beat of the wings.
fn ready(t: &Tune) -> Lie {
    let mut p = Lie::new();
    p.service(false);
    p.step(t);
    for frames in [2, 50] {
        button(&mut p, A);
        (0..frames).for_each(|_| p.step(t));
    }
    let d = &p.view().display;
    assert_eq!((d.screen, d.plane, p.view().roll.a), (12, 0, 90.));
    p
}
/// Somebody flies until so many roofs lie behind the plane.
fn flown(t: &Tune, roofs: i32) -> Lie {
    for beat in 14..60 {
        let mut p = ready(t);
        for f in 0..60 * 20 {
            p.keys(if f % beat == 0 { B } else { 0 });
            p.step(t);
            let d = &p.view().display;
            if d.score >= roofs && d.plane == 1 {
                p.keys(0);
                p.step(t);
                return p;
            }
        }
    }
    panic!("nobody gets past {roofs} roofs");
}
#[test]
fn the_last_strip_of_the_small_display_shows_whole_letters() {
    let mut p = Lie::new();
    wait(&mut p, 1);
    // each letter has ink in its lowest row only, where a comma and the tail of a g are
    let (words, dots) = says(&p);
    let strip = |y: usize| &dots[y * 256..y * 256 + 110];
    assert!(words.contains("메뉴") && (132..146).any(|y| strip(y).windows(2).any(|w| w[0] != w[1])));
}
#[test]
fn a_title_on_the_small_display_begins_at_its_beginning() {
    let (long, other) = (song(1, "a title that is long"), song(2, "another one that is long"));
    let (mut p, mut fresh) = (Lie::new(), Lie::new());
    (0..90).for_each(|_| p.step(&long));
    let runs = says(&p).1;
    p.step(&other);
    fresh.step(&other);
    assert!(says(&p).1 == says(&fresh).1 && runs != says(&p).1);
    let first = says(&fresh).1;
    (0..60).for_each(|_| fresh.step(&other));
    assert!(says(&fresh).1 == first, "and stands there for a second");
    (0..60).for_each(|_| fresh.step(&other));
    assert!(says(&fresh).1 != first, "before it goes round");
}
#[test]
fn a_flight_keeps_the_name_of_its_song() {
    let (a, b) = (song(1, "monday"), song(2, "sunday"));
    let mut p = ready(&a);
    assert!(says(&p).0.contains("monday"));
    p.step(&b);
    assert!(says(&p).0.contains("sunday"), "it had not started: the town of the new song");
    p.keys(B);
    p.step(&b);
    p.step(&a);
    let now = says(&p).0;
    assert!(p.view().display.plane == 1 && !now.contains("monday") && !now.contains("sunday"), "{now}");
}
#[test]
fn a_message_stands_alone_and_a_head_that_turns_by_itself_asks_for_nothing() {
    let t = song(1, "monday");
    let mut p = Lie::new();
    p.step(&t);
    for k in [0, 0, 8, 12] {
        hit(&mut p, k);
    }
    p.step(&t);
    let now = says(&p).0;
    assert!(now.contains("긴급 번호는") && !now.contains("monday"), "{now}");
    let mut p = Lie::new();
    p.service(false);
    p.step(&t);
    button(&mut p, A);
    button(&mut p, A);
    p.step(&t);
    let now = says(&p).0;
    assert!(p.view().roll.a < 45. && p.view().display.screen == 12 && !now.contains("확인"), "{now}");
    (0..60).for_each(|_| p.step(&t));
    p.sideways(false);
    (0..60).for_each(|_| p.step(&t));
    assert!(p.view().roll.a == 0. && says(&p).0.contains("확인: 날기"), "stood up by hand it can be flown from there");
}
#[test]
fn a_flight_that_is_put_away_counts() {
    let t = song(1, "monday");
    for shut in [false, true] {
        let mut p = flown(&t, 2);
        if shut {
            p.fold(true);
            (0..60).for_each(|_| p.step(&t));
            assert_eq!(p.view().lid.a, 0.);
        }
        let mut next = Lie::new();
        assert!(next.load(&p.save()));
        next.step(&t);
        assert_eq!((next.view().display.top, next.view().display.best), (2, 2));
        // and the one that was asked flies on
        assert_eq!((p.view().display.screen, p.view().display.plane), (12, 1));
    }
}
#[test]
fn a_flick_turns_the_head_and_a_slow_push_springs_back() {
    for (by, lies) in [(0.5, 90.), (0.1, 0.)] {
        let mut p = Lie::new();
        wait(&mut p, 1);
        for from in [0., 90.] {
            // less than half of the way by itself
            p.touch(Touch::Down(0., 1.));
            wait(&mut p, 1);
            let steps = (1.3 / by) as usize;
            for f in 1..=steps {
                p.touch(Touch::Move(by * f as f32, 1.));
                wait(&mut p, 1);
            }
            wait(&mut p, 3);
            p.touch(Touch::Up);
            wait(&mut p, 60);
            assert_eq!(p.view().roll.a, if from == 0. { lies } else { 0. }, "{by} from {from}");
        }
    }
}
#[test]
fn a_lying_head_that_is_pulled_down_folds() {
    let mut p = Lie::new();
    p.sideways(true);
    wait(&mut p, 50);
    p.touch(Touch::Down(0., 1.));
    wait(&mut p, 1);
    for f in 1..12 {
        p.touch(Touch::Move(0.02 * f as f32, 1. - 0.1 * f as f32));
        wait(&mut p, 1);
    }
    p.touch(Touch::Up);
    wait(&mut p, 90);
    assert_eq!((p.view().roll.a, p.view().lid.a), (0., 0.));
}

/// Presses a place of the plate for some steps, sliding from `a` to `b`.
fn slide<const L: bool>(p: &mut Handset<L>, a: [f32; 2], b: [f32; 2], n: usize) -> usize {
    p.touch(Touch::Down(a[0], a[1]));
    let mut pressed = 0;
    for k in 0..=n {
        let t = k as f32 / n as f32;
        p.touch(Touch::Move(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t));
        p.step(&Tune::default());
        pressed += p.events().iter().filter(|e| e.sound == Sound::Button).count();
    }
    p.touch(Touch::Up);
    wait(p, 4);
    pressed
}
fn at(keys: &[[f32; 4]], k: usize) -> [f32; 2] {
    [keys[k][0], keys[k][1]]
}
#[test]
fn a_pen_that_slides_over_the_digits_presses_each() {
    let mut p = opened();
    let keys = &ft_toys::phone::KEYS;
    assert_eq!(slide(&mut p, at(keys, 0), at(keys, 2), 30), 3);
    assert_eq!(slide(&mut p, at(keys, 2), at(keys, 8), 30), 3);
    assert_eq!(p.view().display.number(), "123369");
    // on to a key that ends the call: that is not meant
    let was = p.view().display.screen;
    slide(&mut p, at(keys, 2), at(keys, 14), 30);
    assert_eq!(p.view().display.screen, was);
    assert!(p.view().pressed.is_none());
    // a pen that trembles on the edge between two keys
    let mut p = opened();
    let [x, y] = at(keys, 4);
    p.touch(Touch::Down(x, y));
    for k in 0..60 {
        p.touch(Touch::Move(x + keys[4][2] + if k % 2 == 0 { 0.05 } else { -0.05 }, y));
        p.step(&Tune::default());
    }
    p.touch(Touch::Up);
    wait(&mut p, 4);
    assert_eq!(p.view().display.number(), "5");
    let mut p = Lie::new();
    wait(&mut p, 200);
    let keys = &ft_toys::lie::KEYS;
    assert_eq!(slide(&mut p, at(keys, 3), at(keys, 5), 30), 3);
    assert_eq!(p.view().display.number(), "456");
}
#[test]
fn a_digit_tapped_while_the_lid_opens_goes_down_when_it_is_open() {
    let mut p = Phone::new();
    wait(&mut p, 5);
    button(&mut p, A);
    wait(&mut p, 5);
    assert!(p.view().lid.a > 0. && p.view().lid.a < 155.);
    hit(&mut p, 4);
    wait(&mut p, 120);
    assert_eq!((p.view().lid.a, p.view().display.number()), (155., "5"));
    // an arrow opens it too
    let mut p = Phone::new();
    wait(&mut p, 5);
    button(&mut p, UP);
    wait(&mut p, 120);
    assert_eq!(p.view().lid.a, 155.);
}
#[test]
fn a_digit_does_not_wait_below_a_lid_that_is_shut_again() {
    let digit_then = |then: fn(&mut Phone)| {
        let mut p = Phone::new();
        wait(&mut p, 5);
        button(&mut p, A);
        while p.view().lid.a < 30. {
            wait(&mut p, 1);
        }
        hit(&mut p, 4);
        then(&mut p);
        if p.view().lid.a == 0. {
            button(&mut p, A);
        }
        wait(&mut p, 120);
        assert_eq!(p.view().lid.a, 155.);
        p.view().display.number().to_string()
    };
    assert_eq!(digit_then(|p| wait(p, 120)), "5");
    // pulled shut by hand
    let pulled = digit_then(|p| {
        let mut y = if p.view().lid.a > 100. { 5. } else { 0. };
        p.touch(Touch::Down(0., y));
        wait(p, 1);
        for _ in 0..30 {
            y -= 0.25;
            p.touch(Touch::Move(0., y));
            wait(p, 1);
        }
        p.touch(Touch::Up);
        wait(p, 60);
        assert_eq!(p.view().lid.a, 0.);
    });
    assert_eq!(pulled, "");
    // the console was shut meanwhile
    assert_eq!(digit_then(|p| p.console_shut()), "");
}
#[test]
fn the_key_on_the_edge_rings_when_the_clock_is_lit() {
    let mut p = Phone::new();
    wait(&mut p, 5);
    let press = |p: &mut Phone| {
        p.touch(Touch::Down(-2.5, -3.4));
        wait(p, 3);
        p.touch(Touch::Up);
        wait(p, 10);
        p.view().display.screen
    };
    assert_eq!([press(&mut p), press(&mut p), press(&mut p)], [0, 4, 0], "light, ring, silence");
    // later it only lights the clock again
    wait(&mut p, 60 * 14);
    assert_eq!(press(&mut p), 0);
}
#[test]
fn the_pendant_is_changed_by_a_tap() {
    let mut p = opened();
    let tap = |p: &mut Phone, y: f32| {
        p.touch(Touch::Down(-3.4, y));
        wait(p, 3);
        p.touch(Touch::Up);
        wait(p, 5);
        p.view().display.charm
    };
    assert_eq!([tap(&mut p, -3.), tap(&mut p, -5.6), tap(&mut p, -5.6)], [0, 1, 2]);
    // nothing hangs there: where it was is nothing to touch, the eye in the shell brings it back
    assert!(!p.feels(-3.4, -5.6));
    assert_eq!(tap(&mut p, -0.8), 0);
}
#[test]
fn on_the_line_a_digit_sounds_as_its_tones() {
    let mut p = opened();
    // the keys click
    hit(&mut p, 18);
    hit(&mut p, 0);
    p.incoming();
    wait(&mut p, 3);
    hit(&mut p, 12);
    wait(&mut p, 10);
    assert_eq!(p.view().display.screen, 3);
    let [x, y] = at(&ft_toys::phone::KEYS, 6);
    p.touch(Touch::Down(x, y));
    p.step(&Tune::default());
    let tones: Vec<_> = p.events().iter().filter(|e| e.sound == Sound::Call).map(|e| e.part).collect();
    assert_eq!(tones, [0]);
}

#[test]
fn the_air_above_the_aerial_cannot_pull_it_out() {
    let mut p = opened();
    assert!(p.feels(2.5, 0.5));
    assert!(!p.feels(3.0, 3.8));
    p.antenna(true);
    wait(&mut p, 60);
    assert!(p.feels(3.0, 3.8));
    p.touch(Touch::Down(2.26, 6.));
    wait(&mut p, 1);
    p.touch(Touch::Up);
    wait(&mut p, 60);
    assert_eq!((p.view().lid.a, p.view().whip), (0., 3.2));
}

#[test]
fn empty_mat_beyond_the_cord_does_not_rattle() {
    let mut p = opened();
    wait(&mut p, 600);
    assert!(!p.feels(-5.2, -1.2));
    assert!(p.feels(-4.3, -5.6));
}

#[test]
fn a_held_star_does_not_escape_back_to_its_resting_place() {
    let mut p = opened();
    wait(&mut p, 600);
    let tip = |p: &Phone| p.view().beads.p[10][0] as f32 / 65536. - Phone::bead_offset(10);
    let x = tip(&p);
    p.touch(Touch::Down(x, -5.6));
    wait(&mut p, 1);
    for i in 1..=20 {
        p.touch(Touch::Move(x - i as f32 * 0.1, -5.6 + i as f32 * 0.06));
        wait(&mut p, 1);
    }
    wait(&mut p, 100);
    assert!(tip(&p) < x - 1.25, "{} to {}", x, tip(&p));
    p.touch(Touch::Up);
    wait(&mut p, 1600);
    assert!((tip(&p) - x).abs() < 0.15 && p.rest());
}
