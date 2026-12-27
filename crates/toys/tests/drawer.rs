// SPDX-License-Identifier: MIT
use ft_toys::{cd::*, floppy::*, globe::Globe, keys::*, pinwheel::*, *};
fn frames<M: Rules>(s: &mut Toy<M>, n: usize) {
    for _ in 0..n {
        s.step(&Tune::default());
    }
}
fn press<M: Rules>(s: &mut Toy<M>, key: u16) {
    s.keys(key);
    frames(s, 1);
    s.keys(0);
    frames(s, 1);
}
fn noise<M: Rules>(s: &mut Toy<M>) {
    s.touch(Touch::Down(2., 0.));
    for n in 0..40 {
        s.touch(Touch::Move(2., if n % 2 == 0 { 0.12 } else { -0.12 }));
        frames(s, 1);
    }
    s.touch(Touch::Up);
    frames(s, 1);
}
fn stress<M: Rules>(s: &mut Toy<M>) {
    let b = s.save();
    assert!(!s.load(&b[..9]));
    assert!(s.load(&b));
    for n in 0..2000 {
        s.tilt(if n % 2 == 0 { 1e30 } else { -1e30 }, f32::NAN);
        s.shake(f32::MAX);
        s.keys(if n % 11 == 0 { 255 } else { 0 });
        s.touch(match n % 7 {
            0 => Touch::Down(1., 0.),
            1 => Touch::Move(1., 0.1),
            2 => Touch::Move(100., -100.),
            3 => Touch::Move(-4., 5.),
            4 => Touch::Up,
            5 => Touch::Move(f32::NAN, 0.),
            _ => Touch::Cancel,
        });
        frames(s, 1);
        assert!(s.events().iter().all(|e| (0.0..=1.).contains(&e.hard) && e.pan.abs() <= 1.));
    }
}
#[test]
fn four_points_of_noise_do_not_spin() {
    let mut g = Globe::new();
    noise(&mut g);
    assert_eq!(g.view().yaw, 0.);
    let mut f = Floppy::new();
    noise(&mut f);
    assert_eq!(f.view().film.a, 0.);
}
#[test]
fn eleven_presses_and_both_hands() {
    let mut s = Keys::new();
    press(&mut s, RIGHT);
    let mut count = 0;
    for _ in 0..11 {
        s.touch(Touch::Down(-2.9, 0.));
        for j in 0..24 {
            if j == 1 {
                s.touch(Touch::Up);
            }
            frames(&mut s, 1);
            count += s.events().iter().filter(|e| e.action == Action::Pause).count();
        }
    }
    assert_eq!(count, 11);
    s.keys(A | B | X | Y);
    frames(&mut s, 32);
    assert!(s.view().switches.iter().all(|s| s.snapped));
}
#[test]
fn disk_never_slides_through_drive() {
    let mut f = Floppy::new();
    for _ in 0..2000 {
        press(&mut f, X);
        let mut seen = false;
        for n in 0..800 {
            frames(&mut f, 1);
            let s = f.view();
            assert!(s.disk_y <= INSIDE);
            if s.drive == Drive::Read {
                assert_eq!(s.disk_y, INSIDE);
                seen = true;
                if n == 150 {
                    press(&mut f, X);
                }
            }
            if f.view().drive == Drive::Idle {
                break;
            }
        }
        assert!(seen);
        assert_eq!((f.view().disk_y, f.view().deck), (0., 0.));
    }
}
#[test]
fn cd_commits_once_and_returns() {
    let mut c = Cd::new();
    press(&mut c, X);
    frames(&mut c, 160);
    assert_eq!(c.view().seat, Seat::Out);
    press(&mut c, Y);
    assert_ne!(c.view().disc.w, 0.);
    press(&mut c, X);
    frames(&mut c, 100);
    assert_eq!(c.view().seat, Seat::Seated);
    let t = Tune { ms: 10000, length: 60000, ..Default::default() };
    c.touch(Touch::Down(3., 0.));
    c.step(&t);
    c.touch(Touch::Move(2., -1.));
    c.step(&t);
    assert!(c.view().preview.unwrap() > 10000);
    c.touch(Touch::Up);
    c.step(&t);
    assert!(c.events().iter().any(|e| matches!(e.action, Action::Seek(_))));
    c.step(&t);
    assert!(c.events().is_empty());
}
#[test]
fn pinwheel_hears_breath_and_recovers_from_lost_mic() {
    let mut s = Pinwheel::new();
    assert!(s.view().retry);
    let mut seed = 7u32;
    for _ in 0..40 {
        s.feed(&[0; 800]);
        frames(&mut s, 1);
    }
    for _ in 0..32 {
        let mut pcm = [0; 800];
        for chunk in pcm.chunks_mut(80) {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            chunk.fill((seed >> 17) as i16 - 16384);
        }
        s.feed(&pcm);
        frames(&mut s, 1);
    }
    assert!(s.view().ear.on && s.view().wheel.w > 4.);
    frames(&mut s, 61);
    assert!(s.view().retry && !s.view().ear.on);
}
/// Rushing air (low) or a band that plays loudly out of the console's own speakers, as its microphone hears it: 16,364 samples
/// a second, root mean square about `rms`
struct Room {
    seed: u32,
    slow: [f32; 3],
    t: u32,
}
impl Room {
    fn new() -> Room {
        Room { seed: 7, slow: [0.; 3], t: 0 }
    }
    fn white(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 16) as f32 / 32768. - 1.
    }
    fn air(&mut self) -> f32 {
        let x = self.white();
        self.slow[0] += (x - self.slow[0]) * 0.03;
        self.slow[0] * 14.
    }
    fn band(&mut self) -> f32 {
        let x = self.white();
        // the small speakers begin at some 300 Hz; the drum comes twice a second
        self.slow[1] += (x - self.slow[1]) * 0.42;
        self.slow[2] += (self.slow[1] - self.slow[2]) * 0.11;
        let drum = 1. - (self.t % 8182) as f32 / 8182.;
        self.t += 1;
        (self.slow[1] - self.slow[2]) * (1.2 + 2.4 * drum * drum)
    }
}
#[test]
fn loud_music_is_no_breath_and_a_breath_is_one_beside_it() {
    let rms = |pcm: &[i16]| (pcm.iter().map(|&x| (x as f32).powi(2)).sum::<f32>() / pcm.len() as f32).sqrt();
    // a tone of 0.16 out of the speakers came back with -32 dB at gain 50 on the older of the two consoles: music as loud as it
    // gets is heard with about -20 dB at gain 60
    let (mut s, mut room, mut sum) = (Pinwheel::new(), Room::new(), 0.);
    let mut on = 0;
    for frame in 0..60 * 40 {
        let pcm: Vec<i16> = (0..273).map(|_| (room.band() * 6500.) as i16).collect();
        sum += rms(&pcm) / 2400.;
        s.hear(&pcm, 16_364, 60);
        frames(&mut s, 1);
        on += (frame > 180 && s.view().ear.on) as u32;
    }
    assert!((2900. ..3900.).contains(&sum), "{sum}");
    assert_eq!(on, 0, "the music turned the wheel");
    let mut after = 0;
    for frame in 1..=60 {
        let pcm: Vec<i16> =
            (0..273).map(|_| (room.band() * 6500. + room.air() * 24000.).clamp(-32768., 32767.) as i16).collect();
        s.hear(&pcm, 16_364, 60);
        frames(&mut s, 1);
        if after == 0 && s.view().ear.on {
            after = frame;
        }
    }
    assert!((1..=12).contains(&after) && s.view().ear.on && s.view().wheel.w > 8., "{after} {}", s.view().wheel.w);
    // a soft one in a quiet room; and the same breath is one however far the microphone is turned up
    for (gain, more) in [(43, 1.), (60, 2.66), (75, 6.31)] {
        let (mut s, mut room) = (Pinwheel::new(), Room::new());
        for _ in 0..60 {
            s.hear(&[0; 273], 16_364, gain);
            frames(&mut s, 1);
        }
        for _ in 0..40 {
            let pcm: Vec<i16> = (0..273).map(|_| (room.air() * 700. * more).clamp(-32768., 32767.) as i16).collect();
            s.hear(&pcm, 16_364, gain);
            frames(&mut s, 1);
        }
        assert!(s.view().ear.on && s.view().wheel.w > 2., "{gain} {} {}", s.view().ear.loud, s.view().wheel.w);
    }
}
#[test]
fn first_five_extremes() {
    stress(&mut Keys::new());
    stress(&mut Cd::new());
    stress(&mut Floppy::new());
    stress(&mut Pinwheel::new());
    stress(&mut Globe::new());
}
use ft_toys::{camera::*, capsule::*, musicbox::*, rings::*, spring::*};
#[test]
fn second_five_extremes() {
    stress(&mut SpringToy::new());
    stress(&mut Rings::new());
    stress(&mut Capsule::new());
    stress(&mut Camera::new());
    stress(&mut MusicBox::new());
}
#[test]
fn spring_does_not_jam_or_creep() {
    let mut s = SpringToy::new();
    frames(&mut s, 300);
    assert!(s.rest());
    let before = s.view().spring.b;
    frames(&mut s, 2000);
    assert_eq!(before, s.view().spring.b);
    press(&mut s, A);
    frames(&mut s, 650);
    assert!(s.view().spring.landed > 0);
    press(&mut s, X);
    press(&mut s, A);
    frames(&mut s, 1800);
    assert!(s.view().base > 0);
    press(&mut s, X);
    s.keys(Y);
    frames(&mut s, 150);
    s.keys(0);
    frames(&mut s, 400);
    let at_rest = s.view().spring.b;
    frames(&mut s, 500);
    assert_eq!(at_rest, s.view().spring.b);
    assert!(s.rest());
}
fn cm(v: i32) -> f32 {
    v as f32 / 65536.
}
/// Presses, then frames until it sleeps
fn sleeps(s: &mut SpringToy, keys: u16) -> usize {
    press(s, keys);
    let n = (0..3000).position(|_| {
        frames(s, 1);
        s.rest()
    });
    n.expect("it never sleeps")
}
fn spring_in(place: Place) -> SpringToy {
    let mut s = SpringToy::new();
    sleeps(&mut s, 0);
    while s.view().place != place {
        sleeps(&mut s, X);
    }
    s
}
#[test]
fn spring_pours_sixty_times_and_turns_back_where_the_desk_ends() {
    for key in [A, Y] {
        let mut s = spring_in(Place::Desk);
        for n in 0..60 {
            let from = cm(s.view().spring.b[0].x);
            sleeps(&mut s, key);
            let v = &s.view().spring;
            let (x, lean) = (cm(v.b[0].x), cm((v.b[0].x - v.b[12].x).abs()));
            assert!((x - from).abs() > 3. && x.abs() < 5.5 && lean < 0.2, "{n}: {from} to {x}, leans {lean}");
        }
    }
}
/// All of it hangs in the hand, waits a moment when it is let go, and lies there as a stack again.
#[test]
fn spring_hangs_free_swings_and_falls() {
    let ends = |s: &SpringToy| {
        let b = &s.view().spring.b;
        let y = b.iter().map(|b| cm(b.y));
        (y.clone().fold(99., f32::min), y.fold(-99., f32::max))
    };
    let mut s = spring_in(Place::Desk);
    for n in 0..60 {
        s.keys(UP);
        frames(&mut s, 140);
        for k in 0..(n % 4) * 3 {
            s.pad([-1., 0., 1.][(n * 7 + k * k) % 3], 0.);
            frames(&mut s, 14);
        }
        s.pad(0., 0.);
        frames(&mut s, 120);
        let (low, top) = ends(&s);
        assert!(top > 16.3 && (1.2..3.6).contains(&low), "{n}: from {low} to {top}");
        s.keys(0);
        frames(&mut s, 5);
        assert!(ends(&s).0 > low - 0.3, "{n}: its lower end waits for the upper one");
        for _ in 0..400 {
            frames(&mut s, 1);
            let b = &s.view().spring.b;
            assert!(b.iter().all(|b| cm(b.x).abs() < 9. && (-0.2..17.).contains(&cm(b.y))), "{n}");
        }
        let b = &s.view().spring.b;
        let (low, top) = ends(&s);
        assert!(s.rest() && top - low < 3.4 && cm((b[0].x - b[12].x).abs()) < 4.8, "{n}: {low} {top}");
    }
}
/// It had gone to sleep, and leans when the console does.
#[test]
fn spring_at_rest_feels_the_console_lean() {
    let mut s = spring_in(Place::Desk);
    let was = s.view().spring.b;
    let mut far = 0f32;
    s.ground([0.5, -0.866, 0.]);
    for _ in 0..60 {
        frames(&mut s, 1);
        far = far.max(cm(s.view().spring.b.iter().zip(&was).map(|(a, b)| a.x - b.x).max().unwrap()));
    }
    assert!(far > 0.02, "{far}");
    frames(&mut s, 400);
    assert!(s.rest());
}
#[test]
fn spring_in_still_hands_is_quiet_however_they_are_held() {
    for tilt in (-20..=20).map(|n| n as f32 / 20.) {
        let mut s = spring_in(Place::Palms);
        s.ground([tilt * 0.5, -(1. - tilt * tilt * 0.25).sqrt(), 0.]);
        frames(&mut s, 180);
        for _ in 0..150 {
            frames(&mut s, 1);
            assert!(s.events().is_empty(), "a sound at {tilt}");
        }
        assert!(s.rest(), "restless at {tilt}");
    }
}
#[test]
fn the_spring_falls_towards_the_rim_and_back_in_two_hands_or_on_the_desk() {
    for place in [Place::Desk, Place::Palms] {
        let mut s = spring_in(place);
        let height = |s: &SpringToy| s.view().spring.b.iter().map(|b| cm(b.y)).sum::<f32>() / 13.;
        let start = height(&s);
        for n in 1..=8 {
            let (x, y) = (n as f32 * core::f32::consts::FRAC_PI_4).sin_cos();
            s.ground([x, -y, 0.]);
            frames(&mut s, 600);
            assert!(s.rest(), "{place:?}, {n}: {}", height(&s));
            if place == Place::Desk && (n == 2 || n == 6) {
                assert!(x * cm(s.view().spring.b[6].x) > 5.);
            }
            if n == 4 {
                assert!(height(&s) > start + 0.3, "{place:?}: {start} {:?}", height(&s));
            }
            if n == 8 {
                assert!(height(&s) < start + 1., "{place:?}: {start} {:?}", height(&s));
            }
        }
    }
}
#[test]
fn the_flat_desk_keeps_a_thrown_spring_inside_the_screen() {
    for ground in [[0., 0., 1.], [0., 0., -1.], [1., 0., 0.], [-1., 0., 0.], [1., -0.001, 0.], [1., 0.001, 0.]] {
        let mut s = spring_in(Place::Desk);
        s.ground(ground);
        s.shake(1.);
        frames(&mut s, 600);
        let highest = cm(s.view().spring.b.iter().map(|b| b.y).max().unwrap());
        assert!(s.rest() && highest < 7., "{ground:?} {highest} {}", s.rest());
    }
}
#[test]
fn a_roll_and_a_shake_leave_the_coils_within_reach() {
    for place in [Place::Desk, Place::Palms] {
        let mut s = spring_in(place);
        for j in 0..1200 {
            let (x, y) = (j as f32 * 0.051).sin_cos();
            s.ground([x, -y, 0.]);
            if j % 47 == 0 {
                s.shake(0.8);
            }
            frames(&mut s, 1);
            for b in &s.view().spring.b {
                assert!(cm(b.y).abs() < 17. && cm(b.x).abs() < 14., "{place:?}: {j} at {} {}", cm(b.x), cm(b.y));
            }
        }
        s.ground(UPRIGHT);
        frames(&mut s, 600);
        assert!(s.rest());
    }
}
#[test]
fn a_coil_that_chatters_is_heard_once() {
    for (place, key) in [(Place::Desk, A), (Place::Stairs, A), (Place::Palms, A), (Place::Palms, Y)] {
        let mut s = spring_in(place);
        let mut last = [0; 12];
        s.keys(key);
        for n in 10..400 {
            frames(&mut s, 1);
            for e in s.events().iter().filter(|e| e.sound == Sound::Clack) {
                let was = std::mem::replace(&mut last[e.part as usize], n);
                assert!(n - was > 5, "{place:?}: coil {} at {was} and {n}", e.part);
            }
        }
    }
}
#[test]
fn one_press_passes_the_spring_from_hand_to_hand() {
    let mut s = SpringToy::new();
    for _ in 0..2 {
        press(&mut s, X);
        frames(&mut s, 200);
    }
    // so many coils lie to the right of the middle
    let right = |s: &SpringToy| s.view().spring.b.iter().filter(|b| b.x > 0).count();
    for _ in 0..3 {
        // A lifts the right hand, and it goes over to the left one; Y the other way
        press(&mut s, A);
        frames(&mut s, 90);
        assert!(s.view().spring.hand[1].y > s.view().spring.hand[0].y + 2 * 65536);
        frames(&mut s, 260);
        assert!(right(&s) <= 4 && s.rest(), "{}", right(&s));
        press(&mut s, Y);
        frames(&mut s, 300);
        assert!(right(&s) >= 9 && s.rest(), "{}", right(&s));
    }
    press(&mut s, Y);
    frames(&mut s, 200);
    assert!((s.view().spring.hand[0].y - s.view().spring.hand[1].y).abs() < 6554);
}
#[test]
fn spring_hands_push_each_other_and_do_not_cross() {
    let mut s = spring_in(Place::Palms);
    s.touch(Touch::Down(-2.7, 2.7));
    for n in 0..60 {
        s.touch(Touch::Move(-2.7 + n as f32 * 0.15, 2.7));
        frames(&mut s, 1);
        let h = &s.view().spring.hand;
        assert!(cm(h[1].x - h[0].x) > 4.6 && cm(h[1].x) < 5.1);
    }
    s.touch(Touch::Up);
    sleeps(&mut s, 0);
    assert!((cm(s.view().spring.hand[0].x) + 2.7).abs() < 0.01);
}
#[test]
fn spring_lies_on_the_edge_of_a_step_and_not_in_it() {
    let mut s = spring_in(Place::Stairs);
    let mut deep = 0;
    press(&mut s, A);
    for _ in 0..700 {
        frames(&mut s, 1);
        let v = &s.view().spring;
        let inside = v.b.iter().any(|b| {
            let (up, out) = cm(b.a).sin_cos();
            let (up, out) = if up < 0. { (-up, -out) } else { (up, out) };
            let own = ((cm(b.x) - cm(v.left)) / cm(v.deep)).floor();
            out > 0.
                && [own, own - 1.].iter().any(|k| {
                    let (x, y) = (cm(v.left) + (k + 1.) * cm(v.deep) - cm(b.x), -k * cm(v.high) - cm(b.y));
                    (y * out - x * up).abs() < 1.6 && x * out + y * up > 0.3
                })
        });
        deep = if inside { deep + 1 } else { 0 };
        assert!(deep < 6, "a coil goes through the wood");
    }
    assert!(s.rest());
}
#[test]
fn spring_leaves_the_stairs_by_a_tap_only_while_it_waits() {
    let tap = |s: &mut SpringToy| {
        s.touch(Touch::Down(BOX[0], BOX[1]));
        frames(s, 2);
        s.touch(Touch::Up);
        frames(s, 2);
        s.view().place
    };
    let mut s = spring_in(Place::Stairs);
    press(&mut s, A);
    frames(&mut s, 20);
    assert_eq!(tap(&mut s), Place::Stairs);
    sleeps(&mut s, 0);
    assert_eq!(tap(&mut s), Place::Palms);
}
#[test]
fn the_view_of_the_stairs_goes_up_and_down_and_runs_on_when_it_is_let_go() {
    for place in [Place::Stairs, Place::Palms] {
        let mut s = spring_in(place);
        let was = (s.view().yaw, s.view().over);
        // beside everything: far from the coils and the hands
        s.touch(Touch::Down(80., 30.));
        frames(&mut s, 1);
        for i in 1..=6 {
            s.touch(Touch::Move(80. + 0.15 * i as f32, 30. + 0.2 * i as f32));
            frames(&mut s, 1);
        }
        s.touch(Touch::Up);
        frames(&mut s, 1);
        let let_go = (s.view().yaw, s.view().over);
        assert!(let_go.0 > was.0 && let_go.1 < was.1, "{place:?} {let_go:?}");
        assert!(!s.rest(), "it runs on");
        for _ in 0..200 {
            frames(&mut s, 1);
        }
        let v = s.view();
        assert!(v.yaw > let_go.0 && v.over < let_go.1, "{place:?} {} {}", v.yaw, v.over);
        assert!(s.rest() && v.over >= -0.22 && v.yaw <= 1.35);
        // held still before it is let go, it stays
        s.touch(Touch::Down(80., 30.));
        frames(&mut s, 1);
        for i in 0..30 {
            s.touch(Touch::Move(80. - 0.05 * i.min(6) as f32, 30.));
            frames(&mut s, 1);
        }
        let held = s.view().yaw;
        s.touch(Touch::Up);
        for _ in 0..60 {
            frames(&mut s, 1);
        }
        assert!((s.view().yaw - held).abs() < 0.002);
    }
}
#[test]
fn spring_does_not_jump_to_the_finger() {
    let mut s = spring_in(Place::Desk);
    let top = s.view().spring.b.iter().map(|b| b.y).max().unwrap();
    s.touch(Touch::Down(0.6, cm(top) - 0.3));
    frames(&mut s, 2);
    for n in 0..30 {
        let was = s.view().spring.b;
        s.touch(Touch::Move(0.6 + n as f32 * 0.03, cm(top) - 0.3 + n as f32 * 0.05));
        frames(&mut s, 1);
        let far = s.view().spring.b.iter().zip(&was).map(|(a, b)| cm((a.x - b.x).abs().max((a.y - b.y).abs())));
        assert!(far.fold(0., f32::max) < 0.3, "it jumps at {n}");
    }
}
#[test]
fn rings_pump_together() {
    let mut r = Rings::new();
    r.keys(Y | A);
    frames(&mut r, 24);
    assert!(r.view().tank.pump.iter().all(|p| p.x > 0));
    r.keys(0);
    r.invert();
    frames(&mut r, 120);
    assert_eq!(r.view().over, 0);
}
/// Presses the button; `sees`: the eye of the console gives a picture
fn shoots(c: &mut Camera, sees: bool) {
    c.keys(A);
    let asked = (0..20).filter(|_| {
        frames(c, 1);
        c.events().iter().any(|e| matches!(e.action, Action::TakePhoto { .. }))
    });
    assert_eq!(asked.count(), 1);
    c.keys(0);
    assert!(c.view().waits() && c.view().wound);
    if sees {
        c.fire();
        assert_eq!(hears(c, 20, Sound::Shutter, 0), 1);
        c.taken();
    } else {
        c.failed();
    }
    frames(c, 10);
}
#[test]
fn camera_counts_a_frame_when_its_picture_is_there() {
    let mut c = Camera::new();
    for left in (0..27).rev() {
        c.keys(X);
        frames(&mut c, 80);
        c.keys(0);
        assert!(c.view().wound);
        shoots(&mut c, false);
        assert!(c.view().wound && c.view().left == left + 1);
        shoots(&mut c, true);
        assert!(!c.view().wound && c.view().left == left);
    }
    // the film runs on, the way it always ran, and stops; then there is a new one
    let mut wheel = c.view().wheel;
    let mut far = 0.;
    while c.view().fresh == 0 {
        frames(&mut c, 1);
        let by = c.view().wheel - wheel;
        far += if by < -3. { by + core::f32::consts::TAU } else { by };
        assert!(by >= 0. || by < -3., "{by}");
        wheel = c.view().wheel;
    }
    assert!(far > 6. && c.view().left == 0, "{far}");
    c.keys(X | A);
    frames(&mut c, 100);
    c.keys(0);
    assert!(c.view().fresh > 0 && !c.view().waits());
    frames(&mut c, 300);
    assert!(c.view().left == 27 && !c.view().wound && c.rest());
}
#[test]
fn a_picture_that_could_not_be_kept_gives_its_frame_back() {
    let mut c = Camera::new();
    for last in [false, true] {
        let left = if last { 1 } else { 27 };
        assert!(c.load(&[1, 9, left, 1, 0, 0, 0, 0, 0, 0]));
        shoots(&mut c, true);
        assert_eq!(c.view().left, left - 1);
        c.give_back();
        assert!(c.view().wound && c.view().left == left && c.view().rewind == 0);
    }
    // put back while it waits: nothing was taken
    c.keys(A);
    frames(&mut c, 20);
    c.lower();
    c.keys(0);
    frames(&mut c, 200);
    assert!(c.view().wound && c.view().left == 1 && c.rest());
}
#[test]
fn a_tap_on_its_card_turns_the_camera_over() {
    let mut c = Camera::new();
    c.keys(X);
    frames(&mut c, 80);
    c.keys(0);
    for turned in [true, false] {
        c.touch(Touch::Down(0., -1.));
        frames(&mut c, 2);
        c.touch(Touch::Up);
        frames(&mut c, 60);
        assert!(c.view().turned == turned && c.view().turn == turned as u8 as f32);
    }
    press(&mut c, LEFT);
    c.keys(A);
    let mine = (0..20).any(|_| {
        frames(&mut c, 1);
        c.events().iter().any(|e| e.action == Action::TakePhoto { inner: true })
    });
    assert!(mine);
    // not before that picture is there; then, held to the eye, it looks away from the hand again
    press(&mut c, Y);
    assert!(!c.view().looks() && c.view().turned);
    c.fire();
    frames(&mut c, 3);
    c.taken();
    press(&mut c, Y);
    assert!(c.view().looks() && !c.view().turned);
}
/// Events of `sound` on `part` while the frames go by
fn hears(c: &mut Camera, n: usize, sound: Sound, part: u8) -> usize {
    let mut all = 0;
    for _ in 0..n {
        frames(c, 1);
        all += c.events().iter().filter(|e| e.sound == sound && e.part == part).count();
    }
    all
}
#[test]
fn the_wheel_of_the_camera_goes_one_way() {
    let [x, y] = camera::WHEEL;
    // along the near side of the wheel, or along the far one
    let stroke = |c: &mut Camera, side: f32, to: f32| {
        c.touch(Touch::Down(x, y + side));
        for i in 1..=10 {
            c.touch(Touch::Move(x + to * i as f32 / 10., y + side));
            frames(c, 2);
        }
        c.touch(Touch::Up);
        frames(c, 60);
    };
    let mut c = Camera::new();
    stroke(&mut c, -0.8, 1.2);
    stroke(&mut c, 0.8, -1.2);
    assert_eq!((c.view().wind, c.view().give), (0., 0.), "against its pawl");
    stroke(&mut c, -0.8, -1.2);
    let once = c.view().wind;
    assert!((0.7..1.1).contains(&once) && c.rest(), "{once}");
    stroke(&mut c, 0.8, 1.2);
    assert!((c.view().wind - 2. * once).abs() < 0.3 && c.rest());
    // a pen that trembles on it for ten seconds does not wind the film
    let mut c = Camera::new();
    c.touch(Touch::Down(x, y));
    let mut dice = 7u32;
    for _ in 0..600 {
        dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
        c.touch(Touch::Move(x + (dice >> 24) as f32 / 1160. - 0.11, y));
        frames(&mut c, 1);
    }
    assert!(c.view().wind < 0.53, "{}", c.view().wind);
    // and it stops when the thumb is gone
    c.touch(Touch::Up);
    frames(&mut c, 1);
    c.touch(Touch::Down(x + 0.8, y));
    frames(&mut c, 1);
    c.touch(Touch::Move(x - 0.8, y));
    frames(&mut c, 1);
    c.touch(Touch::Up);
    frames(&mut c, 1);
    let was = c.view().wind;
    frames(&mut c, 60);
    assert!(c.view().wind - was < 0.53 && c.rest());
}
#[test]
fn the_full_wheel_is_felt_once_for_a_stroke() {
    let mut c = Camera::new();
    c.keys(X);
    assert_eq!(hears(&mut c, 120, Sound::Snap, 0), 1);
    assert_eq!(hears(&mut c, 600, Sound::Knock, 0), 0, "X is still held");
    c.keys(0);
    frames(&mut c, 30);
    c.keys(X);
    assert_eq!(hears(&mut c, 300, Sound::Knock, 0), 1);
    c.keys(0);
    frames(&mut c, 30);
    assert_eq!(c.view().give, 0.);
    let [x, y] = camera::WHEEL;
    c.touch(Touch::Down(x, y));
    let mut knocks = 0;
    for i in 0..600 {
        c.touch(Touch::Move(x + 0.8 * (i as f32 * core::f32::consts::TAU / 60.).cos(), y));
        knocks += hears(&mut c, 1, Sound::Knock, 0);
    }
    assert!((9..=11).contains(&knocks), "{knocks} for ten strokes");
    c.touch(Touch::Up);
    frames(&mut c, 60);
    assert!(c.rest() && c.view().give == 0. && c.view().wound);
}
#[test]
fn a_loaded_flash_waits_for_its_picture_but_not_for_ever() {
    let mut c = Camera::new();
    c.keys(X);
    frames(&mut c, 90);
    press(&mut c, UP);
    frames(&mut c, 60 * 60);
    assert!(c.view().flash && c.view().lamp > 0.9);
    c.keys(A);
    frames(&mut c, 20);
    c.fire();
    assert_eq!(hears(&mut c, 30, Sound::Flash, 0), 1);
    c.taken();
    c.keys(0);
    press(&mut c, UP);
    frames(&mut c, 60 * 100);
    assert!(!c.view().flash && c.view().lamp < 0.1);
    frames(&mut c, 60 * 60);
    assert!(c.rest() && c.view().volts == 0.);
}
#[test]
fn the_strap_of_the_camera_swings_when_it_is_flicked() {
    let mut c = Camera::new();
    frames(&mut c, 300);
    assert!(c.rest());
    let hangs = c.view().cords[0].p;
    let far = |c: &Camera| {
        let way = |(a, b): (&[i32; 3], &[i32; 3])| (0..3).map(|k| (a[k] - b[k]).abs()).max().unwrap();
        c.view().cords[0].p.iter().zip(&hangs).map(way).max().unwrap() as f32 / 4096.
    };
    for _ in 0..60 {
        c.touch(Touch::Down(6., 3.));
        assert_eq!(hears(&mut c, 1, Sound::Knock, 1), 1);
        c.touch(Touch::Up);
        let most = (0..20).map(|_| (frames(&mut c, 1), far(&c)).1).fold(0., f32::max);
        assert!((0.4..3.).contains(&most), "{most}");
    }
    frames(&mut c, 300);
    assert!(c.rest() && far(&c) < 0.15, "{}", far(&c));
}
#[test]
fn cylinder_changes_and_unwinds() {
    let mut c = MusicBox::new();
    press(&mut c, X);
    press(&mut c, A);
    assert_eq!(c.view().tune.pin[0], 1);
    press(&mut c, A);
    assert_eq!(c.view().tune.pin[0], 0);
    press(&mut c, X);
    c.wind(2.);
    frames(&mut c, 400);
    assert!(!c.view().motion.runs);
    assert!(c.rest());
}
#[test]
fn crank_and_key_turn_clockwise_and_the_lid_holds_the_works() {
    let mut c = MusicBox::new();
    let round = |c: &mut MusicBox, x: f32, turns: f32| {
        c.touch(Touch::Down(x, 0.9));
        for i in 1..=60 {
            let a = i as f32 / 60. * turns * core::f32::consts::TAU;
            c.touch(Touch::Move(x + 0.9 * a.sin(), 0.9 * a.cos()));
            frames(c, 1);
        }
        c.touch(Touch::Up);
        frames(c, 30);
    };
    round(&mut c, 4.3, 1.);
    let at = c.view().motion.at;
    assert!((2.5..3.2).contains(&at), "a turn of the crank is a sixteenth of the cylinder: {at}");
    round(&mut c, -4.3, -1.);
    assert_eq!(c.view().motion.spring, 0., "the ratchet lets the key go back only empty");
    round(&mut c, -4.3, 1.);
    assert!(c.view().motion.runs && c.view().motion.spring > 30.);
    press(&mut c, Y);
    frames(&mut c, 40);
    assert!(c.rest() && c.view().lid == 0.);
    let left = c.view().motion.spring;
    frames(&mut c, 60);
    assert_eq!(c.view().motion.spring, left);
    press(&mut c, Y);
    frames(&mut c, 60);
    assert!(c.view().motion.spring < left && !c.rest());
}
#[test]
fn a_pen_does_on_the_board_what_the_buttons_do() {
    let mut c = MusicBox::new();
    let tap = |c: &mut MusicBox, x: f32, y: f32| {
        c.touch(Touch::Down(x, y));
        frames(c, 2);
        c.touch(Touch::Up);
        frames(c, 30);
    };
    tap(&mut c, 0., 0.8);
    assert!(c.view().board);
    tap(&mut c, -5.2 + 0.5 * 3.5, -2.98 + 0.285 * 7.5);
    assert_eq!(c.view().tune.pin[3], 1 << 7);
    c.touch(Touch::Down(0., 0.));
    for _ in 0..16 {
        c.touch(Touch::Move(-2.63, 0.));
        frames(&mut c, 1);
    }
    c.touch(Touch::Up);
    frames(&mut c, 30);
    assert!((c.view().start - 5.).abs() < 0.1 && c.view().board, "{}", c.view().start);
    tap(&mut c, -5.15, -2.9);
    assert_eq!(c.view().tune.pin[5], 1);
    tap(&mut c, 0., 2.6);
    assert!(!c.view().board && c.rest());
    tap(&mut c, 0., -2.7);
    assert!(c.names() && !c.names());
}
#[test]
fn along_the_comb_no_tooth_is_left_out() {
    let mut c = MusicBox::new();
    c.touch(Touch::Down(-2.6, -1.));
    frames(&mut c, 1);
    let mut heard = c.events().iter().filter(|e| e.sound == Sound::Pluck).count();
    for x in [-1.0, 1.5, 2.65] {
        c.touch(Touch::Move(x, -1.));
        frames(&mut c, 1);
        heard += c.events().iter().filter(|e| e.sound == Sound::Pluck).count();
    }
    assert_eq!(heard, 18);
}
#[test]
fn a_pen_that_trembles_neither_winds_nor_plucks() {
    let mut c = MusicBox::new();
    for (x, y) in [(-4.3, 0.9), (-0.9, -1.)] {
        c.touch(Touch::Down(x, y));
        frames(&mut c, 1);
        c.touch(Touch::Move(x + 0.2, y));
        frames(&mut c, 9);
        let spring = c.view().motion.spring;
        for i in 0..300 {
            c.touch(Touch::Move(x + 0.2 + if i % 2 == 0 { 0.04 } else { -0.04 }, y));
            frames(&mut c, 1);
            assert!(c.events().is_empty(), "{x}: {:?}", c.events());
        }
        assert!(c.view().motion.spring - spring < 1.);
        c.touch(Touch::Up);
        frames(&mut c, 9);
        c.wind(0.);
    }
}
#[test]
fn a_pen_that_comes_down_elsewhere_strokes_nothing_and_slams_nothing() {
    let mut c = MusicBox::new();
    c.touch(Touch::Down(-2.6, -1.));
    frames(&mut c, 1);
    c.touch(Touch::Move(2.55, -1.));
    assert_eq!(played(&mut c, 1), [(Sound::Pluck, 17)]);
    c.touch(Touch::Up);
    frames(&mut c, 9);
    c.touch(Touch::Down(0., 3.));
    frames(&mut c, 1);
    let mut before = c.view().lid;
    for _ in 0..8 {
        c.touch(Touch::Move(0., -2.8));
        frames(&mut c, 1);
        assert!(before - c.view().lid < 21.);
        before = c.view().lid;
    }
}
/// The sounds of so many steps of the music box
fn played(c: &mut MusicBox, n: usize) -> Vec<(Sound, u8)> {
    let mut out = Vec::new();
    for _ in 0..n {
        frames(c, 1);
        out.extend(c.events().iter().map(|e| (e.sound, e.part)));
    }
    out
}
/// A button held for `on` steps, and the sounds until `off` steps later
fn holds(c: &mut MusicBox, key: u16, on: usize, off: usize) -> Vec<(Sound, u8)> {
    c.keys(key);
    let mut out = played(c, on);
    c.keys(0);
    out.extend(played(c, off));
    out
}
/// A finger on a circle around the crank, clockwise, so many radians in so many steps
fn cranks(c: &mut MusicBox, way: f32, steps: usize) {
    for i in 1..=steps {
        let a = way * i as f32 / steps as f32;
        c.touch(Touch::Move(HELD + 0.9 * a.sin(), 0.9 * a.cos()));
        frames(c, 1);
    }
}
#[test]
fn the_lid_knocks_once_at_each_end_whoever_brings_it_there() {
    let mut c = MusicBox::new();
    c.wind(20.);
    for (from, way, sound) in [(3., -5.5, Sound::Shut), (-1., 5.5, Sound::Open)] {
        c.touch(Touch::Down(0., from));
        let mut out = Vec::new();
        for i in 1..=30 {
            c.touch(Touch::Move(0., from + way * i as f32 / 30.));
            out.extend(played(&mut c, 1));
        }
        // the pen trembles while it holds the lid there
        for i in 0..200 {
            c.touch(Touch::Move(0., from + way + if i % 2 == 0 { 0.05 } else { -0.05 }));
            out.extend(played(&mut c, 1));
        }
        c.touch(Touch::Up);
        out.extend(played(&mut c, 30));
        assert_eq!(out.iter().filter(|e| matches!(e.0, Sound::Shut | Sound::Open)).count(), 1, "{sound:?}");
        assert!(out.iter().any(|e| e.0 == sound));
        assert_eq!(c.view().motion.runs && c.view().lid > 0., sound == Sound::Open, "open, the spring plays");
    }
}
#[test]
fn the_pad_reaches_every_tooth_and_does_not_rattle() {
    let mut c = MusicBox::new();
    let mut teeth = [0; 18];
    for i in 0..=200 {
        c.pad((i as f32 / 100. * core::f32::consts::PI).sin(), 0.);
        played(&mut c, 1).iter().for_each(|e| teeth[e.1 as usize] += 1);
    }
    assert!(teeth.iter().all(|n| (1..=2).contains(n)), "once there and once back: {teeth:?}");
    // held between two teeth
    c.pad(0.606, 0.);
    played(&mut c, 9);
    for i in 0..300 {
        c.pad(0.606 + if i % 2 == 0 { 0.006 } else { -0.006 }, 0.);
        assert!(played(&mut c, 1).is_empty());
    }
}
#[test]
fn a_second_tap_does_not_reach_what_comes_or_goes() {
    let mut c = MusicBox::new();
    let twice = |c: &mut MusicBox, x: f32, y: f32| {
        for off in [6, 60] {
            c.touch(Touch::Down(x, y));
            frames(c, 3);
            c.touch(Touch::Up);
            frames(c, off);
        }
    };
    let was = c.view().tune.pin;
    twice(&mut c, 0., 0.8);
    assert!(c.view().board && c.view().tune.pin == was, "no pin was set");
    twice(&mut c, 0., 2.6);
    assert!(!c.view().board && c.view().lid == OPEN, "the lid stays open");
}
/// The middle of a tooth's row, and of a step that is seen, on the board
fn on_board(col: usize, row: usize) -> (f32, f32) {
    (BOARD.0 + (col as f32 + 0.5) * ft_toys::musicbox::STEP, BOARD.1 + (row as f32 + 0.5) * ROW)
}
fn boarded() -> MusicBox {
    let mut c = MusicBox::new();
    holds(&mut c, X, 3, 60);
    c
}
#[test]
fn a_finger_that_goes_up_the_board_hears_each_tooth_and_leaves_the_pin_at_the_last() {
    let mut c = boarded();
    let slide = |c: &mut MusicBox, col: usize, from: usize, to: usize, end: Touch| {
        let (a, b) = (on_board(col, from), on_board(col, to));
        c.touch(Touch::Down(a.0, a.1));
        let mut out = played(c, 1);
        for i in 1..=60 {
            // the pen trembles, and it does not go straight up
            let k = i as f32 / 60.;
            c.touch(Touch::Move(a.0 + 0.3 * k, a.1 + (b.1 - a.1) * k + if i % 2 == 0 { 0.03 } else { -0.03 }));
            out.extend(played(c, 1));
        }
        c.touch(end);
        out.extend(played(c, 4));
        out.into_iter().filter(|e| e.0 == Sound::Pluck).map(|e| e.1 as usize).collect::<Vec<_>>()
    };
    let heard = slide(&mut c, 3, 2, 9, Touch::Up);
    assert!(heard.windows(2).all(|w| w[1] == w[0] + 1) && heard.last() == Some(&9), "each once: {heard:?}");
    assert_eq!((c.view().tune.pin[3], c.view().dirty, c.view().start), (1 << 9, true, 0.));
    // a pin that is there goes along, the others of its step stay
    c.pin(3, 12);
    assert_eq!(slide(&mut c, 3, 9, 5, Touch::Up).last(), Some(&5));
    assert_eq!(c.view().tune.pin[3], 1 << 5 | 1 << 12);
    // over another one, and on
    slide(&mut c, 3, 5, 14, Touch::Up);
    assert_eq!(c.view().tune.pin[3], 1 << 14 | 1 << 12);
    c.kept();
    slide(&mut c, 3, 14, 6, Touch::Cancel);
    assert_eq!((c.view().tune.pin[3], c.view().dirty), (1 << 14 | 1 << 12, false), "back where it was");
    // the board goes back under the finger: the pin stays where it was brought
    let a = on_board(3, 12);
    c.touch(Touch::Down(a.0, a.1));
    frames(&mut c, 2);
    c.touch(Touch::Move(a.0, on_board(3, 10).1));
    frames(&mut c, 2);
    c.keys(B);
    frames(&mut c, 2);
    assert_eq!((c.view().tune.pin[3], c.view().dirty, c.view().board), (1 << 14 | 1 << 10, true, false));
}
#[test]
fn a_board_that_is_flicked_runs_on_and_one_that_is_held_stands() {
    let mut c = boarded();
    let mut t = c.view().tune;
    t.steps = 144;
    c.alter(&t);
    let draw = |c: &mut MusicBox, rests: usize| {
        let (x, y) = on_board(12, 8);
        c.touch(Touch::Down(x, y));
        frames(c, 1);
        for i in 1..=8 {
            c.touch(Touch::Move(x - 0.4 * i as f32, y));
            frames(c, 1);
        }
        for _ in 0..rests {
            c.touch(Touch::Move(x - 3.2, y));
            frames(c, 1);
        }
        // the pen has left: that is known only some steps later
        frames(c, 3);
        let at = c.view().start;
        c.touch(Touch::Up);
        frames(c, 1);
        at
    };
    let at = draw(&mut c, 0);
    frames(&mut c, 90);
    assert!(c.view().start > at + 4. && c.rest(), "{at} {}", c.view().start);
    assert_eq!(c.view().tune.pin, [0; 144], "no pin was set");
    let at = draw(&mut c, 20);
    frames(&mut c, 90);
    assert!((c.view().start - at).abs() < 0.2, "{at} {}", c.view().start);
}
#[test]
fn a_look_at_another_place_of_the_board_lasts_until_the_comb_comes_by() {
    let mut c = boarded();
    let mut t = c.view().tune;
    t.steps = 144;
    c.alter(&t);
    holds(&mut c, Y, 3, 30);
    c.look_at(60.);
    frames(&mut c, 120);
    assert_eq!(c.view().start, 60. - SHOWN as f32 / 2.);
    let mut seen = 0.;
    for _ in 0..2400 {
        frames(&mut c, 1);
        seen = c.view().motion.at;
        if c.view().start > 60. {
            break;
        }
    }
    assert!((60. ..66.).contains(&seen), "{seen}");
}
#[test]
fn the_arrows_are_heard_on_the_teeth_and_go_round_the_cylinder() {
    let mut c = boarded();
    assert_eq!(holds(&mut c, UP, 2, 3), [(Sound::Pluck, 1)]);
    holds(&mut c, LEFT, 2, 3);
    let end = c.view().tune.steps as usize - 1;
    assert_eq!(c.view().col, end);
    holds(&mut c, RIGHT, 2, 3);
    assert_eq!(c.view().col, 0);
    // held, it stops there
    holds(&mut c, RIGHT, 600, 3);
    assert_eq!(c.view().col, end);
}
#[test]
fn a_button_that_was_pressed_at_the_board_means_nothing_in_the_box() {
    for key in [Y, A] {
        let mut c = MusicBox::new();
        holds(&mut c, X, 3, 60);
        c.keys(key);
        frames(&mut c, 5);
        c.keys(key | X);
        frames(&mut c, 3);
        c.keys(key);
        frames(&mut c, 60);
        let at = c.view().motion.at;
        frames(&mut c, 60);
        assert_eq!(c.view().motion.at, at, "it does not play");
        holds(&mut c, 0, 1, 60);
        assert!(c.view().lid == OPEN && !c.view().board && c.rest());
    }
}
#[test]
fn the_spring_goes_on_after_the_crank_and_after_the_board() {
    let mut c = MusicBox::new();
    c.wind(60.);
    frames(&mut c, 30);
    c.touch(Touch::Down(HELD, 0.9));
    cranks(&mut c, 3., 30);
    assert!(!c.view().motion.runs);
    c.touch(Touch::Up);
    frames(&mut c, 2);
    assert!(c.view().motion.runs);
    holds(&mut c, X, 3, 60);
    assert!(!c.view().motion.runs);
    holds(&mut c, B, 3, 60);
    assert!(c.view().motion.runs);
    // what was stopped stays so
    holds(&mut c, A, 3, 30);
    holds(&mut c, X, 3, 60);
    holds(&mut c, X, 3, 60);
    assert!(!c.view().motion.runs && c.view().motion.spring > 0. && c.rest());
}
#[test]
fn the_hand_keeps_the_crank_while_the_board_comes() {
    let mut c = MusicBox::new();
    c.touch(Touch::Down(HELD, 0.9));
    cranks(&mut c, 2., 20);
    c.keys(X);
    frames(&mut c, 1);
    c.keys(0);
    let before = c.view().motion.crank;
    for i in 1..=20 {
        let a = 2. + i as f32 / 10.;
        c.touch(Touch::Move(POST + 0.83 * a.sin(), 0.83 * a.cos()));
        frames(&mut c, 1);
    }
    frames(&mut c, 20);
    assert!(c.view().board);
    let way = c.view().motion.crank - before;
    assert!((1.6..2.4).contains(&way), "{way}");
}
#[test]
fn one_press_is_one_beat_also_after_sixty() {
    for off in [60, 4] {
        let mut c = MusicBox::new();
        for s in 0..48 {
            c.pin(s, s % 18);
        }
        for n in 1..=60 {
            let plucks = holds(&mut c, A, 3, off).iter().filter(|e| e.0 == Sound::Pluck).count();
            if off >= 60 {
                assert_eq!(plucks, 2, "press {n}: a beat has two steps");
                let behind = c.view().motion.at % 2.;
                assert!((behind - 0.3).abs() < 0.1, "press {n} ends at {}", c.view().motion.at);
            }
        }
        // of sixty quick ones none is lost either
        frames(&mut c, 240);
        assert!((c.view().motion.at - (120. % 48.) - 0.3).abs() < 0.1 && c.rest(), "{}", c.view().motion.at);
    }
}
#[test]
fn every_wish_for_another_cylinder_counts_and_sounds_once() {
    let mut c = MusicBox::new();
    let mut out = Vec::new();
    for _ in 0..11 {
        out.extend(holds(&mut c, RIGHT, 3, 3));
    }
    out.extend(holds(&mut c, LEFT, 3, 3));
    assert_eq!((c.view().ask, out.len()), (10, 1));
    let tune = c.view().tune;
    c.put(tune);
    assert_eq!(played(&mut c, 20), [(Sound::Paper, 0)], "it slides in again");
    assert!(c.view().ask == 0 && c.rest());
}
use ft_toys::{card::*, kaleidoscope::*, viewer::*};
#[test]
fn lever_must_bottom_then_release() {
    let mut v = Viewer::new();
    let go = |v: &mut Viewer, y: f32, n: usize| {
        v.touch(Touch::Move(6.8, y));
        frames(v, n);
    };
    for n in 1..=700 {
        v.touch(Touch::Down(6.8, 1.));
        frames(&mut v, 1);
        go(&mut v, 0., 1);
        assert!(v.view().frame == (n - 1) % 7 && v.view().shift() > 0.3);
        go(&mut v, -1., 5);
        assert!(v.view().frame == n % 7 && v.view().shift() == 0.);
        go(&mut v, 0., 2);
        go(&mut v, -1., 2);
        assert_eq!(v.view().frame, n % 7, "one press, one picture");
        v.touch(Touch::Up);
        frames(&mut v, 30);
        assert!(v.rest());
    }
    // not all the way: the disc goes back
    v.touch(Touch::Down(6.8, 1.));
    go(&mut v, 0., 2);
    v.touch(Touch::Up);
    frames(&mut v, 30);
    assert!(v.view().frame == 0 && v.view().shift() == 0. && v.rest());
}
#[test]
fn a_disc_turns_by_hand_comes_out_and_the_next_goes_in() {
    let mut v = Viewer::new();
    v.show(3);
    v.touch(Touch::Down(-2., 3.4));
    frames(&mut v, 1);
    v.touch(Touch::Move(0.6, 3.4));
    frames(&mut v, 2);
    v.touch(Touch::Up);
    frames(&mut v, 60);
    assert!(v.view().frame == 1 && v.view().shift() == 0. && v.rest());
    v.keys(LEFT);
    frames(&mut v, 60);
    v.keys(0);
    frames(&mut v, 60);
    assert_eq!(v.view().frame, 0);
    for (want, up) in [(0, 3.9), (1, 6.4), (2, 6.4), (0, 6.4)] {
        v.touch(Touch::Down(0., 3.2));
        frames(&mut v, 1);
        v.touch(Touch::Move(0., up));
        frames(&mut v, 2);
        assert!(v.view().out > 0.);
        v.touch(Touch::Up);
        frames(&mut v, 90);
        assert!(v.view().disc == want && v.view().out == 0. && v.rest(), "{want}");
    }
    v.keys(DOWN);
    frames(&mut v, 5);
    v.keys(A);
    frames(&mut v, 90);
    v.keys(0);
    frames(&mut v, 90);
    assert!(v.view().index() == 14 && v.rest(), "the lever finds no disc");
}
#[test]
fn to_the_eye_and_back() {
    let mut v = Viewer::new();
    for back in [X, B] {
        v.touch(Touch::Down(3., 0.));
        frames(&mut v, 1);
        v.touch(Touch::Up);
        frames(&mut v, 60);
        assert!(v.view().near && v.view().eye == 1. && v.rest());
        v.touch(Touch::Down(3., 0.));
        frames(&mut v, 1);
        v.touch(Touch::Move(1.5, 0.));
        frames(&mut v, 2);
        assert!(v.view().pan[0] < -0.4);
        v.touch(Touch::Up);
        frames(&mut v, 90);
        assert!(v.view().near && v.view().pan == [0.; 2], "a drag looks around, it does not put it down");
        v.keys(back);
        frames(&mut v, 3);
        v.keys(0);
        frames(&mut v, 60);
        assert!(v.view().eye == 0. && v.rest());
    }
}
#[test]
fn mirrored_edges_match_and_glass_settles() {
    let mut k = Kaleidoscope::new();
    noise(&mut k);
    assert_eq!(k.view().ring, 0.);
    k.pad(1., 0.);
    frames(&mut k, 30);
    // to the right is clockwise, and the pieces go along
    assert!(k.view().speed < -4. && round_the_axis(&k) < -0.5);
    k.pad(0., 0.);
    frames(&mut k, 700);
    assert!(k.rest());
    for i in 0..12 {
        let w = k.view().wedge(i);
        assert_eq!(w[2], k.view().wedge(i + 1)[1]);
        assert!(w.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    }
    let before = k.view().pieces;
    frames(&mut k, 2000);
    assert_eq!(before, k.view().pieces);
}
/// How fast the pieces go round, radians per second in the mean
fn round_the_axis(k: &Kaleidoscope) -> f32 {
    let went = |p: &kaleidoscope::Piece| p.at[0] * p.speed[1] - p.at[1] * p.speed[0];
    k.view().pieces.iter().map(went).sum::<f32>()
        / k.view().pieces.iter().map(|p| p.at[0].powi(2) + p.at[1].powi(2)).sum::<f32>()
}
/// None has left the disc or lies in another one. The mean of where they are
fn heap(k: &Kaleidoscope) -> [f32; 2] {
    let p = k.view().pieces;
    for (a, (size, _)) in PIECES.iter().enumerate() {
        assert!(p[a].at[0].hypot(p[a].at[1]) < kaleidoscope::GLASS - 0.8 * size);
        for b in 0..a {
            let far = (p[a].at[0] - p[b].at[0]).hypot(p[a].at[1] - p[b].at[1]);
            assert!(far > 0.5 * (size + PIECES[b].0), "{a} lies in {b}: {far}");
        }
    }
    [0, 1].map(|n| p.iter().map(|p| p.at[n]).sum::<f32>() / p.len() as f32)
}
#[test]
fn the_console_turns_the_whole_drawer_over() {
    let mut c = capsule::Capsule::new();
    let mut k = Kaleidoscope::new();
    let mut g = Globe::new();
    let mut w = Pinwheel::new();
    let mean = |c: &capsule::Capsule| c.view().caps.p.iter().map(|p| p[1]).sum::<i32>() / 20;
    let low = mean(&c);
    for down in [[1., 0., 0.], [0., 1., 0.]] {
        c.ground(down);
        g.ground(down);
        k.ground(down);
        w.ground(down);
        frames(&mut c, 600);
        frames(&mut g, 1800);
        frames(&mut k, 300);
        frames(&mut w, 1200);
        assert!(
            c.rest() && g.rest() && k.rest() && w.rest(),
            "rest {} {} {} {}",
            c.rest(),
            g.rest(),
            k.rest(),
            w.rest()
        );
        let axis = if down[0] > 0. { 0 } else { 1 };
        // nine large pieces: the middle of so full a heap is not far from that of the ring
        assert!(heap(&k)[axis] > 0.5);
        assert!(g.view().snow.p.iter().map(|p| p[axis]).sum::<i32>() > fx(1.6) * 96);
        if axis == 0 {
            assert!(w.view().wheel.a.abs() > 0.01);
        }
    }
    assert!(mean(&c) > low + 800, "{} -> {}", low, mean(&c));
}
#[test]
fn the_pieces_fall_to_where_it_leans_click_and_lie_in_a_heap() {
    let mut k = Kaleidoscope::new();
    frames(&mut k, 60);
    let first = heap(&k);
    assert!(k.rest(), "nothing falls while nobody moves it");
    let mut from = UPRIGHT;
    for (lean, way) in [((1., 0.), [1., 0.]), ((-1., 0.), [-1., 0.]), ((0., 1.), [0., -1.]), ((0., -1.), [0., 1.])] {
        // Thirty degrees of roll or forty-five of pitch about the twelve-degree rest pose.
        let (s, c) = (lean.1 * core::f32::consts::FRAC_PI_4 - 12_f32.to_radians()).sin_cos();
        let to = direction([lean.0 * 0.57735, -c, s]);
        let mut clicks = 0;
        // Pass through the intermediate poses just as a wrist does.
        for step in 1..=90 {
            let t = step.min(24) as f32 / 24.;
            k.ground([0, 1, 2].map(|j| from[j] + (to[j] - from[j]) * t));
            frames(&mut k, 1);
            clicks += k.events().iter().filter(|e| e.sound == Sound::Glass).count();
        }
        from = to;
        let at = heap(&k);
        assert!(at[0] * way[0] + at[1] * way[1] > 0.5, "{lean:?}: {at:?}, from {first:?}");
        assert!((3..=25).contains(&clicks), "{lean:?}: {clicks} clicks");
        frames(&mut k, 200);
        assert!(k.rest(), "{lean:?}: the heap lies still");
    }
    // level again: they lie where they are until somebody turns the ring
    let there = k.view().pieces;
    k.ground(UPRIGHT);
    frames(&mut k, 200);
    assert!(k.rest() && (0..there.len()).all(|n| (there[n].at[0] - k.view().pieces[n].at[0]).abs() < 0.2));
    // in the hand: on its side, and with the ring down
    k.turned([-1., 0., 0.]);
    frames(&mut k, 200);
    assert!(k.rest() && heap(&k)[0] < -0.55);
    k.turned([0., 0., 1.]);
    frames(&mut k, 200);
    assert!(k.rest());
}
#[test]
fn however_long_the_ring_turns_there_is_something_between_the_mirrors() {
    for pad in [0.15, 0.4, 1., -0.4] {
        let mut k = Kaleidoscope::new();
        k.pad(pad, 0.);
        let (mut seen, mut least, mut clicks) = (0, PIECES.len(), 0);
        for n in 0..3600 {
            frames(&mut k, 1);
            clicks += k.events().iter().filter(|e| e.sound == Sound::Glass).count();
            if n > 600 {
                let now = k.view().pieces.iter().filter(|p| p.at[0].hypot(p.at[1]) < 1.15).count();
                (seen, least) = (seen + now, least.min(now));
            }
        }
        let mean = seen as f32 / 2999.;
        println!("pad {pad}: {mean} pieces of 9 near the mirrors, at least {least}; {clicks} clicks in a minute");
        assert!(mean > 1.6 && (20..400).contains(&clicks), "pad {pad}: {mean}, {clicks}");
        k.pad(0., 0.);
        frames(&mut k, 300);
        assert!(k.rest());
        heap(&k);
    }
}
#[test]
fn a_tap_throws_the_pieces_aside() {
    let mut k = Kaleidoscope::new();
    let p = k.view().pieces[0].at;
    k.touch(Touch::Down(p[0] - 0.1, p[1]));
    frames(&mut k, 1);
    k.touch(Touch::Up);
    frames(&mut k, 200);
    assert!(k.rest() && k.view().pieces[0].at[0] > p[0] + 0.15, "{:?} {p:?}", k.view().pieces[0]);
}
#[test]
fn the_ring_stops_with_the_hand_and_the_pieces_later() {
    let mut k = Kaleidoscope::new();
    k.touch(Touch::Down(2.2, 0.));
    for n in 1..=30 {
        let (s, c) = libm::sincosf(n as f32 * 0.08);
        k.touch(Touch::Move(2.2 * c, 2.2 * s));
        frames(&mut k, 1);
    }
    assert!((k.view().ring - 2.4).abs() < 0.1, "it goes along with the finger: {}", k.view().ring);
    k.touch(Touch::Up);
    frames(&mut k, 45);
    assert!(k.view().speed == 0.);
    frames(&mut k, 200);
    assert!(k.rest());
    // the disc under the glass follows the finger, however it is turned
    k.touch(Touch::Down(0., 0.));
    let under = |k: &Kaleidoscope, p| k.view().spot(p, libm::sincosf(k.view().ring));
    let held = under(&k, [0.13, 0.]);
    k.touch(Touch::Move(0.63, 0.));
    frames(&mut k, 1);
    let now = under(&k, [0.63, 0.]);
    assert!((held[0] - now[0]).abs() + (held[1] - now[1]).abs() < 0.001);
    let saved = k.save();
    let mut other = Kaleidoscope::new();
    assert!(other.load(&saved) && other.save() == saved);
}
/// The pen goes round on the ring from angle `a` on, `by` in each step
fn round(k: &mut Kaleidoscope, a: f32, by: f32, steps: usize) {
    for n in 1..=steps {
        let (s, c) = libm::sincosf(a + n as f32 * by);
        k.touch(Touch::Move(2.2 * c, 2.2 * s));
        frames(k, 1);
    }
}
fn grasp(k: &mut Kaleidoscope) {
    k.touch(Touch::Down(2.2, 0.));
    frames(k, 1);
}
#[test]
fn a_thrown_ring_runs_on_without_a_halt() {
    let mut k = Kaleidoscope::new();
    grasp(&mut k);
    round(&mut k, 0., 0.1, 12);
    // that the pen is gone is certain only three steps later
    let mut least = f32::MAX;
    for n in 0..9 {
        if n == 3 {
            k.touch(Touch::Up);
        }
        let from = k.view().ring;
        frames(&mut k, 1);
        if n > 0 {
            least = least.min(k.view().ring - from);
        }
    }
    assert!(least > 0.05, "{least}");
    frames(&mut k, 200);
    let once = k.view().ring;
    assert!(k.rest() && (2.0..3.2).contains(&once), "{once}");
    // the same when each picture takes two steps
    let mut k = Kaleidoscope::new();
    grasp(&mut k);
    for n in 1..=6 {
        round(&mut k, (2 * n - 1) as f32 * 0.1, 0.1, 1);
        frames(&mut k, 1);
    }
    k.touch(Touch::Up);
    frames(&mut k, 200);
    assert!((k.view().ring - once).abs() < 0.5, "{} and {once}", k.view().ring);
}
#[test]
fn the_ring_lies_under_the_pen_however_fast_and_after_a_gap() {
    for by in [0.02, 0.1, 0.3, -0.25] {
        let mut k = Kaleidoscope::new();
        grasp(&mut k);
        round(&mut k, 0., by, 20);
        let at = k.view().ring;
        // not told for three steps, then two steps further
        frames(&mut k, 3);
        round(&mut k, by * 21., by, 1);
        let went =
            (k.view().ring - at + core::f32::consts::PI).rem_euclid(core::f32::consts::TAU) - core::f32::consts::PI;
        assert!((went - by * 2.).abs() < 0.01, "{by}: {went}");
        // it lies still for a while before it leaves
        for _ in 0..12 {
            round(&mut k, by * 22., 0., 1);
        }
        let at = k.view().ring;
        k.touch(Touch::Up);
        frames(&mut k, 100);
        assert_eq!(k.view().ring, at, "{by}");
    }
}
#[test]
fn a_trembling_pen_on_the_ring_neither_rattles_nor_turns_it() {
    for start in 0..40 {
        let mut k = Kaleidoscope::new();
        grasp(&mut k);
        // anywhere between two notches
        round(&mut k, 0., 0.02, 10 + start);
        let (at, mut heard) = (k.view().ring, 0);
        for n in 0..200 {
            round(&mut k, 0.02 * (10 + start) as f32 + if n % 2 == 0 { 0.03 } else { -0.03 }, 0., 1);
            heard += k.events().iter().filter(|e| e.sound == Sound::Tooth).count();
        }
        assert!(heard <= 1, "{heard} ticks, from {start}");
        k.touch(Touch::Up);
        frames(&mut k, 100);
        assert!((k.view().ring - at).abs() < 0.07);
    }
}
#[test]
fn a_pen_straight_through_the_middle_does_not_whirl_the_ring() {
    let mut k = Kaleidoscope::new();
    k.touch(Touch::Down(2.2, 0.25));
    let (mut most, mut last) = (0f32, 0.);
    for n in 1..=88 {
        k.touch(Touch::Move(2.2 - n as f32 * 0.05, 0.25));
        frames(&mut k, 1);
        most = most.max((k.view().ring - last).abs());
        last = k.view().ring;
    }
    assert!(most > 0. && most < 0.03, "{most}");
}
#[test]
fn eleven_taps_are_heard_eleven_times_at_once_and_a_held_ring_is_not_pushed() {
    for (at, sound) in [([0.4, 0.2], Sound::Tap), ([2.2, 0.], Sound::Knock)] {
        let mut k = Kaleidoscope::new();
        let mut heard = 0;
        for _ in 0..11 {
            k.touch(Touch::Down(at[0], at[1]));
            frames(&mut k, 1);
            assert!(k.events().iter().any(|e| e.sound == sound), "with the pen, not after it");
            for n in 0..9 {
                heard += k.events().iter().filter(|e| e.sound == sound).count();
                if n == 5 {
                    k.touch(Touch::Up);
                }
                frames(&mut k, 1);
            }
        }
        assert_eq!(heard, 11);
        assert_eq!((k.view().ring, k.view().centre), (0., [0.5; 2]));
    }
    let mut k = Kaleidoscope::new();
    grasp(&mut k);
    for _ in 0..20 {
        k.pad(1., 0.);
        press(&mut k, A);
    }
    assert_eq!(k.view().ring, 0.);
}
#[test]
fn a_disc_at_its_end_is_heard_once_and_sixty_times_put_away_it_lies_the_same() {
    let mut k = Kaleidoscope::new();
    let mut heard = 0;
    k.keys(LEFT);
    for _ in 0..120 {
        frames(&mut k, 1);
        heard += k.events().iter().filter(|e| e.sound == Sound::Bottom).count();
    }
    k.keys(0);
    frames(&mut k, 100);
    assert!(heard == 1 && k.rest());
    for n in 0..200 {
        let b = [1, 12, n, 3 * (n / 3), 60 + n % 80, 140 - n % 80, n, n, n, n / 7];
        let mut k = Kaleidoscope::new();
        assert!(k.load(&b));
        let first = k.save();
        for _ in 0..60 {
            let b = k.save();
            assert!(k.load(&b));
        }
        assert_eq!(k.save(), first);
    }
}
#[test]
fn ribbed_card_rocks_under_the_finger_and_comes_home() {
    let mut c = Card::new();
    c.touch(Touch::Down(2.6, -2.));
    frames(&mut c, 40);
    assert_eq!((c.view().angle, c.view().next(0.), c.view().next(1.)), (card::STOP, 1., 1.));
    // over the ribs to the other side: both pictures in turn, and every step of the change
    let (mut soft, mut last) = (0, c.view().angle);
    for k in 1..=60 {
        c.touch(Touch::Move(2.6 - k as f32 * 0.085, -2.));
        frames(&mut c, 1);
        soft += (0.1..0.9).contains(&c.view().next(0.5)) as u32;
        assert!((c.view().angle - last).abs() < 0.12);
        last = c.view().angle;
    }
    assert!(soft >= 4, "{soft}");
    c.touch(Touch::Up);
    let mut sides = 0;
    for _ in 0..200 {
        let before = c.view().angle;
        frames(&mut c, 1);
        sides += (before * c.view().angle < 0.) as u32;
        assert!(c.events().iter().all(|e| e.action == Action::None));
    }
    assert!((3..12).contains(&sides), "{sides}");
    assert!(c.rest() && c.view().angle == 0.);
    // the console leans: it stays aside until a hand takes it away
    c.tilt(1., 0.);
    frames(&mut c, 300);
    assert!(c.rest() && c.view().shows()[1]);
    c.away();
    frames(&mut c, 28);
    assert!(c.rest() && c.view().angle == 0.);
    stress(&mut c);
    stress(&mut Kaleidoscope::new());
    stress(&mut Viewer::new());
}
/// Knocks, ribs that are heard, songs that are asked for
fn told(c: &mut Card, n: usize) -> [usize; 3] {
    let mut sum = [0; 3];
    for _ in 0..n {
        frames(c, 1);
        for e in c.events() {
            sum[0] += (e.sound == Sound::Clack) as usize;
            sum[1] += (e.sound == Sound::Tooth) as usize;
            sum[2] += (e.action == Action::Next) as usize;
        }
    }
    sum
}
#[test]
fn ribbed_card_knocks_once_for_each_press_and_never_wanders() {
    let mut c = Card::new();
    let mut knocks = 0;
    for _ in 0..60 {
        c.touch(Touch::Down(2.4, 0.));
        knocks += told(&mut c, 8)[0];
        c.touch(Touch::Up);
        knocks += told(&mut c, 8)[0];
    }
    assert_eq!(knocks, 60);
    frames(&mut c, 300);
    assert!(c.rest() && c.view().angle == 0.);
}
#[test]
fn each_tap_shows_the_other_picture_wherever_it_comes() {
    for x in [0., 0.1, -0.2, 0.5, -1.2, 2.8] {
        for long in [1, 2, 4, 10] {
            let mut c = Card::new();
            let mut seen = false;
            c.touch(Touch::Down(x, 1.));
            for n in 0..200 {
                if n == long {
                    c.touch(Touch::Up);
                }
                frames(&mut c, 1);
                seen |= c.view().next(0.5) > 0.95;
            }
            assert!(seen, "{x} for {long}");
        }
    }
}
#[test]
fn ribbed_card_lies_still_under_a_pen_that_trembles() {
    let mut c = Card::new();
    c.touch(Touch::Down(0.6, 0.));
    frames(&mut c, 5);
    c.touch(Touch::Move(1.1, 0.));
    told(&mut c, 60);
    let mut places = vec![];
    for n in 0..600 {
        c.touch(Touch::Move(1.1 + [0.074, -0.074, 0., 0.037][n % 4], 0.));
        assert_eq!(told(&mut c, 1), [0; 3]);
        places.push(c.view().angle);
    }
    assert!(places[60..].iter().all(|a| *a == places[60]));
    // beside the card there are no ribs
    for n in 0..200 {
        c.touch(Touch::Move(4. + (n as f32 * 0.2).sin(), 0.));
        assert_eq!(told(&mut c, 1)[1], 0);
    }
}
#[test]
fn a_plays_the_picture_that_is_held_and_nothing_else() {
    let press = |c: &mut Card, with: u16, gap: usize| {
        c.keys(with | A);
        let a = told(c, 3);
        c.keys(with);
        a[2] + told(c, gap)[2]
    };
    // only sent to and fro, however often
    for gap in [3, 6, 10, 15, 30] {
        let mut c = Card::new();
        c.more(true);
        assert_eq!((0..11).map(|_| press(&mut c, 0, gap)).sum::<usize>(), 0);
    }
    let mut c = Card::new();
    c.more(true);
    // not seen yet
    assert_eq!(press(&mut c, RIGHT, 40), 0);
    // also while it turns to the next picture
    let songs = (0..11).map(|_| {
        let n = press(&mut c, RIGHT, 5);
        c.turn([true; 2]);
        n
    });
    assert_eq!(songs.sum::<usize>(), 11);
    // the last song
    c.more(false);
    told(&mut c, 60);
    assert_eq!(press(&mut c, RIGHT, 30), 0);
    assert!(c.view().angle == card::STOP);
}
#[test]
fn ribbed_card_turns_both_pictures_away_when_they_change() {
    // free, held aside, held between the pictures, in the middle; leaning
    let holds: [(Option<f32>, f32); 7] =
        [(None, 0.), (Some(2.6), 0.), (Some(-2.6), 0.), (Some(0.8), 0.), (Some(0.), 0.), (None, 0.4), (None, -1.)];
    for (finger, lean) in holds {
        let mut c = Card::new();
        c.tilt(lean, 0.);
        if let Some(x) = finger {
            c.touch(Touch::Down(x, 0.));
        }
        frames(&mut c, 300);
        let before = c.view().angle;
        for changed in [[true, true], [true, false], [false, true]] {
            c.turn(changed);
            let mut hidden = [false; 2];
            for _ in 0..240 {
                frames(&mut c, 1);
                let shows = c.view().shows();
                hidden = [hidden[0] | shows[1], hidden[1] | shows[0]];
            }
            assert!((0..2).all(|i| hidden[i] || !changed[i]), "{finger:?} {lean} {changed:?}");
            assert!((c.view().angle - before).abs() < 0.001 && (finger.is_some() || c.rest()));
        }
    }
}

#[test]
fn no_jump_no_creep_and_two_thousand_returns_home() {
    let mut b = body::Body::new();
    b.pose(0.23, -0.36);
    let start = b.view().rotation;
    noise(&mut b);
    assert_eq!(start, b.view().rotation);
    for _ in 0..2000 {
        b.touch(Touch::Down(2., 1.));
        frames(&mut b, 1);
        assert_eq!(start, b.view().rotation);
        for k in 1..8 {
            b.touch(Touch::Move(2. + k as f32 * 0.5, 1.));
            frames(&mut b, 1);
        }
        b.touch(Touch::Up);
        frames(&mut b, 1);
        assert_ne!(start, b.view().rotation);
        assert!(b.view().w.iter().all(|v| v.abs() <= 8.));
        b.home();
        b.nod(0, 1.);
        frames(&mut b, 72);
        assert_eq!(start, b.view().visual());
    }
    frames(&mut b, 250);
    assert!(b.rest());
    stress(&mut b);
}

#[test]
fn untrusted_settings_and_ten_minutes_without_input() {
    fn long<M: Rules>() {
        let mut toy = Toy::<M>::new();
        for k in 0..=255 {
            let mut b = [k; 10];
            b[0] = 1;
            b[1] = M::ID;
            assert!(toy.load(&b));
            frames(&mut toy, 1);
        }
        let mut toy = Toy::<M>::new();
        frames(&mut toy, 36000);
        assert!(toy.rest(), "idle toy {}", M::ID);
        let saved = toy.save();
        frames(&mut toy, 100);
        assert!(toy.rest());
        assert_eq!(toy.save(), saved);
        assert!(toy.events().is_empty());
    }
    long::<keys::KeyRing>();
    long::<cd::Case>();
    long::<floppy::Disk>();
    long::<pinwheel::Fan>();
    long::<globe::Dome>();
    long::<rings::Water>();
    long::<spring::Walker>();
    long::<capsule::Machine>();
    long::<camera::FilmCamera>();
    long::<musicbox::BoxState>();
    long::<viewer::Reel>();
    long::<kaleidoscope::Prism>();
    long::<card::Print>();
    long::<body::Motion>();
}
#[test]
fn only_a_hard_shake_unseats_the_shutter_and_the_spring_closes_it() {
    let mut disk = Floppy::new();
    disk.shake(0.2);
    frames(&mut disk, 1);
    assert_eq!(disk.view().shutter.x, 0.);
    disk.shake(1.);
    frames(&mut disk, 1);
    assert!((0.12..0.6).contains(&disk.view().shutter.x));
    frames(&mut disk, 120);
    assert_eq!(disk.view().shutter.x, 0.);
    assert_eq!(disk.view().drive, floppy::Drive::Idle);
    assert!(disk.rest());
}
#[test]
fn the_foil_and_hub_fall_across_the_floppy_and_back_when_flipped() {
    let mut disk = Floppy::new();
    disk.ground([1., 0., 0.]);
    for sign in [1., -1.] {
        frames(&mut disk, 90);
        let d = disk.view();
        assert!(disk.rest() && sign * d.sheet.p[0] > 0.06 && sign * d.tin.p[0] > 0.015, "{:?} {:?}", d.sheet, d.tin);
        disk.turn_over();
    }
}
#[test]
fn noisy_hands_do_not_wake_the_floppy_forever() {
    let mut disk = Floppy::new();
    disk.ground([0.2, -0.96, -0.15]);
    disk.shake(1.);
    frames(&mut disk, 140);
    let pose = (disk.view().sheet, disk.view().tin);
    assert!(disk.rest());
    frames(&mut disk, 1000);
    assert_eq!(pose, (disk.view().sheet, disk.view().tin));
}
#[test]
fn the_globe_is_wound_clockwise_and_its_snow_settles_again() {
    use globe::KEY;
    let circle = |g: &mut Globe, way: f32| {
        g.touch(Touch::Down(0.8, KEY));
        for i in 1..=60 {
            let a = way * i as f32 * core::f32::consts::TAU / 60.;
            g.touch(Touch::Move(0.8 * a.cos(), KEY + 0.8 * a.sin()));
            frames(g, 1);
        }
        g.touch(Touch::Up);
        frames(g, 1);
    };
    let mut g = Globe::new();
    circle(&mut g, 1.);
    assert_eq!(g.view().wound, 0.);
    circle(&mut g, -1.);
    assert!((0.8..1.1).contains(&g.view().wound), "{}", g.view().wound);
    // it plays, turns, runs down and sleeps, sixty times turned over it stands as before
    frames(&mut g, 600);
    assert!(g.view().platform > 0.5);
    for _ in 0..60 {
        press(&mut g, Y);
        frames(&mut g, 40);
        assert!(g.view().angle > 3.);
        press(&mut g, Y);
        frames(&mut g, 40);
        assert_eq!(g.view().angle, 0.);
    }
    let on = g.view().snow.lying;
    frames(&mut g, 60 * 40);
    assert!(g.rest() && g.view().wound == 0.);
    assert_eq!(g.view().snow.lying, 96, "in the air before: {on}");
}
#[test]
fn snow_that_lies_goes_round_with_the_town_and_stays_on_it() {
    use phys::globe::*;
    let mut g = phys::globe::Globe::default();
    globe_reset(&mut g);
    let far = |g: &phys::globe::Globe| g.p.map(|p| (p[0] as f32).hypot(p[2] as f32) / 65536.);
    let was = (far(&g), g.p[0]);
    for _ in 0..6000 {
        globe_carry(&mut g, 0.00524);
    }
    assert!(was.0.iter().zip(far(&g)).all(|(a, b)| (a - b).abs() < 0.03));
    assert!((g.p[0][0] - was.1[0]).abs() < 9000 && (g.p[0][2] - was.1[2]).abs() < 9000);
}
#[test]
fn a_song_takes_some_of_the_snow_along_and_lets_it_down_again() {
    let mut g = Globe::new();
    let loud = |level| Tune { playing: true, length: 200_000, level, ..Tune::default() };
    let mut air = 0;
    for i in 0..1200 {
        g.step(&loud(0.35));
        air += if i >= 600 { 96 - g.view().snow.lying } else { 0 };
    }
    assert!((20..60).contains(&(air / 600)), "{} of 96 in the air", air / 600);
    frames(&mut g, 60 * 30);
    assert!(g.rest() && g.view().snow.lying == 96);
}
fn heard(g: &Globe, s: Sound) -> usize {
    g.events().iter().filter(|e| e.sound == s && e.action == Action::None).count()
}
#[test]
fn every_press_winds_the_globe_and_a_full_spring_stops_the_key() {
    // quicker than the key turns, by finger and by button
    for finger in [true, false] {
        let mut g = Globe::new();
        for _ in 0..3 {
            if finger {
                g.touch(Touch::Down(0.3, globe::KEY));
                frames(&mut g, 2);
                g.touch(Touch::Up);
            } else {
                g.keys(A);
                frames(&mut g, 2);
                g.keys(0);
            }
            frames(&mut g, 5);
        }
        frames(&mut g, 120);
        assert!((2.9..=3.).contains(&g.view().wound), "{}", g.view().wound);
    }
    let mut g = Globe::new();
    let (mut ticks, mut stops) = (0, 0);
    g.touch(Touch::Down(0.8, globe::KEY));
    for i in 1..=600 {
        let a = -i as f32 * core::f32::consts::TAU / 60.;
        g.touch(Touch::Move(0.8 * a.cos(), globe::KEY + 0.8 * a.sin()));
        frames(&mut g, 1);
        (ticks, stops) = (ticks + heard(&g, Sound::Wind), stops + heard(&g, Sound::Stop));
    }
    // ten turns of the hand, five of the key, one knock
    assert_eq!((g.view().wound, stops), (globe::FULL, 1));
    assert!((58..=60).contains(&ticks), "{ticks}");
    g.touch(Touch::Up);
    frames(&mut g, 60);
    assert_eq!(g.view().give, 0.);
    // and each press after that is answered
    for _ in 0..3 {
        let (key, mut stops, mut far) = (g.view().key, 0, 0f32);
        g.keys(A);
        for _ in 0..40 {
            frames(&mut g, 1);
            g.keys(0);
            stops += heard(&g, Sound::Stop);
            far = far.max(g.view().give);
        }
        assert!(stops == 1 && far > 0.15 && (g.view().key - key).abs() < 0.3, "{stops} {far}");
    }
}
#[test]
fn a_lifted_comb_is_silent_and_goes_on_where_it_was() {
    let mut g = Globe::new();
    let notes: Vec<_> = (0..18).map(|i| phys::globe::Pluck { at: i * 6, tone: i as i8 }).collect();
    g.cylinder(&notes, 108, 7.);
    let song = Tune { playing: true, length: 200_000, level: 0.3, ..Tune::default() };
    press(&mut g, A);
    for _ in 0..300 {
        g.step(&song);
        assert_eq!(heard(&g, Sound::Pluck), 0);
    }
    assert!(g.view().platform > 0.3, "the town turns all the same");
    let play = |g: &mut Globe, n| {
        let mut parts = Vec::new();
        for _ in 0..n {
            frames(g, 1);
            parts.extend(g.events().iter().filter(|e| e.sound == Sound::Pluck).map(|e| e.part));
        }
        parts
    };
    let mut all = play(&mut g, 200);
    (0..100).for_each(|_| g.step(&song));
    all.extend(play(&mut g, 200));
    assert!(all.len() > 5 && all.windows(2).all(|w| w[1] == w[0] + 1), "{all:?}");
}
#[test]
fn the_snow_goes_where_down_is_however_a_hand_turns_the_globe() {
    // on its side, on its head, on its back: it comes to lie at the glass there, and at home on the ground again
    for (down, k, way) in [([1., 0., 0.], 0, 1.), ([0., 0., 1.], 1, 1.), ([0., 1., 0.], 2, -1.)] {
        let mut g = Globe::new();
        for i in 0..30 {
            let t = i as f32 / 29.;
            g.swung([down[0] * t, down[1] * t, down[2] * t - 1. + t], [3., 0., 0.], 4.);
            frames(&mut g, 1);
        }
        g.swung(down, [0.; 3], 0.);
        frames(&mut g, 60 * 25);
        let far = g.view().snow.p.iter().map(|p| p[k] as f32 * way / 65536.).sum::<f32>() / 96.;
        assert!(far > 1.7, "{down:?}: {far}");
        g.swung([0., 0., -1.], [0.; 3], 0.);
        frames(&mut g, 60 * 60);
        assert!(g.rest() && g.view().snow.lying == 96, "{} {}", g.rest(), g.view().snow.lying);
    }
}
#[test]
fn the_tune_goes_on_where_it_was_the_last_time() {
    let mut g = Globe::new();
    let notes: Vec<_> = (0..18).map(|i| phys::globe::Pluck { at: i * 6, tone: i as i8 }).collect();
    g.cylinder(&notes, 108, 7.);
    press(&mut g, A);
    let mut last = 0;
    for _ in 0..500 {
        frames(&mut g, 1);
        last = g.events().iter().filter(|e| e.sound == Sound::Pluck).map(|e| e.part).last().unwrap_or(last);
    }
    let mut next = Globe::new();
    assert!(next.load(&g.save()));
    next.cylinder(&notes, 108, 7.);
    let first = (0..300).find_map(|_| {
        frames(&mut next, 1);
        next.events().iter().find(|e| e.sound == Sound::Pluck).map(|e| e.part)
    });
    assert_eq!(first, Some((last + 1) % 18));
}
#[test]
fn a_knock_on_the_glass_lifts_snow_wherever_it_is() {
    for (x, y) in [(0., 2.), (0., 0.), (-1.5, 1.), (1., -1.2)] {
        let mut g = Globe::new();
        g.touch(Touch::Down(x, y));
        frames(&mut g, 2);
        g.touch(Touch::Up);
        frames(&mut g, 12);
        let air = 96 - g.view().snow.lying;
        assert!((5..50).contains(&air), "{x} {y}: {air}");
        frames(&mut g, 60 * 12);
        assert!(g.rest() && g.view().snow.lying == 96);
    }
}
#[test]
fn snow_creeps_to_the_low_side_lies_as_a_heap_and_rests() {
    let mut g = Globe::new();
    let middle = |g: &Globe| g.view().snow.p.iter().map(|p| p[0] as f32 / 65536.).sum::<f32>() / 96.;
    assert!(middle(&g).abs() < 0.3);
    for side in [1., -1.] {
        g.ground([0.59 * side, -0.807, 0.]);
        for _ in 0..60 * 12 {
            let was = g.view().snow.p;
            frames(&mut g, 1);
            let far = was.iter().zip(&g.view().snow.p).flat_map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs())).max();
            assert!(far.unwrap() < 2500, "it creeps, it does not jump");
        }
        assert!(middle(&g) * side > 0.6, "{}", middle(&g));
        assert!(g.rest() && g.view().snow.lying == 96);
        let p = g.view().snow.p;
        assert!(p.iter().all(|p| p.iter().map(|v| (*v as f32 / 65536.).powi(2)).sum::<f32>() < 2.66 * 2.66));
        let places: std::collections::BTreeSet<_> = p.iter().map(|p| (p[0] / 6554, p[2] / 6554)).collect();
        assert!(places.len() > 50, "not all on one spot: {}", places.len());
    }
    // held a little askew it stays where it lies
    let mut g = Globe::new();
    let was = g.view().snow.p;
    g.ground([0.105, -0.994, 0.]);
    frames(&mut g, 600);
    assert!(g.rest() && g.view().snow.p == was);
}
#[test]
fn a_child_plays_with_the_globe() {
    let mut seed = 11u32;
    let mut dice = |n: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 12) % n
    };
    let mut g = Globe::new();
    let mut hand: Option<[f32; 2]> = None;
    let mut tune = Tune { length: 200_000, level: 0.4, ..Tune::default() };
    for _ in 0..60 * 600 {
        match dice(40) {
            0 => g.keys(dice(256) as u16),
            1 | 2 => g.keys(0),
            3 => g.ground([dice(200) as f32 / 100. - 1., -0.7, 0.]),
            4 if dice(8) == 0 => g.shake(1.),
            5 if dice(20) == 0 => tune.playing = !tune.playing,
            6 => g.pad(dice(3) as f32 - 1., 0.),
            12 => {
                let mut v = || dice(200) as f32 / 100. - 1.;
                g.swung([v(), v(), v()], [v() * 9., v() * 9., v() * 9.], 3.);
            }
            7..=10 if hand.is_none() => {
                let p = [dice(60) as f32 / 10. - 3., dice(75) as f32 / 10. - 4.7];
                g.touch(Touch::Down(p[0], p[1]));
                hand = Some(p);
            }
            11 if hand.is_some() => {
                g.touch(if dice(9) == 0 { Touch::Cancel } else { Touch::Up });
                hand = None;
            }
            _ => {}
        }
        if let Some(p) = &mut hand {
            // a hand that trembles, wanders and jumps
            let far = if dice(30) == 0 { 40 } else { 4 };
            for v in p.iter_mut() {
                *v = (*v + (dice(2 * far + 1) as f32 - far as f32) / 30.).clamp(-5., 5.);
            }
            g.touch(Touch::Move(p[0], p[1]));
        }
        let pose = |g: &Globe| {
            let s = g.view();
            [s.angle, s.give, s.key + s.give, s.yaw]
        };
        let was = pose(&g);
        g.step(&tune);
        let full = core::f32::consts::TAU;
        for (i, (a, b)) in was.into_iter().zip(pose(&g)).enumerate() {
            let d = (a - b).abs() % full;
            assert!(d.min(full - d) <= [0.111, 0.48, 0.9, 0.14][i], "{i}: {a} {b}");
        }
        let s = g.view();
        assert!((0. ..=globe::FULL).contains(&s.wound) && s.give.abs() <= 0.25);
        assert!(s.snow.p.iter().all(|p| p.iter().map(|v| (*v as f32 / 65536.).powi(2)).sum::<f32>() < 7.4));
    }
    g.touch(Touch::Up);
    g.keys(0);
    g.pad(0., 0.);
    g.ground(UPRIGHT);
    g.upright();
    g.swung([0., 0., -1.], [0.; 3], 0.);
    frames(&mut g, 60 * 200);
    let s = g.view();
    assert!(g.rest() && (s.angle, s.give, s.wound, s.snow.lying) == (0., 0., 0., 96));
}

