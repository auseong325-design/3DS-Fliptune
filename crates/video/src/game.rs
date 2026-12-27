// SPDX-License-Identifier: MIT
//! Films of games and consoles: each a head, and packets behind it in their order. Pictures are track 0, sound is track 1.
use super::*;
mod disc;
mod ea;
mod mve;
mod pages;
mod pc;
mod vqa;
use ft_media::film::{rare, Rare};

/// What does not change on the way
#[allow(clippy::large_enum_variant)] // one for each film that is open
enum Form {
    Ea(ea::Ea),
    Rpl(pages::Rpl),
    Anm(pages::Anm),
    Delphine,
    Vmd(pc::Vmd),
    Four(pc::Four),
    Mve(mve::Mve),
    Vqa(vqa::Vqa),
    Saturn(disc::Saturn),
    Str(disc::Str),
    /// Smacker: sizes and flags of the pictures lie at this place in the file. `palette`: what stands before the picture `painted`
    Smacker {
        pictures: u64,
        sizes: u64,
        palette: [u8; 768],
        painted: u64,
        sounds: [Smack; 7],
    },
    /// Bink: the places of the pictures are listed here. How many sounds there are
    Bink {
        pictures: u64,
        list: u64,
        end: u64,
        sounds: u32,
        per: u32,
    },
    Thp {
        pictures: u64,
        sound: bool,
    },
    /// `both`: the pictures are for the left and for the right eye in turn, and each is made out of the one before.
    Moflex {
        video: u8,
        sound: u8,
        half: [Vec<u8>; 2],
        per: Per,
        both: bool,
    },
    Mods {
        pictures: u64,
        list: u64,
        keys: u32,
    },
    Roq {
        channels: u32,
    },
    IdCin {
        sound: Option<[u32; 2]>,
        per: u32,
    },
    Cdxl,
    Flic,
    /// The small players from China: chunks as in AVI, but every one tells how long it is
    Amv,
}
/// How many frames so many bytes become
#[derive(Clone, Copy)]
struct Per {
    head: u32,
    bytes: u32,
    frames: u32,
}
#[derive(Clone, Copy, Default)]
struct Smack {
    there: bool,
    /// The size of the sound stands before it, when it is packed
    sized: bool,
    /// Bytes for each moment
    each: u32,
}
pub(super) struct Game {
    form: Form,
    /// Pictures in a second
    fps: (u32, u32),
    /// Rate of the sound
    rate: u32,
}
/// Place in the file, number of the next picture, moments of sound so far, and what else a kind has to know
#[derive(Clone, Copy, Default)]
pub(super) struct At {
    p: u64,
    n: u64,
    heard: u64,
    part: u32,
    end: u64,
}
const PICTURE: usize = 0;
const SOUND: usize = 1;
const RIGHT: usize = 2;

