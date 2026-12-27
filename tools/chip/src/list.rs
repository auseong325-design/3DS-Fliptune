// SPDX-License-Identifier: GPL-3.0-only
//! Reads the orders for the picture chip: the queue (fill, list, copy to a screen) and every word of a list. Each rule stands
//! where it is checked, with the reason if it has one that is known. Sources: docs/HARDWARE.md, chapter 8.
use crate::{
    proven,
    words::{used, PLAYER},
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The names of the registers, from libctru's gpu/registers.h
const NAMES: &[(u16, &str)] = include!(concat!(env!("OUT_DIR"), "/names.rs"));
pub fn name(reg: u16) -> String {
    NAMES.iter().find(|n| n.0 == reg).map_or(format!("register {reg:03x}"), |n| n.1.to_string())
}

/// What was found
#[derive(Clone, Default)]
pub struct Report {
    /// What is wrong, how often, and where first
    pub faults: BTreeMap<String, (u32, String)>,
    /// Every value that a register of `SETTINGS` had while something was drawn, and where last
    pub settings: BTreeMap<(u16, u32), String>,
    /// Registers that were written before the first thing was drawn, in every list
    pub always: BTreeSet<u16>,
    pub lists: u32,
    pub draws: u32,
    /// Words of the longest list
    pub longest: usize,
}

/// Registers that say how something is drawn, not what: few values each, and every one of them should have been seen on a console.
const SETTINGS: &[u16] = &[
    0x40, 0x4F, 0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x61, 0x62, 0x64, 0x65, 0x68, 0x6A, 0x6D, 0x6F, 0x80, 0x83,
    0x8B, 0x8E, 0x8F, 0x93, 0x96, 0xC0, 0xC1, 0xC2, 0xC4, 0xC8, 0xC9, 0xCA, 0xCC, 0xD0, 0xD1, 0xD2, 0xD4, 0xD8, 0xD9,
    0xDA, 0xDC, 0xE0, 0xF0, 0xF1, 0xF2, 0xF4, 0xF8, 0xF9, 0xFA, 0xFC, 0x100, 0x101, 0x102, 0x104, 0x105, 0x106, 0x107,
    0x112, 0x113, 0x114, 0x115, 0x116, 0x117, 0x118, 0x11B, 0x11E, 0x126, 0x130, 0x149, 0x159, 0x1C2, 0x1C3, 0x1C4,
    0x1C6, 0x1D0, 0x1D1, 0x1D2, 0x1D9, 0x200, 0x201, 0x202, 0x204, 0x205, 0x229, 0x242, 0x244, 0x245, 0x24A, 0x251,
    0x252, 0x253, 0x254, 0x25E, 0x289, 0x2B0, 0x2B9, 0x2BB, 0x2BC, 0x2BD,
];
/// Those of the texture units and of made-up textures: nobody reads them for a unit that is off, `textures` looks at the others.
const TEXTURES: std::ops::Range<u16> = 0x81..0xB8;
/// What belongs to one draw: `corners` looks at it.
const DRAWING: std::ops::Range<u16> = 0x227..0x230;
/// The head of the last order of a list
const END: u32 = 0x000F_0010;
const STAGES: [usize; 6] = [0xC0, 0xC8, 0xD0, 0xD8, 0xF0, 0xF8];

extern "C" {
    /// Bytes from here to the end of the piece of memory this place belongs to
    fn chip_piece(at: u32) -> u32;
    fn f32tof24(v: f32) -> u32;
    fn f32tof31(v: f32) -> u32;
}
/// From the numbers of the chip to those of a program
fn seen_by_us(physical: u32) -> u32 {
    match physical {
        0x1800_0000..=0x185F_FFFF => physical + 0x0700_0000,
        0x2000_0000..=0x2FFF_FFFF => physical + 0x1000_0000,
        _ => 0,
    }
}
/// `len` bytes lie in one piece of memory that is in use.
fn ours(physical: u32, len: u32) -> bool {
    // SAFETY: only looks into its own table
    len > 0 && unsafe { chip_piece(seen_by_us(physical)) } >= len
}
fn read(physical: u32, len: usize) -> &'static [u8] {
    assert!(ours(physical, len as u32));
    // SAFETY: a living piece of the memory laid out in pc.c, and nobody writes while an order is looked at
    unsafe { std::slice::from_raw_parts(seen_by_us(physical) as usize as *const u8, len) }
}
/// The three kinds of floats of the chip: is it a number?
fn is_f24(v: u32) -> bool {
    v >> 16 & 0x7F != 0x7F
}
fn is_f16(v: u32) -> bool {
    v >> 10 & 0x1F != 0x1F
}
/// Too large for 7 bits, without end or none at all
fn is_sound(v: f32) -> bool {
    (v.to_bits() >> 23 & 0xFF) < 127 + 60
}

/// Register and byte mask pairs emitted by gfx.c and libctru's shaderProgramConfigure. A new path needs checking.
fn allowed(reg: usize, bytes: u32, v: u32) -> bool {
    match reg {
        0x61 | 0x62 | 0x244 | 0x245 => bytes == 1 && v <= 1,
        0x6A | 0xE0 | 0x100 => bytes == 7,
        0x126 => bytes == 8,
        0x80 => matches!((bytes, v), (0xB, 0x1003) | (4, 0x10000)),
        0x2B9 => bytes == 0xB,
        0x229 => matches!((bytes, v), (3 | 0xA, 0) | (2, 0 | 0x100)),
        0x253 => matches!((bytes, v), (3, 0) | (2, 0 | 0x100) | (1, 0 | 1)),
        0x25E => matches!(bytes, 1 | 2) || (bytes == 8 && v == 0),
        0x63 | 0x110 | 0x111 | 0x22E | 0x22F | 0x231 | 0x25F | 0x2BF => bytes == 0xF && v == 1,
        0x40..=0x44
        | 0x4D..=0x56
        | 0x64..=0x68
        | 0x6D..=0x6F
        | 0x81..=0x85
        | 0x8B
        | 0x8E
        | 0x8F
        | 0x91..=0x96
        | 0xC0..=0xC4
        | 0xC8..=0xCC
        | 0xD0..=0xD4
        | 0xD8..=0xDC
        | 0xE1
        | 0xF0..=0xF4
        | 0xF8..=0xFD
        | 0x101..=0x107
        | 0x112..=0x118
        | 0x11B..=0x11E
        | 0x130
        | 0x140..=0x145
        | 0x149..=0x14B
        | 0x150..=0x155
        | 0x159..=0x15B
        | 0x1C0
        | 0x1C2..=0x1C6
        | 0x1C8
        | 0x1D0..=0x1D2
        | 0x1D9
        | 0x200..=0x228
        | 0x22A
        | 0x242
        | 0x24A
        | 0x251
        | 0x252
        | 0x254
        | 0x289
        | 0x2B0
        | 0x2BA..=0x2BD
        | 0x2C0..=0x2C3
        | 0x2CB
        | 0x2CC
        | 0x2D5
        | 0x2D6 => bytes == 0xF,
        _ => false,
    }
}

