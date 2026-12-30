// SPDX-License-Identifier: MIT
//! A book that can be read at a different speed from the music.
use crate::{
    art::{self, encore_snd},
    model::{Credits, Record},
    scene::Moment,
    Fresh, Input, Intent, Keys, View,
};
use alloc::vec::Vec;
use ft_draw::{Rect, Rgba};

mod counter;
mod sleeve;
mod street;

const LAST: u32 = 90_901;
const ENTER: u32 = 1_340;
const CLOSE: u32 = 1_670;
const EXIT: u32 = 1_250;
const TURNS: [u32; 14] =
    [0, 11_024, 20_062, 28_604, 33_342, 38_081, 42_239, 46_397, 50_459, 54_521, 58_668, 62_815, 67_575, 72_335];

fn ease(t: f32, a: f32, b: f32) -> f32 {
    let p = ((t - a) / (b - a)).clamp(0., 1.);
    p * p * (3. - 2. * p)
}

#[derive(Clone, Copy, Default)]
struct Pose {
    open: f32,
    catch: f32,
    night: f32,
    slide: f32,
    dark: f32,
}

#[derive(Clone, Copy)]
struct Touch {
    from: (f32, f32),
    last: (f32, f32),
    ms: u32,
}

#[derive(Default)]
pub(super) struct Room {
    platter_ms: u32,
    wait: u32,
    entered: u32,
    ending: u32,
    leaving: Option<(u32, Pose)>,
    keys: Keys,
    touch: Option<Touch>,
    manual: Option<usize>,
    page: usize,
    turn: u32,
    yaw: f32,
    aim: f32,
    locked: bool,
    loaded: bool,
    started: bool,
    // Avoid replaying a sound or turning the lid twice after a lost frame.
    latch: bool,
}

impl Room {
    fn motor(&self, c: Credits) -> bool {
        c.playing.is_some()
            && !c.opening
            && !c.paused
            && !c.finished
            && self.leaving.is_none_or(|(elapsed, _)| elapsed < 430)
    }

    // 33 1/3 rpm is exactly 1,800 ms per revolution. Accumulate only
    // running time, so dragging, skipping or replaying never snaps the label.
    fn spin(&mut self, c: Credits, dt: u32, still: bool) {
        if !still && self.motor(c) {
            self.platter_ms = (self.platter_ms + dt % 1800) % 1800;
        }
    }

    fn platter_angle(&self) -> f32 {
        self.platter_ms as f32 * (core::f32::consts::TAU / 1800.)
    }

    /// Ignore subpixel changes from a hand holding the console still.
    /// Use the last requested angle as the reference so a slow pan adds up.
    fn pan(&mut self, axis: f32, dt: f32) {
        const LIMIT: f32 = 0.14;
        const STILL: f32 = 0.0012;
        let target = axis.clamp(-1., 1.) * LIMIT;
        if target.abs() < STILL * 0.5 {
            self.aim = 0.;
        } else if target.abs() == LIMIT || (target - self.aim).abs() >= STILL {
            self.aim = target;
        }
        self.yaw += (self.aim - self.yaw) * (dt * 10.).min(1.);
        if (self.aim - self.yaw).abs() < 0.0003 {
            self.yaw = self.aim;
        }
    }

