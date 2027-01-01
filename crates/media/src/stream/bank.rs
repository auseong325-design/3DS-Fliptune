// SPDX-License-Identifier: MIT
//! Recorded tracks, numbered in directory order. Only the selected description survives opening.
use super::*;
mod g1l;
mod nw;
mod utf;
mod ww;
use crate::{even, render::Beside, Part, Piece};
use alloc::{format, string::String};

const LIMIT: u64 = 10000;
const BAD: Error = Error::Bad("sound bank");
pub(crate) fn known(h: &[u8], name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("");
    nw::known(h)
        || nw::jaudio::known(h, name)
        || matches!(
            h.get(..4),
            Some(
                b"FSB3"
                    | b"G1L_"
                    | b"_L1G"
                    | b"FSB4"
                    | b"FSB5"
                    | b"AFS2"
                    | b"RWAR"
                    | b"CWAR"
                    | b"FWAR"
                    | b"CSAR"
                    | b"FSAR"
                    | b"RSAR"
                    | b"WBND"
                    | b"DNBW"
                    | b"SGXD"
                    | b"BKHD"
                    | b"AKPK"
            )
        )
        || h.starts_with(b"NUS3") && h.get(8..12) == Some(b"BANK")
        || ext.eq_ignore_ascii_case("sgb")
        || h.starts_with(b"KOVS") && ext.eq_ignore_ascii_case("kvs")
        || h.starts_with(b"RIFF") && h.get(8..12) == Some(b"FEV ")
        || h.starts_with(b"AFS\0") && ext.eq_ignore_ascii_case("afs")
        || h.starts_with(b"@UTF") && ["aax", "acb"].iter().any(|e| ext.eq_ignore_ascii_case(e))
        || matches!(h.get(..4), Some(b"RIFF" | b"RIFX"))
            && h.get(8..12) == Some(b"WAVE")
            && ext.eq_ignore_ascii_case("wem")
}
pub(crate) fn playable(e: &str) -> bool {
    matches!(
        e,
        "fsb"
            | "bank"
            | "fev"
            | "afs"
            | "aax"
            | "acb"
            | "bcseq"
            | "cseq"
            | "bfseq"
            | "fseq"
            | "brseq"
            | "rseq"
            | "bcwsd"
            | "cwsd"
            | "bcsar"
            | "bfsar"
            | "brsar"
            | "rwar"
            | "bcwar"
            | "bfwar"
            | "xwb"
            | "sgxd"
            | "sgd"
            | "sgh"
            | "sgb"
            | "kvs"
            | "nus3bank"
            | "bnk"
            | "pck"
            | "wem"
    )
}

#[derive(Clone, Copy, Default)]
enum Sound {
    #[default]
    File,
    Ware(u32),
    Mpeg,
    Pcm(u8, bool),
    Xbox,
    Xma(bool),
    Vorbis(u64, bool, bool),
    Wwise(bool),
    Ms(u32),
    Ps(u32),
    Dsp(u64, u32),
    Nine(u64),
    Opus(u64, u32, u32, bool),
    Unsupported,
}
#[derive(Clone, Copy, Default)]
struct Item {
    at: u64,
    len: u64,
    rate: u32,
    ch: u32,
    frames: u32,
    from: u32,
    to: u32,
    sound: Sound,
}

