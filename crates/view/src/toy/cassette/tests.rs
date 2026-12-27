// SPDX-License-Identifier: MIT
use super::{
    super::{drawer::Drawer, Chest},
    *,
};
use crate::demo::Demo;
use core::f32::consts::TAU;
use ft_draw::Group;
use ft_soft::{Chip, Image, Load};
use std::vec;

const GROUP: &[u8] = include_bytes!("../../../../../assets/cassette.ftg");
const PEN: &[u8] = include_bytes!("../../../../../assets/fonts/pen.ftf");
const BODY: &[u8] = include_bytes!("../../../../../assets/fonts/body.ftf");
const SMALL: &[u8] = include_bytes!("../../../../../assets/fonts/small.ftf");
const REST: Input = Input {
    now: 0,
    dt: 0,
    keys: Keys(0),
    touch: None,
    pad: (0.0, 0.0),
    stick: (0.0, 0.0),
    tilt: (0.0, 0.0),
    ground: Input::DOWN,
    shake: 0.0,
    depth: 0.0,
};

/// A desk with somebody at it
struct Desk {
    toy: Cassette,
    letters: Type,
    demo: Demo,
    now: u64,
    out: Vec<Intent>,
    moved: bool,
    /// The player does not obey
    deaf: bool,
}
impl Desk {
    fn new() -> Desk {
        let mut d = Desk::fresh();
        d.go(REST, 30);
        d.out.clear();
        d
    }
    fn fresh() -> Desk {
        let mut letters = Type::new();
        letters.add(Font::Pen, PEN.to_vec()).unwrap();
        Desk { toy: Cassette::new(), letters, demo: Demo::new(), now: 1000, out: Vec::new(), moved: false, deaf: false }
    }
    /// The player obeys at once, or not at all when it is `deaf`
    fn go(&mut self, i: Input, frames: u32) {
        for _ in 0..frames {
            self.now += if self.now % 3 == 0 { 16 } else { 17 };
            if self.demo.state == Playing::Yes {
                self.demo.ms += 17;
            }
            let m = Moment { model: &self.demo, dt: STEP, time: 0.0, tilt: i.tilt, depth: 0.0 };
            let old = self.out.len();
            self.moved = self.toy.step(&m, &Input { now: self.now, dt: 17, ..i }, &mut self.out);
            self.toy.write(&m, &self.letters);
            for o in &self.out[old..] {
                match o {
                    Intent::Seek(ms) if !self.deaf => self.demo.ms = *ms,
                    Intent::Toggle if self.demo.state == Playing::Yes => self.demo.state = Playing::Paused,
                    Intent::Toggle => self.demo.state = Playing::Yes,
                    _ => {}
                }
            }
        }
    }
    fn seeks(&self) -> Vec<u32> {
        self.out.iter().filter_map(|o| if let Intent::Seek(ms) = o { Some(*ms) } else { None }).collect()
    }
    fn paused() -> Desk {
        let mut d = Desk::new();
        d.demo.state = Playing::Paused;
        d.go(REST, 120);
        d
    }
}
#[test]
fn the_pencil_moves_on_each_picture() {
    let mut d = Desk::paused();
    d.toy.hop = 0.0;
    for ms in [16, 17, 17].into_iter().cycle().take(14) {
        let m = Moment { model: &d.demo, dt: ms as f32 / 1000.0, time: 0.0, tilt: REST.tilt, depth: 0.0 };
        let from = d.toy.hop;
        assert!(d.toy.rest() <= 16);
        d.toy.swing(&REST, &m, &mut d.out);
        assert!((d.toy.hop - from - STEP / 0.24).abs() < 0.0001);
    }
}

#[test]
fn a_late_picture_does_not_borrow_the_next_pencil_move() {
    let mut d = Desk::paused();
    d.toy.hop = 0.0;
    d.toy.rest = 0.69;
    for ms in [17, 16, 17] {
        let m = Moment { model: &d.demo, dt: ms as f32 / 1000.0, time: 0.0, tilt: REST.tilt, depth: 0.0 };
        let from = d.toy.hop;
        d.toy.swing(&REST, &m, &mut d.out);
        assert!((d.toy.hop - from - STEP / 0.24).abs() < 0.0001);
    }
}

#[test]
fn an_early_picture_does_not_put_a_running_tape_to_sleep() {
    let mut d = Desk::new();
    assert_eq!(d.toy.pose.state, Playing::Yes);
    assert!(d.toy.rest() <= 16);
    d.demo.state = Playing::Paused;
    d.go(REST, 180);
    assert!(d.toy.rest() > 16);
}

fn finger(x: f32, y: f32) -> Input {
    Input { touch: Some((160.0 + x * CM, 105.0 - y * CM)), ..REST }
}
/// Around a hub, `a` counter-clockwise from the right, one centimetre from its middle
fn round(hub: usize, a: f32) -> Input {
    finger(HUBS[hub].0 + libm::cosf(a), HUBS[hub].1 + libm::sinf(a))
}

