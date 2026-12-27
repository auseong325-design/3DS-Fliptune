// SPDX-License-Identifier: MIT
//! WAV with its large relatives RF64 and BW64, and AIFF: chunks with a name and a length, one of them full of sound.
use crate::pcm::{self, Format, Kind};
use crate::{ac3, frames, id3, second, Codec, Demux, Info, Packet, Part, Stream};
use alloc::{boxed::Box, vec::Vec};
use ft_base::{Error, Rd, Res, Source, Window};
use id3::{Key, Tags};

/// Frames in one packet
const PACKET: u32 = 1024;

#[derive(Default)]
struct Found {
    format: Option<Format>,
    /// MP3 with a WAV header in front
    mp3: bool,
    rate: u32,
    bits: u8,
    /// Frames as AIFF counts them
    frames: Option<u64>,
    /// Where the sound lies, and its bytes
    at: u64,
    len: u64,
}
impl Found {
    fn wav(&mut self, b: &[u8]) -> Res<()> {
        let mut r = Rd::new(b);
        let (mut tag, ch) = (r.u16le()?, r.u16le()?);
        self.rate = r.u32le()?;
        r.skip(4)?;
        let (block, mut bits) = (r.u16le()?, r.u16le()?);
        let mut whole = bits.div_ceil(8);
        // The size of a frame is more trustworthy: 24 bits often sit in 4 bytes, at the upper end.
        if ch > 0 && block % ch == 0 && block / ch >= whole {
            whole = block / ch;
        }
        if tag == 0xFFFE {
            r.skip(2)?;
            let valid = r.u16le()?;
            bits = if valid > 0 && valid <= bits { valid } else { bits };
            r.skip(4)?;
            tag = r.u16le()?;
        }
        self.mp3 = matches!(tag, 0x50 | 0x55);
        let kind = match tag {
            1 if whole == 1 => Kind::Unsigned,
            1 => Kind::Int,
            3 => Kind::Float,
            6 => Kind::ALaw,
            7 => Kind::MuLaw,
            _ => return Ok(()),
        };
        self.set(kind, whole, false, ch, bits);
        Ok(())
    }
    fn aiff(&mut self, b: &[u8]) -> Res<()> {
        let mut r = Rd::new(b);
        let (ch, frames, bits) = (r.u16be()?, r.u32be()?, r.u16be()?);
        self.frames = Some(frames as u64).filter(|&n| n > 0);
        // 80 bit floating point
        let (power, value) = (r.u16be()?, r.u64be()?);
        self.rate = match 16446u32.checked_sub(power as u32) {
            Some(down @ 1..=63) => (((value >> (down - 1)) + 1) >> 1).min(u32::MAX as u64) as u32,
            _ => 0,
        };
        let mut whole = bits.div_ceil(8);
        let pack = r.array::<4>().unwrap_or(*b"NONE");
        let (kind, little) = match &pack {
            b"NONE" | b"twos" | b"in24" | b"in32" => (Kind::Int, false),
            b"sowt" | b"42ni" | b"23ni" => (Kind::Int, true),
            b"raw " => (Kind::Unsigned, false),
            b"fl32" | b"FL32" | b"fl64" | b"FL64" => (Kind::Float, false),
            b"alaw" | b"ALAW" => (Kind::ALaw, false),
            b"ulaw" | b"ULAW" => (Kind::MuLaw, false),
            _ => return Ok(()),
        };
        match (kind, &pack[2..]) {
            (Kind::ALaw | Kind::MuLaw, _) => whole = 1,
            (Kind::Float, size) => whole = if size == b"64" { 8 } else { 4 },
            _ => {}
        }
        self.set(kind, whole, !little, ch, bits);
        Ok(())
    }
    fn set(&mut self, kind: Kind, bytes: u16, big_endian: bool, channels: u16, bits: u16) {
        let small = |v: u16| v.min(255) as u8;
        self.format = Some(Format { kind, bytes: small(bytes), big_endian, channels: small(channels) });
        self.bits = match kind {
            Kind::ALaw | Kind::MuLaw => 0,
            _ => small(bits),
        };
    }
    /// Music for a DTS decoder, dressed up as PCM
    fn dts(&self, src: &mut dyn Source) -> Res<Option<second::Track>> {
        let cd = |f: &Format| (f.kind, f.bytes, f.big_endian, f.channels) == (Kind::Int, 2, false, 2);
        if !self.format.as_ref().is_some_and(cd) {
            return Ok(None);
        }
        let end = self.at + self.len;
        let Some(at) = ac3::disguised(src, self.at, end)? else { return Ok(None) };
        ac3::spaced(src, at, (end, 4), None).map(Some)
    }
    /// The format, bytes of one frame, and how many there are; or why this cannot be played
    fn plain(&self) -> Res<(Format, u32, u64)> {
        let f = self.format.filter(pcm::known).ok_or(Error::Unsupported("sound in wav"))?;
        if !(1000..=768_000).contains(&self.rate) {
            return Err(Error::Bad("rate"));
        }
        let block = f.bytes as u32 * f.channels as u32;
        Ok((f, block, (self.len / block as u64).min(self.frames.unwrap_or(u64::MAX))))
    }
}

