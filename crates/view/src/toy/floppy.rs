// SPDX-License-Identifier: MIT
//! The 3.5-inch disk and its drive. Rules and movement: `crates/toys/src/floppy.rs`. Shapes and colours: art/floppy.
//! The drive stands behind the disk, on the upper screen all the time. The lower one shows the disk from straight above, and comes
//! round to the front of the drive while the disk goes in.
//! On its label stand the song that plays and how many disks it would take. While the disk is locked its label stays as it is.
use super::{
    room::{self, smooth, Hold, Ink, Spring, METAL, PAINT, PLASTIC},
    stage::{Easel, Note, Noted, Stage, Thing, Voice},
    turn::Solid,
    Toy,
};
use crate::{
    art::{floppy as art, floppy_snd as snd},
    model::{Model, Playing},
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::f32::consts::FRAC_PI_2;
use ft_draw::{mat::sin_cos, Font, Look, Mat, Rgba, Tex, Type};
use ft_toys::{
    body::Motion,
    floppy::{self as rules, Drive, INSIDE, PUSHED, STIFF},
    Event, Sound,
};

/// Measures in cm, as in art/floppy/make.py
const HALF: (f32, f32) = (4.5, 4.7);
const THICK: f32 = 0.33;
/// Middle of hub and film; the hole of the lock; the right edge of the shutter when it is shut
const AXIS: f32 = -0.15;
const LOCK: (f32, f32) = (4.0, -3.83);
const SHUT: f32 = 2.42;
/// The plane of the drive's front, how far the drive stands back while the disk lies free, and how high its slot is above the disk
/// that lies on the mat
const FRONT: f32 = 0.55;
const AWAY: f32 = 5.25;
const HIGH: f32 = 1.70 - THICK / 2.0;
const SLOT: f32 = 0.58;
/// The disk is carried in above the spindle and drops on it.
const DROP: f32 = 0.17;
const DEEP: f32 = 14.6;
const KNOB: (f32, f32) = (3.45, -1.0);
const LAMP: (f32, f32) = (-3.55, -1.02);
/// How far the button stands out: with a disk inside, and without
const OUT: [f32; 2] = [0.34, 0.07];
const CM: f32 = 21.0;
const PEN: Rgba = Rgba::hex(0x1E3486);
const RED: Rgba = Rgba::hex(0xC22E2A);
/// Rolled sheet that lies flat before the eye: it must not mirror the bright ceiling
const SHEET: Look = Look { shine: 0.35, power: 14.0, mirror: 0.35, facing: 0.30, ..METAL };
/// The front stands upright, turned away from the light: the mat throws some on it
const FRONT_LOOK: Look = Look { shine: 0.30, mirror: 0.45, ..PAINT };
const GLOW: Look =
    Look { around: [1.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], shine: 0.0, room: Tex::NONE, ..PLASTIC };

/// The part of the way up from the mat on which the hand pulls the disk out of the drive when all of it is in there
const PULL: f32 = 0.45;

/// What a formatted disk takes, in bytes
const ROOM: u64 = 1_457_664;
/// The longest title that a locked disk keeps, in bytes
const LONG: usize = 240;

/// What is written on a disk: a song, and how many disks it would take (0: not known)
#[derive(Clone, Default, PartialEq)]
pub struct Label {
    title: String,
    disks: u16,
}
impl Label {
    fn of(m: &dyn Model) -> Label {
        let now = m.now();
        if now.state == Playing::Nothing {
            return Label::default();
        }
        let song = m.info(now.id);
        let bytes = song.kbps as u64 * song.ms.max(now.len_ms) as u64 / 8;
        Label { title: now.title.into(), disks: bytes.div_ceil(ROOM).min(999) as u16 }
    }
    fn number(&self) -> String {
        match self.disks {
            0 => String::new(),
            n => format!("1/{n}"),
        }
    }
}
/// The rules of the disk, and its label as long as it is locked
type Floppy = Noted<rules::Floppy, Option<Label>>;
impl Note for Option<Label> {
    fn put(&self, out: &mut Vec<u8>) {
        let Some(l) = self else { return };
        let end = (0..=l.title.len().min(LONG)).rev().find(|&i| l.title.is_char_boundary(i)).unwrap_or(0);
        out.extend(l.disks.to_le_bytes());
        out.extend(&l.title.as_bytes()[..end]);
    }
    fn read(b: &[u8]) -> Option<Label> {
        let (n, title) = b.split_first_chunk::<2>()?;
        Some(Label { title: core::str::from_utf8(title).ok()?.into(), disks: u16::from_le_bytes(*n) })
    }
}

/// The disk in the room
struct Place {
    y: f32,
    z: f32,
    flip: f32,
    /// So much of it is in the slot, in cm
    deep: f32,
    /// How much of what is done to it is still seen: nothing any more in the hand, where it is held as in its picture
    left: f32,
}

/// What only the eye sees
#[derive(Default)]
pub struct Disk {
    /// On the spindle; the button; the whole drive, pushed by the last bit of the way
    drop: Spring,
    knob: Spring,
    push: Spring,
    /// The label of the song that plays, and by which number, length and state it is known
    song: Label,
    of: Option<(u32, u32, bool)>,
    /// What is written on the disk, in lines
    label: Label,
    lines: Vec<String>,
    size: f32,
}
/// 0 the disk lies on the mat, 1 it is in the drive
fn inside(r: &Floppy) -> f32 {
    let t = ((r.view().disk_y + 4.4) / (INSIDE + 4.4)).clamp(0.0, 1.0) * r.view().deck;
    t * t * (3.0 - 2.0 * t)
}
/// So much of the disk is in the slot, in cm
fn deep(r: &Floppy) -> f32 {
    (r.view().disk_y + HALF.1 - FRONT - AWAY * (1.0 - r.view().deck)).max(0.0)
}
/// The title as it is written on the label
fn title(t: &Type, title: &str) -> (Vec<String>, f32) {
    let (lines, size) = room::lines(t, title, 132.0);
    (lines, size.min(1.2))
}
/// On the printed lines, 18.5 points apart
fn foot(two: bool, i: usize) -> f32 {
    if two {
        -15.0 - 18.5 * i as f32
    } else {
        -33.0
    }
}
/// Where its number begins: it ends at the edge of the label
fn right(t: &Type, number: &str) -> f32 {
    67.0 - t.width(Font::Pen, number) as f32 * 0.95
}
/// The writing on the disk that lies in the drawer
pub fn label(m: &dyn Model, t: &Type) -> room::Label {
    let label = Floppy::note(m.kept(super::FLOPPY)).unwrap_or_else(|| Label::of(m));
    let (lines, size) = title(t, &label.title);
    let two = lines.len() > 1;
    let mut lines: Vec<_> = lines.into_iter().enumerate().map(|(i, s)| (s, -66.0, foot(two, i), size, PEN)).collect();
    let number = label.number();
    let x = right(t, &number);
    lines.push((number, x, -91.0, 0.95, RED));
    room::Label { cm: CM, lines }
}
impl Disk {
    fn place(&self, r: &Floppy, there: f32) -> Place {
        let s = r.view();
        let pulled = self.pulled(r);
        let out = if pulled > 0.0 { smooth((1.0 - there) / pulled) } else { 1.0 };
        let left = (there / (1.0 - pulled)).min(1.0);
        let deep = deep(r) * (1.0 - out);
        let flip = s.flip * left;
        let turning = sin_cos(flip).0.abs() * (HALF.0 + 0.4);
        let y = s.disk_y + AWAY * s.deck - self::deep(r) + deep;
        let z = s.deck * (HIGH + 0.10) - DROP * self.drop.at * (1.0 - out) + turning;
        Place { y: y * left, z: z * left, flip, deep, left }
    }
    fn write(&mut self, r: &Floppy, e: &mut Easel, at: &Mat) {
        let label = r.note.as_ref().unwrap_or(&self.song);
        if *label != self.label || self.size == 0.0 {
            (self.lines, self.size) = self::title(e.t, &label.title);
            self.label = label.clone();
        }
        let mut ink =
            Ink { font: Font::Pen, color: PEN, size: self.size, cm: CM, face: THICK / 2.0 + 0.004, seed: 0.7 };
        for (i, s) in self.lines.iter().enumerate() {
            let foot = foot(self.lines.len() > 1, i);
            ink.write(e.l, e.t, &e.eye, &e.eye.before(at), s, -66.0, foot);
            ink.seed += 1.3;
        }
        ink = Ink { color: RED, size: 0.95, ..ink };
        let number = self.label.number();
        let x = right(e.t, &number);
        e.write(&ink, at, &number, x, -91.0);
    }
    fn draw_disk(&mut self, r: &Floppy, p: &Place, e: &mut Easel) {
        let s = r.view();
        let &Place { y, z, flip, left, .. } = p;
        let flat = Mat::moved(0.0, y, z);
        let narrow = sin_cos(flip + FRAC_PI_2).0.abs().max(0.12);
        let shade = flat * Mat::scale(narrow, 1.0, 1.0);
        e.shadow(&art::SHADE, (6.10, 6.30), &shade, Self::MAT + 0.002, z, 0.62 / (1.0 + 0.5 * z));
        let at = flat * Mat::turn_y(flip);
        // the tin is over the shell on both sides and comes first, so that little is painted twice
        e.look(SHEET);
        let stir = if s.drive == Drive::Idle { 0.12 * e.stir } else { 0.0 };
        let tin = Mat::moved(SHUT - s.shutter.x * left - stir + s.tin.p[0], s.tin.p[1], s.tin.p[2]);
        e.mesh(art::SHUTTER, art::ATLAS, &(at * tin));
        e.look(PLASTIC);
        e.mesh(art::SHELL, art::ATLAS, &at);
        let film = at * Mat::moved(s.sheet.p[0], AXIS + s.sheet.p[1], s.sheet.p[2]) * Mat::turn_z(s.film.a);
        e.mesh(art::FILM, art::ATLAS, &film);
        // pushed aside it lies on the back, not inside the shell
        let lifted = -0.10 * (s.slider * 6.0).min(1.0);
        e.mesh(art::SLIDER, art::ATLAS, &(at * Mat::moved(LOCK.0, LOCK.1 - 0.42 * s.slider, lifted)));
        e.look(SHEET);
        e.mesh(art::HUB, art::ATLAS, &film);
        self.write(r, e, &at);
    }
    /// On the mat, before the disk: that lies on it
    fn shade_drive(&self, e: &mut Easel) {
        let at = Mat::moved(0.0, FRONT + AWAY + self.push.at + DEEP / 2.0, 0.0);
        if let Some((l, eye, up, k)) = e.floor() {
            // it lies there itself: its own shade is not painted below it
            room::shadow_beside(
                l,
                eye,
                &art::SHADE_DRIVE,
                (6.68, 8.90),
                (4.7, 6.8),
                &at,
                Self::MAT + 0.002 + up,
                0.62 * k,
            );
        }
    }
    fn draw_drive(&self, r: &Floppy, p: &Place, e: &mut Easel) {
        let s = r.view();
        let y = FRONT + AWAY + self.push.at;
        let at = Mat::moved(0.0, y, HIGH);
        e.look(FRONT_LOOK);
        e.mesh(art::DRIVE, art::DRIVE_ATLAS, &at);
        // the flap is pushed up by the disk and rests on it
        let depth = p.deep - 0.23 - 40.0 * (1.0 - s.deck);
        let below = (SLOT / 2.0 - (p.z - HIGH) - THICK / 2.0).max(0.02);
        let most = libm::acosf((below / 0.56).min(1.0));
        let up = if depth > 0.0 { libm::atan2f(depth, below).min(most) } else { 0.0 };
        let hinge = Mat::moved(0.0, 0.30, SLOT / 2.0) * Mat::turn_x(up);
        e.mesh(art::FLAP, art::DRIVE_ATLAS, &(at * hinge));
        let stir = if s.drive == Drive::Idle { 0.0 } else { 0.10 * e.stir };
        e.mesh(art::KNOB, art::DRIVE_ATLAS, &(at * Mat::moved(KNOB.0, stir - self.knob.at, KNOB.1)));
        let lit = s.light && (s.head.wait > 0.06 || s.head.track % 2 == 0);
        if lit {
            e.look(GLOW);
        }
        let lamp = if lit { art::LAMP_ON } else { art::LAMP_OFF };
        e.mesh(lamp, art::DRIVE_ATLAS, &(at * Mat::moved(LAMP.0, 0.0, LAMP.1)));
    }
}

impl Thing for Disk {
    type Rules = Floppy;
    const NUMBER: u8 = super::FLOPPY;
    const GROUP: u16 = crate::art::FLOPPY;
    const CM: f32 = CM;
    // half points: the points of the painted face fall on those of the screen
    const SPOT: (f32, f32) = (160.5, 104.5);
    const FACE: f32 = THICK / 2.0;
    const MAT: f32 = -THICK / 2.0;
    const LONG: u64 = 250;

    fn upper(&self, r: &Floppy) -> Hold {
        let free = Hold { at: [0.2, -0.32, -35.5], turn: 0.17, tip: -0.62, side: 0.0, glass: 35.5, eyes: 1.9 };
        let read = Hold { at: [0.9, -5.7, -25.5], turn: 0.20, tip: -0.76, glass: 27.0, ..free };
        free.to(&read, inside(r))
    }
    fn lower(&self, r: &Floppy) -> Hold {
        let front = Hold { at: [0.0, -4.0, -24.6], turn: 0.0, tip: -1.02, side: 0.0, glass: 30.0, eyes: 0.0 };
        let t = r.view().deck;
        Hold::straight(CM, Self::SPOT, Self::FACE).to(&front, t * t * (3.0 - 2.0 * t))
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("몸통을 끌면 돌고, 바닥을 톡 하면 제자리", "Drag it to turn it. Tap the mat to put it straight"),
            w.tr("라벨을 톡 하면 드라이브에 들어간다", "Tap the label: into the drive"),
            w.tr("뒷면 귀퉁이를 밀면 라벨이 잠긴다", "Slide the tab on the back: the label is locked"),
        ]
        .into()
    }
    const PAD: bool = true;
    fn solid(&self, r: &Floppy) -> Option<Solid> {
        (r.view().drive == Drive::Idle).then_some(Solid { middle: [0.0; 3], half: [HALF.0, HALF.1, THICK / 2.0] })
    }
    fn only_tapped(&self, r: &Floppy, (x, y): (f32, f32)) -> bool {
        !r.view().part([x, y])
    }
    /// Straight towards the drive, on the mat
    fn pushes(&self, r: &Floppy, from: (f32, f32), to: (f32, f32)) -> Option<bool> {
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let straight = r.view().flip == 0.0 && from.1 < 0.0 && y > 0.1 && x.abs() < 0.1 + 0.3 * y;
        (y >= PUSHED || !straight).then_some(straight)
    }
    fn turned_over(&mut self, r: &mut Floppy) -> Option<bool> {
        r.turn_over();
        Some(true)
    }
    fn swung(&mut self, r: &mut Floppy, by: &Motion) {
        let tip = self.lower(r).tip;
        r.held_in(super::turn::down_in(by, tip), super::turn::back_in(by, tip));
        // the film rustles in its shell
        r.shake((by.jolt - 4.0) * 0.08);
    }
    fn has(&self, r: &Floppy, (x, y): (f32, f32)) -> bool {
        r.view().drive != Drive::Idle || x.abs() < HALF.0 && y.abs() < HALF.1
    }
    fn feed(&mut self, r: &mut Floppy, m: &Moment) {
        let now = m.model.now();
        let of = Some((now.id, now.len_ms, now.state == Playing::Nothing));
        // what is not in the collection has one number for all: there the title tells them apart
        if self.of != of || self.song.title != now.title && now.state != Playing::Nothing {
            (self.of, self.song) = (of, Label::of(m.model));
        }
        if !r.view().safe {
            r.note = None;
        } else if r.note.is_none() {
            r.note = Some(self.song.clone());
        }
    }
    fn step(&mut self, r: &Floppy) -> bool {
        let s = r.view();
        let was = (self.drop, self.knob, self.push);
        let read = s.drive == Drive::Read;
        self.drop.step(read as u8 as f32, 2600.0, 60.0);
        self.knob.step(OUT[!read as usize] * (1.0 - s.press), 1800.0, 70.0);
        let near = s.drive == Drive::Insert && s.disk_y > INSIDE - STIFF;
        self.push.step(if near { 0.09 } else { 0.0 }, 900.0, 34.0);
        was != (self.drop, self.knob, self.push)
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud, vary): (&[u16], f32, f32) = match (e.sound, e.part) {
            (Sound::Shut, _) => (&snd::SHUT, 0.55, 0.04),
            (Sound::Stop, 1) => (&snd::STOP, 0.45, 0.05),
            (Sound::Stop, _) => (&snd::DOWN, 0.8, 0.04),
            (Sound::Knock, 1) => (&snd::TIN, 0.35, 0.06),
            (Sound::Knock, _) => (&snd::RUSTLE, 0.4, 0.08),
            (Sound::Paper, _) => (&snd::PAPER, 0.5, 0.08),
            (Sound::Snap, 2) => (&snd::LOCK, 0.5, 0.05),
            (Sound::Snap, _) => (&snd::IN, 0.7, 0.03),
            (Sound::Open, _) => (&snd::OUT, 0.7, 0.03),
            (Sound::Seek, _) => (&snd::SEEK, 0.34, 0.02),
            (Sound::Step, _) => (&snd::STEP, 0.4, 0.03),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn pulled(&self, r: &Floppy) -> f32 {
        PULL * deep(r) / (INSIDE + HALF.1 - FRONT)
    }
    fn draw(&mut self, r: &Floppy, e: &mut Easel) {
        let place = self.place(r, e.ground.as_ref().map_or(e.mat as u8 as f32, |g| g.there));
        if let Some(mut mat) = e.below() {
            self.shade_drive(&mut mat);
            // what is over the mat is over all that stands there: the disk is not yet, as long as the drive holds it
            if place.deep > 0.0 {
                self.draw_disk(r, &place, &mut mat);
            }
            self.draw_drive(r, &place, &mut mat);
            if place.deep > 0.0 {
                return;
            }
        } else if e.mat {
            self.shade_drive(e);
        }
        // the writing knows no depth: what can hide it comes after it
        self.draw_disk(r, &place, e);
        if e.mat {
            self.draw_drive(r, &place, e);
        }
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Disk>::new()))
}