#[test]
fn a_tap_on_a_hub_moves_nothing() {
    let mut d = Desk::paused();
    let place = d.toy.place;
    for k in 0..11 {
        d.go(round(k % 2, k as f32), 3);
        d.go(REST, 12);
    }
    // three points are a finger that trembles
    let c = HUBS[1];
    d.go(finger(c.0 + 0.8, c.1), 3);
    d.go(finger(c.0 + 0.8, c.1 + 0.1), 30);
    d.go(REST, 12);
    assert_eq!(d.seeks(), []);
    assert_eq!(d.toy.place, place);
}
#[test]
fn one_turn_of_the_hand_is_one_turn_of_the_reel() {
    for (hub, way) in [(1, 1.0), (1, -1.0), (0, 1.0), (0, -1.0)] {
        let mut d = Desk::paused();
        let from = d.toy.place;
        // begins anywhere: nothing jumps to the finger
        d.go(round(hub, 2.0), 2);
        d.go(round(hub, 2.0 + 0.2 * way), 4);
        assert!((d.toy.place - from).abs() < 0.001);
        for k in 0..=120 {
            d.go(round(hub, 2.0 + way * (0.2 + k as f32 / 120.0 * TAU)), 1);
        }
        assert_eq!(d.seeks(), []);
        let want = d.toy.tape.wind(hub, from, TAU * way);
        assert!((d.toy.place - want).abs() < 20.0, "{} {want}", d.toy.place);
        // the circumference of the pack, so and so many seconds of tape
        let cm = (want - from).abs() / 1000.0 * super::super::tape::SPEED;
        assert!(cm > 6.8 && cm < 15.2, "{cm}");
        let place = d.toy.place;
        d.go(REST, 12);
        assert_eq!(d.seeks(), [place as u32]);
        // and it stays there
        d.go(REST, 120);
        assert!((d.toy.place - place).abs() < 2.0);
    }
}
#[test]
fn no_hand_winds_faster_than_a_hand() {
    let mut d = Desk::paused();
    d.go(round(1, 0.0), 2);
    let from = d.toy.place;
    let mut last = d.toy.pose.body.reels[1].angle;
    for k in 0..60 {
        d.go(round(1, k as f32 * 0.9), 1);
        let a = d.toy.pose.body.reels[1].angle;
        assert!(wrapped(a - last).abs() <= FASTEST / 60.0 + 0.01);
        last = a;
    }
    assert!(d.toy.place <= d.toy.tape.wind(1, from, FASTEST));
}
#[test]
fn b_takes_the_tape_back() {
    let mut d = Desk::paused();
    let from = d.toy.place;
    let wind = |d: &mut Desk| (0..40).for_each(|k| d.go(round(1, k as f32 * 0.1), 1));
    wind(&mut d);
    d.go(REST, 12);
    d.go(Input { keys: Keys::B, ..REST }, 3);
    assert_eq!(d.seeks().last(), Some(&(from as u32)));
    assert!(!d.toy.back());
    // while the hand still holds the pencil the player has not heard of anything
    d.go(REST, 60);
    d.out.clear();
    wind(&mut d);
    d.go(Input { keys: Keys::B, ..round(1, 4.0) }, 3);
    d.go(round(1, 4.5), 10);
    d.go(REST, 30);
    assert_eq!(d.seeks(), []);
    assert!((d.toy.place - from).abs() < 2.0 && d.toy.pose.card.is_none());
    d.go(Input { keys: Keys::B, ..REST }, 1);
    d.go(REST, 30);
    assert!(d.toy.back());
}
#[test]
fn b_takes_back_all_of_it() {
    // wound, let go, and taken up again: the card shows the first place, and there it goes
    let mut d = Desk::paused();
    let from = d.toy.place as u32;
    let wind = |d: &mut Desk| (0..40).for_each(|k| d.go(round(1, k as f32 * 0.1), 1));
    wind(&mut d);
    d.go(REST, 12);
    wind(&mut d);
    assert_eq!(d.toy.pose.card.unwrap().0, from / 1000 * 1000);
    d.go(Input { keys: Keys::B, ..round(1, 4.0) }, 1);
    assert_eq!(d.seeks().last(), Some(&from));
    // the tape runs back, it does not jump
    let mut last = d.toy.place;
    for _ in 0..90 {
        d.go(REST, 1);
        assert!(d.toy.place <= last && last - d.toy.place < 900.0);
        last = d.toy.place;
    }
    assert_eq!(d.toy.place as u32, from);
    assert!(!d.moved);
}
#[test]
fn a_player_that_takes_its_time() {
    let mut d = Desk::new();
    d.deaf = true;
    (0..60).for_each(|k| d.go(round(1, k as f32 * 0.12), 1));
    d.go(REST, 6);
    let (to, mut last) = (d.seeks()[0], d.toy.place);
    // the card stalls: the tape does not go back to where the music still is
    for k in 0..60 {
        d.go(REST, 1);
        assert!(d.toy.place > last && d.toy.place - last < 20.0, "{k}");
        last = d.toy.place;
        if k == 50 {
            d.demo.ms = to;
        }
    }
    // one that never comes is believed in the end
    d.deaf = false;
    d.demo.ms = 5_000;
    d.go(REST, 180);
    assert!((d.toy.place - d.demo.ms as f64).abs() < 30.0);
}
#[test]
fn a_seek_from_elsewhere_ends() {
    // on pause a jump by the shoulder buttons: the reels run there and stand, they do not creep for seconds
    let mut d = Desk::paused();
    d.demo.ms += 390;
    d.go(REST, 45);
    d.go(REST, 1);
    assert!(!d.moved && d.toy.place == d.demo.ms as f64);
}
#[test]
fn a_pad_pushed_to_one_side_winds_nothing() {
    let mut d = Desk::paused();
    for k in 0..90 {
        let a = 0.3 + 0.04 * libm::sinf(k as f32 * 1.7);
        d.go(Input { pad: (0.9 * libm::cosf(a), 0.9 * libm::sinf(a)), ..REST }, 1);
    }
    assert!(d.toy.pose.card.is_none());
    d.go(REST, 60);
    assert_eq!(d.seeks(), []);
    // the same with a finger that is pulled away from the hub
    (0..60).for_each(|k| d.go(finger(HUBS[1].0 + 0.8 + k as f32 * 0.04, HUBS[1].1), 1));
    d.go(REST, 60);
    assert_eq!(d.seeks(), []);
    // a finger comes in while the pad is held, and goes: the pad goes on from where it is then
    d.go(Input { pad: (0.9, 0.0), ..REST }, 3);
    d.go(Input { pad: (0.0, 0.9), ..round(1, 0.0) }, 3);
    d.go(Input { pad: (0.0, 0.9), ..REST }, 30);
    d.go(REST, 60);
    assert_eq!(d.seeks(), []);
}
#[test]
fn no_song_no_button() {
    let mut d = Desk::new();
    d.demo.state = Playing::Nothing;
    d.go(REST, 30);
    d.go(Input { touch: Some((299.0, 222.0)), ..REST }, 5);
    d.go(REST, 10);
    d.go(Input { keys: Keys::A, ..REST }, 5);
    assert!(!d.out.contains(&Intent::Toggle));
}
#[test]
fn eleven_short_presses_are_eleven() {
    let mut d = Desk::new();
    let toggles = |d: &Desk| d.out.iter().filter(|o| matches!(o, Intent::Toggle)).count();
    // one picture down, 50 ms up: no finger is quicker, and less than that is a pen that bounces
    for _ in 0..11 {
        d.go(Input { touch: Some((297.0, 222.0)), ..REST }, 1);
        d.go(REST, 3);
    }
    assert_eq!((toggles(&d), d.demo.state), (11, Playing::Paused));
    for _ in 0..11 {
        d.go(Input { keys: Keys::A, ..REST }, 1);
        d.go(REST, 1);
    }
    assert_eq!((toggles(&d), d.demo.state), (22, Playing::Yes));
    assert_eq!(d.seeks(), []);
}
#[test]
fn pad_and_cross_wind_too() {
    let mut d = Desk::paused();
    let from = d.toy.place;
    for k in 0..60 {
        d.go(Input { pad: (libm::cosf(k as f32 * 0.1), libm::sinf(k as f32 * 0.1)), ..REST }, 1);
        // through its middle, on the way
        d.go(Input { pad: (0.1, 0.0), ..REST }, (k % 20 == 7) as u32 * 5);
    }
    d.go(REST, 60);
    let to = d.toy.place;
    assert!(d.seeks().len() == 1 && to > from + 1000.0);
    d.go(Input { keys: Keys::LEFT, ..REST }, 60);
    d.go(REST, 60);
    assert!(d.seeks().len() == 2 && d.toy.place < to - 1000.0);
}
#[test]
fn hubs_turn_evenly_with_a_clock_that_does_not() {
    let mut d = Desk::new();
    let (start, reel) = (d.demo.ms, 1);
    let mut last = d.toy.pose.body.reels[reel].angle;
    let want = super::super::tape::SPEED as f32 / 60.0 / d.toy.pose.body.reels[reel].radius;
    for k in 0..600 {
        d.go(REST, 1);
        // blocks of sound, one of them late now and then
        d.demo.ms = start + (k * 1000 / 60) / 26 * 26 - 26 * (k % 90 == 0) as u32;
        let a = d.toy.pose.body.reels[reel].angle;
        if k > 60 {
            assert!((wrapped(a - last) - want).abs() < want * 0.12, "{k}: {} {want}", wrapped(a - last));
        }
        last = a;
    }
    // and with a pause everything stands
    d.demo.state = Playing::Paused;
    d.go(REST, 120);
    for _ in 0..200 {
        d.go(REST, 1);
        assert!(!d.moved);
    }
}
#[test]
fn rest_is_rest_after_two_thousand_pushes() {
    let mut d = Desk::paused();
    let pose = d.toy.pose;
    for k in 0..2000 {
        let (x, y) = (-1.0 + (k % 7) as f32 * 0.2, 2.2 - (k % 5) as f32 * 0.1);
        d.go(finger(x, y), 2);
        d.go(finger(x + 0.5 - (k % 3) as f32 * 0.5, y + 0.3), 3);
        d.go(REST, 4);
    }
    // a tap beside it lays it straight again
    lay_down(&mut d);
    if d.toy.over {
        d.go(X, 2);
        d.go(REST, 150);
    }
    let c = HUBS[1];
    d.go(finger(c.0 + 0.6, c.1), 2);
    d.go(REST, 60);
    assert!(!d.moved);
    // the screws too: a quarter turn of a cross is none
    for k in 0..7 {
        d.go(finger(body::SCREWS[k % 5].0, body::SCREWS[k % 5].1), 1 + k as u32);
        d.go(REST, 7);
    }
    d.go(REST, 60);
    assert_eq!(d.toy.pose, pose);
    assert_eq!(d.seeks(), []);
    // a hand that holds the console trembles: nothing moves with it
    for k in 0..300 {
        d.go(Input { tilt: (0.03 * libm::sinf(k as f32 * 0.7), 0.03 * libm::cosf(k as f32)), ..REST }, 1);
        assert!(!d.moved);
    }
}
#[test]
fn the_loose_loop_and_pencil_follow_the_console_without_winding() {
    let mut d = Desk::paused();
    let at = d.toy.lean;
    d.go(Input { tilt: (0.85, 0.), ground: [1., 0., 0.], ..REST }, 60);
    assert!(d.toy.spill.far > 0. && d.toy.spill.down[0] > 0.98);
    assert!(d.toy.lean.0 > at.0 + 0.10);
    d.go(Input { ground: [0., 1., 0.], ..REST }, 90);
    assert!(d.toy.spill.down[2] > 0.98);
    assert_eq!(d.toy.lean, at);
    assert!(d.seeks().is_empty());
}
#[test]
fn small_things_do_something_small() {
    let mut d = Desk::paused();
    let rest = d.toy.pose.body;
    type Look = fn(&Body) -> f32;
    let parts: [((f32, f32), Look); 4] = [
        (body::STAR, |b| b.star),
        (body::TABS[1], |b| b.tabs[1]),
        ((0.3, -3.1), |b| b.felt),
        (body::SCREWS[4], |b| b.screws[4]),
    ];
    for (at, part) in parts {
        d.out.clear();
        let mut most = 0.0f32;
        for _ in 0..12 {
            d.go(finger(at.0, at.1), 1);
            most = most.max(part(&d.toy.pose.body));
        }
        assert!(most > 0.2, "{at:?} {most}");
        assert!(d.out.iter().any(|o| matches!(o, Intent::Sound(..))));
        d.go(REST, 200);
        assert!(!d.moved);
        assert_eq!(d.toy.pose.body, rest);
    }
}
#[test]
fn few_sounds_at_once_and_none_when_buttons_are_silent() {
    let mut r = ft_base::Rng::new(5);
    let mut d = Desk::new();
    for quiet in [false, true] {
        d.demo.settings[Setting::Clicks as usize] = 1 - quiet as i32;
        let mut heard: Vec<(u16, u64)> = vec![];
        let mut count = 0;
        for _ in 0..3000 {
            d.out.clear();
            let i = if r.below(3) == 0 { REST } else { finger(r.range(-6.0, 6.0), r.range(-4.0, 4.0)) };
            d.go(Input { tilt: (r.range(-1.0, 1.0), r.range(-1.0, 1.0)), ..i }, 1 + r.below(3));
            for o in &d.out {
                if let Intent::Sound(id, loud, pan, speed) = *o {
                    assert!(loud <= 0.5 && pan.abs() <= 1.0 && (0.9..1.12).contains(&speed));
                    assert!(heard.iter().all(|h| h.0 != id || d.now >= h.1 + 25 - 34));
                    heard.push((id, d.now));
                    count += 1;
                }
            }
            heard.retain(|h| d.now < h.1 + 100);
            assert!(heard.len() <= 5);
        }
        assert_eq!(count == 0, quiet);
    }
}
#[test]
fn sensors_only_while_it_is_out() {
    for on in [true, false] {
        let mut d = Desk::fresh();
        d.demo.settings[Setting::Tilt as usize] = on as i32;
        d.go(REST, 60);
        d.toy.leave(&mut d.out);
        let s: Vec<u8> =
            d.out.iter().filter_map(|o| if let Intent::Sensors(s) = o { Some(*s) } else { None }).collect();
        assert_eq!(s, if on { vec![1, 0] } else { vec![] });
    }
}
#[test]
fn leaving_keeps_what_was_wound() {
    let mut d = Desk::paused();
    (0..40).for_each(|k| d.go(round(1, k as f32 * 0.1), 1));
    let place = d.toy.place as u32;
    d.toy.leave(&mut d.out);
    assert_eq!(d.seeks(), [place]);
}
#[test]
fn whatever_the_hand_does() {
    let mut r = ft_base::Rng::new(9);
    let mut d = Desk::new();
    for k in 0..20_000u32 {
        if k % 500 == 0 {
            // another song, very short or very long, or none
            d.demo.state = [Playing::Yes, Playing::Paused, Playing::Nothing][r.below(3) as usize];
            d.demo.at = r.below(d.demo.queue.len() as u32) as usize;
            let song = d.demo.queue[d.demo.at].song as usize;
            d.demo.songs[song].ms = [0, 1, 999, 200_000, 9_000_000, u32::MAX][r.below(6) as usize];
        }
        let i = Input {
            keys: Keys(r.next() & r.next() & r.next()),
            touch: (r.below(3) > 0).then(|| (r.range(-20.0, 340.0), r.range(-20.0, 260.0))),
            pad: (r.range(-1.0, 1.0), r.range(-1.0, 1.0)),
            tilt: (r.range(-9.0, 9.0), r.range(-9.0, 9.0)),
            ..REST
        };
        d.now += 16;
        let m = Moment { model: &d.demo, dt: r.range(0.0, 0.3), time: 0.0, tilt: i.tilt, depth: 0.0 };
        d.toy.step(&m, &Input { now: d.now, ..i }, &mut d.out);
        d.out.clear();
        let p = &d.toy.pose;
        let b = &p.body;
        let pen = b.pencil.unwrap();
        for v in [p.rock.0, p.rock.1, b.star, b.felt, pen.lean.0, pen.lean.1, pen.at.0, pen.at.1] {
            assert!(v.abs() < 6.0, "{k} {p:?}");
        }
        assert!(b.reels.iter().all(|r| libm::hypotf(r.at.0, r.at.1) < PLAY + 0.001 && r.radius < 2.5));
        if d.toy.away.is_some() {
            d.toy = Cassette::new();
        }
    }
}

