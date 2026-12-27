// SPDX-License-Identifier: MIT
//! Shared by phone and lie. Only the LCD code uses static scratch, under a try-lock.
use super::*;
use core::{
    ffi::c_void,
    mem::MaybeUninit,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};
use phys::{
    lie::{roll_rests, roll_step, Roll},
    parts::{lid_step, Lid},
};
type Storage = [MaybeUninit<u64>; 128];
#[repr(C)]
struct Feed {
    key: i32,
    open: i32,
    lying: i32,
    english: i32,
    command: i32,
    clock: [i32; 7],
    playing: i32,
    valid: i32,
    id: u32,
    ms: u32,
    len: u32,
    beat: i32,
    battery: i32,
    antenna: i32,
    title: [u8; 256],
    artist: [u8; 256],
}
impl Default for Feed {
    fn default() -> Self {
        // SAFETY: integer fields and byte arrays only.
        Self {
            key: -1,
            open: 1,
            clock: [2000, 1, 1, 6, 0, 0, 0],
            battery: -1,
            antenna: -1,
            ..unsafe { core::mem::zeroed() }
        }
    }
}
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Display {
    pub screen: i32,
    pub pose: i32,
    pub cues: i32,
    ask: i32,
    pub lamp: i32,
    idle: i32,
    pub mode: i32,
    pub money: i32,
    pub top: i32,
    pub score: i32,
    pub paused: i32,
    pub owned: i32,
    pub off: i32,
    pub charm: i32,
    pub tone: i32,
    pub manner: i32,
    pub note: i32,
    pub changed: i32,
    pub dirty: i32,
    pub buzz: i32,
    pub locked: i32,
    pub selection: i32,
    pub caret: i32,
    pub plane: i32,
    pub best: i32,
    pub kb: i32,
    pub packets: i32,
    pub session: i32,
    pub escape: i32,
    pub message: i32,
    number: [u8; 24],
    memo: [u8; 160],
}
const _: () = assert!(core::mem::size_of::<Feed>() == 592 && core::mem::size_of::<Display>() == 304);