struct List {
    info: Info,
    first: Option<Item>,
    want: usize,
    count: usize,
    other: Option<Box<dyn Source>>,
}
impl List {
    fn add(&mut self, h: &Head, x: Item, title: String) -> Res<()> {
        let end = self.other.as_ref().map_or(h.w.len(), |s| s.len());
        if x.len == 0 || x.len > end.saturating_sub(x.at) {
            return Err(Error::Short);
        }
        if self.count >= LIMIT as usize {
            return Err(Error::TooBig);
        }
        self.count += 1;
        if self.count == self.want.max(1) {
            self.first = Some(x)
        }
        if self.want == 0 {
            let ms = duration(x.frames, x.rate, x.from, x.to);
            self.info.pieces.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.info.pieces.push(Piece { title, ms });
        }
        Ok(())
    }
}
fn duration(n: u32, rate: u32, from: u32, to: u32) -> u32 {
    if rate == 0 {
        return 0;
    }
    let frames = if from < to && to <= n { to as u64 * 2 - from as u64 + 8 * rate as u64 } else { n as u64 };
    (frames * 1000 / rate as u64).min(u32::MAX as u64) as u32
}
impl Head<'_> {
    pub(super) fn id(&mut self, p: u64) -> Res<[u8; 4]> {
        self.w.get(p, 4)?.try_into().map_err(|_| BAD)
    }
    fn count(&mut self, p: u64) -> Res<u64> {
        self.off(p).and_then(|n| if n > LIMIT { Err(Error::TooBig) } else { Ok(n) })
    }
    fn label(&mut self, p: u64, size: u64) -> Res<String> {
        let b = self.w.get(p, size.min(128) as usize)?;
        let b = b.split(|&x| x == 0).next().unwrap_or_default();
        Ok(ft_text::charset::decode(b, ft_text::charset::guess(b)))
    }
    pub(super) fn chunk(&mut self, mut p: u64, end: u64, key: &[u8; 4], pad: bool) -> Res<(u64, u64)> {
        for _ in 0..1024 {
            if p + 8 > end {
                break;
            }
            let n = self.off(p + 4)?;
            if n > end - p - 8 {
                return Err(Error::Short);
            }
            if &self.id(p)? == key {
                return Ok((p + 8, n));
            }
            p += 8 + n + if pad { n % 2 } else { 0 };
        }
        Err(Error::Missing)
    }
}
fn adjacent(name: &str, ext: &str, beside: Option<&dyn Beside>) -> Res<Box<dyn Source>> {
    let stem = name.rsplit('/').next().and_then(|s| s.rsplit_once('.')).ok_or(Error::Missing)?.0;
    let b = beside.ok_or(Error::Missing)?;
    b.open(&format!("{stem}.{ext}")).or_else(|_| b.open(&format!("{stem}.{}", ext.to_ascii_uppercase())))
}
fn list(s: File, name: &str, want: usize, beside: Option<&dyn Beside>) -> Res<List> {
    let end = s.len();
    if end > 1 << 40 {
        return Err(Error::TooBig);
    }
    let mut h = Head { w: Window::new(s, 16384), big: false };
    let mut l = List { info: Info::default(), first: None, want, count: 0, other: None };
    let key = h.id(0)?;
    match &key {
        b"G1L_" | b"_L1G" => g1l::read(&mut h, &mut l, key == *b"G1L_")?,
        b"FSB5" => fsb5(&mut h, &mut l, 0, end)?,
        b"FSB3" | b"FSB4" => fsb_old(&mut h, &mut l, key[3] == b'4')?,
        b"RIFF" if h.id(8)? == *b"FEV " => fev(&mut h, &mut l)?,
        b"AFS2" => awb(&mut h, &mut l, 0, end)?,
        b"AFS\0" => afs(&mut h, &mut l)?,
        b"NUS3" => nus(&mut h, &mut l)?,
        b"SGXD" => sg(&mut h, &mut l, name, beside)?,
        b"KOVS" => {
            if h.id(32)? != *b"OggS" {
                return Err(Error::Unsupported("encrypted KOVS"));
            }
            l.add(&h, Item { at: 32, len: end - 32, ..Default::default() }, String::new())?
        }
        _ if name.to_ascii_lowercase().ends_with(".sgb") => {
            let mut header = adjacent(name, "sgh", beside)?;
            let mut sub = Head { w: Window::new(&mut header, 16384), big: false };
            if sub.id(0)? != *b"SGXD" || sub.off(8)? != sub.w.len() || sub.d(12)? >> 31 != 0 {
                return Err(BAD);
            }
            sg(&mut sub, &mut l, name, beside)?;
            l.other = None;
        }
        b"WBND" | b"DNBW" => {
            xwb(&mut h, &mut l, key[0] == b'D')?;
            if want == 0 && l.info.pieces.iter().any(|p| p.title.is_empty()) {
                if let Ok(mut s) = adjacent(name, "xsb", beside) {
                    let _ = xsb(&mut l, &mut s);
                }
            }
        }
        b"RWAR" | b"CWAR" | b"FWAR" | b"CSAR" | b"FSAR" | b"RSAR" => nintendo_bank(&mut h, &mut l, 0, end, 0)?,
        b"BKHD" | b"AKPK" | b"RIFF" | b"RIFX" => wwise(&mut h, &mut l, 0, end)?,
        b"@UTF" => utf::read(&mut h, &mut l, name, beside)?,
        _ => return Err(BAD),
    }
    if l.first.is_none() {
        return Err(Error::Missing);
    }
    Ok(l)
}
pub(crate) fn probe(s: File, name: &str, beside: Option<&dyn Beside>) -> Res<Info> {
    let head = read::<4>(s, 0)?;
    if nw::known(&head) {
        return nw::probe(s, name, beside);
    }
    if nw::jaudio::known(&head, name) {
        let t = nw::jaudio::inspect(s, name, beside)?;
        return Ok(crate::second::told(&t, s.len(), Info::default()));
    }
    let mut list = list(s, name, 0, beside)?;
    let x = list.first.ok_or(BAD)?;
    let src: File = match list.other.as_mut() {
        Some(other) => other,
        None => s,
    };
    let i = match x.sound {
        Sound::Ware(i) => nw::archive::inspect(src, i, beside).map(|t| crate::second::told(&t, x.len, Info::default())),
        Sound::Mpeg => crate::frames::probe(&mut Part { src, at: x.at, len: x.len }, "a.mp3"),
        Sound::File => {
            let mut f = Part { src, at: x.at, len: x.len };
            let key = read::<4>(&mut f, 0)?;
            match &key {
                b"RIFF" | b"RIFX" => crate::wav::probe(&mut f, "a.wav"),
                b"OggS" => crate::ogg::probe(&mut f, "a.ogg"),
                _ => crate::second::probe(&mut f, "a"),
            }
        }
        _ => raw(src, x).map(|(t, _)| crate::second::told(&t, x.len, Info::default())),
    };
    let mut i = match i {
        Ok(i) => i,
        Err(_) if list.count > 1 => Info::default(),
        Err(e) => return Err(e),
    };
    i.album = list.info.album;
    let first = &mut list.info.pieces[0];
    if first.ms == 0 {
        first.ms = i.ms
    }
    if list.count == 1 {
        if !first.title.is_empty() {
            i.title = core::mem::take(&mut first.title)
        }
        i.ms = first.ms;
    } else {
        i.pieces = list.info.pieces;
        i.title.clear();
    }
    Ok(i)
}
pub(crate) fn open(mut s: Box<dyn Source>, name: &str, num: u16, beside: Option<&dyn Beside>) -> Res<Box<dyn Demux>> {
    let head = read::<4>(&mut s, 0)?;
    if nw::jaudio::known(&head, name) {
        if num > 1 {
            return Err(Error::Missing);
        }
        let (t, r) = nw::jaudio::open(&mut s, name, beside)?;
        return Ok(crate::second::owned(s, t, r));
    }
    if nw::known(&head) {
        let (t, r) = nw::open(&mut s, name, num, beside)?;
        return Ok(crate::second::owned(s, t, r));
    }
    let l = list(&mut s, name, num.max(1) as usize, beside)?;
    let x = l.first.ok_or(BAD)?;
    if let Some(other) = l.other {
        s = other
    }
    if let Sound::Ware(i) = x.sound {
        let (t, r) = nw::archive::open(&mut s, i, beside)?;
        return Ok(crate::second::owned(s, t, r));
    }
    if matches!(x.sound, Sound::File | Sound::Mpeg) {
        let mut f = Box::new(Part { src: s, at: x.at, len: x.len });
        if matches!(x.sound, Sound::Mpeg) {
            return crate::frames::open(f, "a.mp3");
        }
        return match &read::<4>(&mut f, 0)? {
            b"RIFF" | b"RIFX" => crate::wav::open(f, "a.wav"),
            b"OggS" => crate::ogg::open(f, "a.ogg"),
            _ => crate::second::open(f, "a"),
        };
    }
    let (t, r) = raw(&mut s, x)?;
    Ok(crate::second::owned(s, t, r))
}
fn raw(s: File, x: Item) -> Res<Track> {
    let Item { rate, ch, frames, sound, at, len, .. } = x;
    if !(1..=8).contains(&ch) || !(1000..=384000).contains(&rate) {
        return Err(BAD);
    }
    if let Sound::Xma(first) = sound {
        return crate::xma::bank(s, at, len, rate, ch, frames, first);
    }
    if let Sound::Pcm(n, big) = sound {
        if ch <= 2 && (x.to <= x.from || x.to > frames) {
            let bytes = if n == 6 { 1 } else { n.min(4) };
            let f = Format {
                kind: match n {
                    1 => Kind::Unsigned,
                    5 => Kind::Float,
                    _ => Kind::Int,
                },
                bytes,
                big_endian: big,
                channels: ch as u8,
            };
            let total = len / (ch * bytes as u32) as u64;
            if frames as u64 > total {
                return Err(Error::Short);
            }
            return crate::more::pieces(
                f,
                bytes * 8,
                rate,
                alloc::vec![(at, len)],
                Some(if frames > 0 { frames as u64 } else { total }),
            );
        }
    }
    let kind = match sound {
        Sound::Wwise(_) | Sound::Pcm(1 | 2 | 6, _) | Sound::Ps(_) | Sound::Dsp(..) => {
            let (code, block, big) = match sound {
                Sound::Pcm(n, big) => (
                    match n {
                        1 => Code::Unsigned,
                        6 => Code::P8,
                        _ => Code::P16,
                    },
                    if n == 2 { 2 } else { 1 },
                    big,
                ),
                Sound::Wwise(big) => (Code::Wwise, 36, big),
                Sound::Ps(b) => (Code::Vag, b, false),
                Sound::Dsp(_, b) => (Code::Dsp, b, true),
                _ => return Err(BAD),
            };
            let (u, w) = code.shape();
            if block == 0 || block > 1 << 24 || block % w != 0 {
                return Err(BAD);
            }
            let total = if frames == 0 {
                (len / ch as u64 / w as u64 * u as u64).try_into().map_err(|_| Error::TooBig)?
            } else {
                frames
            };
            let mut a = Layout {
                code,
                rate,
                total,
                inputs: ch,
                data: at,
                block,
                spb: block / w * u,
                big,
                start: x.from,
                end: x.to,
                ..Default::default()
            };
            a.slots(&[0, 1][..ch.min(2) as usize])?;
            let mut h = Head { w: Window::new(s, 1024), big };
            if let Sound::Dsp(p, _) = sound {
                for c in &mut a.channels {
                    h.coef(c, p + c.slot as u64 * 46, true)?
                }
            }
            return finish(a, at + len);
        }
        Sound::Pcm(n, big) => {
            let bytes = n.min(4);
            let (mut t, r) = even::Kind::new(Codec::Pcm, ch * bytes as u32, 1).packed(512).track(
                rate,
                ch,
                &[(at, len)],
                0,
                Some(frames as u64),
            )?;
            t.pcm = Some(Format {
                kind: if n == 5 { Kind::Float } else { Kind::Int },
                bytes,
                big_endian: big,
                channels: ch as u8,
            });
            t.bits = bytes * 8;
            return Ok((t, r));
        }
        Sound::Xbox if ch <= 2 => even::Kind::adpcm(7, 4, 36 * ch, 64),
        Sound::Ms(block) if ch <= 2 && block >= 7 * ch => even::Kind::adpcm(1, 4, block, (block / ch - 7) * 2 + 2),
        Sound::Opus(table, n, skip, big) => {
            let (mut t, r) = super::nx::packets(
                &mut Head { w: Window::new(s, 1024), big },
                at,
                len,
                skip,
                frames,
                ch,
                Some((table, n, big)),
            )?;
            super::compressed::mark(&mut t, x.from, x.to);
            return Ok((t, r));
        }
        Sound::Vorbis(v, wide, big) => return ww::open(s, x, v, wide, big),
        Sound::Nine(p) => {
            let mut extra = [0; 12];
            extra[0] = 1;
            s.read_full(p, &mut extra[4..8])?;
            crate::sony::nine(&extra)?
        }
        _ => return Err(Error::Unsupported("bank encoding")),
    };
    kind.track(rate, ch, &[(at, len)], 0, Some(frames as u64))
}