/// A rule: what has to be true, and what is wrong if it is not
macro_rules! want {
    ($chip:expr, $good:expr, $what:expr) => {
        let good = $good;
        if !good {
            let what: String = $what;
            $chip.fault(what);
        }
    };
}

/// All registers, and all numbers of the program
type Told = ([u32; 0x300], [Option<[f32; 4]>; 96]);
pub struct Chip {
    owner: std::thread::ThreadId,
    regs: [u32; 0x300],
    /// Written in this list
    here: [bool; 0x300],
    uniform: [Option<[f32; 4]>; 96],
    uniform_at: u32,
    uniform_words: Vec<u32>,
    code: Vec<u32>,
    code_at: usize,
    operand_at: usize,
    lut_at: u32,
    /// Numbers of each table of the light that came in this list, by its number
    luts: [u32; 32],
    /// The registers of a texture unit have changed since the memory of the units was emptied
    dirty: [bool; 3],
    drawn: u32,
    /// Since the last draw: the corners behind it were forgotten; the row of corners was begun anew
    after: bool,
    begun: bool,
    /// Since the buffers were chosen: their memory was forgotten; since the last draw: it was written out
    forgotten: bool,
    flushed: bool,
    /// The fourth unit has heard since the program how many values a corner has
    told: bool,
    /// Texture units of the last draw
    units: u32,
    /// The last point of the last draw may still wait for a word about mixing
    waits: bool,
    /// Since the last draw, if that went by a list of corners: how often its end was said
    listed: bool,
    ends: u32,
    /// What the last draw went by, and how often each thing has been said the way it is now since then
    last: Option<Told>,
    said: [u8; 0x300],
    said_uniform: [u8; 96],
    /// Colour -> (depth, bytes per buffer), as a pair until the display transfer.
    filled: HashMap<u32, (u32, u32)>,
    painted: HashSet<u32>,
    /// Linear destinations of the transfers still due to appear on a screen, with their heights
    copied: HashMap<u32, u32>,
    /// Meshes whose numbers were read already
    known: HashMap<(u32, u32), u32>,
    noted: [Option<u32>; 0x300],
    place: String,
    /// What the diagnosis app has shown on a console
    proven: Option<&'static Report>,
    /// The words come from a console, and what they point at is not here: one line for each draw, with what changed before it
    away: Option<Vec<String>>,
    line: String,
    /// The last list as it was given
    pub words: Vec<u32>,
    report: Report,
    news: Vec<String>,
}
impl Chip {
    pub fn new(proven: Option<&'static Report>) -> Chip {
        Chip {
            owner: std::thread::current().id(),
            regs: [0; 0x300],
            here: [false; 0x300],
            uniform: [None; 96],
            uniform_at: 0,
            uniform_words: vec![],
            code: vec![0; 4096],
            code_at: 0,
            operand_at: 0,
            lut_at: 0,
            luts: [0; 32],
            dirty: [true; 3],
            drawn: 0,
            after: true,
            begun: false,
            forgotten: false,
            flushed: true,
            told: false,
            units: 0,
            waits: false,
            listed: false,
            ends: 0,
            last: None,
            said: [0; 0x300],
            said_uniform: [0; 96],
            filled: HashMap::new(),
            painted: HashSet::new(),
            copied: HashMap::new(),
            known: HashMap::new(),
            noted: [None; 0x300],
            place: String::new(),
            proven,
            away: None,
            line: String::new(),
            words: vec![],
            report: Report::default(),
            news: vec![],
        }
    }
    /// A list that a console has left on its card
    pub fn read_away(&mut self, words: &[u32]) -> Vec<String> {
        self.away = Some(vec![]);
        let mut all = words.to_vec();
        // written down before the library has put an end to it
        if all.last() != Some(&END) {
            all.extend([0x1234_5678, END]);
            if all.len() % 4 != 0 {
                all.extend([0x1234_5678, END]);
            }
        }
        self.list(&all);
        self.away.take().unwrap_or_default()
    }
    fn ours(&self, physical: u32, len: u32) -> bool {
        let end = match physical {
            0x1800_0000..0x1860_0000 => 0x1860_0000,
            0x2000_0000..0x3000_0000 => 0x3000_0000,
            _ => return false,
        };
        len != 0 && len <= end - physical && (self.away.is_some() || ours(physical, len))
    }
    pub fn begin(&mut self, place: &str) {
        self.finished();
        self.place = place.into();
        self.known.clear();
    }
    pub fn finished(&mut self) {
        if !self.filled.is_empty() || !self.painted.is_empty() || !self.copied.is_empty() {
            self.fault("queue: a fill, drawing or transfer never reached a screen");
            self.filled.clear();
            self.painted.clear();
            self.copied.clear();
        }
    }
    pub fn report(&self) -> Report {
        self.report.clone()
    }
    pub fn fault(&mut self, what: impl Into<String>) {
        let what = what.into();
        if let Some(f) = self.report.faults.get_mut(&what) {
            f.0 += 1;
            return;
        }
        let place = format!("{}, draw {}", self.place, self.drawn);
        self.news.push(format!("{what} ({place})"));
        self.report.faults.insert(what, (1, place));
    }
    /// What was not told yet
    pub fn news(&mut self) -> Vec<String> {
        std::mem::take(&mut self.news)
    }