/// Moving picture on the wide phone. Coordinates in 120ths of a display dot.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct FlightPiece {
    pub x: i16,
    pub y: i16,
    pub pic: u8,
    pub h: u8,
}
const _: () = assert!(core::mem::size_of::<FlightPiece>() == 6);
fn text(b: &[u8]) -> &str {
    core::str::from_utf8(b.split(|&c| c == 0).next().unwrap_or_default()).unwrap_or_default()
}
impl Display {
    pub fn number(&self) -> &str {
        text(&self.number)
    }
    pub fn memo(&self) -> &str {
        text(&self.memo)
    }
}
#[repr(C)]
#[derive(Default)]
pub struct Beads {
    /// Centimetres in 16.16, including the eyelet at index zero.
    pub p: [[i32; 3]; 11],
    q: [[i32; 3]; 11],
}
type Paint = unsafe extern "C" fn(*mut c_void, *const u8, usize, i32, i32, i32, i32, u16, *mut u16) -> i32;
unsafe extern "C" {
    fn ft_phone_load(state: *mut Storage, lie: i32, data: *const u8, n: i32, english: i32) -> i32;
    fn ft_phone_save(state: *const Storage, lie: i32, data: *mut u8) -> i32;
    fn ft_phone_frame(state: *mut Storage, lie: i32, feed: *const Feed, view: *mut Display);
    fn ft_phone_lcd(
        state: *const Storage,
        lie: i32,
        feed: *const Feed,
        out: *mut u16,
        bitmap: *const u8,
        album: *const u16,
        paint: Paint,
        user: *mut c_void,
        layers: i32,
    );
    fn ft_phone_flight(state: *const Storage, beat: i32, out: *mut FlightPiece) -> i32;
    fn beads_reset(s: *mut Beads, at: *const i32, link: i32);
    fn beads_step(s: *mut Beads, at: *const i32, link: i32, fall: *const i32) -> i32;
}
pub const PIXELS: usize = 256 * 162;
#[derive(Default, Clone, Copy)]
pub struct Glyph {
    /// How far the next letter is: 0 for a mark over or under the letter before
    pub width: u8,
    /// Where bit zero lies, seen from the place of the letter
    pub left: i8,
    pub rows: [u16; 16],
}
static BUSY: AtomicBool = AtomicBool::new(false);
unsafe extern "C" fn paint<F: FnMut(char, u8) -> Glyph>(
    font: *mut c_void,
    t: *const u8,
    n: usize,
    size: i32,
    x: i32,
    y: i32,
    room: i32,
    ink: u16,
    buf: *mut u16,
) -> i32 {
    // SAFETY: lcd() lends F to this synchronous callback. C supplies strlen(t) bytes.
    let font = unsafe { &mut *font.cast::<F>() };
    let s = unsafe { core::slice::from_raw_parts(t, n) };
    let mut at = x;
    for c in text(s).chars() {
        let g = font(c, size as u8);
        let w = g.width.min(16) as i32;
        if !buf.is_null() {
            if at + w > x + room || at >= 256 {
                break;
            }
            if at + w > 0 || w == 0 {
                // all of them: g and y hang two rows below the size of their font
                for (j, &row) in g.rows.iter().enumerate() {
                    let yy = y + j as i32;
                    if (0..162).contains(&yy) && row != 0 {
                        for k in 0..16 {
                            let xx = at + g.left as i32 + k;
                            if row & (1 << k) != 0 && (0..256).contains(&xx) {
                                // SAFETY: C passes the exclusive 256 by 162 output for ink, null for measurement.
                                unsafe {
                                    *buf.add((yy * 256 + xx) as usize) = ink;
                                }
                            }
                        }
                    }
                }
            }
        }
        at += w;
    }
    at - x
}
fn put(out: &mut [u8; 256], s: &str) {
    let n = s.floor_char_boundary(255);
    out[..n].copy_from_slice(&s.as_bytes()[..n]);
    out[n] = 0;
}
pub struct View {
    pub display: Display,
    pub lid: Lid,
    pub roll: Roll,
    pub beads: Beads,
    pub whip: f32,
    pub depth: [f32; 21],
    /// The key on the left edge, 1: pushed in
    pub side: f32,
    pub pressed: Option<u8>,
    pub thumb: u8,
    pub closeup: bool,
    pub lean: [f32; 2],
    pub backlight: u16,
}
/// Keys of the one that lies, and its screen with the plane
const END: u8 = 14;
const OK: u8 = 18;
const GAME: i32 = 12;
/// The folding one is called.
const RINGING: i32 = 4;
#[derive(Default, PartialEq, Clone, Copy)]
enum Grip {
    #[default]
    None,
    Head,
    Roll,
    Lid,
    Whip,
    Key,
    Side,
    Beads(u8),
}
pub struct Handset<const LIE: bool> {
    raw: Storage,
    feed: Feed,
    v: View,
    input: Input,
    rest: bool,
    out: Events,
    grip: Grip,
    by: u16,
    to: f32,
    drive: i8,
    /// Degrees that the head turns for each centimetre of the finger
    way: f32,
    /// How fast the hand moved the lid or the head last, degrees a second, and steps since then
    thrown: (f32, u8),
    bead_wait: u8,
    bead_sleep: u8,
    fall: [i32; 2],
    screen_side: bool,
    /// The pen came down on a digit: it presses each one that it slides over.
    slides: bool,
    /// A key that was tapped while the lid was still on its way: it goes down as soon as that is open.
    waits: Option<u8>,
    /// The key on the side has lit the clock: pressed again, the telephone rings.
    again: bool,
}
const EYE: [i32; 3] = [-153354, -27525, -6553];
const DIR: [[f32; 2]; 4] = [[-1., 0.], [1., 0.], [0., 1.], [0., -1.]];
fn spot(k: u8) -> [f32; 2] {
    if k >= 21 {
        let [x, y] = DIR[(k - 21) as usize];
        [x * 0.72, y * 0.72 - 2.1]
    } else {
        let [x, y, _, _] = phone::KEYS[k as usize];
        [x, y]
    }
}
fn navigate(at: u8, d: usize) -> u8 {
    let [x, y] = spot(at);
    let [dx, dy] = DIR[d];
    let mut target = at;
    let mut best = 100.;
    for k in 0..25 {
        if k == 19 || k == at {
            continue;
        }
        let [u, v] = spot(k);
        let a = (u - x) * dx + (v - y) * dy;
        let score = a + ((u - x) * dy - (v - y) * dx).abs() * 1.7;
        if a > 0.2 && score < best {
            target = k;
            best = score;
        }
    }
    target
}
fn pick(lie: bool, [x, y]: [f32; 2]) -> Option<u8> {
    let keys = if lie { lie::KEYS } else { phone::KEYS };
    let ring = keys.len() - 2;
    let dy = y - keys[ring][1];
    let r2 = dist([x, dy]);
    if r2 < sq(keys[ring][2] + 0.05) {
        return Some(if r2 < sq(keys[ring + 1][2] + if lie { 0.10 } else { 0.03 }) {
            (ring + 1) as u8
        } else if x.abs() > dy.abs() {
            if x > 0. {
                22
            } else {
                21
            }
        } else if dy > 0. {
            23
        } else {
            24
        });
    }
    // The TENA key plate has visible gutters. Keep them clear, including on the first touch.
    let mut best = if lie { 0.0 } else { 0.20 };
    let mut hit = None;
    for (k, &[u, v, w, h]) in keys[..ring].iter().enumerate() {
        let d = ((x - u).abs() - w).max((y - v).abs() - h);
        if d < best {
            hit = Some(k as u8);
            best = d;
        }
    }
    hit
}
/// What hangs at its end
const PENDANT: usize = 10;
/// Nothing hangs from the eye in the shell.
const BARE: i32 = 2;
fn eyelet([x, y]: [f32; 2]) -> bool {
    (-4.2..-2.2).contains(&x) && (-1.7..0.3).contains(&y)
}
/// The digit (or * and #) that lies squarely under a point
fn digit(lie: bool, [x, y]: [f32; 2]) -> Option<u8> {
    let keys = if lie { lie::KEYS } else { phone::KEYS };
    let on = |&[u, v, w, h]: &[f32; 4]| (x - u).abs() < w && (y - v).abs() < h;
    keys[..12].iter().position(on).map(|k| k as u8)
}
fn sq(n: f32) -> f32 {
    n * n
}