/// Goes from chunk to chunk; without `tags` only as far as it must.
fn find(src: &mut dyn Source, mut tags: Option<&mut Tags>) -> Res<Found> {
    let end = src.len();
    let mut w = Window::new(src, 16 << 10);
    let aiff = w.get(0, 4)? == b"FORM";
    let number = |b: &[u8]| {
        let b = [b[0], b[1], b[2], b[3]];
        if aiff {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        }
    };
    let (mut f, mut known, mut large, mut list) = (Found::default(), false, None, None);
    let mut at = 12;
    for _ in 0..4096 {
        let b = w.peek(at, 8)?;
        if b.len() < 8 || known && f.at > 0 && tags.is_none() {
            break;
        }
        let (id, size) = ([b[0], b[1], b[2], b[3]], number(&b[4..8]) as u64);
        let from = at + 8;
        let mut to = from + size;
        match &id {
            b"ds64" => {
                let b = w.peek(from, 16)?;
                large = b.get(8..16).map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()));
            }
            b"fmt " | b"COMM" => {
                let b = w.peek(from, size.min(64) as usize)?;
                if aiff {
                    f.aiff(b)?
                } else {
                    f.wav(b)?
                };
                known = true;
            }
            b"XMA2" => known = true,
            b"data" | b"SSND" if f.at == 0 => {
                if size == u32::MAX as u64 {
                    to = from.saturating_add(large.unwrap_or(u64::MAX - from));
                } else if size == 0 && !chunk(w.peek(from, 8)?, end.saturating_sub(from + 8), number) {
                    // A program that could not go back to write the size
                    to = end;
                }
                to = to.min(end);
                let skip = if aiff { 8 + w.peek(from, 4)?.get(..4).map_or(0, number) as u64 } else { 0 };
                (f.at, f.len) = (from + skip, to.saturating_sub(from + skip));
            }
            _ => {}
        }
        if let Some(t) = &mut tags {
            match &id {
                b"id3 " | b"ID3 " => {
                    id3::front(&mut w, from, Some(t))?;
                }
                b"LIST" if w.peek(from, 4)? == b"INFO" => list = Some((from + 4, to.min(end))),
                b"NAME" | b"AUTH" if aiff => {
                    let key = if id == *b"NAME" { Key::Title } else { Key::Artist };
                    t.old(key, w.peek(from, size.min(512) as usize)?);
                }
                _ => {}
            }
        }
        // Chunks begin at even places, but some writers do not know.
        at = to.saturating_add(size & 1);
        if size & 1 == 1 && !chunk(w.peek(at, 8)?, u64::MAX, number) && chunk(w.peek(to, 8)?, u64::MAX, number) {
            at = to;
        }
    }
    // An ID3 tag knows more and in better letters.
    if let (Some(t), Some((mut at, end))) = (tags, list) {
        loop {
            let b = w.peek(at, 8)?;
            if b.len() < 8 {
                break;
            }
            let (id, size) = ([b[0], b[1], b[2], b[3]], number(&b[4..8]) as u64);
            let key = match &id {
                b"INAM" => Some(Key::Title),
                b"IART" => Some(Key::Artist),
                b"IPRD" => Some(Key::Album),
                b"IGNR" => Some(Key::Genre),
                b"ICRD" => Some(Key::Year),
                b"ITRK" | b"IPRT" | b"TRCK" => Some(Key::Track),
                b"IMUS" => Some(Key::Composer),
                _ => None,
            };
            if at + 8 + size > end {
                break;
            }
            if let Some(key) = key {
                t.old(key, w.peek(at + 8, size.min(512) as usize)?);
            }
            at += 8 + size + (size & 1);
        }
    }
    if !known {
        return Err(Error::Bad("no format in wav"));
    }
    if f.at == 0 {
        return Err(Error::Bad("no sound in wav"));
    }
    Ok(f)
}
/// Does this look like the beginning of a chunk of at most `most` bytes?
fn chunk(b: &[u8], most: u64, number: impl Fn(&[u8]) -> u32) -> bool {
    b.len() == 8 && b[..4].iter().all(|c| (b' '..=b'~').contains(c)) && number(&b[4..]) as u64 <= most
}