    // ---------------------------------------------------------------- the queue

    /// One order as libctru gives it to the system, with the addresses of a program
    pub fn order(&mut self, w: &[u32; 8]) {
        // pc.c runs a queue synchronously on its submitter, unlike the GSP completion callback on the console.
        want!(self, self.owner == std::thread::current().id(), "queue: submitted from another thread".into());
        let place = |v: u32| match v {
            0x1F00_0000..=0x1F5F_FFFF => v - 0x0700_0000,
            0x3000_0000..=0x3FFF_FFFF => v - 0x1000_0000,
            _ => 0,
        };
        // libctru gpu/gx.c:47-102. Reject an unfamiliar path even if its low byte looks like one of ours.
        want!(self, w[0] & !0xFF == 0x0100_0100, format!("queue: header {:#x}", w[0]));
        match w[0] & 0xFF {
            1 => {
                want!(self, w[3..] == [0; 5], "list: unexpected flags or command-only flush".into());
                let (at, bytes) = (place(w[1]), w[2]);
                want!(self, at % 16 == 0 && bytes % 16 == 0, {
                    "list: neither place nor length may end within 16 bytes".into()
                });
                if !ours(at, bytes) || at < 0x2000_0000 {
                    return self.fault("list: lies outside of our memory");
                }
                let words: Vec<u32> =
                    read(at, bytes as usize).as_chunks().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
                self.list(&words);
                self.words = words;
            }
            2 => {
                // framebuffer.c:71-92. Both are 32-bit, even for a view without depth tests.
                let (colour, depth) = (place(w[1]), place(w[4]));
                let bytes = w[3].saturating_sub(w[1]);
                let pair = w[7] == 0x0201_0201 && w[5] == 0 && bytes > 0 && w[6].checked_sub(w[4]) == Some(bytes);
                if !pair {
                    return self.fault("fill: colour and depth must be cleared together at full size");
                }
                for from in [colour, depth] {
                    let good = from < 0x1900_0000 && from % 32 == 0 && bytes % 32 == 0 && ours(from, bytes);
                    if !good {
                        return self.fault("fill: outside aligned video memory");
                    }
                }
                let distinct = self.filled.iter().all(|(&c, &(d, n))| {
                    [colour, depth].iter().all(|&p| [c, d].iter().all(|&q| p + bytes <= q || q + n <= p))
                });
                want!(self, distinct && colour.abs_diff(depth) >= bytes, "fill: repeated buffer".into());
                self.filled.insert(colour, (depth, bytes));
                want!(self, self.painted.is_empty(), "fill: issued after drawing began".into());
            }
            3 => {
                let (from, to) = (place(w[1]), place(w[2]));
                let (wide, high) = (w[3] & 0xFFFF, w[3] >> 16);
                want!(self, w[3] == w[4], "copy: two different sizes".into());
                want!(self, w[5..] == [0x1000, 0, 0], format!("copy: {:#x}", w[5]));
                if wide != 240 || !matches!(high, 320 | 400 | 800) {
                    return self.fault(format!("copy: {wide} x {high}"));
                }
                let source = from < 0x1900_0000 && from % 32 == 0 && ours(from, wide * high * 4);
                let screen = to >= 0x2000_0000 && to % 32 == 0 && ours(to, wide * high * 3);
                want!(self, source, "copy: source".into());
                want!(self, screen, "copy: screen".into());
                want!(self, self.copied.insert(w[2], high).is_none(), "copy: duplicate destination".into());
                let cleared = self.filled.remove(&from).is_some_and(|(_, n)| n == wide * high * 4);
                want!(self, cleared, "copy: a picture that was not begun with an empty one".into());
                // the diagnosis app has drawn something into each. That an empty one stops the chip is not known: CTR-3D started
                // on a console with fills and copies alone (native_renderer_3ds.c, g_dbg_skipSplashDraws)
                want!(self, self.painted.remove(&from), "copy: a picture on which nothing was drawn".into());
            }
            // the diagnosis app brings its pictures into the memory of the chip with it
            4 if self.proven.is_none() => {
                // tex3ds.c:134-163, texture.c:112-123. A straight copy from staging memory, no gaps.
                let (from, to, n) = (place(w[1]), place(w[2]), w[3]);
                let aligned = (from | to | n) % 32 == 0;
                let valid = from >= 0x2000_0000 && to < 0x1900_0000 && ours(from, n) && ours(to, n);
                want!(self, aligned && valid && w[4..] == [0, 0, 8, 0], "texture copy: unexpected transfer".into());
            }
            n => self.fault(format!("queue: order {n}")),
        }
    }
    /// A picture goes to a screen.
    pub fn shown(&mut self, screen: u32, at: [u32; 2], stride: u32, mode: u32) {
        let height = if screen != 0 {
            320
        } else if mode == 0x101 {
            800
        } else {
            400
        };
        let bytes = 240 * 3 * height;
        let stereo = mode == 0x121;
        // The first presentation at gfxInit has no transfer. Later each eye gets exactly the image just copied.
        if !self.copied.is_empty() || !self.painted.is_empty() || !self.filled.is_empty() {
            for v in &at[..1 + stereo as usize] {
                want!(self, self.copied.remove(v) == Some(height), format!("screen {screen}: wrong transfer"));
            }
        }
        for v in at {
            // SAFETY: only looks into its own table
            let good = v % 32 == 0 && v >= 0x3000_0000 && unsafe { chip_piece(v) } >= bytes;
            want!(self, good, format!("screen {screen}: its picture lies outside of our memory"));
        }
        want!(self, stride == 720, format!("screen {screen}: {stride} bytes for a row"));
        // two pictures, or one twice as wide as the slider can tell; the lower screen has neither
        let known: &[u32] = if screen == 0 { &[0x141, 0x121, 0x101] } else { &[0x101] };
        want!(self, known.contains(&mode), format!("screen {screen}: mode {mode:#x}"));
        let right = at[0].checked_add(if stereo { bytes } else { 0 });
        want!(self, right == Some(at[1]), format!("screen {screen}: wrong pair of pictures"));
    }

    // ---------------------------------------------------------------- a list