impl<const L: bool> Default for Handset<L> {
    fn default() -> Self {
        let mut raw = [MaybeUninit::uninit(); 128];
        let mut beads = Beads::default();
        // SAFETY: C checks both structs fit Storage. Null data selects the constructor.
        unsafe {
            ft_phone_load(&mut raw, L as i32, ptr::null(), 0, 0);
            beads_reset(&mut beads, EYE.as_ptr(), 32768);
        }
        // SAFETY: all fields of Display are integers or bytes.
        let display = unsafe { core::mem::zeroed() };
        let v = View {
            display,
            // the folding one comes out of the drawer as it lies there
            lid: Lid { a: if L { 155. } else { 0. }, ..Default::default() },
            roll: Roll::default(),
            beads,
            whip: 0.,
            depth: [0.; 21],
            side: 0.,
            pressed: None,
            thumb: 20,
            closeup: true,
            lean: [0.; 2],
            backlight: 2400,
        };
        Self {
            raw,
            feed: Feed::default(),
            v,
            input: Input::default(),
            rest: false,
            out: Events::default(),
            grip: Grip::None,
            by: 0,
            to: 0.,
            drive: 0,
            way: 0.,
            thrown: (0., 0),
            bead_wait: 0,
            bead_sleep: 0,
            fall: [0; 2],
            screen_side: false,
            slides: false,
            waits: None,
            again: false,
        }
    }
}
impl<const L: bool> Handset<L> {
    controls!();
    pub fn new() -> Self {
        Self::default()
    }
    pub fn view(&self) -> &View {
        &self.v
    }
    pub fn english(&mut self, en: bool) {
        self.feed.english = en as i32;
        self.rest = false;
    }
    pub fn battery(&mut self, value: i32) {
        self.feed.battery = value.clamp(-1, 16);
        self.rest = false;
    }
    /// Year, month, day, day of week (0 Sunday), hour, minute, second.
    pub fn clock(&mut self, time: [i32; 7]) {
        let mut next = time;
        for (i, max) in [9999, 12, 31, 6, 23, 59, 59].into_iter().enumerate() {
            next[i] = next[i].clamp(if i < 3 { 1 } else { 0 }, max);
        }
        self.rest &= next == self.feed.clock;
        self.feed.clock = next;
    }
    pub fn load(&mut self, data: &[u8]) -> bool {
        if data.len() != if L { 272 } else { 63 } {
            return false;
        }
        let mut fresh = Self::new();
        fresh.feed.english = self.feed.english;
        fresh.feed.clock = self.feed.clock;
        fresh.feed.battery = self.feed.battery;
        // SAFETY: C reads exactly the versioned record length checked above.
        if unsafe { ft_phone_load(&mut fresh.raw, L as i32, data.as_ptr(), data.len() as i32, fresh.feed.english) } == 0
        {
            return false;
        }
        if !L && data[8] & 1 != 0 {
            fresh.to = 3.2;
            fresh.v.whip = 3.2;
        }
        *self = fresh;
        true
    }
    /// Returns the visible width and height. The outer 48 by 27 starts at x=128.
    /// Rows have 256 dots, r in bits 0..4, g 5..9, b 10..14, opaque bit 15.
    /// A busy skin returns None. Supply a non-panicking 12/16 dot glyph lookup.
    pub fn lcd<F: FnMut(char, u8) -> Glyph>(
        &self,
        out: &mut [u16; PIXELS],
        cover: Option<&[u16; 48 * 48]>,
        glyph: F,
    ) -> Option<(usize, usize)> {
        self.paint_display(out, cover, false, glyph)
    }
    fn paint_display<F: FnMut(char, u8) -> Glyph>(
        &self,
        out: &mut [u16; PIXELS],
        cover: Option<&[u16; 48 * 48]>,
        layers: bool,
        mut glyph: F,
    ) -> Option<(usize, usize)> {
        if BUSY.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            return None;
        }
        let bitmap = if L {
            include_bytes!("../c/pocket/gen/art.bin").as_ptr()
        } else {
            include_bytes!("../c/wall.bin").as_ptr()
        };
        let feed = Feed { lying: self.screen_side as i32, ..self.feed };
        // SAFETY: skin retains no live borrows. Bitmap lengths match the generated tables.
        unsafe {
            ft_phone_lcd(
                &self.raw,
                L as i32,
                &feed,
                out.as_mut_ptr(),
                bitmap,
                cover.map_or(ptr::null(), |c| c.as_ptr()),
                paint::<F>,
                ptr::from_mut(&mut glyph).cast(),
                layers as i32,
            );
        }
        BUSY.store(false, Ordering::Release);
        Some(if L { (if self.screen_side { 195 } else { 110 }, 146) } else { (128, 128) })
    }
    fn command(&mut self, cmd: i32) {
        self.feed.command = cmd;
        self.rest = false;
    }
    pub fn fold(&mut self, shut: bool) {
        self.drive = if shut { -1 } else { 1 };
        self.v.lid.held = false;
        // turned round on its way, it must not swing over the middle first
        if shut == (self.v.lid.w > 0.) {
            self.v.lid.w = 0.;
        }
        self.rest = false;
    }
    /// The console is not in anybody's hands now: closed, or in its HOME menu. Queue before the first frame after that.
    pub fn console_away(&mut self) {
        self.input = Input::default();
        self.grip = Grip::None;
        (self.slides, self.waits, self.again) = (false, None, false);
        self.v.roll.held = false;
        self.v.lid.held = false;
        self.command(7);
    }
    /// The console was closed: the lid of the phone falls shut with it.
    pub fn console_shut(&mut self) {
        self.console_away();
        if !L {
            self.v.lid.a = 60.;
            self.v.lid.w = 500.;
            self.drive = 1;
        }
    }
    fn release(&mut self) {
        if let Some(k) = self.v.pressed.take() {
            self.feed.key = -2;
            self.out.hit(Sound::Release, 0.55, 0., k);
        }
        self.by = 0;
    }
    fn press(&mut self, k: u8, by: u16) {
        self.release();
        self.v.pressed = Some(k);
        self.by = by;
        self.feed.key = if self.flying() && k != END { OK } else { k } as i32;
        self.v.backlight = 2400;
        self.v.lean = if k >= 21 { DIR[(k - 21) as usize].map(|x| x * 0.6) } else { [0.; 2] };
        self.out.hit(Sound::Button, 0.95, if k < 12 { (k % 3) as f32 * 0.12 - 0.12 } else { 0. }, k);
    }
    /// Where the lid is or goes: a second push turns it round on its way.
    fn opens(&self) -> bool {
        match self.v.lid {
            _ if self.drive != 0 => self.drive > 0,
            Lid { a, w, .. } if w != 0. => a > 45.,
            Lid { a, .. } => a > 100.,
        }
    }
    /// Screen gravity for the free end when the telephone is picked up.
    pub fn weight(&self) -> [f32; 3] {
        self.input.ground
    }
    /// The same curve on the mat for drawing and picking a bead.
    pub fn bead_offset(k: usize) -> f32 {
        // 0.55 + 0.10 k + 0.045 k sin(0.75 k), cm from the case.
        const OUT: [f32; 11] =
            [0.55000, 0.68067, 0.83977, 0.95504, 0.97540, 0.92140, 0.88607, 0.97944, 1.24941, 1.63227, 1.97210];
        OUT[k.min(PENDANT)]
    }
    /// The same edge of the shell stops a bead in the picture and under the pen.
    pub fn bead_at(&self, k: usize, stir: f32) -> [f32; 2] {
        let [x, y, _] = self.v.beads.p[k];
        let out = Self::bead_offset(k) + 0.05 * stir * k as f32;
        [(x as f32 / 65536. - out).min(-2.685), y as f32 / 65536.]
    }
    fn link_at(&self, at: [f32; 2]) -> Grip {
        if self.v.display.charm == BARE {
            return if eyelet(at) { Grip::Beads(0) } else { Grip::None };
        }
        let mut near = Grip::None;
        let mut best = sq(0.65);
        for k in 1..=PENDANT {
            let [x, y] = self.bead_at(k, 0.);
            let d = sq(at[0] - x) + sq(at[1] - y);
            // The star and heart are wider than the beads.
            if d < best || k == PENDANT && d < sq(1.16) && at[1] <= y + 0.45 {
                best = d;
                near = Grip::Beads(k as u8);
            }
        }
        near
    }
    /// What a finger there takes hold of
    fn reach(&self, at: [f32; 2]) -> Grip {
        let [x, y] = at;
        let open = self.v.lid.a > 100.;
        if !L && (2.15..=3.4).contains(&x) && (-0.6..self.v.whip + 1.2).contains(&y) {
            Grip::Whip
        } else if (-2.9..-2.3).contains(&x) && (-4.4..-2.4).contains(&y) && (!L || open) {
            Grip::Side
        } else if L && lie::head(at, self.v.lid.a, self.v.roll.a)
            || !L && x.abs() <= 2.7 && if open { (0.0..=9.).contains(&y) } else { (-9.4..=1.).contains(&y) }
        {
            Grip::Head
        } else if open && pick(L, at).is_some() {
            Grip::Key
        } else if !L {
            self.link_at(at)
        } else {
            Grip::None
        }
    }
    /// A plane is in the air, or waits for its first flap: then all there is, but for the key that ends it, is its wing.
    pub fn flying(&self) -> bool {
        let d = &self.v.display;
        L && d.screen == GAME && d.plane < 3 && d.paused == 0 && self.v.lid.a > 100. && self.v.roll.a == 90.
    }
    /// Is there something that answers a finger?
    pub fn feels(&self, x: f32, y: f32) -> bool {
        self.flying() || self.reach([x, y]) != Grip::None
    }
    /// A finger lies on it.
    pub fn touched(&self) -> bool {
        self.input.held
    }
    fn buttons(&mut self, i: Input) {
        let open = self.v.lid.a > 100.;
        let screen = self.v.display.screen;
        // seen as a whole, A is for all of it, not for its keys
        let whole = open && screen == 0 && !self.v.closeup;
        if !L && i.press(A) || L && (!open && i.press(A | X | Y) || whole && i.press(A)) {
            self.release();
            self.fold(self.opens());
            return;
        }
        if i.press(Y) {
            self.release();
            if open {
                self.v.closeup = !self.v.closeup;
            } else {
                self.command(8);
            }
            return;
        }
        if L && open && (i.press(A) || screen == 12 && i.press(B)) {
            self.press(18, i.pressed & (A | B));
            return;
        }
        if i.press(X) {
            if L {
                if screen != 0 {
                    self.press(14, X)
                } else {
                    self.turn(self.v.roll.a < 45.);
                }
            } else if !self.v.closeup || !open {
                self.command(1)
            } else {
                self.press(
                    match screen {
                        4 => 12,
                        5 | 9 => 20,
                        _ => self.v.thumb,
                    },
                    X,
                );
            }
            return;
        }
        if !open {
            if i.pressed & (LEFT | RIGHT | UP | DOWN) != 0 {
                self.fold(false);
            }
            return;
        }
        for (d, k) in [LEFT, RIGHT, UP, DOWN].into_iter().enumerate() {
            if i.press(k) {
                if L || matches!(screen, 5 | 9) {
                    self.press(21 + d as u8, k)
                } else if self.v.closeup {
                    self.v.thumb = navigate(self.v.thumb, d);
                }
                break;
            }
        }
    }
    fn turn(&mut self, lie: bool) {
        if L && !self.v.roll.held && self.v.roll.a != if lie { 90. } else { 0. } {
            self.v.roll.drive = if lie { 1 } else { -1 };
            self.rest = false;
        }
    }

    fn control(&mut self) {
        let i = self.input;
        if self.v.pressed.is_some() && (self.by != 0 && !i.key(self.by) || self.by == 0 && (!i.held || i.down)) {
            self.release();
        }
        let open = self.v.lid.a > 100.;
        if i.down && !i.cancel {
            self.release();
            self.grip = self.reach(i.start);
            self.thrown = (0., 0);
            self.slides = self.grip == Grip::Key && !self.flying() && digit(L, i.start).is_some();
            if self.feed.open != 1 && self.v.lid.a > 0. && self.opens() {
                // the thumb is quicker than the lid
                self.waits = digit(L, i.start);
                if self.waits.is_some() {
                    self.grip = Grip::None;
                }
            }
            match (self.grip, pick(L, i.start)) {
                (Grip::Head | Grip::Side | Grip::None, ..) if self.flying() => self.press(OK, 0),
                (Grip::Key, Some(k)) => self.press(k, 0),
                (Grip::Side, ..) => {
                    // as those keys did with a folded telephone: a light to read the clock by, then what it rings with
                    let rings = !L && !open && (self.again || self.v.display.screen == RINGING);
                    self.command(if rings { 1 } else { 8 });
                    self.again = !rings;
                    self.v.backlight = 2400;
                    self.out.hit(Sound::Button, 0.6, -0.25, 20);
                }
                (Grip::Beads(k), _) if k != 0 => {
                    // pushed away a little, and the others with it
                    self.push(k as usize, [-0.15, 0.]);
                    self.out.hit(Sound::Clack, 0.45, -0.3, 2);
                }
                _ => {}
            }
        }
        if i.held || i.up {
            let [dx, dy] = i.delta;
            let way = [i.pos[0] - i.start[0], i.pos[1] - i.start[1]];
            // a flap that slips folds nothing
            let far = !self.flying() || dist(way) > 1.;
            if self.grip == Grip::Head && i.drag && far && !i.cancel {
                self.grip = if L && open && self.v.roll.a == 90. && -way[1] > way[0].abs() {
                    // pulled down while it lies: it gets up on the way
                    self.fold(true);
                    Grip::None
                } else if L && open && (dx.abs() > dy.abs() || self.v.roll.a > 0.) {
                    // Taking the swivel back in hand interrupts a pending fold.
                    self.drive = 0;
                    self.v.roll.hand = self.v.roll.a;
                    self.way = 0.;
                    Grip::Roll
                } else {
                    self.v.lid.hand = self.v.lid.a;
                    self.drive = 0;
                    Grip::Lid
                };
            }
            match self.grip {
                Grip::Roll => {
                    self.v.roll.held = i.held;
                    if self.way == 0. && dx != 0. {
                        // from where it stands it goes with the finger, whichever side that pushes
                        self.way = if (self.v.roll.a > 45.) == (dx > 0.) { -30. } else { 30. };
                    }
                    self.v.roll.hand = (self.v.roll.hand + dx * self.way).clamp(0., 90.);
                    if let Some(on) = self.flung(dx * self.way, &i) {
                        self.turn(on);
                    }
                }
                Grip::Lid => {
                    let lid = &mut self.v.lid;
                    lid.held = i.held;
                    lid.hand = (lid.hand + dy * 24.).clamp(0., 155.);
                    if let Some(on) = self.flung(dy * 24., &i) {
                        self.fold(!on);
                    }
                }
                Grip::Whip => {
                    self.to = (self.to + dy).clamp(0., 3.2);
                    if i.tap() {
                        self.to = if self.to > 1.6 { 0. } else { 3.2 };
                    }
                    if i.up {
                        self.feed.antenna = (self.to > 1.6) as i32;
                    }
                }
                Grip::Beads(k) if i.tap() => {
                    let kind = self.v.display.charm;
                    if kind == BARE || k as usize == PENDANT {
                        self.command(4 + (kind + 1) % 3);
                        self.bead_sleep = 0;
                        self.out.hit(Sound::Clack, 0.7, -0.3, 2);
                    }
                }
                Grip::Beads(k) if k != 0 && i.drag && i.held => {
                    // The same link stays in the fingers when they stop. The cord still limits its reach.
                    let k = k as usize;
                    let at = self.bead_at(k, 0.);
                    let by = [0, 1].map(|j| ((i.pos[j] - at[j]) * 0.45).clamp(-0.32, 0.32));
                    self.push(k, by);
                }
                Grip::Side if i.up => self.out.hit(Sound::Release, 0.4, -0.25, 20),
                Grip::Head if i.tap() && !self.flying() => self.fold(self.opens()),
                Grip::Key if i.drag && i.held => self.slide(i.pos, i.delta),
                _ => {}
            }
            if i.up {
                self.grip = Grip::None;
            }
        }
        // a pen that rests somewhere does not keep the buttons from working, a hand that moves a part does
        let busy = matches!(self.grip, Grip::Lid | Grip::Roll | Grip::Whip);
        if i.pressed != 0 && !busy {
            self.grip = Grip::None;
            self.buttons(i);
        }
    }
    /// A key is left when the pen has gone some way from it, the next digit goes down when the pen is on it: on the edge between
    /// them neither trembles. A pen that jumps has not slid.
    fn slide(&mut self, at: [f32; 2], by: [f32; 2]) {
        self.slides &= dist(by) < 1.2;
        let on = digit(L, at).filter(|_| self.slides);
        if on.is_some() && on != self.v.pressed {
            self.press(on.unwrap_or_default(), 0);
        } else if pick(L, at) != self.v.pressed {
            self.release();
        }
    }
    /// Thrown, a part goes on where the hand sent it: to larger angles or not. `by`: degrees in this step. That a pen is gone is
    /// known a few steps late.
    fn flung(&mut self, by: f32, i: &Input) -> Option<bool> {
        let (speed, ago) = self.thrown;
        self.thrown = if by != 0. { (by * 60., 0) } else { (speed, ago.saturating_add(1)) };
        let (speed, ago) = self.thrown;
        (i.up && !i.cancel && speed.abs() > 300. && ago < 6).then_some(speed > 0.)
    }
    fn push(&mut self, k: usize, by: [f32; 2]) {
        for (a, b) in self.v.beads.p[k].iter_mut().zip(by) {
            *a += fx(b);
        }
        self.bead_sleep = 0;
    }
    fn hinges(&mut self) {
        let lid = &mut self.v.lid;
        let roll = &mut self.v.roll;
        for _ in 0..4 {
            if self.drive < 0 && roll.a > 0. {
                roll.drive = -1;
            } else if self.drive != 0 {
                let target = if self.drive > 0 { 155. } else { 0. };
                let delta = target - lid.a;
                if delta.abs() < 0.5 || self.drive > 0 && lid.a > 45. || self.drive < 0 && lid.a < 45. {
                    self.drive = 0;
                    lid.held = false;
                } else {
                    lid.held = true;
                    // the folding one is as quick as a thumb: the eye above has to come along
                    let (down, up) = if L { (54., 54.) } else { (40., 32.) };
                    lid.hand = (lid.a + delta.clamp(-down, up)).clamp(0., 155.);
                }
            }
            if lid.held || lid.w != 0. || lid.a != 0. && lid.a != 155. {
                let h = lid_step(lid, DT);
                if h.over {
                    self.out.hit(Sound::Hinge, 0.5, 0., 0);
                }
                if h.open > 60. {
                    self.out.hit(Sound::Open, h.open / 1300., 0., 0);
                    self.v.backlight = 2400;
                }
                if h.shut > 60. {
                    self.out.hit(Sound::Shut, h.shut / 1150., 0., 0);
                }
                if !lid.held && lid.a == 155. && lid.w > -40. {
                    lid.w = 0.;
                }
            }
            if L && (!roll_rests(roll) || roll.drive != 0) {
                let h = roll_step(roll, DT);
                if h.over {
                    self.out.hit(Sound::Hinge, 0.5, 0., 1);
                }
                let hard = h.up.max(h.lie);
                if hard > 0. {
                    self.out.hit(Sound::Snap, hard / 700., 0., 1);
                    self.v.backlight = 2400;
                }
            }
        }
        self.feed.open = if L {
            (lid.a > 100.) as i32
        } else if lid.a >= 155. {
            1
        } else if lid.a <= 0. {
            0
        } else {
            -1
        };
        if self.feed.open == 1 {
            self.again = false;
            if let Some(k) = self.waits.take() {
                self.press(k, 0);
            }
        } else if !self.opens() {
            // shut again, by a push or by hand: what was meant for the open one is forgotten
            self.waits = None;
        }
        let (lid, roll) = (&self.v.lid, &self.v.roll);
        self.feed.lying = (roll.a >= 90.) as i32;
        self.screen_side = roll.a > 45.;
        if L && self.v.display.pose >= 0 && lid.a > 100. && roll_rests(roll) && roll.drive == 0 && self.drive == 0 {
            self.turn(self.v.display.pose == 1);
        }
    }
    fn charm(&mut self) {
        if L || self.v.display.charm == 2 {
            self.bead_sleep = 60;
            return;
        }
        let v = &mut self.v;
        let kick = self.input.shake + if v.display.buzz > 0 { 0.05 } else { 0. };
        // Project onto the mat. The eyelet itself is riveted to the shell.
        const FALL: f32 = (700 * 65536 / 120 / 120) as f32;
        let fall = [0, 1].map(|k| (self.input.ground[k] * FALL) as i32);
        if self.fall != fall || kick > 0. || v.lid.w != 0. {
            self.bead_sleep = 0;
            if self.fall[1] * fall[1] < 0 && fall[0] == 0 {
                // Start a perfectly straight cord over the outside of the eye.
                v.beads.p[4][0] -= fx(0.025);
            }
            self.fall = fall;
            v.beads.p[4][0] += fx(kick * 0.35);
            v.beads.p[4][2] += fx(v.lid.w * 0.00003);
        }
        if self.bead_sleep >= 60 {
            return;
        }
        // SAFETY: Beads has C layout, EYE has three components and fall two.
        let mut step = || unsafe { beads_step(&mut v.beads, EYE.as_ptr(), 32768, fall.as_ptr()) };
        let speed = step().max(step());
        self.bead_sleep = if speed <= 1 { self.bead_sleep + 1 } else { 0 };
        self.bead_wait = self.bead_wait.saturating_sub(1);
        if speed > 24 && self.bead_wait == 0 {
            self.out.hit(Sound::Clack, (speed - 16) as f32 * 0.009, -0.3, 2);
            self.bead_wait = 6;
        }
    }
    pub fn step(&mut self, t: &Tune<'_>) {
        self.out.len = 0;
        self.feed.key = -1;
        self.control();
        self.hinges();
        follow(&mut self.v.whip, self.to, if self.grip == Grip::Whip { 0.5 } else { 0.25 });
        let f = &mut self.feed;
        f.playing = t.playing as i32;
        f.valid = (t.id != 0 || !t.title.is_empty() || t.length != 0) as i32;
        f.id = t.id;
        f.ms = t.ms.min(t.length);
        f.len = t.length;
        f.beat = (unit(t.beat) * 255.) as i32;
        put(&mut f.title, t.title);
        put(&mut f.artist, t.artist);
        // SAFETY: constructor/load initialized the matching C state, all pointers are disjoint.
        unsafe {
            ft_phone_frame(&mut self.raw, L as i32, f, &mut self.v.display);
        }
        f.command = 0;
        f.antenna = -1;
        self.charm();
        let v = &mut self.v;
        v.backlight = if L { v.backlight.saturating_sub(4) } else { v.display.lamp as u16 };
        self.again &= v.backlight > 0;
        for (idx, d) in v.depth.iter_mut().enumerate() {
            let down = v.pressed.map(|k| {
                if k >= 21 {
                    if L {
                        17
                    } else {
                        19
                    }
                } else {
                    k
                }
            });
            approach(d, (down == Some(idx as u8)) as i32 as f32, 0.5);
        }
        approach(&mut v.side, (self.grip == Grip::Side) as i32 as f32, 0.5);
        if v.pressed.is_none() {
            v.lean = [0.; 2];
        }
        let d = &v.display;
        for k in 0..13 {
            if d.cues & (1 << k) != 0 {
                self.out.hit(if L && k == 7 { Sound::Flap } else { Sound::Call }, 0.85, 0., k);
            }
        }
        if d.ask != 0 {
            self.out.act(match d.ask {
                1 => Action::Pause,
                2 => Action::Next,
                _ => Action::Previous,
            });
        }
        let idle = d.idle != 0
            && v.backlight == 0
            && self.drive == 0
            && v.lid.w == 0.
            && (v.lid.a == 155. || v.lid.a == 0.)
            && roll_rests(&v.roll)
            && v.roll.drive == 0
            && v.whip == self.to
            && self.bead_sleep >= 60
            && v.depth == [0.; 21]
            && v.side == 0.
            && v.pressed.is_none();
        self.finish(idle);
    }
}