#[cfg(test)]
mod tests {
    use super::{super::stage::Machine, *};
    use crate::{demo::Demo, Input, Intent, Keys};

    #[test]
    fn the_free_disk_keeps_all_four_corners_in_both_eyes() {
        let (disk, r) = (Disk::default(), Floppy::default());
        for right in [-1.0, 0.0, 1.0] {
            for down in [-1.0, 0.0, 1.0] {
                let h = disk.upper(&r).around((right, down), disk.middle(&r));
                let eye = room::upper(&h);
                for x in [-HALF.0, HALF.0] {
                    for y in [-HALF.1, HALF.1] {
                        for z in [-THICK / 2.0, THICK / 2.0] {
                            let (u, v, gap) = eye.spot(&eye.cam.view, [x, y, z]);
                            assert!((4.0..236.0).contains(&v), "{right} {down}: {v}");
                            assert!((u - 200.0).abs() + gap.abs() * 0.5 <= 196.0);
                        }
                    }
                }
            }
        }
    }
    /// A disk in front of a drive is pushed into it. Every other stroke turns it, also one that sets out like that.
    #[test]
    fn a_pen_pushes_it_into_the_drive_or_turns_it() {
        let m = Demo::new();
        let go = |way: &[(f32, f32)]| {
            let (mut s, mut now) = (Stage::<Disk>::new(), 1000);
            let mut one = |s: &mut Stage<Disk>, touch| {
                now += 17;
                let i = Input { now, dt: 17, touch, ..Input::default() };
                let m = Moment { model: &m, dt: 0.017, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
                s.step(&m, &i, &mut Vec::new());
            };
            (0..12).for_each(|_| one(&mut s, None));
            for w in way.windows(2) {
                for k in 0..=12 {
                    let k = k as f32 / 12.0;
                    one(&mut s, Some((w[0].0 + (w[1].0 - w[0].0) * k, w[0].1 + (w[1].1 - w[0].1) * k)));
                }
            }
            (0..12).for_each(|_| one(&mut s, None));
            (s.rules().view().drive != Drive::Idle, s.is_turned())
        };
        assert_eq!(go(&[(160.0, 170.0), (166.0, 120.0)]), (true, false), "pushed");
        assert_eq!(go(&[(160.0, 170.0), (160.0, 150.0), (230.0, 140.0)]), (false, true), "aside");
        assert_eq!(go(&[(160.0, 170.0), (160.0, 156.0)]), (false, false), "not far enough");
        assert_eq!(go(&[(160.0, 170.0), (100.0, 160.0)]), (false, true));
        assert_eq!(go(&[(160.0, 150.0), (160.0, 198.0)]), (false, true));
        assert_eq!(go(&[(20.0, 170.0), (20.0, 60.0)]), (false, true), "over the mat");
    }
    /// Songs that are not in the collection all have the same number.
    #[test]
    fn another_title_is_another_label() {
        let mut demo = Demo::new();
        let mut toy = Stage::<Disk>::new();
        let song = demo.now().id as usize;
        for name in ["One", "", "Two"] {
            demo.songs[song].name = name.into();
            let m = Moment { model: &demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            toy.step(&m, &Input { now: 17, dt: 17, ..Input::default() }, &mut Vec::new());
            assert_eq!(toy.thing.song.title, name);
        }
    }
    #[test]
    fn a_locked_disk_keeps_its_label_and_an_open_one_has_the_song_that_plays() {
        let mut demo = Demo::new();
        let mut toy = Stage::<Disk>::new();
        let go = |toy: &mut Stage<Disk>, demo: &Demo, keys: Keys, touch: Option<(f32, f32)>, n: u32| {
            let mut out = Vec::new();
            for i in 0..n as u64 {
                let m = Moment { model: demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                toy.step(&m, &Input { now: i * 17, dt: 17, keys, touch, ..Input::default() }, &mut out);
            }
            out
        };
        go(&mut toy, &demo, Keys(0), None, 20);
        go(&mut toy, &demo, Keys::A, None, 3);
        go(&mut toy, &demo, Keys(0), None, 60);
        // the slider in the corner of its back
        go(&mut toy, &demo, Keys(0), Some((76.0, 185.0)), 4);
        go(&mut toy, &demo, Keys(0), None, 60);
        assert!(toy.rules().view().safe);
        let first = Label::of(&demo);
        demo.obey(&Intent::Next);
        assert!(Label::of(&demo) != first);
        go(&mut toy, &demo, Keys(0), None, 5);
        let mut out = Vec::new();
        toy.leave(&mut out);
        let kept = out.iter().find_map(|o| if let Intent::Keep(_, b) = o { Some(b.clone()) } else { None }).unwrap();
        assert!(Floppy::note(&kept) == Some(first));
        let mut again = Floppy::default();
        assert!(again.load(&kept) && again.bytes() == kept);
        assert!(Floppy::note(&kept[..10]).is_none() && Floppy::note(&[]).is_none());
        // a long title ends after a whole letter
        again.note = Some(Label { title: "가".repeat(200), disks: 3 });
        assert!(again.bytes().len() <= 252 && Floppy::note(&again.bytes()).unwrap().title.chars().all(|c| c == '가'));
    }
    #[test]
    fn it_takes_as_many_disks_as_the_song_is_long() {
        assert_eq!(1u64.div_ceil(ROOM), 1);
        let l = |disks| Label { title: String::new(), disks }.number();
        assert_eq!((l(0), l(1), l(28)), ("".into(), "1/1".into(), "1/28".into()));
    }
}