    fn list(&mut self, w: &[u32]) {
        self.report.lists += 1;
        self.report.longest = self.report.longest.max(w.len());
        // Our lists count on nothing: whoever had the chip before may have left anything. The diagnosis app counts on what it
        // has said in a list before, as citro3d does.
        if self.proven.is_some() {
            self.here = [false; 0x300];
            self.uniform = [None; 96];
            self.luts = [0; 32];
            self.regs.fill(0);
            self.code.fill(0);
            self.code_at = 0;
            self.operand_at = 0;
            self.told = false;
        }
        self.uniform_words.clear();
        want!(self, w.len() % 4 == 0, "list: length is not a multiple of 16 bytes".into());
        self.dirty = [true; 3];
        (self.units, self.waits, self.listed, self.last) = (0, false, false, None);
        (self.drawn, self.after, self.begun, self.forgotten, self.flushed) = (0, true, false, false, true);
        let (mut i, mut ends) = (0, 0);
        while i + 1 < w.len() {
            let head = w[i + 1];
            let (reg, bytes, more) = (head as u16, head >> 16 & 0xF, (head >> 20 & 0xFF) as usize);
            let next = i + ((2 + more + 1) & !1);
            if next > w.len() {
                return self.fault("list: ends in the middle of an order");
            }
            want!(self, head >> 28 & 7 == 0, format!("list: no head: {head:#x}"));
            if reg == 0x10 {
                ends += 1;
                want!(self, w[i] == 0x1234_5678 && head == END && ends <= 2, "list: a strange end".into());
                i = next;
                continue;
            }
            if ends != 0 {
                return self.fault("list: words behind its end");
            }
            for k in 0..=more {
                let v = if k == 0 { w[i] } else { w[i + 1 + k] };
                let reg = reg as usize + if head >> 31 == 1 { k } else { 0 };
                if reg >= 0x300 {
                    return self.fault(format!("list: there is no register {reg:x}"));
                }
                self.write(reg, bytes, v);
            }
            i = next;
        }
        want!(self, ends > 0 && w.last() == Some(&END), "list: has no end".into());
        want!(self, !self.listed || self.ends >= 2, "the end of a list of corners is not said twice".into());
        want!(self, self.uniform_words.is_empty(), "program: incomplete number".into());
        want!(self, self.after && self.flushed, "list: what was drawn last is not written out".into());
        want!(self, self.drawn > 0, "list: draws nothing".into());
    }
    fn write(&mut self, reg: usize, bytes: u32, v: u32) {
        if self.proven.is_some() {
            want!(
                self,
                allowed(reg, bytes, v),
                format!("unexpected write to {} with byte mask {bytes:x}", name(reg as u16))
            );
            if self.here[0x245] && self.regs[0x245] == 0 {
                let follows = if self.after { matches!(reg, 0x22E | 0x22F) } else { reg == 0x245 && v == 1 };
                want!(self, follows, "draw: missing trigger or return to listening".into());
            }
            if matches!(reg, 0x2C0 | 0x2CB) {
                let ready = [0x229, 0x253, 0x244].iter().all(|&r| self.here[r] && self.regs[r] == 0);
                want!(self, ready, "program: the fourth unit is not ready before upload".into());
            }
        }
        let old = self.regs[reg];
        let mask = (0..4).filter(|b| bytes >> b & 1 == 1).fold(0u32, |m, b| m | 0xFF << (8 * b));
        self.regs[reg] = old & !mask | v & mask;
        // not the long rows: numbers of the program, its code, tables of the light
        if self.away.is_some()
            && self.regs[reg] != old
            && !matches!(reg, 0x1C8..=0x1CF | 0x2C1..=0x2C8 | 0x2CC..=0x2D3 | 0x2D6..=0x2DD)
        {
            self.line += &format!(" {}={:x}", name(reg as u16), self.regs[reg]);
        }
        if self.here[0x245] && self.regs[0x245] & 1 == 0 && !matches!(reg, 0x22E | 0x22F | 0x245) {
            self.fault(format!("{} is written while the chip is set to draw", name(reg as u16)));
        }
        self.here[reg] = true;
        self.said[reg] = if self.regs[reg] == old { self.said[reg].saturating_add(1) } else { 1 };
        match reg {
            0x80 if bytes & 4 != 0 && v >> 16 & 1 == 1 => self.dirty = [false; 3],
            0x81..=0x8A | 0x8E => self.dirty[0] = true,
            0x91..=0x96 => self.dirty[1] = true,
            0x99..=0x9E => self.dirty[2] = true,
            0x101 => {
                // undertale-3ds, ctr_renderer.c, setBlendFunc: seen on old consoles
                want!(
                    self,
                    !self.waits || v == old,
                    "the last point of the draw before is mixed like the next one".into()
                );
                self.waits = false;
            }
            0x110 => self.forgotten = true,
            0x111 => (self.flushed, self.waits, self.forgotten) = (true, false, false),
            0x11C..=0x11E if self.regs[reg] != old && !self.flushed => {
                self.fault("another picture is chosen before the last one is written out")
            }
            0x1C5 => self.lut_at = v,
            0x1C8..=0x1CF => {
                let which = (self.lut_at >> 8 & 0x1F) as usize;
                want!(self, self.lut_at & 0xFF == 0, "light: a table does not begin at its beginning".into());
                self.luts[which] += 1;
                want!(self, v >> 24 == 0, "light: a value of a table with more than 24 bits".into());
            }
            0x22E | 0x22F => {
                want!(
                    self,
                    self.here[0x245] && self.regs[0x245] & 1 == 0,
                    "drawn while the chip is set to listen".into()
                );
                want!(self, self.uniform_words.is_empty(), "program: incomplete number".into());
                self.draw(reg == 0x22F);
            }
            0x231 => self.after = true,
            0x25E if bytes == 8 => self.ends += 1,
            0x25F => self.begun = true,
            // while there is no program between corners and picture, the fourth unit hears what is said to the other three
            0x289 => self.told = false,
            0x2B9 => self.told = true,
            0x2BF if self.proven.is_some() => {
                want!(self, self.code_at == PLAYER.code.len(), "program: incomplete code for this build".into());
            }
            0x2C0 => {
                want!(self, self.uniform_words.is_empty(), "program: incomplete number".into());
                want!(self, v & 0x7FFF_FFFF < 96, "program: invalid number address".into());
                self.uniform_at = v;
                self.uniform_words.clear();
            }
            0x2C1..=0x2C8 => {
                want!(self, self.here[0x2C0], "program: number without an address".into());
                self.uniform(v)
            }
            0x2CB => {
                want!(
                    self,
                    self.proven.is_none() || (v == 0 && self.code_at == 0),
                    "program: unexpected code start".into()
                );
                self.code_at = v as usize & 0xFFF;
            }
            0x2CC..=0x2D3 => {
                if self.proven.is_some() {
                    let same = self.here[0x2CB] && !self.here[0x2BF] && PLAYER.code.get(self.code_at) == Some(&v);
                    want!(self, same, "program: code differs from this build".into());
                }
                want!(self, self.code_at < 512, "program: longer than 512 words".into());
                // a unit that still works on corners would read half of the old and half of the new
                want!(self, self.drawn == 0, "program: is changed after something was drawn".into());
                self.code[self.code_at & 0xFFF] = v;
                self.code_at += 1;
            }
            0x2D5 if self.proven.is_some() => {
                let start = v == 0 && self.here[0x2BF] && self.operand_at == 0;
                want!(self, start, "program: unexpected operand start".into());
            }
            0x2D6..=0x2DD if self.proven.is_some() => {
                let same = self.drawn == 0 && self.here[0x2D5] && PLAYER.operands.get(self.operand_at) == Some(&v);
                want!(self, same, "program: operands differ from this build".into());
                self.operand_at += 1;
            }
            _ => {}
        }
    }
    fn uniform(&mut self, v: u32) {
        self.uniform_words.push(v);
        let wide = self.uniform_at >> 31 == 1;
        let w = &self.uniform_words;
        let value = if wide && w.len() == 4 {
            [w[3], w[2], w[1], w[0]].map(f32::from_bits)
        } else if !wide && w.len() == 3 {
            let of = |v: u32| match v & 0x7F_FFFF {
                0 => 0.0,
                n if is_f24(v) => f32::from_bits((v & 0x80_0000) << 8 | (n + (64 << 16)) << 7),
                _ => f32::NAN,
            };
            [
                of(w[2] & 0xFF_FFFF),
                of(w[1] << 8 & 0xFF_FF00 | w[2] >> 24),
                of(w[0] << 16 & 0xFF_0000 | w[1] >> 16),
                of(w[0] >> 8),
            ]
        } else {
            return;
        };
        self.uniform_words.clear();
        let i = (self.uniform_at & 0xFF) as usize;
        if i >= 96 {
            return self.fault("program: a number beyond the last of its 96");
        }
        // 3dbrew: a float that is none hangs the chip, and the system's gsp with it
        want!(self, value.iter().all(|v| is_sound(*v)), format!("program: number c{i} is without end or none"));
        self.said_uniform[i] = if self.uniform[i] == Some(value) { self.said_uniform[i].saturating_add(1) } else { 1 };
        self.uniform[i] = Some(value);
        self.uniform_at = self.uniform_at.wrapping_add(1);
    }