pub fn open(mut src: Box<dyn Source>, name: &str) -> Res<Box<dyn Demux>> {
    let f = find(&mut *src, None)?;
    if f.mp3 {
        return frames::open(Box::new(Part { src, at: f.at, len: f.len }), name);
    }
    if f.format.is_none() {
        return second::open(src, name);
    }
    let (format, _, frames) = f.plain()?;
    if let Some(track) = f.dts(&mut *src)? {
        return Ok(second::owned(src, track.0, track.1));
    }
    Ok(plain(src, f.at, frames, format, f.rate, f.bits))
}
/// Sound that is not packed, from byte `at` on
pub(crate) fn plain(src: Box<dyn Source>, at: u64, frames: u64, format: Format, rate: u32, bits: u8) -> Box<dyn Demux> {
    let block = format.channels as u32 * format.bytes as u32;
    Box::new(Plain {
        w: Window::new(src, 32 << 10),
        at,
        block,
        here: 0,
        frames,
        stream: Stream {
            codec: Codec::Pcm,
            rate,
            channels: format.channels,
            bits,
            extra: Vec::new(),
            start: 0,
            frames: Some(frames),
            guess: frames,
            packet_frames: PACKET,
            packet_bytes: PACKET * block,
            pcm: Some(format),
            whole: None,
        },
    })
}
pub fn probe(src: &mut dyn Source, name: &str) -> Res<Info> {
    let mut tags = Tags::default();
    let f = find(src, Some(&mut tags))?;
    let mut info = if f.mp3 {
        let mut info = frames::probe(&mut Part { src, at: f.at, len: f.len }, name)?;
        info.cover.at += f.at;
        info.lyrics.at += f.at;
        info
    } else if f.format.is_none() {
        second::probe(src, name)?
    } else if let Some((t, _)) = f.dts(src)? {
        second::told(&t, f.len, Info::default())
    } else {
        let (format, block, frames) = f.plain()?;
        Info {
            ms: (frames as u128 * 1000 / f.rate as u128).min(u32::MAX as u128) as u32,
            codec: Some(Codec::Pcm),
            rate: f.rate,
            channels: format.channels,
            bits: f.bits,
            kbps: (f.rate as u64 * block as u64 * 8 / 1000).min(65535) as u16,
            ..Info::default()
        }
    };
    tags.finish(&mut info);
    Ok(info)
}

