// SPDX-License-Identifier: MIT
//! What a hand that is quick, slow, trembling or in the way does to the CD and its case. As in the drawer, nothing moves on while the
//! rules say that all is at rest and no song plays, and that a pen has left is known three steps late.
use ft_toys::{cd::*, *};

struct Hand {
    cd: Cd,
    song: Tune<'static>,
    heard: Vec<Event>,
    /// The player is told about a jump so many steps later
    late: u32,
    jump: Option<(u32, u32)>,
}
impl Hand {
    fn new(playing: bool) -> Hand {
        let song = Tune { id: 1, playing, ms: 60_000, length: 200_000, ..Tune::default() };
        let mut h = Hand { cd: Cd::new(), song, heard: Vec::new(), late: 0, jump: None };
        h.go(3);
        h
    }
    fn go(&mut self, steps: u32) {
        for _ in 0..steps {
            self.song.ms += self.song.playing as u32 * 17;
            if let Some((left, ms)) = self.jump.take() {
                match left {
                    0 => self.song.ms = ms,
                    _ => self.jump = Some((left - 1, ms)),
                }
            }
            if self.cd.rest() && !self.song.playing {
                continue;
            }
            self.cd.step(&self.song);
            self.heard.extend(self.cd.events());
            for e in self.cd.events() {
                if let Action::Seek(ms) = e.action {
                    self.jump = Some((self.late, ms));
                }
            }
        }
    }
    fn key(&mut self, k: u16, then: u32) {
        self.cd.keys(k);
        self.go(2);
        self.cd.keys(0);
        self.go(then);
    }
    fn down(&mut self, x: f32, y: f32) {
        self.cd.touch(Touch::Down(x, y));
        self.go(1);
    }
    fn to(&mut self, x: f32, y: f32) {
        self.cd.touch(Touch::Move(x, y));
        self.go(1);
    }
    fn up(&mut self, then: u32) {
        self.go(3);
        self.cd.touch(Touch::Up);
        self.go(then);
    }
    fn tap(&mut self, x: f32, y: f32, steps: u32, then: u32) {
        self.down(x, y);
        let was = self.lid();
        // it trembles by two points
        (0..steps).for_each(|n| self.to(x + [0.1, 0., -0.1][n as usize % 3], y));
        assert!(steps < 60 || self.lid() == was);
        self.up(then);
    }
    /// Around the hub, `by` radians in every step
    fn round(&mut self, by: f32, steps: i32) {
        (1..=steps).for_each(|n| self.to(4. * (n as f32 * by).cos(), 4. * (n as f32 * by).sin()));
    }
    fn count(&mut self, s: Sound) -> usize {
        self.heard.drain(..).filter(|e| e.sound == s && e.action == Action::None).count()
    }
    fn jumps(&mut self) -> Vec<u32> {
        let ms = |e: Event| if let Action::Seek(ms) = e.action { Some(ms) } else { None };
        self.heard.drain(..).filter_map(ms).collect()
    }
    fn lid(&self) -> f32 {
        self.cd.view().lid.a
    }
    fn seat(&self) -> Seat {
        self.cd.view().seat
    }
    fn still(&mut self) {
        self.song.playing = false;
        self.go(1600);
        let v = self.cd.view();
        let state = (v.lid, v.disc, v.seat, v.lift, v.flip, v.press, v.preview);
        assert!(self.cd.rest(), "it never lies still: {state:?}");
    }
}