fn fsb5(h: &mut Head, l: &mut List, base: u64, end: u64) -> Res<()> {
    if h.id(base)? != *b"FSB5" {
        return Err(BAD);
    }
    let (mut p, flags) = match h.d(base + 4)? {
        0 => (base + 64, 0),
        1 => (base + 60, h.d(base + 32)?),
        _ => return Err(BAD),
    };
    let n = h.count(base + 8)?;
    let names = p + h.off(base + 12)?;
    let data = names + h.off(base + 16)?;
    let stop = data + h.off(base + 20)?;
    let ty = h.d(base + 24)?;
    if stop > end || names < p + n * 8 || names != data && data < names + 4 * n {
        return Err(BAD);
    }
    let mut strings = ft_base::Pane::default();
    let mut offsets = ft_base::Pane::default();
    for i in 0..n {
        let bits = Rd::new(h.w.get(p, 8)?).u64le()?;
        let mut x = Item {
            at: data + ((bits >> 7) & 0x7ffffff) * 32,
            frames: (bits >> 34) as u32,
            ch: [1, 2, 6, 8][(bits as usize >> 5) & 3],
            rate: *[4000, 8000, 11000, 11025, 16000, 22050, 24000, 32000, 44100, 48000, 96000]
                .get((bits as usize >> 1) & 15)
                .ok_or(BAD)?,
            ..Default::default()
        };
        p += 8;
        let mut more = bits & 1 != 0;
        let mut extra = 0;
        for _ in 0..64 {
            if !more {
                break;
            }
            let f = h.d(p)?;
            p += 4;
            let len = ((f >> 1) & 0xffffff) as u64;
            if p + len > names {
                return Err(BAD);
            }
            match f >> 25 {
                1 if len >= 1 => x.ch = h.b(p)? as u32,
                2 if len >= 4 => x.rate = h.d(p)?,
                3 if len >= 4 => {
                    x.from = h.d(p)?;
                    x.to = if len >= 8 { h.d(p + 4)?.saturating_add(1).min(x.frames) } else { x.frames }
                }
                7 if len >= 46 * x.ch as u64 => extra = p,
                9 if len >= 4 => extra = p,
                _ => (),
            }
            p += len;
            more = f & 1 != 0;
        }
        if more || p > names || x.ch == 0 || x.ch > 32 {
            return Err(BAD);
        }
        let next = if i + 1 == n { stop } else { data + ((Rd::new(h.w.get(p, 8)?).u64le()? >> 7) & 0x7ffffff) * 32 };
        if next > stop || next <= x.at {
            return Err(BAD);
        }
        x.len = next - x.at;
        let plane = (x.len / x.ch as u64) as u32;
        x.sound = match ty {
            1..=5 => Sound::Pcm(ty as u8, flags & 1 != 0),
            6 if extra != 0 && (flags & 2 != 0 || x.ch == 1) => Sound::Dsp(extra, if x.ch == 1 { 8 } else { plane }),
            7 => Sound::Xbox,
            8 => Sound::Ps(if flags & 2 != 0 { plane } else { 16 }),
            10 => Sound::Xma(false),
            11 if x.ch <= 2 => Sound::Mpeg,
            13 if extra != 0 => Sound::Nine(extra),
            _ => Sound::Unsupported,
        };
        let mut title = String::new();
        if names != data && l.want == 0 {
            h.w.exchange(&mut offsets);
            let at = names + h.off(names + i * 4)?;
            h.w.exchange(&mut offsets);
            h.w.exchange(&mut strings);
            if at >= data {
                return Err(BAD);
            }
            title = h.label(at, data - at)?;
            h.w.exchange(&mut strings)
        }
        l.add(h, x, title)?
    }
    Ok(())
}
fn fsb_old(h: &mut Head, l: &mut List, four: bool) -> Res<()> {
    let n = h.count(4)?;
    let flags = h.d(20)?;
    if flags & 4 != 0 {
        return Err(Error::Unsupported("locked bank"));
    }
    let mut p = if four { 48 } else { 24 };
    let mut data = p + h.off(8)?;
    let hd = data;
    let end = data + h.off(12)?;
    if end > h.w.len() {
        return Err(Error::Short);
    }
    let mut x = Item::default();
    let mut mode = 0;
    for i in 0..n {
        let mut title = String::new();
        if i > 0 && flags & 2 != 0 {
            x.frames = h.d(p)?;
            x.len = h.off(p + 4)?;
            x.to = 0;
            p += 8;
        } else {
            let size = h.h(p)? as u64;
            if size < 64 {
                return Err(BAD);
            }
            title = h.label(p + 2, 30)?;
            mode = h.d(p + 48)?;
            x.ch = h.h(p + 62)?;
            x.rate = h.d(p + 52)?;
            x.frames = h.d(p + 32)?;
            x.len = h.off(p + 36)?;
            if mode & 2 != 0 {
                x.from = h.d(p + 40)?;
                x.to = h.d(p + 44)?.saturating_add(1).min(x.frames)
            } else {
                x.to = 0
            }
            x.sound = if mode & 0x400000 != 0 {
                Sound::Xbox
            } else if mode & 0x800000 != 0 {
                Sound::Ps(16)
            } else if mode & 0x2000000 != 0 && x.ch == 1 && size >= 126 {
                Sound::Dsp(p + 80, 8)
            } else if mode & 0x1000000 != 0 {
                Sound::Xma(!four)
            } else if mode & 0x10000200 != 0 && x.ch <= 2 && flags & 0x60 == 0 {
                Sound::Mpeg
            } else if mode & 0x18000200 != 0 || flags & 16 != 0 && x.ch > 1 {
                Sound::Unsupported
            } else {
                Sound::Pcm(
                    if mode & 8 == 0 {
                        2
                    } else if mode & 128 != 0 {
                        1
                    } else {
                        6
                    },
                    flags & 8 != 0,
                )
            };
            p += size;
        }
        if mode & 0x8000 == 0 {
            x.at = data;
            data += x.len;
            if flags & 64 != 0 {
                data = data.next_multiple_of(32)
            }
        }
        if p > hd || x.at + x.len > end {
            return Err(BAD);
        }
        l.add(h, x, title)?
    }
    Ok(())
}
fn fev(h: &mut Head, l: &mut List) -> Res<()> {
    let end = h.w.len();
    let v = h.d(20)?;
    let (p, n) = h.chunk(12, end, b"LIST", true)?;
    if h.id(p)? != *b"PROJ" || h.id(p + 4)? != *b"BNKI" {
        return Err(BAD);
    }
    let (q, len) = h.chunk(p + 4, p + n, b"SNDH", false).or_else(|_| {
        let (q, size) = h.chunk(p + 4, p + n, b"LIST", false)?;
        h.chunk(q + 4, q + size, b"SNDH", false)
    })?;
    let step = if v <= 40 { 4 } else { 8 };
    let count = len.saturating_sub(4) / step;
    if count > 256 {
        return Err(Error::TooBig);
    }
    for k in 0..count {
        let z = q + 4 + k * step;
        let off = h.off(z)?;
        let stop = if step == 8 { off + h.off(z + 4)? } else { end };
        if stop > end {
            return Err(BAD);
        }
        fsb5(h, l, off, stop)?
    }
    Ok(())
}
fn awb(h: &mut Head, l: &mut List, p: u64, end: u64) -> Res<()> {
    let width = h.b(p + 5)? as u64;
    let ids = h.h(p + 6)? as u64;
    let n = h.count(p + 8)?;
    let align = h.h(p + 12)? as u64;
    if !matches!(width, 2 | 4) || !matches!(ids, 2 | 4) || align == 0 || h.h(p + 14)? != 0 {
        return Err(BAD);
    }
    let table = p + 16 + n * ids;
    let off = |h: &mut Head, i: u64| if width == 2 { h.h(table + i * 2).map(u64::from) } else { h.off(table + i * 4) };
    for i in 0..n {
        let at = p + off(h, i)?.next_multiple_of(align);
        let next = p + off(h, i + 1)?;
        if at < table + (n + 1) * width || next > end || next <= at {
            return Err(BAD);
        }
        l.add(h, Item { at, len: next - at, ..Default::default() }, String::new())?
    }
    Ok(())
}
fn afs(h: &mut Head, l: &mut List) -> Res<()> {
    let n = h.count(4)?;
    let dir = 8 + n * 8;
    let names = if h.off(8)? >= dir + 8 { h.off(dir)? } else { 0 };
    let mut strings = ft_base::Pane::default();
    for i in 0..n {
        let at = h.off(8 + i * 8)?;
        let len = h.off(12 + i * 8)?;
        if len == 0 {
            continue;
        }
        if at < dir {
            return Err(BAD);
        }
        let mut title = String::new();
        if names != 0 && names + n * 48 <= h.w.len() {
            h.w.exchange(&mut strings);
            title = h.label(names + i * 48, 32)?;
            h.w.exchange(&mut strings)
        }
        l.add(h, Item { at, len, ..Default::default() }, title)?
    }
    Ok(())
}
fn nus(h: &mut Head, l: &mut List) -> Res<()> {
    let end = h.w.len();
    let start = 20 + h.off(16)?;
    let (t, n) = h.chunk(start, end, b"TONE", false)?;
    let (data, size) = h.chunk(start, end, b"PACK", false)?;
    for k in 0..h.count(t)? {
        let mut p = t + h.off(t + 4 + k * 8)?;
        let len = h.off(t + 8 + k * 8)?;
        if len <= 12 {
            continue;
        }
        let stop = p + len;
        if stop > t + n {
            return Err(BAD);
        }
        p += if h.b(p + 7)? & 128 != 0 { 12 } else { 8 };
        let chars = h.b(p)? as u64;
        let title = h.label(p + 1, chars)?;
        p += (chars + 1).next_multiple_of(4);
        if p + 16 > stop || h.d(p + 4)? != 8 {
            continue;
        }
        let at = data + h.off(p + 8)?;
        let len = h.off(p + 12)?;
        if at + len > data + size {
            return Err(BAD);
        }
        if len != 0 {
            l.add(h, Item { at, len, ..Default::default() }, title)?
        }
    }
    Ok(())
}
fn sg(h: &mut Head, l: &mut List, name: &str, beside: Option<&dyn Beside>) -> Res<()> {
    let end = h.off(8)?;
    let split = end == h.w.len() && h.d(12)? >> 31 == 0;
    let data = if split {
        l.other = Some(adjacent(name, "sgb", beside)?);
        0
    } else {
        end
    };
    let (p, size) = h.chunk(16, end, b"WAVE", false)?;
    let n = h.count(p + 4)?;
    if 8 + n * 56 > size {
        return Err(BAD);
    }
    for k in 0..n {
        let q = p + 8 + k * 56;
        let label = h.off(q + 4)?;
        let title = if label == 0 { String::new() } else { h.label(label, end.checked_sub(label).ok_or(BAD)?)? };
        let mut len = h.off(q + 44)?;
        let ch = h.b(q + 9)? as u32;
        let sound = match h.b(q + 8)? {
            1 => Sound::Pcm(2, true),
            2 | 4 => Sound::File,
            3 if split => Sound::Ps(16),
            3 => {
                let b = len as u32;
                len *= ch as u64;
                Sound::Ps(b)
            }
            _ => Sound::Unsupported,
        };
        let x = Item {
            at: data + h.off(q + 48)?,
            len,
            ch,
            rate: h.d(q + 12)?,
            frames: h.d(q + 32)?,
            from: h.d(q + 36)?,
            to: h.d(q + 40)?,
            sound,
        };
        l.add(h, x, title)?
    }
    Ok(())
}
fn xwb(h: &mut Head, l: &mut List, big: bool) -> Res<()> {
    h.big = big;
    let version = h.d(4)?;
    if !(35..=46).contains(&version) {
        return Err(Error::Unsupported("XACT version"));
    }
    let q = if version > 41 { 12 } else { 8 };
    let b = h.off(q)?;
    let table = h.off(q + 8)?;
    let names = h.off(q + if version <= 38 { 16 } else { 24 })?;
    let data = h.off(q + 32)?;
    let size = h.off(q + 36)?;
    let n = h.count(b + 4)?;
    let compact = h.d(b)? & 0x20000 != 0;
    let step = h.off(b + 72)?;
    let stride = h.off(b + 76)?;
    let align = h.off(b + 80)?;
    l.info.album = h.label(b + 8, 64)?;
    if step < if compact { 4 } else { 24 } || step * n > h.off(q + 12)? || data + size > h.w.len() {
        return Err(BAD);
    }
    for i in 0..n {
        let p = table + i * step;
        let (fmt, at, len, frames, from, to) = if compact {
            let v = h.off(p)?;
            let a = (v & 0x1fffff) * align;
            let next = if i + 1 == n { size } else { (h.off(p + step)? & 0x1fffff) * align };
            (h.d(b + 84)?, a, next.checked_sub(a + (v >> 21)).ok_or(BAD)?, 0, 0, 0)
        } else {
            let from = h.d(p + 16)?;
            (h.d(p + 4)?, h.off(p + 8)?, h.off(p + 12)?, h.d(p)? >> 4, from, from.saturating_add(h.d(p + 20)?))
        };
        if at + len > size {
            return Err(BAD);
        }
        let ch = (fmt >> 2) & 7;
        let rate = (fmt >> 5) & 0x3ffff;
        let sound = match fmt & 3 {
            0 => Sound::Pcm(1 + (fmt >> 31) as u8, big),
            1 => Sound::Xma(version <= 38),
            2 => Sound::Ms((((fmt >> 23) & 255) + 22) * ch),
            _ => Sound::Unsupported,
        };
        let title = if names > 0 && stride != 0 { h.label(names + i * stride, stride)? } else { String::new() };
        l.add(h, Item { at: data + at, len, ch, rate, frames, from, to, sound }, title)?
    }
    Ok(())
}