    // ---------------------------------------------------------------- one draw

    /// The value, which has to have been written in this list: before the first one of ours somebody else had the chip.
    fn get(&mut self, reg: usize) -> u32 {
        if !self.here[reg] && !(self.proven.is_none() && matches!(reg, 0x8F | 0x1C6)) {
            self.fault(format!("{} is used and was never set", name(reg as u16)));
        }
        self.regs[reg]
    }
    /// What stands straight behind a draw does not always arrive: Diddy-Kong-Racing-3DS, port/3ds/gfx_c3d.c, `drain_before_draw`
    /// and `unif_write_twice_now`, seen on a New 3DS and gone when it was said twice. The diagnosis app did not know that.
    fn heard(&mut self) {
        if self.proven.is_none() {
            return;
        }
        if let Some((regs, uniform)) = self.last.take() {
            let points = (0x40..0x4F).chain(0x65..0x68).chain(0x81..0x108).chain(0x140..0x1C5).chain(0x1D0..0x1DA);
            for r in points.filter(|r| self.regs[*r] != regs[*r] && self.said[*r] < 2).collect::<Vec<_>>() {
                self.fault(format!("{} is new and said only once behind a draw", name(r as u16)));
            }
            for i in
                (0..96).filter(|i| self.uniform[*i] != uniform[*i] && self.said_uniform[*i] < 2).collect::<Vec<_>>()
            {
                self.fault(format!("program: number c{i} is new and said only once behind a draw"));
            }
        }
        self.last = Some((self.regs, self.uniform));
        (self.said, self.said_uniform) = ([0; 0x300], [0; 96]);
    }
    fn draw(&mut self, listed: bool) {
        if self.drawn == 0 && self.report.lists == 1 {
            self.report.always = (0..0x300).filter(|r| self.here[*r as usize]).collect();
        } else if self.drawn == 0 {
            let here = self.here;
            self.report.always.retain(|r| here[*r as usize]);
        }
        if let (0, Some(p)) = (self.drawn, self.proven) {
            for r in p
                .always
                .iter()
                .filter(|r| !self.here[**r as usize] && !TEXTURES.contains(r) && !DRAWING.contains(r))
                .copied()
                .collect::<Vec<_>>()
            {
                self.fault(format!("{} is not set before something is drawn", name(r)));
            }
        }
        self.drawn += 1;
        if let Some(told) = &mut self.away {
            told.push(format!("draw {}:{}", self.drawn, std::mem::take(&mut self.line)));
        }
        self.report.draws += 1;
        want!(self, self.after, "the corners of the draw before are not forgotten".into());
        want!(self, self.begun, "no new row of corners is begun".into());
        want!(self, self.forgotten, "the memory of the picture before is not forgotten".into());
        // ctr64, pica_state.c: said once, a chip goes on by the list now and then, and stops at a draw that has none
        want!(self, !self.listed || self.ends >= 2, "the end of a list of corners is not said twice".into());
        self.heard();
        (self.after, self.begun, self.flushed) = (false, false, false);
        (self.waits, self.listed, self.ends) = (true, listed, 0);
        for &reg in SETTINGS {
            let v = self.regs[reg as usize];
            if self.here[reg as usize] && self.noted[reg as usize] != Some(v) {
                self.noted[reg as usize] = Some(v);
                if self.report.settings.insert((reg, v), self.place.clone()).is_none() {
                    let seen = |p: &Report| p.settings.contains_key(&(reg, v)) || proven::seen(reg, v);
                    want!(self, self.proven.is_none_or(seen), {
                        format!("never seen on a console: {} = {v:#010x}", name(reg))
                    });
                }
            }
        }
        let inputs = self.corners(listed);
        self.program(inputs);
        self.picture();
        let lit = self.get(0x8F) & 1 == 1;
        let off = self.get(0x1C6) & 1 == 1;
        // the diagnosis app has not asked for either before its first light
        want!(self, lit != off || self.proven.is_none(), "light: on and off at once".into());
        self.textures();
        self.stages(lit);
        if lit {
            self.light();
        }
    }
    /// Where the corners come from. Gives the number of values for each.
    fn corners(&mut self, listed: bool) -> u32 {
        let (loc, low, high) = (self.get(0x200) << 3, self.get(0x201), self.get(0x202));
        let n = (high >> 28) + 1;
        let agree = self.get(0x242) & 0xF == n - 1 && self.get(0x2B9) & 0xA000_000F == 0xA000_0000 | (n - 1);
        want!(self, agree, "corners: two registers do not agree about the number of values".into());
        // Diddy-Kong-Racing-3DS, port/README.md, DKR_PROG_SWITCH: libctru's program ends with one value for the fourth unit
        want!(self, self.told, "corners: the fourth unit has not heard how many values there are".into());
        let formats = low as u64 | (high as u64 & 0xFFFF) << 32;
        let mut found = high >> 16 & 0xFFF & ((1 << n) - 1);
        want!(self, high >> 16 & 0xFFF == 0xFFF & !((1 << n) - 1), "corners: which values are fixed".into());
        let count = self.get(0x228);
        let first = if listed { 0 } else { self.get(0x22A) };
        want!(self, count > 0 && count % 3 == 0, format!("corners: {count} for triangles"));
        let mut last = first.saturating_add(count.saturating_sub(1));
        let numbers = self.get(0x227);
        want!(self, numbers >> 28 & 7 == 0, "corners: their numbers lie farther than 28 bits reach".into());
        if listed {
            let at = loc.wrapping_add(numbers & 0x0FFF_FFFF);
            want!(self, at % 2 == 0 && numbers >> 31 == 1, "corners: numbers that are not two bytes each".into());
            if !self.ours(at, count.saturating_mul(2)) || at < 0x2000_0000 {
                self.fault("corners: their numbers lie outside of our memory");
                return n;
            }
            if self.away.is_some() {
                // Only the index count is known. Even a million triangles could use the same three corners.
                last = 0;
            } else {
                let most = |b: &[u8]| b.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b) as u32).max();
                let read = || most(read(at, 2 * count as usize)).unwrap_or(0);
                last = *self.known.entry((at, count)).or_insert_with(read);
            }
        }
        for b in 0..12 {
            let (offset, c1, c2) = (self.get(0x203 + 3 * b), self.get(0x204 + 3 * b), self.get(0x205 + 3 * b));
            let (parts, stride) = (c2 >> 28, c2 >> 16 & 0xFF);
            if parts == 0 {
                want!(self, offset | c1 | c2 == 0, "corners: a buffer without values that is not empty".into());
                continue;
            }
            // Pomelo, gpu-memory-transfers: from the memory of the chip to that of the system it can be too far
            want!(self, offset >> 28 == 0, "corners: farther than 28 bits reach".into());
            let order = c1 as u64 | (c2 as u64 & 0xFFFF) << 32;
            let (mut size, mut widest, mut floats) = (0u32, 1, vec![]);
            for k in 0..parts {
                let a = (order >> (4 * k) & 0xF) as u32;
                if a >= n {
                    self.fault("corners: a value that is not counted, or a gap");
                    continue;
                }
                want!(self, found >> a & 1 == 0, "corners: a value that comes from two places".into());
                found |= 1 << a;
                let f = (formats >> (4 * a) & 0xF) as u32;
                let (one, many) = ([1, 1, 2, 4][f as usize & 3], (f >> 2) + 1);
                size = size.div_ceil(one) * one;
                if one == 4 {
                    floats.extend((0..many).map(|m| (size + 4 * m) as usize));
                }
                size += one * many;
                widest = widest.max(one);
            }
            size = size.div_ceil(widest) * widest;
            // 3dbrew, pitfalls, and citro3d, issue 57: with a distance that is not the sum of the values the chip freezes
            want!(self, size == stride, format!("corners: {stride} bytes apart, and their values take {size}"));
            let at = loc.wrapping_add(offset & 0x0FFF_FFFF);
            want!(self, at % widest == 0, "corners: not aligned".into());
            let size_needed = last.saturating_add(1).saturating_mul(stride);
            if !self.ours(at, size_needed) || at < 0x2000_0000 {
                self.fault("corners: lie outside of our memory");
                continue;
            }
            if self.away.is_some() || size != stride {
                continue;
            }
            if !floats.is_empty() && self.known.insert((at, last), 0).is_none() {
                let all = read(at, size_needed as usize).chunks_exact(stride as usize);
                let good = all
                    .into_iter()
                    .all(|c| floats.iter().all(|&f| is_sound(f32::from_le_bytes(c[f..f + 4].try_into().unwrap()))));
                want!(self, good, "corners: a value without end or none".into());
            }
        }
        want!(self, found == (1 << n) - 1, "corners: a value that comes from nowhere".into());
        // the two ways of drawing triangles, as citro3d sets them
        let (stage, other, kind) = (self.get(0x229), self.get(0x253), self.get(0x25E));
        let good = if listed {
            stage & 0xFFFF == 0x100 && other & 0xFFFF == 0x100 && kind >> 8 & 3 == 3
        } else {
            stage & 0xFFFF == 0 && other & 0xFFFF == 1 && kind >> 8 & 3 == 0
        };
        want!(self, good, format!("way of drawing: {stage:#x} {other:#x} {kind:#x}"));
        n
    }
    /// The program: what it reads was given, and what it writes is what the next stage expects. That every part of an output is
    /// written on every way through it, exactly once, is the business of app/shaders/check.py.
    fn program(&mut self, inputs: u32) {
        let entry = self.get(0x2BA);
        if self.proven.is_some() {
            want!(self, PLAYER.entries.contains(&(entry & 0xFFFF)), "program: unknown entry for this build".into());
            want!(self, self.operand_at == PLAYER.operands.len(), "program: incomplete operands for this build".into());
        }
        want!(self, entry >> 16 == 0x7FFF, "program: its beginning".into());
        want!(self, self.here[0x2BF] && self.here[0x2D6], "program: no code in this list".into());
        want!(self, self.get(0x2B0) == 0x7FFF_0000, "program: yes and no".into());
        let used = used(&self.code, (entry & 0xFFFF) as usize);
        for i in (0..96).filter(|i| used.numbers >> i & 1 == 1) {
            want!(self, self.uniform[i].is_some(), format!("program: number c{i} is read and was not given"));
        }
        let places = self.get(0x2BB) as u64 | (self.get(0x2BC) as u64) << 32;
        for v in (0..16).filter(|v| used.inputs >> v & 1 == 1) {
            want!(self, (0..inputs).any(|a| places >> (4 * a) & 0xF == v), {
                format!("program: input v{v} is read and empty")
            });
        }
        let mask = self.get(0x2BD) & 0xFFFF;
        want!(self, used.outputs == mask, {
            format!("program: writes the outputs {:#x}, promised are {mask:#x}", used.outputs)
        });
        let n = mask.count_ones();
        let counts = [
            self.get(0x24A).saturating_add(1),
            self.get(0x251).saturating_add(1),
            (self.get(0x25E) & 0xF) + 1,
            self.get(0x4F),
        ];
        want!(self, counts == [n; 4], format!("program: {n} outputs, and the registers say {counts:?}"));
    }
    fn has(&self, meaning: u32) -> bool {
        (0..7).any(|o| (0..4).any(|c| self.regs[0x50 + o] >> (8 * c) & 0x1F == meaning))
    }
    /// The buffers, the part of them that is drawn on, tests and mixing
    fn picture(&mut self) {
        let (depth, colour, dim) =
            (self.get(0x11C).saturating_mul(8), self.get(0x11D).saturating_mul(8), self.get(0x11E));
        let (w, h) = (dim & 0x7FF, (dim >> 12 & 0x3FF) + 1);
        want!(self, dim == self.get(0x6E) && dim >> 24 == 1 && w % 8 == 0 && h % 8 == 0, {
            format!("picture: size {dim:#x}")
        });
        want!(self, self.get(0x117) == 2 && self.get(0x11B) == 0, "picture: not the kind of our buffers".into());
        for (at, what) in [(colour, "colour"), (depth, "depth")] {
            // drawing into the memory of the program is slow and unproven
            let good = at % 64 == 0 && self.ours(at, w * h * 4) && at < 0x1900_0000;
            want!(self, good, format!("picture: no memory for its {what}"));
        }
        want!(self, colour.abs_diff(depth) >= w * h * 4, "picture: colour and depth overlap".into());
        if self.away.is_none() && self.painted.insert(colour) {
            let pair = self.filled.get(&colour) == Some(&(depth, w * h * 4));
            want!(self, pair, "picture: colour and depth do not match their fill".into());
        }
        let size = [self.get(0x41), self.get(0x42), self.get(0x43), self.get(0x44)];
        // SAFETY: nothing but arithmetic
        let window = unsafe { [w, h].map(|v| [f32tof24(v as f32 / 2.0), f32tof31(2.0 / v as f32) << 1]) };
        want!(self, size == *window.as_flattened(), "picture: its window".into());
        want!(self, self.get(0x68) == 0, "picture: its window does not begin at 0".into());
        let (mode, from, to) = (self.get(0x65), self.get(0x66), self.get(0x67));
        if mode != 0 {
            let inside = from & 0xFFFF <= to & 0xFFFF && from >> 16 <= to >> 16 && to & 0xFFFF < w && to >> 16 < h;
            want!(self, mode == 3 && inside, format!("picture: cut out {mode} {from:#x} {to:#x}"));
        }
        want!(self, self.get(0x6D) == 1, "depth: not measured as in the probe".into());
        let map = [self.get(0x4D), self.get(0x4E)];
        want!(self, map.into_iter().all(is_f24), "depth: a number without end or none".into());
        let test = self.get(0x107);
        let [read_colour, write_colour, read_depth, write_depth] = [0x112, 0x113, 0x114, 0x115].map(|r| self.get(r));
        want!(self, read_colour == 0xF && write_colour == 0xF && test >> 8 & 0xF == 0xF, {
            "picture: colours are not written".into()
        });
        want!(self, test & 1 == 0 || (read_depth != 0 && write_depth != 0), {
            "depth: is asked for and cannot be read".into()
        });
        want!(self, read_depth == write_depth && matches!(read_depth, 0 | 3), "depth: how it is read".into());
        want!(self, self.get(0x40) <= 2, "triangles: which ones are left out".into());
        for r in [0x100, 0x101, 0x102, 0x103, 0x104, 0x105, 0x106] {
            self.get(r);
        }
        want!(self, self.regs[0x104] & 1 == 0 && self.regs[0x105] & 1 == 0, "a test that nobody has asked for".into());
        want!(self, self.get(0x62) & 1 == 0 && self.get(0x118) == 0, "depth: the early test is on".into());
    }
    fn textures(&mut self) {
        let on = self.get(0x80);
        want!(self, on & !7 & !0x10000 == 0x1000, format!("textures: {on:#x}"));
        // undertale-3ds, ctr_renderer.c, drawMultiBatch: what is drawn next came out wrong on consoles
        want!(self, self.units & !on & 7 == 0, "textures: a unit is switched off between two draws".into());
        self.units = on & 7;
        want!(self, self.regs[0x64] & 1 == (on & 7 != 0 || self.has(12)) as u32, "textures: places on them".into());
        for (u, base, kind) in [(0, 0x82, 0x8E), (1, 0x92, 0x96), (2, 0x9A, 0x9E)] {
            if on >> u & 1 == 0 {
                continue;
            }
            let [dim, how, levels, at] = [0, 1, 2, 3].map(|k| self.get(base + k));
            let (kind, at) = (self.get(kind), at.saturating_mul(8));
            want!(self, !self.dirty[u], format!("texture {u}: what was read of the one before is not forgotten"));
            let (h, w) = (dim & 0xFFFF, dim >> 16);
            let side = |v: u32| v.is_power_of_two() && (8..=1024).contains(&v);
            let bits = [32, 24, 16, 16, 16, 16, 16, 8, 8, 8, 4, 4, 4, 8].get(kind as usize).copied().unwrap_or(0);
            if !side(w) || !side(h) || bits == 0 {
                self.fault(format!("texture {u}: {w} x {h}, kind {kind}"));
                continue;
            }
            let most = levels >> 16 & 0xF;
            want!(self, levels & !0xF_0000 == 0 && w.min(h) >> most >= 8, {
                format!("texture {u}: smaller copies {levels:#x}")
            });
            let bytes = (0..=most).map(|l| (w >> l) * (h >> l) * bits / 8).sum();
            let linear = self.proven.is_none() || at >= 0x2000_0000;
            want!(
                self,
                linear && at % 128 == 0 && self.ours(at, bytes),
                format!("texture {u}: lies outside of our memory")
            );
            want!(self, how >> 28 == 0, format!("texture {u}: not a flat one"));
            // tex3ds and citro3d set this bit for ETC1 alone
            want!(self, (how >> 4 & 3 == 2) == (kind == 12), format!("texture {u}: {how:#x} for kind {kind}"));
            // 3dbrew, pitfalls: four bits to a point in the chip's own memory freeze it sooner or later in this unit
            let odd = u == 1 && bits == 4 && at < 0x1900_0000;
            want!(self, !odd, "texture 1: four bits to a point in the memory of the chip".into());
            let tc = [12, 14, 22][u];
            want!(self, self.has(tc) && self.has(tc + 1), format!("texture {u}: the program gives no place on it"));
            want!(self, self.regs[0x6F] >> (8 + u) & 1 == 1, format!("texture {u}: its places have no clock"));
        }
    }
    /// How the colours are put together
    fn stages(&mut self, lit: bool) {
        let on = self.regs[0x80];
        want!(self, self.get(0xE0) & 0xFFFF == 0, "stages: fog, or the memory between them".into());
        for (i, base) in STAGES.into_iter().enumerate() {
            let [source, operand, function, _, scale] = [0, 1, 2, 3, 4].map(|k| self.get(base + k));
            want!(self, scale == 0, format!("stage {i}: {scale:#x} times"));
            for (half, most) in [(0, 13), (16, 7)] {
                let f = function >> half & 0xF;
                let takes = [1, 2, 2, 2, 3, 2, 2, 2, 3, 3].get(f as usize).copied().unwrap_or(0);
                want!(self, takes > 0, format!("stage {i}: function {f}"));
                for k in 0..takes {
                    let s = source >> (half + 4 * k) & 0xF;
                    let good = match s {
                        0 => self.has(8) && self.has(11) && self.regs[0x6F] & 2 != 0,
                        1 | 2 => lit,
                        3..=5 => on >> (s - 3) & 1 == 1,
                        0xE => true,
                        0xF => i > 0,
                        _ => false,
                    };
                    want!(self, good, format!("stage {i}: takes {s}, which there is not"));
                    let bits = if half == 0 { 4 } else { 3 };
                    let way = operand >> (if half == 0 { 4 * k } else { 12 + 4 * k }) & ((1 << bits) - 1);
                    want!(self, way <= most && !(half == 0 && matches!(way, 6 | 7 | 10 | 11)), {
                        format!("stage {i}: way {way}")
                    });
                }
            }
        }
    }
    fn light(&mut self) {
        let n = self.get(0x1C2).saturating_add(1);
        let (c0, c1, order) = (self.get(0x1C3), self.get(0x1C4), self.get(0x1D9));
        want!(self, n <= 8, format!("light: {n} lamps"));
        for r in [0x1C0, 0x1D0, 0x1D1, 0x1D2] {
            self.get(r);
        }
        want!(self, self.has(4) && self.has(7) && self.has(18) && self.has(20), {
            "light: neither normal nor way to the eye".into()
        });
        want!(self, self.regs[0x6F] >> 24 & 1 == 1, "light: normals have no clock".into());
        for k in 0..n.min(8) {
            let base = 0x140 + 0x10 * (order >> (4 * k) & 7) as usize;
            for r in [0, 1, 2, 3, 9, 10, 11] {
                self.get(base + r);
            }
            let (xy, z) = (self.get(base + 4), self.get(base + 5));
            want!(self, is_f16(xy) && is_f16(xy >> 16) && is_f16(z), "light: a place without end or none".into());
        }
        // the tables: 0 and 1 for the highlight, 3 fresnel, 4 to 6 the mirror; those of single lamps are not used
        const LAYERS: [u8; 7] = [0b1000001, 0b1001000, 0b1000011, 0b0001011, 0b1110011, 0b1111001, 0b1001011];
        let wanted: Vec<usize> = [0, 1, 3, 4, 5, 6].into_iter().filter(|t| c1 >> (16 + t) & 1 == 0).collect();
        for &t in &wanted {
            want!(self, self.luts[t] > 0 && self.luts[t] % 256 == 0, {
                format!("light: {} numbers of table {t} came in this list", self.luts[t])
            });
        }
        let layer = LAYERS.get((c0 >> 4 & 0xF) as usize).copied().unwrap_or(0);
        want!(self, wanted.iter().all(|t| layer >> t & 1 == 1), "light: a table that this layer does not have".into());
        want!(self, c1 & 0xFFFF == 0xFFFF && c1 >> 24 == 0xFF, "light: spots or distances".into());
    }
}