#[test]
fn a_tap_opens_and_shuts_however_long_it_lasts_and_two_quick_ones_are_two() {
    for steps in [1, 5, 25, 200] {
        let mut h = Hand::new(false);
        h.tap(0., 3., steps, 100);
        assert_eq!(h.lid(), 122., "{steps}");
        h.tap(6.2, -4., steps, 100);
        assert_eq!(h.lid(), 0., "{steps}");
    }
    // the second one in the middle comes while the lid still hangs there: it is not for the hub below it
    for gap in 1..60 {
        let mut h = Hand::new(false);
        h.tap(0., 0., 3, gap);
        h.tap(0., 0., 3, 100);
        assert!(h.lid() == 0. || h.lid() == 122.);
        assert!(h.lid() == 122. || h.seat() == Seat::Seated, "{gap}");
        assert!(gap > 14 || h.seat() == Seat::Seated, "{gap}");
        h.still();
    }
    // all of the tray around the disc is the case
    for (x, y) in [(-5.5, 5.6), (5.2, 5.6), (-5.5, -5.6), (-7., 0.), (6.3, 0.)] {
        let mut h = Hand::new(false);
        h.key(A, 100);
        h.tap(x, y, 3, 100);
        assert_eq!(h.lid(), 0., "{x} {y}");
    }
}
#[test]
fn a_lid_follows_the_pen_falls_when_it_is_let_go_and_flies_when_it_is_thrown() {
    // paused, it must not hang in the air
    let mut h = Hand::new(false);
    h.down(6., 0.);
    (1..14).for_each(|n| h.to(6. - n as f32 * 0.2, 0.));
    (0..10).for_each(|_| h.to(3.4, 0.));
    assert!((25. ..50.).contains(&h.lid()), "{}", h.lid());
    // a pen that trembles by a point does not move it
    let tremble = |h: &mut Hand| (0..30).for_each(|n| h.to(3.4 + [0.06, 0., -0.06][n % 3], [0.06, -0.06][n % 2]));
    tremble(&mut h);
    let at = h.lid();
    tremble(&mut h);
    assert_eq!(h.lid(), at);
    h.up(100);
    assert_eq!(h.lid(), 0.);
    assert_eq!(h.count(Sound::Shut), 1);
    h.still();
    // the same way, but quickly and let go on the way
    h.down(6., 0.);
    (1..8).for_each(|n| h.to(6. - n as f32 * 0.35, 0.));
    h.up(100);
    assert!(h.lid() > 60., "{}", h.lid());
    h.still();
}
#[test]
fn another_song_does_not_take_the_lid_or_the_loose_disc_out_of_the_hand() {
    let mut h = Hand::new(true);
    h.down(6., 0.);
    for n in 1..30 {
        h.song.id = 1 + n / 10;
        h.to(6. - n as f32 * 0.2, 0.);
    }
    assert!(h.lid() > 90., "{}", h.lid());
    let mut h = Hand::new(true);
    h.key(X, 200);
    h.down(4., 0.);
    h.round(0.2, 8);
    h.song.id = 2;
    h.round(0.2, 8);
    h.up(1);
    assert!(h.cd.view().disc.w > 8., "{}", h.cd.view().disc.w);
}
#[test]
fn winding_ends_with_the_song_and_below_a_shut_lid() {
    // Y is still held when the next song begins
    let mut h = Hand::new(true);
    h.key(A, 100);
    h.cd.keys(Y | RIGHT);
    h.go(40);
    assert!(h.cd.view().preview.is_some());
    (h.song.id, h.song.ms) = (2, 0);
    h.go(40);
    assert_eq!(h.cd.view().preview, None);
    h.cd.keys(0);
    h.go(5);
    assert_eq!(h.jumps(), []);
    // A shuts the case while the finger turns the disc
    h.down(4., 0.);
    h.round(-0.1, 10);
    h.key(A, 60);
    assert_eq!((h.lid(), h.cd.view().preview), (0., None));
    assert_eq!(h.jumps().len(), 1);
    h.up(5);
    assert_eq!(h.jumps(), []);
    h.still();
}
#[test]
fn turned_again_at_once_it_goes_on_from_where_it_was_turned_to() {
    let mut h = Hand::new(true);
    h.late = 25;
    h.key(A, 100);
    for _ in 0..4 {
        h.down(4., 0.);
        h.round(-0.2, 10);
        h.up(2);
    }
    let all = h.jumps();
    assert_eq!(all.len(), 4);
    assert!(all.windows(2).all(|w| (1200..1800).contains(&(w[1] - w[0]))), "{all:?}");
    // some time later from where the song has come to
    h.go(300);
    let now = h.song.ms;
    h.down(4., 0.);
    h.round(-0.2, 10);
    h.up(2);
    assert!((1200..1900).contains(&(h.jumps()[0] - now)));
    // a pen that only trembles on the disc does not change the time
    h.down(4., 0.);
    h.round(-0.1, 6);
    let at = h.cd.view().preview;
    let (x, y) = (4. * 0.6f32.cos(), -4. * 0.6f32.sin());
    for n in 0..60 {
        h.to(x + [0.06, 0., -0.06][n % 3], y + [0.06, -0.06][n % 2]);
        assert!(h.cd.view().preview.unwrap().abs_diff(at.unwrap()) < 40);
    }
}
#[test]
fn the_pen_alone_takes_the_disc_out_and_puts_it_back() {
    let mut h = Hand::new(false);
    // the hub lets it go, a pull takes it
    h.key(A, 100);
    h.tap(0., 0., 3, 60);
    assert_eq!(h.seat(), Seat::Free);
    h.tap(3., 3., 3, 60);
    assert_eq!(h.seat(), Seat::Free, "a touch is not a pull");
    h.down(3., 3.);
    (1..12).for_each(|n| h.to(3. + n as f32 * 0.1, 3.));
    h.up(150);
    assert_eq!((h.seat(), h.cd.view().lift), (Seat::Out, 1.));
    assert_eq!(h.jumps(), []);
    // back at the tray beside the disc, at the lid or at the cone, and out again with the stub, also of a shut case
    for (x, y) in [(5.5, 5.5), (-9., 0.), (0.2, 0.3)] {
        h.tap(x, y, 3, 200);
        assert_eq!((h.seat(), h.cd.view().lift, h.lid()), (Seat::Seated, 0., 122.), "{x} {y}");
        h.key(A, 100);
        assert_eq!(h.lid(), 0.);
        h.tap(7.7, -1., 3, 200);
        assert_eq!((h.seat(), h.cd.view().lift), (Seat::Out, 1.));
    }
    // a pull of the stub and one at the lid are worth a tap, and only one
    for (x, seat) in [(-9., Seat::Seated), (7.7, Seat::Out)] {
        h.down(x, 0.);
        (1..40).for_each(|n| h.to(x - n as f32 * 0.1, 0.));
        h.up(200);
        assert_eq!(h.seat(), seat, "{x}");
    }
    h.still();
}
#[test]
fn a_disc_goes_with_the_pen_on_either_side_and_stops_below_it() {
    for over in [false, true] {
        let mut h = Hand::new(false);
        h.key(X, 200);
        if over {
            h.key(A, 100);
        }
        // from above, the other side turns the other way around the axis of the disc
        let seen = |h: &Hand| if over { -h.cd.view().disc.a } else { h.cd.view().disc.a };
        let was = seen(&h);
        h.down(4., 0.);
        h.round(0.1, 10);
        assert!((0.8..1.1).contains(&(seen(&h) - was)), "{over} {}", seen(&h) - was);
        h.up(1);
        let w = h.cd.view().disc.w;
        assert!(if over { w < -4. } else { w > 4. }, "{over} {w}");
        assert_eq!(h.count(Sound::Flick), usize::from(w.abs() > 6.));
        // a finger that is only laid on it
        h.tap(3., 0., 12, 30);
        assert_eq!(h.cd.view().disc.w, 0.);
        assert_eq!(h.seat(), Seat::Out);
        h.still();
    }
}
#[test]
fn what_is_asked_while_the_disc_is_on_its_way_happens_when_it_has_arrived() {
    let mut h = Hand::new(false);
    h.key(X, 40);
    (0..3).for_each(|_| h.key(Y, 1));
    assert_eq!(h.cd.view().disc.w, 0., "nobody turns it in the air");
    h.go(60);
    assert!(h.cd.view().disc.w > 50., "{} {:?}", h.cd.view().disc.w, h.heard);
    assert_eq!(h.count(Sound::Flick), 3);
    // the hand stops it before it takes it up
    h.key(X, 0);
    while h.cd.view().lift == 1. {
        h.go(1);
    }
    assert!(h.cd.view().disc.w.abs() < 6.);
    // A in the meantime shuts the case after that
    h.key(A, 200);
    assert_eq!((h.seat(), h.lid()), (Seat::Seated, 0.));
    h.still();
}
#[test]
fn whatever_happens_in_between_it_comes_to_rest() {
    // the lid is pulled shut while the disc was asked for
    let mut h = Hand::new(false);
    h.key(X, 20);
    h.down(-7., 0.);
    (1..20).for_each(|n| h.to(-7. + n as f32 * 0.6, 0.));
    h.up(100);
    assert_eq!(h.lid(), 0.);
    h.still();
    h.key(A, 200);
    assert_ne!(h.seat(), Seat::Out, "asked for long ago");
    // the pen still turns the disc when it is put back
    let mut h = Hand::new(false);
    h.key(X, 200);
    h.down(4., 0.);
    h.cd.keys(X);
    h.round(0.1, 90);
    h.cd.keys(0);
    h.up(100);
    assert_eq!((h.seat(), h.cd.view().disc.w), (Seat::Seated, 0.));
    h.still();
}
#[test]
fn a_child_plays_for_an_hour() {
    let mut seed = 0x2545_F491u32;
    let mut any = move |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) % n
    };
    for round in 0..200 {
        let mut h = Hand::new(any(2) == 0);
        let (mut on, mut at) = (false, (0., 0.));
        for _ in 0..1000 {
            match any(40) {
                0 => h.cd.keys([A, X, Y, Y | RIGHT, B, X | A][any(6) as usize]),
                1..=3 => h.cd.keys(0),
                4 | 5 if !on => {
                    at = (any(170) as f32 / 10. - 8.5, any(120) as f32 / 10. - 6.);
                    h.cd.touch(Touch::Down(at.0, at.1));
                    on = true;
                }
                6 if on => {
                    h.cd.touch(Touch::Up);
                    on = false;
                }
                7 => h.song.id += (any(4) == 0) as u32,
                8 => h.song.playing ^= any(5) == 0,
                _ if on => {
                    at = (at.0 + any(9) as f32 / 10. - 0.4, at.1 + any(9) as f32 / 10. - 0.4);
                    h.cd.touch(Touch::Move(at.0, at.1));
                }
                _ => {}
            }
            h.go(1);
            let v = h.cd.view();
            assert!((0. ..=122.).contains(&v.lid.a) && (0. ..=1.).contains(&v.lift));
            assert!(v.seat != Seat::Out || v.lid.a > 60., "{round}: the lid is shut on the disc that is out");
            assert!(v.seat == Seat::Out || v.disc.w == 0.);
        }
        // everything is let go, and there is the case, shut, with the disc in it
        h.cd.keys(0);
        h.cd.touch(Touch::Up);
        h.still();
        if h.seat() == Seat::Out {
            h.key(X, 300);
        }
        assert!(h.seat() != Seat::Out && h.cd.view().lift == 0.);
        if h.lid() != 0. {
            h.key(A, 200);
        }
        assert_eq!(h.lid(), 0., "{round}");
        h.still();
    }
}
#[test]
fn a_tap_turns_the_disc_over_while_it_lies_still() {
    let mut h = Hand::new(false);
    h.key(X, 300);
    assert_eq!((h.seat(), h.cd.view().flip), (Seat::Out, 0.));
    for back in [true, false] {
        h.tap(3., 2., 3, 150);
        assert_eq!(h.cd.view().flip, if back { core::f32::consts::PI } else { 0. });
        assert_eq!(h.seat(), Seat::Out);
    }
    // the tap that stops it is not another one
    h.key(Y, 30);
    assert!(h.cd.view().disc.w != 0.);
    h.tap(3., 2., 8, 150);
    assert_eq!((h.cd.view().disc.w, h.cd.view().flip), (0., 0.));
    h.still();
}
#[test]
fn the_hinge_creaks_in_a_hand_and_not_when_the_lid_falls() {
    let mut h = Hand::new(false);
    h.count(Sound::Hinge);
    h.key(A, 100);
    let n = h.count(Sound::Hinge);
    assert!((2..7).contains(&n), "{n}");
}