impl Game {
    fn time(&self, n: u64) -> i64 {
        us(n.saturating_mul(self.fps.1 as u64), self.fps.0)
    }
    fn picture(&self, n: u64, key: bool) -> Packet {
        let pts = self.time(n);
        Packet { track: PICTURE, pts, dts: pts, duration: self.time(1), key }
    }
    fn sound(&self, at: &mut At, frames: u32) -> Packet {
        let pts = us(at.heard, self.rate);
        at.heard += frames as u64;
        Packet { track: SOUND, pts, dts: pts, duration: us(frames as u64, self.rate), key: true }
    }
}
/// Reads a piece of the file behind `front`, if somebody wants it.
fn take(w: &mut Input<impl Source>, out: Option<&mut Vec<u8>>, front: &[u8], p: u64, n: u64) -> Res<()> {
    if p + n > w.end {
        return Err(Error::Short);
    }
    if let Some(out) = out {
        w.copy(p, n, out)?;
        out.splice(0..0, front.iter().copied());
    }
    Ok(())
}
/// The palette of a picture of Smacker, made out of the one before
fn mix(b: &[u8], palette: &mut [u8; 768]) -> Option<()> {
    let level = |n: u8| (n & 63) << 2 | (n & 63) >> 4;
    let old = *palette;
    let (mut i, mut p) = (0, 0);
    while i < 256 {
        let t = *b.get(p)?;
        p += 1;
        if t & 128 != 0 {
            i += (t & 127) as usize + 1;
        } else if t & 64 != 0 {
            let (from, n) = (*b.get(p)? as usize, (t & 63) as usize + 1);
            p += 1;
            let n = n.min(256 - i);
            palette[3 * i..3 * (i + n)].copy_from_slice(old.get(3 * from..3 * (from + n))?);
            i += n;
        } else {
            let two = b.get(p..p + 2)?;
            palette[3 * i..3 * i + 3].copy_from_slice(&[level(t), level(two[0]), level(two[1])]);
            (i, p) = (i + 1, p + 2);
        }
    }
    Some(())
}
/// Bits that MOFLEX puts before each piece, from the highest of each byte on
struct Bits {
    p: u64,
    mask: u8,
}
impl Bits {
    fn one(&mut self, w: &mut Input<impl Source>) -> Res<u32> {
        if self.mask == 0 {
            (self.p, self.mask) = (self.p + 1, 128);
        }
        let bit = w.get(self.p, 1)?[0] & self.mask != 0;
        self.mask >>= 1;
        Ok(bit as u32)
    }
    fn some(&mut self, w: &mut Input<impl Source>, n: u32) -> Res<u32> {
        (0..n).try_fold(0u32, |v, _| Ok(v << 1 | self.one(w)?))
    }
    /// How many bits come: so many zeros before a one
    fn many(&mut self, w: &mut Input<impl Source>) -> Res<u32> {
        for n in 1..=28 {
            if self.one(w)? != 0 {
                return Ok(n);
            }
        }
        Err(BAD)
    }
}
fn var(w: &mut Input<impl Source>, p: &mut u64) -> Res<u32> {
    let mut v = 0;
    for i in 0..4 {
        let b = w.get(*p, 1)?[0];
        *p += 1;
        if i == 3 {
            return Ok(v << 8 | b as u32);
        }
        v = v << 7 | b as u32 & 127;
        if b & 128 == 0 {
            break;
        }
    }
    Ok(v)
}
impl row::Row for Game {
    type At = At;
    fn step(&mut self, w: &mut Input<impl Source>, at: &mut At, mut out: Option<&mut Vec<u8>>) -> Res<Option<Packet>> {
        let want = [w.wants(PICTURE), w.wants(SOUND)];
        match &mut self.form {
            Form::Ea(d) => d.step(w, at, out, self.rate),
            Form::Rpl(d) => d.step(w, at, out, self.rate),
            Form::Anm(d) => d.step(w, at, out),
            Form::Delphine => pages::cin(w, at, out),
            Form::Vmd(d) => d.step(w, at, out, self.rate),
            Form::Four(d) => d.step(w, at, out, self.rate),
            Form::Mve(d) => d.step(w, at, out, self.rate),
            Form::Vqa(d) => d.step(w, at, out, self.rate),
            Form::Saturn(d) => d.step(w, at, out, self.rate),
            Form::Str(d) => d.step(w, at, out, self.rate),
            Form::Smacker { pictures, sizes, palette, painted, sounds } => {
                loop {
                    if at.n >= *pictures {
                        return Ok(None);
                    }
                    let size = le(w.get(*sizes + 4 * at.n, 4)?);
                    let flags = w.get(*sizes + 4 * *pictures + at.n, 1)?[0];
                    if at.part == 0 {
                        // the palette is needed even if nobody wants this picture
                        at.end = at.p + (size & !3) as u64;
                        if flags & 1 != 0 {
                            let n = w.get(at.p, 1)?[0] as u64 * 4;
                            if n == 0 || at.p + n > at.end {
                                return Err(BAD);
                            }
                            if at.n == 0 || *painted < at.n {
                                if at.n == 0 {
                                    *palette = [0; 768];
                                }
                                let b = w.get(at.p + 1, n as usize - 1)?;
                                _ = mix(b, palette);
                                *painted = at.n;
                            }
                            at.p += n;
                        }
                        at.part = 1;
                    }
                    while at.part <= 7 {
                        let i = at.part as usize - 1;
                        at.part += 1;
                        if flags >> (i + 1) & 1 == 0 {
                            continue;
                        }
                        let n = le(w.get(at.p, 4)?) as u64;
                        let (p, s) = (at.p + 4, sounds[i]);
                        if n < 4 + 4 * s.sized as u64 || at.p + n > at.end {
                            return Err(BAD);
                        }
                        at.p += n;
                        // the first sound is the one that is heard
                        if s.there && sounds[..i].iter().all(|s| !s.there) {
                            let bytes = if s.sized { le(w.get(p, 4)?) } else { n as u32 - 4 };
                            if want[SOUND] {
                                take(w, out, &[], p, n - 4)?;
                            }
                            return Ok(Some(self.sound(at, bytes / s.each.max(1))));
                        }
                    }
                    let (n, key) = (at.n, at.n == 0 || size & 1 != 0);
                    let p = at.p;
                    (at.p, at.n, at.part) = (at.end, n + 1, 0);
                    if !want[PICTURE] {
                        continue;
                    }
                    let mut front = [0; 769];
                    front[0] = 1 | (key as u8) << 1;
                    front[1..].copy_from_slice(palette);
                    take(w, out, &front, p, at.end - p)?;
                    // the palette goes on from the first picture only
                    return Ok(Some(self.picture(n, n == 0)));
                }
            }
            Form::Bink { pictures, list, end, sounds, per } => {
                let (sounds, per) = (*sounds, *per);
                if at.n >= *pictures {
                    return Ok(None);
                }
                let place = le(w.get(*list + 4 * at.n, 4)?);
                if at.part == 0 {
                    at.p = (place & !1) as u64;
                    at.end =
                        if at.n + 1 == *pictures { *end } else { (le(w.get(*list + 4 * at.n + 4, 4)?) & !1) as u64 };
                }
                while at.part < sounds {
                    let n = le(w.get(at.p, 4)?) as u64;
                    let p = at.p + 4;
                    if p + n > at.end {
                        return Err(BAD);
                    }
                    at.p = p + n;
                    at.part += 1;
                    if at.part == 1 && n >= 4 && want[SOUND] {
                        let bytes = le(w.get(p, 4)?);
                        take(w, out, &[], p, n)?;
                        return Ok(Some(self.sound(at, bytes / per)));
                    }
                }
                let (n, p) = (at.n, at.p);
                let size = at.end.checked_sub(p).ok_or(BAD)?;
                (at.n, at.part) = (n + 1, 0);
                take(w, out.filter(|_| want[PICTURE]), &[], p, size)?;
                Ok(Some(self.picture(n, n == 0 || place & 1 != 0)))
            }
            Form::Thp { pictures, sound } => {
                if at.n >= *pictures {
                    return Ok(None);
                }
                let sound = *sound;
                let b = w.get(at.p, 12 + 4 * sound as usize)?;
                let (next, size) = (be(&b[..4]), be(&b[8..12]));
                let heard = if sound { be(&b[12..16]) } else { 0 };
                let p = at.p + 12 + 4 * sound as u64;
                if at.part == 0 && sound {
                    at.part = 1;
                    if want[SOUND] {
                        let frames = be(w.get(p + size + 4, 4)?) as u32;
                        take(w, out, &[], p + size, heard)?;
                        return Ok(Some(self.sound(at, frames)));
                    }
                }
                take(w, out.filter(|_| want[PICTURE]), &[], p, size)?;
                let n = at.n;
                // the size of a picture stands in the one before
                (at.p, at.end) = (at.p + at.end.max(1), next);
                (at.n, at.part) = (n + 1, 0);
                Ok(Some(self.picture(n, true)))
            }
            Form::Moflex { video, sound, half, per, both } => {
                let (ours, per, both) = ([*video, *sound], *per, *both);
                // where a place is taken up again nothing is left from before
                if at.part & 2 == 0 {
                    half.iter_mut().for_each(Vec::clear);
                    at.part |= 2;
                }
                let mut sizes = [0u32; 2];
                let mut begin = 0;
                loop {
                    if at.part & 1 == 0 {
                        // a block: with a head now and then, always with its flags
                        if at.p + 2 > w.end {
                            return Ok(None);
                        }
                        let b = w.get(at.p, 14.min(w.end - at.p) as usize)?;
                        let start = at.p;
                        if b[..2] == *b"L2" && b.len() == 14 {
                            at.heard = at.heard & !0xffff_ffff | (be(&b[12..14]) + 1);
                            let mut p = at.p + 14;
                            loop {
                                let (kind, n) = (var(w, &mut p)?, var(w, &mut p)?);
                                p += n as u64;
                                if kind == 0 {
                                    break;
                                }
                            }
                            at.p = p;
                        }
                        let flags = w.get(at.p, 1)?[0];
                        at.p += 1 + (flags & 2) as u64;
                        at.end = start + (at.heard & 0xffff_ffff);
                        at.part = at.part & !4 | 1 | ((flags & 1) as u32) << 2;
                    }
                    while at.p < at.end && at.p < w.end {
                        if w.get(at.p, 1)?[0] == 0 {
                            at.p += 1;
                            break;
                        }
                        let mut bits = Bits { p: at.p, mask: 128 };
                        let n = bits.many(w)?;
                        let id = bits.some(w, n)?;
                        let ends = bits.one(w)? != 0;
                        if ends {
                            let n = bits.many(w)?;
                            bits.some(w, n + 1)?;
                            let n = bits.many(w)?;
                            bits.some(w, n * 2 + 26)?;
                        }
                        let size = bits.some(w, 13)? + 1;
                        let p = bits.p + 1;
                        at.p = p + size as u64;
                        let Some(i) = ours.iter().position(|x| *x as u32 == id) else { continue };
                        if sizes[i] + (half[i].len() as u32) == 0 && i == PICTURE {
                            begin = w.get(p, 2)?[1];
                        }
                        sizes[i] += size;
                        if out.is_some() && want[i] {
                            let n = half[i].len();
                            if n + size as usize > MAX {
                                return Err(Error::TooBig);
                            }
                            half[i].try_reserve(size as usize).map_err(|_| Error::NoMemory)?;
                            half[i].extend_from_slice(w.get(p, size as usize)?);
                        }
                        if !ends {
                            continue;
                        }
                        if let Some(out) = out.as_deref_mut().filter(|_| want[i]) {
                            core::mem::swap(out, &mut half[i]);
                            half[i].clear();
                            sizes[i] = out.len() as u32;
                            begin = out.get(1).copied().unwrap_or(0);
                        }
                        if i == PICTURE {
                            let n = at.n;
                            at.n += 1;
                            let key = begin & 128 != 0;
                            if !both {
                                return Ok(Some(self.picture(n, key)));
                            }
                            let one = self.picture(n & !1, key && n & 1 == 0);
                            let track = if n & 1 == 0 { PICTURE } else { RIGHT };
                            return Ok(Some(Packet { track, duration: 2 * one.duration, ..one }));
                        }
                        let frames = sizes[i].saturating_sub(per.head) / per.bytes * per.frames;
                        let pts = us(at.heard >> 32 << 5, self.rate);
                        at.heard += (frames as u64 >> 5) << 32;
                        let duration = us(frames as u64, self.rate);
                        return Ok(Some(Packet { track: SOUND, pts, dts: pts, duration, key: true }));
                    }
                    // the last flag: another block follows at once
                    if at.part & 4 == 0 {
                        at.p = at.end;
                    }
                    at.part &= !1;
                }
            }
            Form::Mods { pictures, list, keys } => {
                if at.n >= *pictures || at.p == *list {
                    return Ok(None);
                }
                let size = le(w.get(at.p, 4)?) as u64 >> 14;
                take(w, out, &[], at.p + 4, size)?;
                // the list has the number and the place of each whole picture
                let mut key = false;
                let (mut lo, mut hi) = (0, *keys as u64);
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let n = le(w.get(*list + 8 * mid, 4)?) as u64;
                    if n <= at.n {
                        (key, lo) = (key || n == at.n, mid + 1)
                    } else {
                        hi = mid
                    }
                }
                at.p += 4 + size;
                at.n += 1;
                Ok(Some(self.picture(at.n - 1, key)))
            }
            Form::Roq { channels } => {
                let channels = *channels;
                while at.p + 8 <= w.end {
                    let b = w.get(at.p, 8)?;
                    let (kind, size) = (le(&b[..2]), le(&b[2..6]) as u64);
                    let p = at.p;
                    let mut all = 8 + size;
                    match kind {
                        0x1020 | 0x1021 if channels > 0 => {
                            take(w, out.filter(|_| want[SOUND]), &[], p, all)?;
                            at.p += all;
                            return Ok(Some(self.sound(at, size as u32 / channels)));
                        }
                        0x1002 | 0x1011 => {
                            if kind == 0x1002 {
                                // the book of blocks belongs to the picture behind it
                                all += 8 + le(&w.get(p + all, 8)?[2..6]) as u64;
                            }
                            take(w, out.filter(|_| want[PICTURE]), &[], p, all)?;
                            at.p += all;
                            at.n += 1;
                            return Ok(Some(self.picture(at.n - 1, at.n == 1)));
                        }
                        _ => at.p += all,
                    }
                }
                Ok(None)
            }
            Form::IdCin { sound, per } => {
                let (sound, per) = (*sound, *per);
                if at.part == 1 {
                    let size = sound.map_or(0, |s| s[at.n as usize & 1 ^ 1]);
                    take(w, out.filter(|_| want[SOUND]), &[], at.p, size as u64)?;
                    at.p += size as u64;
                    at.part = 0;
                    return Ok(Some(self.sound(at, size / per)));
                }
                if at.p + 4 > w.end || le(w.get(at.p, 4)?) == 2 {
                    return Ok(None);
                }
                let new = le(w.get(at.p, 4)?) == 1;
                let mut front = alloc::vec![new as u8];
                at.p += 4;
                if new {
                    let b = w.get(at.p, 768)?;
                    let small = b.iter().all(|n| *n < 64);
                    front.extend(b.iter().map(|n| if small { n << 2 | n >> 4 } else { *n }));
                    at.p += 768;
                }
                let size = le(w.get(at.p, 4)?).checked_sub(4).ok_or(BAD)? as u64;
                take(w, out.filter(|_| want[PICTURE]), &front, at.p + 8, size)?;
                at.p += 8 + size;
                at.part = sound.is_some() as u32;
                at.n += 1;
                Ok(Some(self.picture(at.n - 1, new)))
            }
            Form::Cdxl => {
                if at.p + 32 > w.end {
                    return Ok(None);
                }
                let c = Cdxl::read(w.get(at.p, 32)?)?;
                let p = at.p;
                if at.part == 0 && c.sound > 0 {
                    at.part = 1;
                    if want[SOUND] {
                        take(w, out.as_deref_mut(), &[], p + 32 + c.picture, c.sound)?;
                        if let Some(out) = out.filter(|_| c.channels == 2) {
                            // one channel behind the other
                            let (l, r) = out.split_at(c.sound as usize / 2);
                            *out = l.iter().zip(r).flat_map(|(l, r)| [*l, *r]).collect();
                        }
                        return Ok(Some(self.sound(at, (c.sound / c.channels) as u32)));
                    }
                }
                take(w, out.filter(|_| want[PICTURE]), &[], p, 32 + c.picture)?;
                (at.p, at.part, at.n) = (p + c.all, 0, at.n + 1);
                Ok(Some(self.picture(at.n - 1, true)))
            }
            Form::Amv => {
                while at.p + 8 <= w.end {
                    let b = w.get(at.p, 8)?;
                    let (id, size, p) = ([b[0], b[1], b[2], b[3]], le(&b[4..]) as u64, at.p + 8);
                    at.p = p + size;
                    match &id {
                        b"00dc" => {
                            take(w, out.filter(|_| want[PICTURE]), &[], p, size)?;
                            at.n += 1;
                            return Ok(Some(self.picture(at.n - 1, true)));
                        }
                        b"01wb" => {
                            let frames = le(&w.get(p, 8)?[4..]);
                            take(w, out.filter(|_| want[SOUND]), &[], p, size)?;
                            return Ok(Some(self.sound(at, frames)));
                        }
                        b"AMV_" => break,
                        _ => {}
                    }
                }
                Ok(None)
            }
            Form::Flic => {
                while at.p + 16 <= w.end {
                    let b = w.get(at.p, 16)?;
                    let (size, kind) = (le(&b[..4]) as u64, le(&b[4..6]));
                    let p = at.p;
                    at.p += size.max(6);
                    if matches!(kind, 0xf1fa | 0xf5fa) && size > 6 {
                        // the last one leads back to the first
                        take(w, out, &[], p, size)?;
                        at.n += 1;
                        return Ok(Some(self.picture(at.n - 1, at.n == 1)));
                    }
                }
                Ok(None)
            }
        }
    }
}
/// The head of a picture in CDXL
struct Cdxl {
    all: u64,
    picture: u64,
    sound: u64,
    channels: u64,
    rate: u32,
}
impl Cdxl {
    fn read(b: &[u8]) -> Res<Self> {
        let n = |at: usize| be(&b[at..at + 2]);
        let channels = 1 + (b[1] >> 4 & 1) as u64;
        let (wide, high, planes) = (n(14), n(16), b[19] as u64);
        let wide = if b[1] & 0xe0 == 0x20 { wide } else { wide.next_multiple_of(16) };
        let (colours, sound) = (n(20), n(22) * channels);
        let picture = colours + wide * high * planes / 8;
        let all = be(&b[2..6]);
        if b[0] > 1 || planes == 0 || wide == 0 || high == 0 || colours > 768 || all < 32 + picture + sound {
            return Err(BAD);
        }
        Ok(Self { all, picture, sound, channels, rate: if n(24) > 0 { n(24) as u32 } else { 11_025 } })
    }
}
/// Is it one of these? Two of them have no sign at the beginning, only their name.
fn ours(name: &str, head: &[u8]) -> bool {
    let end = name.rsplit('.').next().unwrap_or("");
    ["cin", "cdxl", "xl", "str"].iter().any(|e| end.eq_ignore_ascii_case(e))
        || matches!(
            head,
            b"RIFF"
                | b"FILM"
                | b"FORM"
                | b"ARMo"
                | b"LPF "
                | [0, 0, 170, 85]
                | b"MVIh"
                | b"SEAD"
                | b"1SNh"
                | b"SCHl"
                | b"kVGT"
                | b"MADk"
                | b"TGQs"
                | b"pQGT"
                | b"pIQT"
                | b"Inte"
                | [0x2e, 3, _, _]
                | [0, 255, 255, 255]
                | b"SMK2"
                | b"SMK4"
                | b"THP\0"
                | b"MODS"
                | [b'B', b'I', b'K', _]
                | [b'L', b'2', ..]
                | [0x84, 0x10, 255, 255]
        )
        || ["flc", "fli", "flx"].iter().any(|e| end.eq_ignore_ascii_case(e))
}
fn sounds(info: &mut Info, s: Res<ft_media::film::Sound>) -> Res<()> {
    let mut t = Track::new(1, Kind::Mute);
    if let Ok(s) = s {
        t.own(s);
    }
    info.add(t).map(|_| ())
}
fn values(info: &mut Info, rate: u32, channels: u32, kind: pcm::Kind, bytes: u8) -> Res<()> {
    let mut t = Track::new(1, Kind::Mute);
    (t.rate, t.channels) = (rate, channels as u16);
    t.plain(kind, bytes, false);
    info.add(t).map(|_| ())
}
pub(super) fn open(
    w: &mut Input<impl Source>,
    info: &mut Info,
    name: &str,
    sign: [u8; 4],
) -> Res<Option<row::Reader<Game>>> {
    if !ours(name, &sign) && (w.end < 12 || w.get(8, 4)? != [0x60, 1, 1, 0x80]) {
        return Ok(None);
    }
    let head = w.get(0, 48.min(w.end) as usize)?.to_vec();
    let b = head.get(..48).ok_or(Error::Short)?;
    let n = |at: usize| le(&b[at..at + 4]);
    let m = |at: usize| be(&b[at..at + 4]) as u32;
    let size = |v: u32| u16::try_from(v).map_err(|_| BAD);
    let mut at = At::default();
    let picture = |info: &mut Info, v, extra: &[u8], (wide, high): (u16, u16)| {
        let mut t = Track::new(0, Kind::Picture(v));
        t.extra = extra.to_vec();
        (info.width, info.height) = (wide, high);
        info.add(t).map(|_| ())
    };
    let mut rate = 0;
    let (form, fps) = match b {
        _ if b.starts_with(b"ARMovie") => {
            let (d, f, hz) = pages::Rpl::open(w, info)?;
            rate = hz;
            (Form::Rpl(d), (f, 1))
        }
        _ if &sign == b"LPF " => {
            let (d, f) = pages::Anm::open(w, info)?;
            (Form::Anm(d), (f, 1))
        }
        _ if sign == [0, 0, 170, 85] && n(12) == 22050 && b[16..18] == [16, 0] => {
            picture(info, Video::Delphine, &[], (le(&b[8..10]) as u16, le(&b[10..12]) as u16))?;
            rate = 22050;
            sounds(info, rare(Rare::Delphine, rate, 1, 16, &[]))?;
            at.p = 20;
            (Form::Delphine, (12, 1))
        }
        _ if matches!(
            &sign,
            b"MVIh" | b"SEAD" | b"1SNh" | b"SCHl" | b"kVGT" | b"MADk" | b"TGQs" | b"pQGT" | b"pIQT"
        ) =>
        {
            let (d, f, hz) = ea::Ea::open(w, info, b)?;
            rate = hz;
            (Form::Ea(d), f)
        }
        _ if b.starts_with(&[0x2e, 3]) => {
            let (d, fps, hz) = pc::Vmd::open(w, info, &mut at)?;
            rate = hz;
            (Form::Vmd(d), fps)
        }
        _ if sign == *b"RIFF" && &b[8..12] == b"4XMV" => {
            let (d, f, hz) = pc::Four::open(w, info, &mut at)?;
            rate = hz;
            (Form::Four(d), (f, 1000))
        }
        _ if b.starts_with(b"Interplay MVE File\x1a\0") => {
            let (d, step, hz) = mve::Mve::open(w, info, &mut at)?;
            rate = hz;
            (Form::Mve(d), (1000000, step))
        }
        _ if sign == *b"FORM" && &b[8..16] == b"WVQAVQHD" && be(&b[16..20]) == 42 => {
            let (d, f, hz) = vqa::Vqa::open(w, info, &mut at)?;
            rate = hz;
            (Form::Vqa(d), (f, 1))
        }
        _ if sign == *b"FILM" => {
            let (d, f, hz) = disc::Saturn::open(w, info, &mut at, b)?;
            rate = hz;
            (Form::Saturn(d), f)
        }
        _ if sign == [0, 255, 255, 255]
            || sign == *b"RIFF" && &b[8..12] == b"CDXA"
            || b[8..12] == [0x60, 1, 1, 0x80]
            || name.rsplit('.').next().is_some_and(|e| e.eq_ignore_ascii_case("str")) =>
        {
            let (d, hz) = disc::Str::open(w, info, &mut at, b)?;
            rate = hz;
            let fps = d.fps;
            (Form::Str(d), (fps, 1))
        }
        [b'S', b'M', b'K', b'2' | b'4', ..] => {
            let (all, step, flags) = (n(12) as u64 + (n(20) & 1) as u64, n(16) as i32, n(20));
            let step = if step < 0 { step.unsigned_abs() } else { step.unsigned_abs().saturating_mul(100) };
            let more = w.get(48, 56)?.to_vec();
            let tree = le(&more[4..8]);
            if all == 0 || all > 0xff_ffff || step == 0 || tree > 1 << 16 {
                return Err(BAD);
            }
            let sizes = 104;
            let mut extra = b[..4].to_vec();
            extra.extend(&more[8..24]);
            let trees = sizes + 5 * all;
            let mut tables = Vec::new();
            w.copy(trees, tree as u64, &mut tables)?;
            extra.extend(tables);
            picture(info, Video::Smacker, &extra, (size(n(4))?, size(n(8))?))?;
            if flags & 6 != 0 {
                info.sar = (1, 2);
            }
            let mut list = [Smack::default(); 7];
            for (i, s) in list.iter_mut().enumerate() {
                let v = le(&more[24 + 4 * i..28 + 4 * i]);
                let (hz, flags) = (v & 0xff_ffff, v >> 24);
                if hz == 0 {
                    continue;
                }
                let (ch, bits) = (1 + (flags >> 4 & 1), if flags & 32 != 0 { 16 } else { 8 });
                let packed = flags & 0x8c != 0;
                *s = Smack { there: true, sized: packed || bits == 8, each: ch * bits / 8 };
                if info.tracks.len() > 1 {
                    continue;
                }
                rate = hz;
                if packed {
                    let kind = if flags & 8 != 0 {
                        Rare::BinkRdft
                    } else if flags & 4 != 0 {
                        Rare::BinkDct
                    } else {
                        Rare::Smacker
                    };
                    sounds(info, rare(kind, hz, ch, bits as u8, &[]))?;
                } else {
                    let kind = if bits == 8 { pcm::Kind::Unsigned } else { pcm::Kind::Int };
                    values(info, hz, ch, kind, bits as u8 / 8)?;
                }
            }
            at.p = trees + tree as u64;
            let form = Form::Smacker { pictures: all, sizes, palette: [0; 768], painted: 0, sounds: list };
            (form, (100_000, step))
        }
        [b'B', b'I', b'K', version @ (b'b' | b'f'..=b'k'), ..] => {
            let (end, all) = (n(4) as u64 + 8, n(8) as u64);
            let mut extra = b[..4].to_vec();
            extra.extend(&b[36..40]);
            picture(info, Video::Bink, &extra, (size(n(20))?, size(n(24))?))?;
            let count = n(40);
            if all == 0 || all > 1_000_000 || count > 256 {
                return Err(BAD);
            }
            let mut p = 44 + 4 * (*version == b'k') as u64;
            let mut per = 1;
            if count > 0 {
                p += 4 * count as u64;
                let v = w.get(p, 4)?;
                let (hz, flags) = (le(&v[..2]), le(&v[2..4]));
                let ch = 1 + (flags >> 13 & 1);
                let kind = if flags & 0x1000 != 0 { Rare::BinkDct } else { Rare::BinkRdft };
                (rate, per) = (hz, 2 * ch);
                sounds(info, rare(kind, hz, ch, 16, &b[..4]))?;
                p += 8 * count as u64;
            }
            (Form::Bink { pictures: all, list: p, end: end.min(w.end), sounds: count, per }, (n(28), n(32)))
        }
        [b'T', b'H', b'P', 0, ..] => {
            let fps = f32::from_bits(m(16));
            if !(1.0..=240.0).contains(&fps) {
                return Err(BAD);
            }
            let parts = m(32) as u64;
            (at.p, at.end) = (m(40) as u64, m(24) as u64);
            let kinds = w.get(parts, 20)?.to_vec();
            let mut p = parts + 20;
            let mut sound = false;
            for kind in kinds[4..].iter().take(be(&kinds[..4]).min(16) as usize) {
                let v = w.get(p, 16)?;
                let v = [be(&v[..4]) as u32, be(&v[4..8]) as u32];
                match kind {
                    0 if info.tracks.is_empty() => {
                        picture(info, Video::Thp, &[], (size(v[0])?, size(v[1])?))?;
                        p += 8 + 4 * (m(4) == 0x11000) as u64;
                    }
                    1 if !sound && !info.tracks.is_empty() => {
                        (sound, rate) = (true, v[1]);
                        sounds(info, rare(Rare::Thp, v[1], v[0], 4, &[]))?;
                        p += 12;
                    }
                    _ => break,
                }
            }
            (Form::Thp { pictures: m(20) as u64, sound }, ((fps * 1000.0) as u32, 1000))
        }
        [b'L', b'2', _, _, ..] => {
            let mut p = 14;
            let (mut video, mut sound) = (255, 255);
            let (mut fps, mut both) = ((0, 0), false);
            let mut per = Per { head: 0, bytes: 1, frames: 0 };
            loop {
                let (kind, len) = (var(w, &mut p)?, var(w, &mut p)?);
                let v = w.get(p, len.min(16) as usize)?.to_vec();
                match kind {
                    0 => break,
                    1 | 3 if v.len() >= 10 && v[1] == 0 && video == 255 => {
                        let n = |at: usize| be(&v[at..at + 2]) as u32;
                        (video, fps) = (v[0], (n(2), n(4)));
                        picture(info, Video::Mobiclip, &[], (n(6) as u16, n(8) as u16))?;
                        // one for each eye in turn, the left one first
                        both = kind == 3 && v.get(12) == Some(&0);
                    }
                    2 if v.len() >= 6 && sound == 255 && video != 255 => {
                        let ch = v[5] as u32 + 1;
                        (sound, rate) = (v[0], be(&v[2..5]) as u32 + 1);
                        match v[1] {
                            0 => {
                                per = Per { head: 0, bytes: 40 * ch, frames: 256 };
                                sounds(info, rare(Rare::Fast, rate, ch, 0, &[]))?
                            }
                            1 => {
                                per = Per { head: 4 * ch, bytes: 128 * ch, frames: 256 };
                                sounds(info, rare(Rare::Moflex, rate, ch, 4, &[]))?
                            }
                            _ => {
                                per = Per { head: 0, bytes: 2 * ch, frames: 1 };
                                values(info, rate, ch, pcm::Kind::Int, 2)?
                            }
                        }
                    }
                    _ => {}
                }
                p += len as u64;
            }
            if both {
                if info.tracks.len() == 1 {
                    info.add(Track::new(1, Kind::Mute))?;
                }
                info.other = Some(info.add(Track::new(2, Kind::Picture(Video::Mobiclip)))?);
            }
            (Form::Moflex { video, sound, half: Default::default(), per, both }, fps)
        }
        [b'M', b'O', b'D', b'S', b'N', b'3', 10, 0, ..] => {
            let (list, keys) = (n(40) as u64, n(44));
            picture(info, Video::Mobiclip, &[], (size(n(12))?, size(n(16))?))?;
            // there is sound in it, but nobody has written down how it is packed
            info.add(Track::new(1, Kind::Mute))?;
            at.p = le(&w.get(list, 8)?[4..]) as u64;
            (Form::Mods { pictures: n(8) as u64, list, keys }, (n(20), 1 << 24))
        }
        [0x84, 0x10, 255, 255, 255, 255, fps, 0, ..] => {
            // what is in it shows only on the way
            let (mut p, mut channels) = (8, 0);
            for _ in 0..64 {
                let Ok(v) = w.get(p, 12) else { break };
                let (kind, len) = (le(&v[..2]), le(&v[2..6]) as u64);
                match kind {
                    0x1001 if info.tracks.is_empty() => {
                        picture(info, Video::Roq, &[], (le(&v[8..10]) as u16, le(&v[10..12]) as u16))?
                    }
                    0x1020 | 0x1021 if !info.tracks.is_empty() => {
                        (channels, rate) = (kind - 0x101f, 22_050);
                        sounds(info, rare(Rare::Roq, rate, channels, 16, &[]))?;
                        break;
                    }
                    _ => {}
                }
                p += 8 + len;
            }
            at.p = 8;
            (Form::Roq { channels }, (*fps as u32, 1))
        }
        [_, _, _, _, 0x11 | 0x12 | 0x30 | 0x44, 0xaf, ..] => {
            let mut extra = Vec::new();
            w.copy(0, 128, &mut extra)?;
            picture(info, Video::Flic, &extra, (le(&b[8..10]) as u16, le(&b[10..12]) as u16))?;
            let fli = b[4] == 0x11;
            let step = if n(16) == 0 { 5 } else { n(16) };
            // one kind is said to have a shorter head
            let short = le(&b[16..18]) == 0xf1fa;
            if short {
                info.tracks[0].extra.truncate(12);
            }
            // the last picture leads back to the first one
            info.duration =
                us(le(&b[6..8]) as u64 * if short { 5 } else { step as u64 }, if fli || short { 70 } else { 1000 });
            at.p = if short { 12 } else { 128 };
            (Form::Flic, (if fli || short { 70 } else { 1000 }, if short { 5 } else { step }))
        }
        [b'R', b'I', b'F', b'F', _, _, _, _, b'A', b'M', b'V', b' ', ..] => {
            let more = w.get(48, 512)?.to_vec();
            let n = |at: usize| le(&more[at..at + 4]);
            picture(info, Video::Amv, &[], (size(n(16))?, size(n(20))?))?;
            let fps = (n(24).max(1), 1);
            // the only description that has something in it
            let form = more.windows(8).rposition(|b| b == [b's', b't', b'r', b'f', 20, 0, 0, 0]).ok_or(BAD)? + 8;
            let form = more.get(form..form + 8).ok_or(BAD)?;
            rate = le(&form[4..]);
            sounds(info, rare(Rare::Amv, rate, le(&form[2..4]), 4, &[]))?;
            let movi = more.windows(4).position(|b| b == b"movi").ok_or(BAD)?;
            at.p = 48 + movi as u64 + 4;
            (Form::Amv, fps)
        }
        _ if b[0] <= 1 && Cdxl::read(b).is_ok() => {
            let c = Cdxl::read(b)?;
            picture(info, Video::Cdxl, &[], (be(&b[14..16]) as u16, be(&b[16..18]) as u16))?;
            let fps = if b[26] > 0 {
                (b[26] as u32, 1)
            } else if c.sound > 0 {
                (c.rate, (c.sound / c.channels) as u32)
            } else {
                (15, 1)
            };
            if c.sound > 0 {
                rate = c.rate;
                values(info, rate, c.channels as u32, pcm::Kind::Int, 1)?;
            }
            info.duration = us((w.end / c.all).saturating_mul(fps.1 as u64), fps.0);
            (Form::Cdxl, fps)
        }
        _ if (1..=1024).contains(&n(0)) && (1..=1024).contains(&n(4)) && n(12) <= 2 && n(16) <= 2 && w.end > 65556 => {
            let mut extra = Vec::new();
            w.copy(20, 65536, &mut extra)?;
            picture(info, Video::IdCin, &extra, (n(0) as u16, n(4) as u16))?;
            let per = (n(12) * n(16)).max(1);
            rate = n(8);
            let sound = (rate > 0).then(|| [rate / 14 * per, rate.div_ceil(14) * per]);
            if rate > 0 {
                let kind = if n(12) == 1 { pcm::Kind::Unsigned } else { pcm::Kind::Int };
                values(info, rate, n(16), kind, n(12) as u8)?;
            }
            at.p = 65556;
            (Form::IdCin { sound, per }, (14, 1))
        }
        _ => return Ok(None),
    };
    if fps.0 == 0 || fps.1 == 0 || info.tracks.is_empty() {
        return Err(BAD);
    }
    info.fps = if info.other.is_some() { (fps.0, fps.1 * 2) } else { fps };
    let all = match form {
        Form::Smacker { pictures, .. }
        | Form::Bink { pictures, .. }
        | Form::Thp { pictures, .. }
        | Form::Mods { pictures, .. } => pictures,
        _ => 0,
    };
    if all > 0 {
        info.duration = us(all.saturating_mul(fps.1 as u64), fps.0);
    }
    let mut game = Game { form, fps, rate };
    if info.duration == 0 {
        info.duration = length(&mut game, w, at)?;
    }
    if let Form::Smacker { painted, .. } = &mut game.form {
        *painted = 0;
    }
    Ok(Some(row::Reader::new(game, at)))
}
/// Those that do not tell how long they are: by the part of the file that the first pictures take
fn length(game: &mut Game, w: &mut Input<impl Source>, mut at: At) -> Res<i64> {
    let begin = at.p;
    let (mut n, mut end) = (0, 0);
    while n < 200 {
        match row::Row::step(game, w, &mut at, None) {
            Ok(Some(p)) if p.track == PICTURE => (n, end) = (n + 1, p.pts + p.duration),
            Ok(Some(_)) => {}
            Ok(None) => return Ok(end),
            Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
            Err(_) => break,
        }
    }
    let bytes = at.p.saturating_sub(begin).max(1);
    Ok((end as i128 * (w.end - begin) as i128 / bytes as i128).min(i64::MAX as i128) as i64)
}