    fn pose(&self, ms: u32) -> Pose {
        let a = self.entered as f32;
        let b = self.ending as f32;
        let c = ms as f32;
        let mut p = Pose {
            open: ease(a, 395., 1195.) * (1. - ease(b, 120., 1000.)),
            catch: 0.69 * ease(a, 225., 420.) + 0.26 * ease(a, 530., 1200.)
                - 0.31 * ease(b, 110., 730.)
                - 0.64 * ease(b, 930., 1105.),
            night: 1. - ease(a, 90., 850.) + 0.19 * ease(c, 78000., 89000.) + 0.81 * ease(b, 10., 1130.),
            slide: 1. - ease(a, 70., 720.),
            dark: (1. - ease(a, 0., 430.)) * 0.93 + 0.19 * ease(b, 780., 1530.),
        };
        if let Some((elapsed, original)) = self.leaving {
            let t = elapsed as f32;
            p.open = original.open * (1. - ease(t, 120., 1000.));
            p.catch = original.catch * (1. - ease(t, 110., 1105.));
            p.night = original.night + (1. - original.night) * ease(t, 0., 970.);
            p.slide = original.slide + (1. - original.slide) * ease(t, 120., 810.);
            p.dark = original.dark + (1. - original.dark) * ease(t, 650., EXIT as f32);
        }
        p
    }
    fn input(&mut self, i: &Input, k: Keys, c: Credits, out: &mut Vec<Intent>) {
        let mut back = k.has(Keys::B);
        let mut toggle = k.has(Keys::A);
        let mut restart = k.has(Keys::Y);
        let mut follow = k.has(Keys::X);
        let mut forward = k.has(Keys::RIGHT);
        let mut previous = k.has(Keys::LEFT);
        let mut seek = None;
        match (&mut self.touch, i.touch) {
            (None, Some(p)) => self.touch = Some(Touch { from: p, last: p, ms: c.ms }),
            (Some(d), Some(p)) => d.last = p,
            (Some(d), None) => {
                let ((x, y), (a, b)) = (d.from, d.last);
                if y >= 205. && b >= 205. {
                    if x < 102. {
                        back = true;
                    } else if x < 205. {
                        toggle = true;
                    } else {
                        restart = true;
                    }
                } else if x >= sleeve::DECK_LEFT {
                    if (y - b).abs() > 6. {
                        seek = Some(scrub(*d));
                    } else if (a - x).abs() < 12. {
                        toggle = true;
                    }
                } else if y < 45. {
                    follow = true;
                } else if (b - y).abs() < 45. {
                    previous = a - x > 12. || (a - x).abs() <= 12. && x < 96.;
                    forward = !previous;
                }
                self.touch = None;
            }
            _ => {}
        }
        if back {
            let pose = self.pose(c.ms);
            self.leaving = Some((0, pose));
            if !c.finished && !c.opening {
                out.push(Intent::Record(Record::Fade));
            }
            if pose.open > 0.06 && !self.locked {
                out.push(Intent::Sound(encore_snd::LOCK, 1., 0., 1.));
            }
            return;
        }
        if forward || previous {
            let by = if previous { TURNS.len() - 1 } else { 1 };
            self.manual = Some((self.page + by) % TURNS.len());
        } else if follow {
            self.manual = None;
        }
        if c.opening {
            return;
        }
        if (toggle || restart) && c.finished {
            out.push(Intent::Record(Record::Replay));
        } else if toggle {
            out.push(Intent::Record(Record::Toggle));
        } else if restart {
            self.manual = None;
            out.push(Intent::Record(Record::Seek(0)));
        } else if let Some(ms) = seek.filter(|_| !c.finished) {
            out.push(Intent::Record(Record::Seek(ms)));
        }
    }
}

fn scrub(d: Touch) -> u32 {
    (d.ms as f32 + (d.from.1 - d.last.1) * (LAST as f32 / 155.)).clamp(0., (LAST - 1) as f32) as u32
}