struct Plain {
    w: Window<Box<dyn Source>>,
    stream: Stream,
    at: u64,
    block: u32,
    here: u64,
    frames: u64,
}
impl Demux for Plain {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let frames = (self.frames - self.here).min(PACKET as u64) as u32;
        if frames == 0 {
            return Ok(None);
        }
        let len = (frames * self.block) as usize;
        let out = out.get_mut(..len).ok_or(Error::TooBig)?;
        self.w.copy(self.at + self.here * self.block as u64, out)?;
        let at = self.here;
        self.here += frames as u64;
        Ok(Some(Packet { len, at, frames, warm_up: false }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.here = if to >= self.frames { self.frames } else { to - to % PACKET as u64 };
        Ok(self.here)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::{damaged, same_everywhere, walk, Counted, Row};
    use crate::probe;

    fn chunk(id: &[u8; 4], b: &[u8]) -> Vec<u8> {
        [&id[..], &(b.len() as u32).to_le_bytes(), b, &[0][..b.len() & 1]].concat()
    }
    fn fmt(tag: u16, ch: u16, rate: u32, bytes: u16, bits: u16) -> Vec<u8> {
        let block = ch * bytes;
        let mut b = Vec::new();
        b.extend(tag.to_le_bytes().into_iter().chain(ch.to_le_bytes()).chain(rate.to_le_bytes()));
        b.extend((rate * block as u32).to_le_bytes().into_iter().chain(block.to_le_bytes()).chain(bits.to_le_bytes()));
        chunk(b"fmt ", &b)
    }
    fn wav(chunks: &[&[u8]]) -> Counted {
        let all = chunks.concat();
        Counted::new([&b"RIFF"[..], &(all.len() as u32 + 4).to_le_bytes(), b"WAVE", &all].concat())
    }
    fn noise(n: usize) -> Vec<u8> {
        (0..n).map(|i| ((i * i * 31) >> 7) as u8).collect()
    }
    fn info(f: &Counted) -> Info {
        probe(&mut f.clone(), "").unwrap()
    }
    fn sound(f: &Counted) -> Vec<u8> {
        walk(&mut *f.open().unwrap()).concat_bytes()
    }
    trait Bytes {
        fn concat_bytes(&self) -> Vec<u8>;
    }
    impl Bytes for Vec<(Packet, Vec<u8>)> {
        fn concat_bytes(&self) -> Vec<u8> {
            self.iter().flat_map(|a| a.1.clone()).collect()
        }
    }

    #[test]
    fn every_format() {
        for (tag, ch, bytes, bits, kind) in [
            (1, 2, 2, 16, Kind::Int),
            (1, 1, 1, 8, Kind::Unsigned),
            (1, 2, 3, 24, Kind::Int),
            (1, 2, 4, 24, Kind::Int),
            (1, 6, 3, 20, Kind::Int),
            (3, 2, 4, 32, Kind::Float),
            (3, 8, 8, 64, Kind::Float),
            (6, 1, 1, 8, Kind::ALaw),
            (7, 2, 1, 8, Kind::MuLaw),
        ] {
            let data = noise(5000 * (ch * bytes) as usize);
            let f = wav(&[&fmt(tag, ch, 48000, bytes, bits), &chunk(b"data", &data)]);
            let all = same_everywhere(&f, 50);
            assert!(all.concat_bytes() == data && all.len() == 5 && all[4].0.frames == 5000 - 4096);
            let s = f.open().unwrap().stream().clone();
            assert_eq!((s.frames, s.start, s.rate, s.channels), (Some(5000), 0, 48000, ch as u8));
            assert_eq!(s.pcm, Some(Format { kind, bytes: bytes as u8, big_endian: false, channels: ch as u8 }));
            assert_eq!(s.packet_bytes, 1024 * (ch * bytes) as u32);
            let i = info(&f);
            assert_eq!((i.ms, i.rate, i.channels, i.codec), (104, 48000, ch as u8, Some(Codec::Pcm)));
            assert_eq!(i.bits, if tag > 3 { 0 } else { bits as u8 });
        }
        // extensible: 24 bits in 32, float, and something else
        for (sub, valid, want) in
            [(1u16, 24u16, Some((Kind::Int, 24))), (3, 32, Some((Kind::Float, 32))), (0x92, 16, None)]
        {
            let mut b = fmt(0xFFFE, 2, 96000, 4, 32)[8..].to_vec();
            b.extend([22, 0].into_iter().chain(valid.to_le_bytes()).chain([3, 0, 0, 0]).chain(sub.to_le_bytes()));
            b.extend(b"\0\0\0\0\x10\0\x80\0\0\xAA\0\x38\x9B\x71");
            let f = wav(&[&chunk(b"fmt ", &b), &chunk(b"data", &noise(800))]);
            match (f.open(), want) {
                (Ok(m), Some((kind, bits))) => {
                    assert_eq!((m.stream().pcm.unwrap().kind, m.stream().bits), (kind, bits));
                }
                (m, want) => assert!(matches!(m.err(), Some(Error::Unsupported(_))) && want.is_none()),
            }
        }
    }
    #[test]
    fn sizes_that_are_not_true() {
        let (format, data) = (fmt(1, 2, 44100, 2, 16), noise(40_000));
        for size in [0, u32::MAX, 0x7FFF_FFFF, 40_004] {
            let mut d = chunk(b"data", &data);
            d[4..8].copy_from_slice(&size.to_le_bytes());
            let f = wav(&[&format, &d]);
            assert!(sound(&f) == data, "{size}");
            assert_eq!(info(&f).ms, 10_000 * 1000 / 44100);
        }
        // truly empty, with something behind
        let f = wav(&[&format, &chunk(b"data", &[]), &chunk(b"LIST", b"INFOINAM\x02\0\0\0Hi")]);
        assert_eq!((sound(&f).len(), &info(&f).title[..]), (0, "Hi"));
        // half a frame at the end
        assert_eq!(sound(&wav(&[&format, &chunk(b"data", &data[..4003])])), data[..4000]);
        // more than 4 GB, as far as the header goes
        let mut d = chunk(b"data", &data);
        d[4..8].fill(0xFF);
        let large = [&[0; 8][..], &40_000u64.to_le_bytes(), &[0; 12]].concat();
        let mut f =
            wav(&[&chunk(b"ds64", &large), &format, &d, &chunk(b"LIST", b"INFOINAM\x02\0\0\0Hi")]).data.to_vec();
        f[..4].copy_from_slice(b"RF64");
        let f = Counted::new(f);
        assert!(sound(&f) == data && info(&f).title == "Hi");
        for bad in
            [wav(&[&format]), wav(&[&chunk(b"data", &data)]), wav(&[&fmt(1, 0, 44100, 2, 16), &chunk(b"data", &data)])]
        {
            assert!(bad.open().is_err() && probe(&mut bad.clone(), "").is_err());
        }
    }
    #[test]
    fn tags() {
        let list =
            [&b"INFO"[..], &chunk(b"INAM", "봄날\0".as_bytes()), &chunk(b"IART", b"List"), &chunk(b"ICRD", b"2001-1")]
                .concat();
        let id3 = b"ID3\x03\0\0\0\0\0\x10TPE1\0\0\0\x06\0\0\0Three";
        let f = wav(&[
            &chunk(b"JUNK", &[7; 27]),
            &fmt(1, 2, 44100, 2, 16),
            &chunk(b"LIST", &list),
            &chunk(b"data", &noise(100_000)),
            &chunk(b"id3 ", id3),
        ]);
        let i = info(&f);
        assert_eq!((&i.title[..], &i.artist[..], i.year), ("봄날", "Three", 2001));
        assert!(f.cost().0 <= 3);
        // a writer that forgets the byte that makes the size even
        let mut odd = chunk(b"JUNK", &[7; 27]);
        odd.pop();
        let f = wav(&[&odd, &fmt(1, 2, 44100, 2, 16), &chunk(b"data", &noise(4000))]);
        assert_eq!(sound(&f), noise(4000));
    }
    #[test]
    fn mp3_inside() {
        let mut row = Row::varied(50, 1);
        let sign = row.sign(b"Xing", None);
        let id3 = b"ID3\x03\0\0\0\0\0\x1BAPIC\0\0\0\x11\0\0\0image/png\0\x03\0\x89PNG";
        let f = wav(&[&fmt(0x55, 2, 44100, 1, 0), &chunk(b"data", &[id3, &sign[..], &row.data].concat())]);
        assert!(sound(&f) == row.data);
        let i = info(&f);
        assert_eq!((i.codec, i.ms), (Some(Codec::Mp3), 50 * 1152 * 10 / 441));
        assert_eq!(&f.data[i.cover.at as usize..][..i.cover.len as usize], b"\x89PNG");
    }
    fn aiff(pack: Option<&[u8; 4]>, ch: u16, bits: u16, frames: u32, data: &[u8]) -> Counted {
        let turn = |id: &[u8; 4], b: &[u8]| {
            let mut c = chunk(id, b);
            c[4..8].reverse();
            c
        };
        let mut comm = [&ch.to_be_bytes()[..], &frames.to_be_bytes(), &bits.to_be_bytes()].concat();
        comm.extend(b"\x40\x0E\xAC\x44\0\0\0\0\0\0");
        if let Some(p) = pack {
            comm.extend([&p[..], b"\0\0"].concat());
        }
        let kind = if pack.is_some() { b"AIFC" } else { b"AIFF" };
        let ssnd = [&[0, 0, 0, 2, 0, 0, 0, 0, 9, 9], data].concat();
        let all = [&kind[..], &turn(b"NAME", b"Song"), &turn(b"SSND", &ssnd), &turn(b"COMM", &comm)].concat();
        Counted::new([&b"FORM"[..], &(all.len() as u32).to_be_bytes(), &all].concat())
    }
    #[test]
    fn apple() {
        for (pack, bits, kind, bytes, big_endian) in [
            (None, 16, Kind::Int, 2, true),
            (None, 8, Kind::Int, 1, true),
            (Some(b"NONE"), 20, Kind::Int, 3, true),
            (Some(b"sowt"), 16, Kind::Int, 2, false),
            (Some(b"fl32"), 32, Kind::Float, 4, true),
            (Some(b"FL64"), 64, Kind::Float, 8, true),
            (Some(b"raw "), 8, Kind::Unsigned, 1, true),
            (Some(b"ulaw"), 16, Kind::MuLaw, 1, true),
        ] {
            let data = noise(3000 * 2 * bytes);
            let f = aiff(pack, 2, bits, 3000, &data);
            assert!(same_everywhere(&f, 20).concat_bytes() == data, "{pack:?}");
            let s = f.open().unwrap().stream().clone();
            assert_eq!(s.pcm, Some(Format { kind, bytes: bytes as u8, big_endian, channels: 2 }));
            assert_eq!((s.rate, &info(&f).title[..]), (44100, "Song"));
        }
        assert!(aiff(Some(b"QDM2"), 2, 16, 10, &[0; 100]).open().is_err());
        // fewer frames than bytes, and more
        assert_eq!(sound(&aiff(None, 1, 16, 10, &noise(100))).len(), 20);
        assert_eq!(sound(&aiff(None, 1, 16, 1000, &noise(100))).len(), 100);
    }
    #[test]
    fn damaged_files() {
        let list = chunk(b"LIST", &[&b"INFO"[..], &chunk(b"INAM", b"\xBA\xBD"), &chunk(b"IGNR", b"17")].concat());
        let files = [
            wav(&[&list, &fmt(1, 2, 44100, 2, 16), &chunk(b"data", &noise(9000)), &chunk(b"id3 ", b"ID3")])
                .data
                .to_vec(),
            aiff(Some(b"NONE"), 2, 24, 900, &noise(5400)).data.to_vec(),
        ];
        damaged(&files, "", 3, 20_000);
    }
}