impl Handset<false> {
    pub fn save(&self) -> [u8; 63] {
        let mut b = [0; 63];
        // SAFETY: the array matches the exact C record size.
        unsafe {
            ft_phone_save(&self.raw, 0, b.as_mut_ptr());
        }
        b
    }
    pub fn incoming(&mut self) {
        self.command(1);
    }
    pub fn charm_kind(&mut self, kind: u8) {
        self.command(4 + (kind % 3) as i32);
    }
    pub fn antenna(&mut self, out: bool) {
        self.to = if out { 3.2 } else { 0. };
        self.feed.antenna = out as i32;
        self.rest = false;
    }
}

impl Handset<true> {
    /// Paint the sky, strips and prompt alone while the shell draws the moving parts.
    pub fn sky<F: FnMut(char, u8) -> Glyph>(&self, out: &mut [u16; PIXELS], glyph: F) -> Option<(usize, usize)> {
        self.paint_display(out, None, true, glyph)
    }
    pub fn flight<'a>(&self, out: &'a mut [FlightPiece; 32]) -> &'a [FlightPiece] {
        // SAFETY: this handset contains pocket_t. C reads a copy of its plane
        // and fills at most SMALL_PARTS entries, without calling the LCD skin.
        let n = unsafe { ft_phone_flight(&self.raw, self.feed.beat, out.as_mut_ptr()) };
        &out[..n as usize]
    }
    pub fn save(&self) -> [u8; 272] {
        let mut b = [0; 272];
        // SAFETY: the array matches the exact C record size.
        unsafe {
            ft_phone_save(&self.raw, 1, b.as_mut_ptr());
        }
        b
    }
    pub fn service(&mut self, on: bool) {
        self.command(if on { 2 } else { 3 });
    }
    pub fn sideways(&mut self, lie: bool) {
        self.turn(lie);
    }
}