fn nintendo_bank(h: &mut Head, l: &mut List, base: u64, end: u64, depth: u8) -> Res<()> {
    if depth > 2 || end > h.w.len() {
        return Err(BAD);
    }
    let id = h.id(base)?;
    let rev = id[0] == b'R';
    let wave = id[1] == b'W';
    h.big = false;
    h.big = rev || h.h(base + 4)? == 0xfffe;
    let big = h.big;
    let mut dir = 0;
    let mut strings = 0;
    let mut data = 0;
    let mut stop = 0;
    let step = if rev { 8 } else { 12 };
    for j in 0..h.h(base + if rev { 14 } else { 16 })?.min(16) {
        let p = base + if rev { 16 } else { 24 } + j as u64 * step;
        let at = base + h.off(p)?;
        let size = h.off(p + 4)?;
        if at + size > end || size < 8 {
            return Err(BAD);
        }
        match &h.id(at)? {
            b"TABL" | b"INFO" => dir = at + 8,
            b"STRG" | b"SYMB" => strings = at + 8,
            b"DATA" | b"FILE" => {
                data = at;
                stop = at + size
            }
            _ => (),
        }
    }
    if dir == 0 || data == 0 {
        return Err(BAD);
    }
    if wave {
        let origin = data + if rev { 0 } else { 8 };
        for i in 0..h.count(dir)? {
            let p = dir + 4 + i * 12;
            let at = origin + h.off(p + 4)?;
            let len = h.off(p + 8)?;
            if at + len > stop {
                return Err(BAD);
            }
            l.add(h, Item { at, len, ..Default::default() }, String::new())?
        }
        return Ok(());
    }
    if depth > 0 {
        return Err(BAD);
    }
    let mut names =
        if l.want == 0 { sound_names(h, dir, strings, end, rev).unwrap_or_default() } else { Names::default() };
    // Revolution stores groups with separate headers and wave bodies.
    if rev {
        let mut budget = LIMIT;
        let groups = dir + h.off(dir + 36)?;
        for i in 0..h.count(groups)? {
            let g = dir + h.off(groups + 8 + i * 8)?;
            let headers = h.off(g + 16)?;
            let sounds = h.off(g + 24)?;
            let files = dir + h.off(g + 36)?;
            let count = h.count(files)?;
            budget = budget.checked_sub(count).ok_or(Error::TooBig)?;
            for k in 0..count {
                let f = dir + h.off(files + 8 + k * 8)?;
                for (pos, origin) in [(4, headers), (12, sounds)] {
                    let at = origin + h.off(f + pos)?;
                    let len = h.off(f + pos + 4)?;
                    if len >= 32 && at >= data && at + len <= stop {
                        let start = l.count;
                        member(h, l, at, len)?;
                        h.big = big;
                        let id = h.d(f)?;
                        names.assign(h, l, start, id)
                    }
                }
            }
        }
    } else {
        // Some writers include an extra reference. Select the file table by its type.
        let mut table = dir + 6 * 8;
        for j in 0..8 {
            let p = dir + j * 8;
            if h.h(p)? == 0x2106 {
                table = p;
                break;
            }
        }
        let files = dir + h.off(table + 4)?;
        for i in 0..h.count(files)? {
            let f = files + h.off(files + 8 + i * 8)?;
            if !matches!(h.h(f)?, 0x220c | 0x220d) {
                continue;
            }
            let r = f + h.off(f + 4)?;
            let at = data + 8 + h.off(r + 4)?;
            let len = h.off(r + 8)?;
            if at + len <= stop && len >= 32 {
                let start = l.count;
                member(h, l, at, len)?;
                h.big = big;
                names.assign(h, l, start, i as u32)
            }
        }
    }
    drop(names);
    // A malformed optional sequence list must not hide previously supported recordings.
    if let Err(e) = nw::archive::append(h, l, dir, strings, data, stop, id[0]) {
        if l.first.is_none() || e == Error::NoMemory {
            return Err(e);
        }
    }
    Ok(())
}
fn member(h: &mut Head, l: &mut List, at: u64, len: u64) -> Res<()> {
    match &h.id(at)? {
        b"RWAR" | b"CWAR" | b"FWAR" => nintendo_bank(h, l, at, at + len, 1),
        b"RWAV" | b"CWAV" | b"FWAV" | b"RSTM" | b"CSTM" | b"FSTM" => {
            l.add(h, Item { at, len, ..Default::default() }, String::new())
        }
        _ => Ok(()),
    }
}