/// The disc on its cone, out of the case
fn disc_out() -> Cd {
    let mut c = Cd::new();
    press(&mut c, X);
    frames(&mut c, 160);
    assert_eq!((c.view().seat, c.view().lift), (Seat::Out, 1.));
    c
}
#[test]
fn a_disc_that_is_thrown_turns_as_fast_as_the_pen_moved_it() {
    let mut c = disc_out();
    let at = |n: i32| (4. * (n as f32 * 0.15).cos(), 4. * (n as f32 * 0.15).sin());
    c.touch(Touch::Down(at(0).0, at(0).1));
    for n in 1..12 {
        c.touch(Touch::Move(at(n).0, at(n).1));
        frames(&mut c, 1);
    }
    let turned = c.view().disc.a;
    // that it has left is known three steps later; until then the disc runs on
    frames(&mut c, 3);
    assert!(c.view().disc.a > turned + 0.3);
    c.touch(Touch::Up);
    frames(&mut c, 1);
    assert!((7.5..9.5).contains(&c.view().disc.w), "{}", c.view().disc.w);
    // held still before it leaves, it is not thrown
    let mut c = disc_out();
    c.touch(Touch::Down(4., 0.));
    for n in 1..8 {
        c.touch(Touch::Move(at(n).0, at(n).1));
        frames(&mut c, 1);
    }
    frames(&mut c, 12);
    c.touch(Touch::Up);
    frames(&mut c, 1);
    assert!(c.view().disc.w.abs() < 1.);
}
#[test]
fn a_case_that_is_asked_again_on_the_way_turns_round() {
    let mut c = Cd::new();
    for n in 1..=11 {
        press(&mut c, A);
        frames(&mut c, if n % 3 == 0 { 40 } else { 3 });
    }
    frames(&mut c, 120);
    assert_eq!(c.view().lid.a, 122., "an odd number of times opens it");
    // asked for the disc while it shuts, it opens again and gives it
    press(&mut c, A);
    press(&mut c, X);
    frames(&mut c, 200);
    assert_eq!(c.view().seat, Seat::Out);
    c.put_back();
    frames(&mut c, 200);
    assert_eq!((c.view().seat, c.view().lift), (Seat::Seated, 0.));
    // sixty times there and back, and it lies as before
    for _ in 0..60 {
        press(&mut c, A);
        frames(&mut c, 70);
    }
    assert_eq!(c.view().lid.a, 122.);
    // at the lid itself it shuts too, and a tap on the cover opens it
    for (x, a) in [(-7.6, 0.), (0., 122.)] {
        c.touch(Touch::Down(x, 0.));
        frames(&mut c, 3);
        c.touch(Touch::Up);
        frames(&mut c, 120);
        assert_eq!(c.view().lid.a, a);
    }
}
/// Each screen shows it from another side, and on both of them its cord goes to the side of the console that is lowered.
#[test]
fn camera_cord_falls_to_the_lowered_side_on_both_screens() {
    let middle = |c: &Camera| c.view().cords.map(|c| c.p[6]);
    for turned in [false, true] {
        let mut c = Camera::new();
        if turned {
            c.keys(RIGHT);
            frames(&mut c, 2);
            c.keys(0);
        }
        frames(&mut c, 300);
        let (was, ends) = (middle(&c), c.view().cords.map(|c| [c.p[0], c.p[12]]));
        for (right, near) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
            c.tilt(right, near);
            frames(&mut c, 300);
            let now = middle(&c);
            for side in 0..2 {
                // who stands behind it has its +x on the left and its lens away from the hand
                let sees = if (side == 0) != turned { 1. } else { -1. };
                let way = [0, 2].map(|k| (now[side][k] - was[side][k]) as f32 * sees);
                let k = (near != 0.) as usize;
                assert!(way[k] * (right + near) > 200., "{turned} {side} {right} {near}: {way:?}");
            }
            assert_eq!(c.view().cords.map(|c| [c.p[0], c.p[12]]), ends, "it hangs where it is tied");
        }
        c.tilt(0., 0.);
        c.ground([0., 1., 0.]);
        frames(&mut c, 300);
        for (now, old) in middle(&c).into_iter().zip(was) {
            assert!(now[1] > old[1] + 500, "the free end rises past its old place");
        }
        assert_eq!(c.view().cords.map(|c| [c.p[0], c.p[12]]), ends);
        c.ground(UPRIGHT);
        frames(&mut c, 400);
        assert!(c.rest());
    }
}
/// Whoever tilts the console on the stairs saw nothing happen at all.
#[test]
fn stairs_that_lean_let_the_spring_walk_and_turned_over_it_falls_off_and_back() {
    let mut s = spring_in(Place::Stairs);
    frames(&mut s, 200);
    let lean = |s: &mut SpringToy, degrees: f32, steps| {
        let (x, y) = degrees.to_radians().sin_cos();
        s.ground([x, -y, 0.]);
        frames(s, steps);
    };
    lean(&mut s, 20., 200);
    assert_eq!(s.view().base, 0, "a hand that holds it a little askew");
    lean(&mut s, 50., 300);
    let steps = s.view().base;
    assert!(steps >= 2, "{steps}");
    lean(&mut s, 0., 300);
    assert!(s.rest());
    lean(&mut s, -50., 300);
    let there = s.view().base;
    assert!(s.rest() && there - steps <= 1, "uphill it leans on the step behind it");
    let low = |s: &SpringToy| s.view().spring.b.iter().map(|b| b.y).min().unwrap() as f32 / 65536.;
    lean(&mut s, 180., 300);
    assert!(s.rest() && s.view().off && low(&s) > 2., "{}", low(&s));
    lean(&mut s, 0., 400);
    assert!(s.rest() && !s.view().off && low(&s) < 0.5, "{}", low(&s));
    // back and forth in the middle of a step, a pen that has it meanwhile: it always lands again
    for k in 0..60 {
        lean(&mut s, 60., 21 + k * 3);
        lean(&mut s, 180., k * 2);
        if k % 3 == 0 {
            s.touch(Touch::Down(0., 2.));
            frames(&mut s, 2);
            s.touch(Touch::Move(-3., 4.));
            frames(&mut s, 10);
            s.touch(if k % 2 == 0 { Touch::Up } else { Touch::Cancel });
        }
        lean(&mut s, 0., 500);
        assert!(s.rest() && ft_toys::phys::spring::spring_stacked(&s.view().spring), "{k}");
    }
}