#[test]
fn a_diameter_is_not_a_turn_or_a_throw() {
    for key in [A, X] {
        let mut h = Hand::new(false);
        h.key(key, 140);
        h.down(4., 0.);
        for x in [2., 1., -1., -2., -4.] {
            h.to(x, 0.);
        }
        h.up(1);
        assert_eq!(h.cd.view().disc.a, 0.);
        assert_eq!(h.cd.view().disc.w, 0.);
        assert!(h.jumps().is_empty());
    }
}

#[test]
fn the_lid_falls_right_but_never_through_a_disc_on_its_stand() {
    let mut h = Hand::new(false);
    h.key(A, 100);
    h.cd.ground([-1., 0., 0.]);
    h.go(120);
    assert_eq!(h.lid(), 122.);
    h.cd.ground([1., 0., 0.]);
    h.go(150);
    assert!(h.lid() < 45., "{}", h.lid());
    h.cd.ground(UPRIGHT);
    h.go(120);
    assert_eq!(h.lid(), 0.);
    assert_eq!(h.count(Sound::Shut), 1);
    h.key(X, 160);
    for g in [[1., 0., 0.], [0., 1., 0.], [0., 0., -1.]] {
        h.cd.ground(g);
        h.go(120);
        assert!(h.lid() > 70. && h.cd.view().lift == 1.);
    }
    h.still();
}