/// A press on the way counts: B sends it down again, A up, from where it is
#[test]
fn it_turns_round_on_its_way() {
    let (mut s, d) = (Screens::new(), Desk::paused());
    let (mut w, mut now) = (Drawer::new(), 5000);
    let mut step = |w: &mut Drawer, keys: Keys, dt: f32| {
        now += 17;
        let m = Moment { model: &d.demo, dt, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        w.step(&m, &Input { now, keys, ..REST }, &mut Vec::new())
    };
    let none = Keys::default();
    step(&mut w, none, STEP);
    let lying = s.drawer(&mut w, &d.demo);
    // B is for the page, until something comes up
    assert!(!w.keys().has(Keys::B));
    step(&mut w, Keys::A, STEP);
    for turn in [Keys::B, Keys::A, Keys::B] {
        (0..4).for_each(|_| assert_eq!(step(&mut w, none, STEP), (true, None)));
        assert_eq!(w.keys().has(Keys::B), turn == Keys::B);
        // no time passes: nothing may move
        let before = s.drawer(&mut w, &d.demo);
        assert_eq!(step(&mut w, turn, 0.0), (true, None));
        let after = s.drawer(&mut w, &d.demo);
        assert!((0..2).all(|n| differ(&before[n].0, &after[n].0) < 2), "{turn:?}");
    }
    let frames = (0..40).take_while(|_| step(&mut w, none, STEP).0).count();
    assert!(frames < 18, "{frames}");
    let again = s.drawer(&mut w, &d.demo);
    assert!((0..2).all(|n| lying[n].0 == again[n].0));
}

/// Both screens as the picture chip shows them
struct Screens {
    chip: Chip,
    letters: Type,
}
type Page<'a> = &'a mut dyn FnMut(usize, &Moment, &mut List, &mut Type);
impl Screens {
    fn new() -> Screens {
        let mut s = Screens { chip: Chip::new(), letters: Type::new() };
        s.chip.load(crate::art::CASSETTE, &Group::parse(GROUP.to_vec()).unwrap());
        for (f, file) in [(Font::Pen, PEN), (Font::Body, BODY), (Font::Small, SMALL)] {
            s.letters.add(f, file.to_vec()).unwrap();
        }
        s
    }
    fn draw(&mut self, demo: &Demo, page: Page) -> [(Image, Load); 2] {
        self.letters.begin();
        [0, 1].map(|n| {
            let mut l = List::default();
            page(
                n,
                &Moment { model: demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 },
                &mut l,
                &mut self.letters,
            );
            self.letters.uploads().iter().for_each(|u| self.chip.upload(u));
            assert_eq!(self.chip.missing(&l), []);
            (self.chip.draw(&l, [400, 320][n], 240, 0.0), self.chip.count(&l))
        })
    }
    fn toy(&mut self, d: &mut Desk) -> [(Image, Load); 2] {
        let toy = &mut d.toy;
        self.draw(&d.demo, &mut |n, m, l, t| if n == 0 { toy.top(m, l, t) } else { toy.bottom(m, l, t) })
    }
    fn drawer(&mut self, w: &mut Drawer, demo: &Demo) -> [(Image, Load); 2] {
        self.draw(demo, &mut |n, m, l, t| {
            if n == 0 {
                w.top(m, l, t);
            } else {
                w.bottom(m, l, t);
                w.over(m, l, t);
            }
        })
    }
}
/// How many of a thousand points are clearly different
fn differ(a: &Image, b: &Image) -> usize {
    let far = |(x, y): &(&[u8], &[u8])| x.iter().zip(*y).any(|(&p, &q)| p.abs_diff(q) > 24);
    a.rgb.chunks(3).zip(b.rgb.chunks(3)).filter(far).count() * 3000 / a.rgb.len()
}
fn within(l: &Load, triangles: u32, points: u32) {
    assert!(l.triangles <= triangles && l.orders <= 40 && l.points <= 3 * points, "{l:?}");
}
#[test]
fn out_of_the_drawer_and_back_without_a_jump() {
    let mut s = Screens::new();
    let mut d = Desk::paused();
    d.demo.songs[d.demo.queue[d.demo.at].song as usize].name =
        "Somewhere Between the Last Train and the First Light of Sunday Morning (Live at the Harbor)".into();
    let (mut w, mut now) = (Drawer::new(), 5000);
    let mut stride = |w: &mut Drawer, i: Input, demo: &Demo, dt: f32| {
        now += 17;
        let m = Moment { model: demo, dt, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        w.step(&m, &Input { now, ..i }, &mut Vec::new())
    };
    // the last picture on the way up, a thousandth of it before the end
    let mut up = Drawer::new();
    for (i, dt) in [(REST, 0.0), (REST, 0.0), (Input { keys: Keys::A, ..REST }, 0.0), (REST, 0.2497)] {
        assert_eq!(stride(&mut up, i, &d.demo, dt).1, None);
    }
    let up = s.drawer(&mut up, &d.demo);
    let mut step = |w: &mut Drawer, i: Input, demo: &Demo| stride(w, i, demo, STEP);
    // what was held before counts for nothing
    assert_eq!(step(&mut w, Input { keys: Keys::A, ..REST }, &d.demo), (true, None));
    assert_eq!(step(&mut w, REST, &d.demo), (false, None));
    let lying = s.drawer(&mut w, &d.demo);
    // beside it, and off it again: it stays where it is
    let at = |x, y| Input { touch: Some((x, y)), ..REST };
    for path in [[(60.0, 160.0), (60.0, 160.0)], [(150.0, 110.0), (150.0, 130.0)], [(290.0, 80.0), (150.0, 110.0)]] {
        path.iter().for_each(|&(x, y)| _ = step(&mut w, at(x, y), &d.demo));
        for _ in 0..30 {
            assert_eq!(step(&mut w, REST, &d.demo).1, None);
        }
        assert!(!step(&mut w, REST, &d.demo).0);
    }
    step(&mut w, at(150.0, 110.0), &d.demo);
    let mut film = vec![s.drawer(&mut w, &d.demo)];
    let mut frames = 0;
    while step(&mut w, REST, &d.demo).1.is_none() {
        film.push(s.drawer(&mut w, &d.demo));
        frames += 1;
        assert!(frames < 18);
    }
    let mut out = Cassette::new();
    core::mem::swap(&mut out, &mut d.toy);
    // the first picture may come before the first step
    let first = s.toy(&mut d);
    film.push(s.toy(&mut d));
    for n in 0..2 {
        assert!(differ(&film[film.len() - 2][n].0, &first[n].0) < 90);
        assert!(differ(&up[n].0, &first[n].0) < 4, "{n}: {}", differ(&up[n].0, &first[n].0));
    }
    d.go(REST, 2);
    let still = s.toy(&mut d);
    assert!((0..2).all(|n| differ(&still[n].0, &first[n].0) < 3));
    // wound on the other hub, tilted, pushed, a screw turned, and put back at once
    d.demo.settings[Setting::Tilt as usize] = 1;
    for k in 0..60 {
        d.go(Input { tilt: (0.8, 0.5), ..round(0, -0.1 * k as f32) }, 1);
    }
    d.go(Input { tilt: (0.8, 0.5), touch: Some((30.0, 220.0)), ..REST }, 5);
    d.go(REST, 40);
    d.go(finger(body::SCREWS[4].0, body::SCREWS[4].1), 2);
    d.go(REST, 4);
    d.go(Input { touch: Some((30.0, 220.0)), ..REST }, 5);
    let mut frames = 0;
    while !d.toy.back() {
        d.go(REST, 1);
        frames += 1;
        assert!(frames < 24);
    }
    let last = s.toy(&mut d);
    w.put(0);
    let back = s.drawer(&mut w, &d.demo);
    for n in 0..2 {
        assert!(differ(&last[n].0, &back[n].0) < 4, "{n}: {}", differ(&last[n].0, &back[n].0));
    }
    while step(&mut w, REST, &d.demo).0 {
        film.push(s.drawer(&mut w, &d.demo));
    }
    let again = s.drawer(&mut w, &d.demo);
    assert!((0..2).all(|n| differ(&lying[n].0, &again[n].0) < 25));
    // sixty times out and back: it lies where it lay
    for k in 0..60 {
        step(&mut w, Input { keys: Keys::A, ..REST }, &d.demo);
        let frames = (0..40).take_while(|_| step(&mut w, REST, &d.demo).1.is_none()).count();
        assert!(frames < 18, "{k}: {frames}");
        let mut toy = Cassette::new();
        core::mem::swap(&mut toy, &mut d.toy);
        d.go(REST, 1);
        d.go(Input { keys: Keys::B, ..REST }, 1);
        let frames = (0..40)
            .take_while(|_| {
                !d.toy.back() && {
                    d.go(REST, 1);
                    true
                }
            })
            .count();
        assert!(frames < 24, "{k}: {frames}");
        d.toy.leave(&mut d.out);
        w.put(0);
        while step(&mut w, REST, &d.demo).0 {}
    }
    let often = s.drawer(&mut w, &d.demo);
    assert!((0..2).all(|n| often[n].0 == again[n].0));
    film.push(again);
    film.push(last);
    for [top, bottom] in &film {
        within(&top.1, 3000, 400 * 240);
        // drawn once, not for two eyes; the bar and its letters come on top
        within(&bottom.1, 3100, 320 * 240 * 5 / 4);
    }
    assert!(GROUP.len() <= 900_000, "{}", GROUP.len());
}
/// Out of the drawer comes the cassette alone. A hand brings the pencil from beyond a corner of both screens, over its hub and then
/// down, and takes it away before the cassette is taken up, from whichever hub it is in.
#[test]
fn a_hand_brings_the_pencil_and_takes_it_away_first() {
    let (mut s, mut d) = (Screens::new(), Desk::paused());
    let mut at = |brought: f32| {
        d.toy.pose.brought = brought;
        s.toy(&mut d)
    };
    let (alone, begins, there) = (at(0.0), at(0.001), at(1.0));
    for n in 0..2 {
        assert!(alone[n].0 == begins[n].0, "{n}: it appears on the screen");
        assert!(differ(&alone[n].0, &there[n].0) > 15, "{n}");
    }
    let pencil = d.toy.pose.body.pencil.unwrap();
    assert!(pencil.brought(0.0).is_none() && pencil.brought(1.0) == Some(pencil));
    for k in 1..100 {
        let p = pencil.brought(k as f32 / 100.0).unwrap();
        let far = libm::hypotf(p.at.0 - pencil.at.0, p.at.1 - pencil.at.1);
        assert!(far < 0.1 || p.up - pencil.up > 1.0, "{k}: through the shell, {far} beside its hub");
    }

    let from = room::Held { at: (150.0, 110.0), cm: 11.0, turn: 0.2, size: (110.0, 70.0) };
    let pokes = |d: &Desk| d.out.iter().filter(|o| matches!(o, Intent::Sound(snd::POKE, ..))).count();
    d.out.clear();
    let mut was = 0.0;
    for frame in 0..40 {
        let there = room::smooth(frame as f32 / 15.0);
        for lower in [false, true] {
            let m = Moment { model: &d.demo, dt: STEP, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            let pass = Pass { from, lower, there, mat: &mut List::default() };
            d.toy.passes(&m, pass, &mut List::default(), &mut d.letters);
        }
        d.go(REST, 1);
        let is = d.toy.pose.brought.max(0.0);
        assert!((0.0..=0.1).contains(&(is - was)), "{frame}: from {was} to {is}");
        assert_eq!(pokes(&d), (is == 1.0) as usize, "{frame}: heard when it lands");
        was = is;
    }
    assert_eq!(was, 1.0);
    // wound with it in the other hub
    for k in 0..30 {
        d.go(round(0, -0.1 * k as f32), 1);
    }
    // the first B takes back what was wound
    for _ in 0..2 {
        d.go(REST, 2);
        d.go(Input { keys: Keys::B, ..REST }, 1);
    }
    let frames = (0..30).take_while(|_| !d.toy.back() && (d.go(REST, 1), true).1).count();
    assert!(frames <= 8 && d.toy.pose.brought == 0.0, "{frames}");
}

/// A tap beside it: one of the corners is always free
fn lay_down(d: &mut Desk) {
    for (x, y) in [(-5.3, 3.5), (5.3, 3.5), (-5.3, -3.2), (5.3, -3.2), (0.0, 3.5)] {
        d.go(finger(x, y), 2);
        d.go(REST, 150);
        if d.toy.turn.home() {
            return;
        }
    }
    panic!("nothing of the mat is to be seen");
}
const X: Input = Input { keys: Keys::X, ..REST };
fn turned_over() -> Desk {
    let mut d = Desk::paused();
    d.go(X, 2);
    d.go(REST, 120);
    assert!(d.toy.over && d.toy.turn.home() && !d.moved);
    d.out.clear();
    d
}
#[test]
fn a_hand_that_drags_the_shell_turns_it_and_a_tap_on_the_mat_lays_it_down() {
    let mut d = Desk::paused();
    for k in 0..20 {
        d.go(finger(0.08 * k as f32, -1.5), 1);
    }
    assert!(!d.toy.turn.home());
    d.go(REST, 30);
    assert_eq!(d.toy.pose.brought, 0.0, "nobody holds the pencil while it is turned");
    // there is always a place beside it
    d.go(finger(-5.3, 3.5), 3);
    d.go(REST, 160);
    assert!(d.toy.turn.home() && !d.toy.over && d.toy.pose.brought == 1.0 && !d.moved);
    assert_eq!(d.seeks(), []);
}
#[test]
fn side_b_is_the_same_tape_from_behind() {
    let mut d = turned_over();
    // the pencil is on the right again, in the other hub
    assert_eq!(d.toy.reel, 0);
    assert!((d.toy.pose.body.pencil.unwrap().at.0 - HUBS[1].0).abs() < 0.1);
    let from = d.toy.place;
    for k in 0..=60 {
        d.go(round(1, 2.0 + k as f32 / 60.0 * TAU), 1);
    }
    let want = d.toy.tape.wind(0, from, -(TAU - BEGIN) - BEGIN);
    assert!(d.toy.place != from && (d.toy.place - want).abs() < 400.0, "{} {want}", d.toy.place);
    d.go(REST, 12);
    assert_eq!(d.seeks().len(), 1);
    // to the right is forwards on both sides
    d.go(REST, 120);
    let from = d.toy.place;
    d.go(Input { keys: Keys::RIGHT, ..REST }, 30);
    assert!(d.toy.place > from);
}
#[test]
fn it_comes_back_to_side_a_before_it_lies_in_the_drawer() {
    let mut d = turned_over();
    d.go(Input { keys: Keys::B, ..REST }, 1);
    let mut frames = 1;
    while !d.toy.back() {
        d.go(REST, 1);
        frames += 1;
    }
    assert!(!d.toy.over && frames < 20, "{frames}");
}
#[test]
fn the_pencil_can_lie_somewhere_else() {
    let mut d = Desk::paused();
    // a tap on what stands out of the hub, and one on the other hub
    d.go(finger(4.1, 1.2), 3);
    d.go(REST, 40);
    assert!(d.toy.taken && d.toy.pose.brought == 0.0 && !d.moved);
    d.go(finger(HUBS[0].0 + 0.6, HUBS[0].1), 3);
    d.go(REST, 40);
    assert!(!d.toy.taken && d.toy.reel == 0 && d.toy.pose.brought == 1.0);
    let y = Input { keys: Keys::Y, ..REST };
    d.go(y, 2);
    d.go(REST, 40);
    assert_eq!(d.toy.pose.brought, 0.0);
    d.go(y, 2);
    d.go(REST, 40);
    assert_eq!(d.toy.pose.brought, 1.0);
    assert_eq!(d.seeks(), []);
}
/// Whoever takes the pencil out while it winds has stopped winding; who winds again gets it back first.
#[test]
fn nothing_winds_without_the_pencil() {
    let turn = |k: u32| (libm::cosf(k as f32 * 0.12), libm::sinf(k as f32 * 0.12));
    let pad = |k: u32| Input { pad: turn(k), ..REST };
    let cross = |_| Input { keys: Keys::RIGHT, ..REST };
    let pen = |k: u32| round(1, k as f32 * 0.12);
    for by in [&pad as &dyn Fn(u32) -> Input, &cross, &pen] {
        let mut d = Desk::paused();
        (0..60).for_each(|k| d.go(by(k), 1));
        assert!(d.toy.wound.is_some());
        let y = |i: Input| Input { keys: Keys(i.keys.0 | Keys::Y.0), ..i };
        d.go(y(by(60)), 1);
        let place = d.toy.place;
        assert_eq!(d.seeks(), [place as u32]);
        (61..140).for_each(|k| d.go(by(k), 1));
        assert!(d.toy.taken && (d.toy.place - place).abs() < 1.0);
        d.go(REST, 90);
        // the hand comes back to it
        for k in 0..90 {
            let was = d.toy.place;
            d.go(by(k), 1);
            assert!(d.toy.brought == 1.0 || d.toy.place == was || matches!(d.toy.grip, Some(Grip::Wind { .. })));
        }
        assert!(!d.toy.taken && d.toy.brought == 1.0 && (d.toy.place - place).abs() > 1.0);
    }
}
/// Who has wound with the pen has let go of the cassette: it sleeps again, and X shows the other side with the pencil in it.
#[test]
fn a_hand_that_winds_does_not_hold_the_shell() {
    let mut d = Desk::paused();
    (0..60).for_each(|k| d.go(round(1, k as f32 * 0.12), 1));
    d.go(REST, 200);
    assert!(d.toy.turn.rest() && d.toy.turn.home() && !d.moved);
    // nor does one that rests on it when B takes the tape back
    let on = |keys| Input { keys, ..finger(0.0, -1.0) };
    d.go(on(Keys::RIGHT), 60);
    d.go(on(Keys(Keys::RIGHT.0 | Keys::B.0)), 1);
    d.go(on(Keys(0)), 5);
    d.go(REST, 200);
    assert!(d.toy.away.is_none() && d.toy.turn.rest() && !d.moved);
    d.go(Input { keys: Keys::X, ..REST }, 2);
    d.go(REST, 120);
    assert!(d.toy.over && d.toy.turn.home() && d.toy.brought == 1.0);
}
/// Turned in the hand it has no pencil: the pad lays it down first. A cross that is still held after B winds nothing.
#[test]
fn a_turned_cassette_lies_down_before_it_is_wound() {
    let mut d = Desk::paused();
    for k in 0..30 {
        d.go(Input { touch: Some((10.0 + k as f32 * 7.0, 12.0)), ..REST }, 1);
    }
    d.go(REST, 90);
    assert!(!d.toy.turn.home() && d.toy.brought < 1.0);
    let right = Input { keys: Keys::RIGHT, ..REST };
    let place = d.toy.place;
    d.go(right, 3);
    assert_eq!(d.toy.place, place);
    d.go(right, 180);
    assert!(d.toy.turn.home() && d.toy.brought == 1.0 && d.toy.place != place);
    d.go(Input { keys: Keys(Keys::RIGHT.0 | Keys::B.0), ..REST }, 1);
    d.go(right, 120);
    assert!((d.toy.place - place).abs() < 5.0 && d.toy.away.is_none(), "{} {place}", d.toy.place);
}
/// Swung about, a cassette that stands loses tape. The pencil takes it in before the song goes along, a deck that plays takes it in
/// by itself, and none of it is left when the cassette lies in the drawer.
#[test]
fn rough_hands_pull_tape_out_and_it_goes_in_again() {
    let shaken = |d: &mut Desk| {
        for k in 0..240 {
            let x = 160.0 + 120.0 * libm::sinf(k as f32 * 0.35);
            d.go(Input { touch: Some((x, 14.0)), ..REST }, 1);
        }
        d.go(REST, 60);
    };
    let mut d = Desk::new();
    shaken(&mut d);
    assert_eq!(d.toy.spilled, 0.0, "a deck holds it");
    let mut d = Desk::paused();
    shaken(&mut d);
    let (out, place) = (d.toy.spilled, d.toy.place);
    assert!(out > 1.0 && out <= SPILLS && d.toy.spill.far > 0.3, "{out}");
    lay_down(&mut d);
    (0..20).for_each(|k| d.go(round(1, k as f32 * 0.12), 1));
    assert!(d.toy.spilled < out && d.toy.place == place);
    (20..400).for_each(|k| d.go(round(1, k as f32 * 0.12), 1));
    assert!(d.toy.spilled == 0.0 && d.toy.place != place);
    d.go(REST, 90);
    for how in [Keys::A, Keys::B] {
        shaken(&mut d);
        assert!(d.toy.spilled > 1.0);
        d.go(Input { keys: how, ..REST }, 1);
        d.go(REST, if how == Keys::A { 240 } else { 60 });
        assert!(d.toy.spilled == 0.0 && d.toy.spill == Spill::default());
        if how == Keys::A {
            d.go(Input { keys: Keys::A, ..REST }, 1);
            d.go(REST, 5);
        } else {
            assert!(d.toy.back());
        }
    }
}
/// Some songs do not say how long they are.
#[test]
fn a_song_of_unknown_length_turns_the_reels() {
    let mut d = Desk::new();
    d.demo.songs.iter_mut().for_each(|s| s.ms = 0);
    d.demo.ms = 5_000;
    d.go(REST, 60);
    let (place, reels) = (d.toy.place, d.toy.pose.body.reels[1].angle);
    d.go(REST, 60);
    assert!(d.toy.place > place + 900.0 && d.toy.pose.body.reels[1].angle != reels, "{place} {}", d.toy.place);
    assert!(d.toy.rest() <= 16);
}
#[test]
fn a_tape_without_a_song_winds_and_tells_nobody() {
    let mut d = Desk::fresh();
    d.demo.state = Playing::Nothing;
    d.go(REST, 60);
    d.out.clear();
    let from = d.toy.place;
    for k in 0..=120 {
        d.go(round(1, k as f32 / 60.0 * TAU), 1);
    }
    d.go(REST, 120);
    assert!(d.toy.place > from + 2000.0 && d.toy.pose.card.is_none() && d.seeks().is_empty());
}
/// Whatever side of it is up, and wherever one looks from: there is plastic, and not what lies behind it.
#[test]
fn it_has_no_hole_from_any_side() {
    let mut s = Screens::new();
    let d = Desk::paused();
    let w = Writing::new(&d.demo, &s.letters, &d.toy.tape);
    let loud = Rgba::hex(0xFF00FF);
    let places =
        [(-4.7, 2.2), (4.7, 2.2), (-4.7, -1.5), (4.7, -1.5), (0.0, 2.4), (-3.2, 1.6), (3.2, 1.6), (-1.0, -1.1)];
    for (over, k) in (0..48).map(|k| (k % 2 == 1, k / 2)) {
        let turned = Mat::turn_y(k as f32 * TAU / 24.0) * Mat::turn_x((k % 5) as f32 * 0.35 - 0.7);
        let eye = body::lower(&Hold { at: [0.0, 0.0, -34.0], ..LOWER }).round(&turned);
        let mut l = List::default();
        l.clear(loud);
        l.camera(eye.cam);
        let mut b = Body::still(&d.toy.tape, d.toy.place);
        (b.pencil, b.over) = (None, over);
        b.draw(&eye, &Mat::ONE, [&w, &w], &mut l, &mut s.letters);
        let img = s.chip.draw(&l, 320, 240, 0.0);
        for (x, y) in places {
            for z in [0.3, -0.3] {
                let (x, y, _) = eye.spot(&eye.cam.view, [x, y, z]);
                let at = (y as usize * 320 + x as usize) * 3;
                assert_ne!(img.rgb[at..at + 3], [255, 0, 255], "{k} {over}: {x} {y}");
            }
        }
    }
}
/// The clumsy hand: turned from the shell, from the mat and by X, in the middle of everything, and always within what a picture may
/// cost.
#[test]
fn turned_by_a_clumsy_hand() {
    let mut s = Screens::new();
    let mut d = Desk::paused();
    let mut r = ft_base::Rng::new(5);
    for k in 0..120 {
        let (a, b) = ((r.range(0.0, 320.0), r.range(0.0, 208.0)), (r.range(0.0, 320.0), r.range(0.0, 208.0)));
        for j in 0..1 + r.below(12) {
            let t = j as f32 / 12.0;
            d.go(Input { touch: Some((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)), ..REST }, 1);
        }
        d.go(Input { keys: [Keys(0), Keys(0), Keys::X, Keys::Y][r.below(4) as usize], ..REST }, 1);
        d.go(REST, 3 + r.below(20));
        if k % 6 == 0 {
            for (_, load) in s.toy(&mut d) {
                assert!(load.triangles <= 3500 && load.orders <= 45, "{load:?}");
            }
        }
    }
    lay_down(&mut d);
    assert!(!d.moved && d.toy.away.is_none());
}

#[test]
fn both_reels_settle_against_every_low_edge_on_either_side() {
    for mut d in [Desk::paused(), turned_over()] {
        for [x, y] in [[1., 0.], [0., 1.], [-1., 0.], [0., -1.]] {
            d.go(Input { ground: [x, y, 0.], ..REST }, 180);
            for l in d.toy.loose {
                assert_eq!(l.at, (x * d.toy.side() * PLAY, y * PLAY));
            }
            assert!(!d.moved);
        }
    }
}

#[test]
fn a_vertical_shake_rattles_and_spills_but_a_step_does_not() {
    for plays in [false, true] {
        let mut d = if plays { Desk::new() } else { Desk::paused() };
        d.go(Input { shake: 0.1, ..REST }, 30);
        assert_eq!(d.toy.spilled, 0.);
        d.out.clear();
        for _ in 0..5 {
            d.go(Input { shake: 0.9, ..REST }, 6);
            d.go(REST, 9);
        }
        assert!(d.out.iter().any(|o| matches!(o,Intent::Sound(n,..) if snd::RATTLES.contains(n))));
        assert_eq!(d.toy.spilled > 0.5, !plays);
        d.go(REST, 180);
        assert_eq!(d.moved, plays);
        assert!(d.seeks().is_empty());
    }
}

#[test]
fn pulling_the_open_edge_draws_slack_without_turning_or_seeking() {
    let mut d = Desk::paused();
    d.go(finger(0., -2.9), 4);
    d.go(finger(0., -3.), 6);
    assert_eq!(d.toy.spilled, 0.);
    for k in 1..=20 {
        d.go(finger(0., -3. - k as f32 * 0.04), 1);
    }
    d.go(REST, 120);
    assert!(d.toy.turn.home() && d.toy.spilled > 1. && !d.moved);
    let slack = d.toy.spilled;
    d.go(finger(1.8, -3.1), 4);
    assert!(!matches!(d.toy.grip, Some(Grip::Wind { .. })));
    d.go(REST, 20);
    assert_eq!(d.toy.spilled, slack);
    assert!(d.seeks().is_empty());
}

#[test]
fn a_stroke_across_the_axis_cannot_throw_the_hub() {
    let mut d = Desk::paused();
    for x in [-30., -20., -10., 10., 20., 30.] {
        d.go(Input { touch: Some((222. + x, 97.)), ..REST }, 3);
    }
    d.go(REST, 30);
    assert!(d.seeks().is_empty(), "{:?}", d.seeks());
}

#[test]
fn print_beside_a_hub_cannot_move_the_pencil() {
    let mut d = Desk::paused();
    for x in [59., 60., 61.] {
        d.go(Input { touch: Some((x, 97.)), ..REST }, 4);
        d.go(REST, 15);
        assert_eq!(d.toy.reel, 1);
    }
}

#[test]
fn neither_face_keeps_the_hubs_moving_or_chattering() {
    let mut d = Desk::paused();
    for z in [1., -1.] {
        let face = Input { ground: [0., 0., z], ..REST };
        d.go(Input { shake: 1., ..face }, 3);
        d.go(face, 180);
        d.out.clear();
        for _ in 0..120 {
            d.go(face, 1);
            assert!(!d.moved);
        }
        assert!(d.out.is_empty());
    }
}

#[test]
fn every_hub_still_answers_above_the_longest_loop() {
    let mut d = Desk::paused();
    for k in 0..=10 {
        d.toy.spilled = SPILLS * k as f32 / 10.;
        d.go(REST, 90);
        let h = d.toy.lower();
        let e = body::lower(&h);
        let project = |x, y, z| e.spot(&e.cam.view, [x, y, z]);
        assert!(project(0., -body::HALF.1 - d.toy.spill.far, 0.).1 < bar::AT.y);
        for (j, (x, y)) in HUBS.into_iter().enumerate() {
            let (px, py, _) = project(x, y, body::FACE);
            d.go(Input { touch: Some((px, py)), ..REST }, 3);
            assert_eq!(d.toy.reel, j);
            d.go(REST, 24);
        }
    }
    assert!(d.seeks().is_empty());
}