fn wwise(h: &mut Head, l: &mut List, p: u64, end: u64) -> Res<()> {
    match &h.id(p)? {
        b"BKHD" => {
            h.big = h.d(p + 4)? > 0xffff;
            let (t, n) = h.chunk(p, end, b"DIDX", false)?;
            let (a, len) = h.chunk(p, end, b"DATA", false)?;
            if n % 12 != 0 || n / 12 > LIMIT {
                return Err(BAD);
            }
            let big = h.big;
            for k in 0..n / 12 {
                let q = t + 12 * k;
                let id = h.d(q)?;
                let off = a + h.off(q + 4)?;
                let size = h.off(q + 8)?;
                if off + size > a + len {
                    return Err(BAD);
                }
                if size >= 12 {
                    let x = if l.want.max(1) != l.count + 1 && (l.want != 0 || n / 12 > 128) {
                        Item { at: off, len: size, ..Default::default() }
                    } else {
                        wem(h, off, off + size).unwrap_or(Item {
                            at: off,
                            len: size,
                            sound: Sound::Unsupported,
                            ..Default::default()
                        })
                    };
                    h.big = big;
                    l.add(h, x, format!("{id}"))?
                }
            }
        }
        b"AKPK" => {
            h.big = h.d(8)? != 1;
            if h.d(8)? != 1 {
                return Err(BAD);
            }
            let table = p + 28 + h.off(12)? + h.off(16)?;
            let stop = p + 8 + h.off(4)?;
            let n = h.count(table)?;
            if n == 0 || table + 4 + 20 * n > stop || stop > end {
                return Err(BAD);
            }
            let big = h.big;
            for k in 0..n {
                let q = table + 4 + k * 20;
                let id = h.d(q)?;
                let at = h.off(q + 4)? * h.off(q + 12)?;
                let len = h.off(q + 8)?;
                if at < stop || at > end || len > end - at {
                    return Err(BAD);
                }
                let x = if l.want.max(1) != l.count + 1 && (l.want != 0 || n > 128) {
                    Item { at, len, ..Default::default() }
                } else {
                    wem(h, at, at + len).unwrap_or(Item { at, len, sound: Sound::Unsupported, ..Default::default() })
                };
                h.big = big;
                l.add(h, x, format!("{id}"))?
            }
        }
        _ => {
            let x = wem(h, p, end)?;
            l.add(h, x, String::new())?
        }
    }
    Ok(())
}
fn wem(h: &mut Head, p: u64, end: u64) -> Res<Item> {
    h.big = match &h.id(p)? {
        b"RIFF" => false,
        b"RIFX" => true,
        _ => return Err(BAD),
    };
    if h.id(p + 8)? != *b"WAVE" {
        return Err(BAD);
    }
    let (f, n) = h.chunk(p + 12, end, b"fmt ", true)?;
    let (at, len) = h.chunk(p + 12, end, b"data", true)?;
    if n < 16 {
        return Err(BAD);
    }
    let ch = h.h(f + 2)?;
    let rate = h.d(f + 4)?;
    if !(1..=8).contains(&ch) {
        return Err(BAD);
    }
    let block = h.h(f + 12)?;
    let bits = h.h(f + 14)?;
    let mut frames = 0;
    let sound = match h.h(f)? {
        1 | 0xfffe if matches!(bits, 8 | 16 | 24 | 32) => {
            frames = (len / ch as u64 / (bits / 8) as u64) as u32;
            Sound::Pcm((bits / 8) as u8, h.big)
        }
        2 | 0x69 if block == 36 * ch && bits == 4 => {
            frames = (len / block as u64 * 64).try_into().map_err(|_| Error::TooBig)?;
            Sound::Wwise(h.big)
        }
        0x3041 if n >= 36 && h.b(f + 34)? == 1 => {
            frames = h.d(f + 24)?;
            let count = h.d(f + 28)?;
            let skip = h.h(f + 32)?;
            let (table, size) = h.chunk(p + 12, end, b"seek", true)?;
            if count > 1_000_000 || count as u64 * 2 > size {
                return Err(BAD);
            }
            Sound::Opus(table, count, skip, h.big)
        }
        0xfffc if n >= 32 => {
            frames = h.d(f + 28)?;
            Sound::Nine(f + 24)
        }
        0xffff => {
            let (v, size) =
                h.chunk(p + 12, end, b"vorb", true).map_err(|_| Error::Unsupported("Wwise Vorbis setup"))?;
            if !matches!(size, 0x28 | 0x2c | 0x34) {
                return Err(Error::Unsupported("Wwise Vorbis setup"));
            }
            frames = h.d(v)?;
            Sound::Vorbis(v, size != 0x34, h.big)
        }
        _ if !h.big => return Ok(Item { at: p, len: end - p, ..Default::default() }),
        _ => Sound::Unsupported,
    };
    let (mut from, mut to) = (0, 0);
    if let Ok((m, size)) = h.chunk(p + 12, end, b"smpl", true) {
        if size >= 60 && h.d(m + 28)? == 1 {
            from = h.d(m + 44)?;
            to = h.d(m + 48)?.saturating_add(1)
        }
    }
    Ok(Item { at, len, rate, ch, frames, from, to, sound })
}