impl View {
    pub(super) fn room(&mut self, w: &Moment, i: &Input, out: &mut Vec<Intent>) -> Fresh {
        let c = w.model.credits();
        let dt = i.dt.min(100);
        let r = self.credits.get_or_insert_with(|| Room { keys: i.keys, ..Room::default() });
        let k = i.keys.without(r.keys);
        r.keys = i.keys;
        self.rest = 0;
        if !w.model.ready(art::ENCORE) {
            r.wait = r.wait.saturating_add(i.dt.min(250));
            // Broken or missing RomFS art cannot trap the listener in the transition.
            if k.has(Keys::B) || r.wait >= 8_000 {
                out.push(Intent::Record(Record::Leave));
            }
            return Fresh::default();
        }
        if k.has(Keys::START) {
            self.screens.dark = true;
        }
        // Wait until the shell has actually cued the next record. Resetting on
        // the button frame would latch it again using the old Finished state.
        if c.opening && r.locked && r.leaving.is_none() {
            // Keep the current view when the lid opens again.
            *r = Room { keys: i.keys, aim: r.aim, yaw: r.yaw, platter_ms: r.platter_ms, ..Room::default() };
        }
        if !r.loaded {
            r.loaded = true;
            r.keys = i.keys;
        } else if r.leaving.is_none() {
            r.input(i, k, c, out);
        }
        if let Some((elapsed, _)) = &mut r.leaving {
            *elapsed += dt;
            if *elapsed >= EXIT {
                out.push(Intent::Record(Record::Leave));
                return Fresh::default();
            }
        } else if c.finished {
            if !r.locked {
                out.push(Intent::Sound(encore_snd::LOCK, 1., 0., 1.));
                r.locked = true;
            }
            r.ending = (r.ending + dt).min(CLOSE);
        } else if c.opening {
            r.entered = (r.entered + dt).min(ENTER);
            if r.entered >= 135 && !r.latch {
                r.latch = true;
                out.push(Intent::Sound(encore_snd::RELEASE, 1., 0., 1.));
            }
            if r.entered == ENTER && !r.started {
                r.started = true;
                out.push(Intent::Record(Record::Begin));
            }
        } else {
            r.entered = ENTER;
        }
        r.spin(c, dt, w.still());
        let dragging =
            r.touch.filter(|d| d.from.0 >= sleeve::DECK_LEFT && d.from.1 < 205. && (d.from.1 - d.last.1).abs() > 6.);
        let ms = dragging.map_or(c.ms, scrub).min(LAST);
        let sheet = r.manual.unwrap_or_else(|| TURNS.partition_point(|t| *t <= ms).saturating_sub(1));
        if sheet != r.page {
            r.page = sheet;
            r.turn = if w.still() { 0 } else { 220 };
        }
        r.turn = r.turn.saturating_sub(dt);
        r.pan(if w.still() { 0. } else { i.pad.0 + i.stick.0 + w.tilt.0 * 0.25 }, w.dt);
        let pose = r.pose(c.ms);
        self.letters.begin();
        counter::draw(&mut self.top, pose, c.ms, r.yaw, w.still());
        sleeve::draw(&mut self.bottom, &mut self.letters, w, r, pose, ms, w.model.words());
        if pose.dark > 0. {
            let dim = Rgba::BLACK.fade(pose.dark);
            for l in [&mut self.top, &mut self.bottom] {
                l.rect(Rect::new(0., 0., 400., 240.), dim, 0.);
            }
        }
        let settled = if c.finished { r.ending == CLOSE } else { c.paused && !c.opening };
        if settled && r.leaving.is_none() && r.turn == 0 && r.aim == r.yaw && r.touch.is_none() {
            self.rest = 500;
        }
        Fresh { top: true, bottom: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        demo::Demo,
        words::{self, Words},
        Setting,
    };
    use ft_draw::Group;
    use ft_soft::Chip;
    use std::{env, fs, path::Path};

    fn view_and_demo() -> (View, Demo) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        let fonts = ["small", "body", "bold", "title", "pen"]
            .iter()
            .map(|s| fs::read(root.join(format!("{s}.ftf"))).unwrap())
            .collect();
        let mut d = Demo::new();
        d.settings[Setting::Opening as usize] = 0;
        d.settings[Setting::Language as usize] = 1;
        d.credits.playing = Some(2);
        (View::new(fonts).unwrap(), d)
    }
    fn moment(d: &Demo) -> Moment<'_> {
        Moment { model: d, dt: 0.016, time: 0., tilt: (0., 0.), depth: 1. }
    }

    #[test]
    fn a_held_scene_stops_but_a_slow_pan_still_reaches_both_ends() {
        let mut room = Room::default();
        for step in 0..600 {
            room.pan(if step % 2 == 0 { 0.007 } else { -0.007 }, 0.016);
            assert_eq!(room.yaw, 0.);
        }
        for direction in [-1., 1.] {
            for step in 0..=1000 {
                let was = room.yaw;
                room.pan(direction * step as f32 / 1000., 0.016);
                assert!(room.yaw.abs() >= was.abs() && room.yaw.abs() <= 0.14);
            }
            for _ in 0..90 {
                room.pan(direction * 0.997, 0.016);
            }
            assert_eq!(room.yaw, direction * 0.14);
            for _ in 0..90 {
                room.pan(0., 0.016);
            }
            assert_eq!(room.yaw, 0.);
        }
    }

    #[test]
    fn replay_keeps_the_camera_and_never_stalls_the_lid() {
        let (mut v, mut d) = view_and_demo();
        let mut out = Vec::new();
        let tick = Input { pad: (1., 0.), dt: 100, ..Input::default() };
        d.credits.paused = true;
        for _ in 0..60 {
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(v.rest, 500);
        assert_eq!(v.credits.as_ref().unwrap().yaw, 0.14);
        // The completion event can arrive on the same tick as pause.
        d.credits.finished = true;
        d.credits.ms = LAST;
        for _ in 0..20 {
            v.room(&moment(&d), &tick, &mut out);
            let room = v.credits.as_ref().unwrap();
            if room.ending < CLOSE {
                assert_eq!(v.rest, 0);
            }
        }
        assert_eq!(v.rest, 500);
        d.credits.finished = false;
        d.credits.paused = false;
        d.credits.opening = true;
        d.credits.ms = 0;
        v.room(&moment(&d), &tick, &mut out);
        let room = v.credits.as_ref().unwrap();
        assert_eq!((room.aim, room.yaw), (0.14, 0.14));
        assert_eq!(room.ending, 0);
        assert_eq!(v.rest, 0);
    }

    #[test]
    fn loading_acts_and_a_missing_group_never_block_the_way_out() {
        let (mut v, mut d) = view_and_demo();
        let mut out = Vec::new();
        d.credits.opening = true;
        let mut tick = Input { dt: 100, ..Input::default() };
        for _ in 0..17 {
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(out.iter().filter(|i| matches!(i, Intent::Record(Record::Begin))).count(), 1);
        assert_eq!(out.iter().filter(|i| matches!(i, Intent::Sound(art::encore_snd::RELEASE, ..))).count(), 1);
        d.credits.opening = false;
        d.credits.ms = 25_000;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(v.credits.as_ref().unwrap().page, 2);
        tick.keys = Keys::RIGHT;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(v.credits.as_ref().unwrap().page, 3);
        d.credits.ms = 71_500;
        tick.keys = Keys::A;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(v.credits.as_ref().unwrap().page, 3);
        assert!(out.contains(&Intent::Record(Record::Toggle)));
        tick.keys = Keys::X;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(v.credits.as_ref().unwrap().page, 12);
        tick.keys = Keys::default();
        for at in [Some((225., 123.)), Some((221., 160.)), None] {
            tick.touch = at;
            v.room(&moment(&d), &tick, &mut out);
        }
        assert!(out.iter().any(|a| matches!(a, Intent::Record(Record::Seek(49000..=50000)))));
        d.credits.finished = true;
        d.credits.ms = LAST;
        for _ in 0..21 {
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(out.iter().filter(|i| matches!(i, Intent::Sound(art::encore_snd::LOCK, ..))).count(), 1);
        assert!(!out.contains(&Intent::Record(Record::Leave)));
        tick.keys = Keys::A;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(out.last(), Some(&Intent::Record(Record::Replay)));
        d.credits.finished = false;
        d.credits.opening = true;
        d.credits.ms = 0;
        for _ in 0..17 {
            v.room(&moment(&d), &tick, &mut out);
        }
        let room = v.credits.as_ref().unwrap();
        assert!(!room.locked && room.ending == 0 && room.started);
        assert_eq!(room.page, 0);
        assert_eq!(out.iter().filter(|i| matches!(i, Intent::Record(Record::Begin))).count(), 2);
        assert_eq!(out.iter().filter(|i| matches!(i, Intent::Sound(art::encore_snd::LOCK, ..))).count(), 1);
        d.credits.opening = false;
        d.credits.finished = true;
        d.credits.ms = LAST;
        for _ in 0..21 {
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(out.iter().filter(|i| matches!(i, Intent::Sound(art::encore_snd::LOCK, ..))).count(), 2);
        tick.keys = Keys::B;
        for _ in 0..13 {
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(out.last(), Some(&Intent::Record(Record::Leave)));
        out.clear();
        v.credits = None;
        d.groups = Some(vec![]);
        for _ in 0..80 {
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(out.last(), Some(&Intent::Record(Record::Leave)));
    }

    #[test]
    fn stereo_room_and_all_pages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let (mut v, mut d) = view_and_demo();
        let mut chip = Chip::new();
        chip.load(art::ENCORE, &Group::parse(fs::read(root.join("encore.ftg")).unwrap()).unwrap());
        let mut room = Room { entered: ENTER, ..Default::default() };
        let gallery = env::var_os("FT_ROOM_SHOTS");
        let words_dir = env::var_os("FT_ROOM_WORDS");
        if let Some(s) = &gallery {
            fs::create_dir_all(s).unwrap();
        }
        for (id, lang) in ft_text::tongue::ALL.iter().enumerate() {
            // Loading a whole gallery must not pre-fill the player's shared language cache.
            let labels = if id > 1 {
                let Some(path) = &words_dir else { break };
                let bytes = fs::read(Path::new(path).join(format!("{}.ftw", lang.code))).unwrap();
                Words::load(lang, &bytes).unwrap()
            } else {
                words::words(id as i32 + 1)
            };
            d.settings[Setting::Language as usize] = id as i32 + 1;
            for large in [false, true] {
                d.settings[Setting::Letters as usize] = i32::from(large);
                for (n, &ms) in TURNS.iter().enumerate() {
                    room.page = n;
                    d.credits.ms = ms;
                    d.credits.finished = n == TURNS.len() - 1;
                    room.ending = if d.credits.finished { CLOSE } else { 0 };
                    let pos = if d.credits.finished { LAST } else { ms };
                    let pose = room.pose(pos);
                    v.letters.begin();
                    sleeve::draw(&mut v.bottom, &mut v.letters, &moment(&d), &room, pose, pos, labels);
                    for up in v.uploads() {
                        chip.upload(&up);
                    }
                    if let Some(dir) = &gallery {
                        if matches!(lang.code, "ko" | "en" | "ar" | "ja" | "de" | "zh-Hant") && (!large || n == 13) {
                            let path = Path::new(dir).join(format!("{}-{}-{n}.png", lang.code, large as u8));
                            chip.draw(&v.bottom, 320, 240, 0.).save_png(&path).unwrap();
                        }
                    }
                }
            }
        }
        for (name, ms, entry, end, angle) in [
            ("latch", 0, 315, 0, 0.),
            ("open", 16000, ENTER, 0, 0.),
            ("angle", 40000, ENTER, 0, -0.14),
            ("right", 40000, ENTER, 0, 0.14),
            ("night", LAST, ENTER, CLOSE, 0.),
        ] {
            room.entered = entry;
            room.ending = end;
            counter::draw(&mut v.top, room.pose(ms), ms, angle, false);
            assert!(chip.missing(&v.top).is_empty());
            let budget = chip.count(&v.top);
            println!("{name}: {} triangles / {} orders", budget.triangles, budget.orders);
            let a = chip.draw(&v.top, 400, 240, -1.);
            let b = chip.draw(&v.top, 400, 240, 1.);
            assert!(a.rgb.iter().zip(&b.rgb).filter(|(u, v)| u != v).count() > 4000);
            if name == "open" {
                for eye in [&a, &b] {
                    let light = |x: usize, y: usize, w: usize, h: usize| {
                        let mut sum = 0usize;
                        for row in eye.rgb.chunks_exact(400 * 3).skip(y).take(h) {
                            for p in row.chunks_exact(3).skip(x).take(w) {
                                sum += 54 * p[0] as usize + 183 * p[1] as usize + 19 * p[2] as usize;
                            }
                        }
                        sum / (256 * w * h)
                    };
                    let edge = light(0, 202, 31, 36);
                    let pool = light(145, 213, 117, 26);
                    let keys = light(298, 167, 73, 36);
                    assert!((25..=44).contains(&edge) && (106..=139).contains(&pool));
                    assert!(pool > 3 * edge && (46..=72).contains(&keys), "{pool} {edge} {keys}");
                }
            }
            if let Some(s) = &gallery {
                let path = Path::new(s);
                chip.draw(&v.top, 400, 240, 0.).save_png(&path.join(format!("{name}.png"))).unwrap();
                a.save_png(&path.join(format!("{name}-l.png"))).unwrap();
                b.save_png(&path.join(format!("{name}-r.png"))).unwrap();
            }
        }
    }
    #[test]
    fn the_insert_cannot_cover_the_plinth_and_all_four_corners_show_wood() {
        let (mut v, d) = view_and_demo();
        let mut chip = Chip::new();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        chip.load(art::ENCORE, &Group::parse(fs::read(root.join("encore.ftg")).unwrap()).unwrap());
        let mut render = |slide: f32, platter_ms: u32| {
            let r = Room { entered: ENTER, platter_ms, ..Room::default() };
            let pose = Pose { slide, ..r.pose(0) };
            v.letters.begin();
            sleeve::draw(&mut v.bottom, &mut v.letters, &moment(&d), &r, pose, 0, words::words(1));
            for up in v.uploads() {
                chip.upload(&up);
            }
            assert!(chip.missing(&v.bottom).is_empty());
            chip.draw(&v.bottom, 320, 240, 0.).rgb
        };
        let still = render(0., 0);
        // Dark opaque corner texels used to stick out above the round case.
        // The two lower corners may be in shadow, but still show the wood.
        for (x, y) in [(193, 11), (316, 11), (193, 198), (316, 198)] {
            let at = (y * 320 + x) * 3;
            assert!(still[at] > 68 && still[at] > 2 * still[at + 2]);
        }
        for slide in [1., 0.67, 0.34, 0.025] {
            let frame = render(slide, 0);
            for y in 0..205 {
                let strip = (y * 320 + 193) * 3..(y + 1) * 320 * 3;
                assert_eq!(still[strip.clone()], frame[strip]);
            }
        }
        let mut changed = 0;
        let turned = render(0., 450);
        for (i, (a, b)) in still.chunks_exact(3).zip(turned.chunks_exact(3)).enumerate() {
            if a != b {
                let dx = (i % 320) as f32 + 0.5 - 252.;
                let dy = (i / 320) as f32 + 0.5 - 93.;
                // The metal spindle, tonearm base, card and speed dial stay fixed.
                assert!((1.0..52.0 * 52.0).contains(&(dx * dx + dy * dy)));
                changed += 1;
            }
        }
        assert!(changed > 450);
        assert_eq!(still, render(0., 1800));
    }

    #[test]
    fn the_platter_runs_only_during_playback_and_keeps_its_phase_on_replay() {
        let (mut v, mut d) = view_and_demo();
        d.settings[Setting::Motion as usize] = 1;
        let mut tick = Input { dt: 50, ..Input::default() };
        let mut out = Vec::new();
        d.credits.opening = true;
        for _ in 0..28 {
            v.room(&moment(&d), &tick, &mut out);
            assert_eq!(v.credits.as_ref().unwrap().platter_ms, 0);
        }
        d.credits.opening = false;
        for _ in 0..9 {
            d.credits.ms += 50;
            v.room(&moment(&d), &tick, &mut out);
        }
        let phase = v.credits.as_ref().unwrap().platter_angle();
        assert!((phase - core::f32::consts::FRAC_PI_2).abs() < 0.0001);
        d.credits.paused = true;
        for at in [Some((256., 156.)), Some((260., 86.)), None] {
            tick.touch = at;
            v.room(&moment(&d), &tick, &mut out);
        }
        assert!(out.iter().any(|event| matches!(event, Intent::Record(Record::Seek(_)))));
        d.credits.ms = 62_000;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(v.credits.as_ref().unwrap().platter_angle(), phase);
        d.credits.paused = false;
        d.settings[Setting::Motion as usize] = 0;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(v.credits.as_ref().unwrap().platter_angle(), phase);
        d.settings[Setting::Motion as usize] = 1;
        for _ in 0..36 {
            d.credits.ms += 50;
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(v.credits.as_ref().unwrap().platter_angle(), phase);
        d.credits.finished = true;
        d.credits.ms = LAST;
        for _ in 0..36 {
            v.room(&moment(&d), &tick, &mut out);
        }
        assert_eq!(v.credits.as_ref().unwrap().platter_angle(), phase);
        d.credits.finished = false;
        d.credits.opening = true;
        d.credits.ms = 0;
        v.room(&moment(&d), &tick, &mut out);
        assert_eq!(v.credits.as_ref().unwrap().platter_angle(), phase);
    }

    #[test]
    fn only_the_bus_insert_slides_even_when_back_interrupts_the_opening() {
        use ft_draw::{Cmd, List, Tex, Vtx};
        fn quad(list: &List, texture: Tex) -> &[Vtx] {
            let start = list.cmds.iter().find_map(|cmd| match *cmd {
                Cmd::Tris { tex, first, count: 6, .. } if tex == texture => Some(first as usize),
                _ => None,
            });
            let i = start.expect("the whole turntable is present");
            &list.verts[i..i + 6]
        }
        let (mut v, mut d) = view_and_demo();
        let mut out = Vec::new();
        let mut tick = Input { dt: 16, ..Input::default() };
        d.settings[Setting::Motion as usize] = 1;
        for back in [12, 34, 214] {
            v.credits = None;
            let mut previous = -200.;
            tick.keys = Keys::default();
            for n in 0..back + 77 {
                d.credits.opening = n < 84;
                d.credits.ms = (n as u32).saturating_sub(84) * 16;
                if n == back {
                    tick.keys = Keys::B;
                }
                assert!(v.room(&moment(&d), &tick, &mut out).bottom);
                let list = &v.bottom;
                let base = quad(list, art::encore::DECK);
                let foot = quad(list, art::encore::DECK_FOOT);
                assert_eq!((base[0].x, base[0].y, foot[5].x, foot[5].y), (193 * 16, 11 * 16, 317 * 16, 199 * 16));
                let record = quad(list, art::encore::VINYL);
                // Opposite corners must straddle the same pin at every angle.
                for (i, j) in [(0, 5), (1, 2)] {
                    assert!((record[i].x + record[j].x - 252 * 32).abs() <= 1);
                    assert!((record[i].y + record[j].y - 93 * 32).abs() <= 1);
                }
                let pose = v.credits.as_ref().unwrap().pose(d.credits.ms);
                let insert = 5. - libm::roundf(pose.slide * 194.);
                assert!(insert + 186. < 193.);
                assert!(if n < back { insert >= previous } else { insert <= previous });
                previous = insert;
                if n == 82 && back > 100 {
                    assert_eq!(insert, 5.);
                }
                if let Some(street) = list.cmds.iter().find_map(|c| match c {
                    Cmd::Clip(Some(area)) if area.h == 50. => Some(area),
                    _ => None,
                }) {
                    assert!(street.x + street.w <= 177.);
                }
            }
            assert_eq!(previous, -189.);
        }
    }

    #[test]
    fn lid_and_catch_are_at_rest_at_both_ends() {
        let mut r = Room::default();
        let start = r.pose(0);
        assert_eq!((start.open, start.catch, start.slide), (0., 0., 1.));
        r.entered = ENTER;
        assert_eq!(r.pose(0).open, 1.);
        r.ending = CLOSE;
        let end = r.pose(LAST);
        assert_eq!(end.open, 0.);
        assert!(end.catch.abs() < 0.001);
        assert_eq!(end.slide, 0.);
        assert!(end.night > 0.99);
    }
}