#[test]
fn a_loose_disc_knocks_when_shaken_then_lies_still() {
    let mut h = Hand::new(false);
    h.key(A, 100);
    h.tap(0., 0., 1, 50);
    assert_eq!(h.seat(), Seat::Free);
    for _ in 0..60 {
        h.cd.shake(0.9);
        h.go(1);
    }
    let knocks = h.count(Sound::Knock);
    assert!((1..=8).contains(&knocks), "{knocks}");
    h.still();
    assert_eq!(h.count(Sound::Knock), 0);
    assert!(h.jumps().is_empty());
}

#[test]
fn two_points_off_the_diameter_still_does_not_seek() {
    let mut h = Hand::new(false);
    h.key(A, 100);
    h.down(3.1, 0.125);
    for k in 1..=30 {
        h.to(3.1 - 0.21 * k as f32, 0.125);
    }
    h.up(12);
    assert!(h.jumps().is_empty());
}

#[test]
fn the_loose_disc_has_clearance_but_not_a_way_through_the_hub() {
    let mut h = Hand::new(false);
    h.key(A, 100);
    h.tap(0., 0., 1, 30);
    for x in [-1., 1.] {
        h.cd.ground([x, 0., 0.]);
        h.go(12);
        assert_eq!(h.cd.view().shift, [x * 0.08, 0.]);
        assert_eq!(h.seat(), Seat::Free);
    }
    h.still();
}