fn xsb(l: &mut List, s: File) -> Res<()> {
    let mut h = Head { w: Window::new(s, 16384), big: false };
    h.big = match &h.id(0)? {
        b"SDBK" => false,
        b"KBDS" => true,
        _ => return Err(BAD),
    };
    if !(42..=46).contains(&h.h(4)?) {
        return Err(BAD);
    }
    let n = h.h(19)? as u64;
    if n > LIMIT {
        return Err(Error::TooBig);
    }
    let banks = h.off(58)?;
    let mut bank = None;
    for j in 0..h.b(27)? {
        let title = h.label(banks + 64 * j as u64, 64)?;
        if title.eq_ignore_ascii_case(&l.info.album) {
            bank = Some(j);
            break;
        }
    }
    let bank = bank.ok_or(Error::Missing)?;
    let cues = h.off(34)?;
    let names = h.off(66)?;
    if cues + n * 5 > h.w.len() || names + n * 6 > h.w.len() {
        return Err(Error::Short);
    }
    for j in 0..n {
        let sound = h.off(cues + 5 * j + 1)?;
        if h.b(sound)? & 1 != 0 || h.b(sound + 11)? != bank {
            continue;
        }
        let k = h.h(sound + 9)? as usize;
        let Some(piece) = l.info.pieces.get_mut(k) else { continue };
        if piece.title.is_empty() {
            let at = h.off(names + j * 6)?;
            piece.title = h.label(at, h.w.len().saturating_sub(at))?
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

// The sound table names a file by number. A sequence or player can occur between two streams.
// The file number alone need not be unique. Store bounded references, not one
// decoded String per alias, and use the earliest nonempty row in the sound table.
struct NameRef {
    at: u64,
    file: u32,
    order: u16,
    len: u8,
}
#[derive(Default)]
struct Names {
    refs: Vec<NameRef>,
    pane: ft_base::Pane,
}
fn sound_names(h: &mut Head, dir: u64, strings: u64, end: u64, rev: bool) -> Res<Names> {
    let mut names = Names::default();
    if strings == 0 {
        return Ok(names);
    }
    let voices = dir + h.off(dir + 4)?;
    let n = h.count(voices)?;
    if voices + 4 + 8 * n > end {
        return Err(BAD);
    }
    let table = strings + h.off(strings + if rev { 0 } else { 4 })?;
    let labels = h.count(table)?;
    names.refs.try_reserve_exact(n as usize).map_err(|_| Error::NoMemory)?;
    for i in 0..n {
        let p = (if rev { dir } else { voices }) + h.off(voices + 8 + 8 * i)?;
        if p + 28 > end {
            continue;
        }
        let (file, key) = if rev {
            (h.d(p + 4)?, h.off(p)?)
        } else {
            if h.d(p + 20)? & 1 == 0 {
                continue;
            }
            (h.d(p)?, h.off(p + 24)?)
        };
        if key >= labels {
            continue;
        }
        h.w.exchange(&mut names.pane);
        let (at, len) = if rev {
            (strings + h.off(table + 4 + key * 4)?, 128)
        } else {
            let item = table + 4 + key * 12;
            (table + h.off(item + 4)?, h.off(item + 8)?)
        };
        let len = len.min(end.saturating_sub(at)).min(128) as u8;
        if len > 0 && h.b(at)? != 0 {
            names.refs.push(NameRef { at, file, order: i as u16, len });
        }
        h.w.exchange(&mut names.pane);
    }
    names.refs.sort_unstable_by_key(|n| (n.file, n.order));
    Ok(names)
}
impl Names {
    fn assign(&mut self, h: &mut Head, l: &mut List, start: usize, id: u32) {
        if l.want == 0 && l.count == start + 1 {
            let i = self.refs.partition_point(|n| n.file < id);
            if let Some(n) = self.refs.get(i).filter(|n| n.file == id) {
                h.w.exchange(&mut self.pane);
                if let Ok(title) = h.label(n.at, n.len as u64) {
                    l.info.pieces[start].title = title;
                }
                h.w.exchange(&mut self.pane);
            }
        }
    }
}
