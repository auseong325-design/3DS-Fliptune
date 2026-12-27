// SPDX-License-Identifier: MIT
use crate::adpcm::{Ima, Mode};
use crate::pcm::{self, Format, Kind};
use crate::second::*;
#[derive(Default)]
struct Sound {
    rate: u32,
    ch: u32,
    bits: u32,
    kind: Option<Kind>,
    big: bool,
    mode: Option<Mode>,
    align: u32,
    data: u64,
    size: u64,
    total: Option<u64>,
    spans: Vec<(u64, u64)>,
    /// For the decoders in C
    even: Option<crate::even::Kind>,
    start: u32,
}
struct Blocks {
    a: Sound,
    at: u64,
    packed: Vec<u8>,
    history: [Ima; 2],
    marks: Vec<[Ima; 2]>,
}
impl Sound {
    fn finish(mut self, s: File) -> Res<Track> {
        if self.data > s.len() || self.size > s.len() - self.data {
            return Err(Error::Bad("audio data"));
        }
        if let Some(kind) = self.even.take() {
            let first = self.spans.first().map_or((self.data, self.size), |&s| s);
            self.even = Some(kind.listen(s, self.ch, &[first])?);
        }
        let size = self.size;
        self.finish_sized(size)
    }
    fn finish_sized(mut self, size: u64) -> Res<Track> {
        self.size = size;
        if self.ch == 0 || self.ch > 8 || self.bits > 64 {
            return Err(Error::Bad("audio data"));
        }
        if let Some(kind) = self.even {
            let one = [(self.data, self.size)];
            let spans = if self.spans.is_empty() { &one[..] } else { &self.spans[..] };
            return kind.track(self.rate, self.ch, spans, self.start, self.total);
        }
        let (kind, width, pf, frames) = if let Some(mode) = self.mode {
            let n = mode.frames(self.align as usize, self.ch as usize)? as u32;
            let count = self.size / self.align as u64;
            (Kind::Int, 2, n, count * n as u64)
        } else {
            let width = self.bits.div_ceil(8);
            if width == 0 {
                return Err(Error::Bad("PCM width"));
            }
            self.align = width * self.ch;
            (self.kind.ok_or(Error::Unsupported("PCM encoding"))?, width, 1024, self.size / self.align as u64)
        };
        let f =
            Format { kind, bytes: width as u8, big_endian: self.big && self.mode.is_none(), channels: self.ch as u8 };
        if !pcm::known(&f) {
            return Err(Error::Unsupported("PCM format"));
        }
        let total = self.total.unwrap_or(frames).min(frames);
        let mut t = stream(
            Codec::Pcm,
            self.rate,
            self.ch,
            if self.mode.is_some() { 16 } else { self.bits as u8 },
            Some(total),
            pf,
            pf * self.ch * width,
        )?;
        t.pcm = Some(f);
        let mut packed = Vec::new();
        if self.mode.is_some() {
            packed.try_reserve_exact(self.align as usize).map_err(|_| Error::NoMemory)?;
            packed.resize(self.align as usize, 0)
        }
        Ok((t, Box::new(Blocks { a: self, at: 0, packed, history: [Ima::default(); 2], marks: Vec::new() })))
    }
}
impl Reader for Blocks {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let at = self.at;
        if at >= t.length() {
            return Ok(None);
        }
        let count = (t.length() - at).min(t.packet_frames as u64) as u32;
        let ch = t.channels as usize;
        let a = &self.a;
        let mut n = count as usize;
        let len = if let Some(mode) = a.mode {
            let k = at / t.packet_frames as u64;
            s.read_full(a.data + k * a.align as u64, &mut self.packed)?;
            if mode == Mode::Qt
                && k.is_multiple_of(128)
                && k / 128 == self.marks.len() as u64
                && self.marks.len() < 16384
            {
                self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                self.marks.push(self.history)
            }
            match mode.decode(&self.packed, out, ch, &mut self.history) {
                Ok(done) => n = done,
                // A damaged block is silence: the next one stands for itself.
                Err(_) => out.get_mut(..2 * n * ch).ok_or(Error::Short)?.fill(0),
            }
            2 * n * ch
        } else {
            let mut off = at * a.align as u64;
            let mut p = a.data + off;
            if !a.spans.is_empty() {
                for &(start, len) in &a.spans {
                    if off < len {
                        p = start + off;
                        n = n.min(((len - off) / a.align as u64) as usize);
                        break;
                    }
                    off -= len
                }
            }
            if n == 0 {
                return Err(Error::Bad("PCM span"));
            }
            let len = n * a.align as usize;
            s.read_full(p, out.get_mut(..len).ok_or(Error::Short)?)?;
            len
        };
        self.at += n as u64;
        packet(len, at, n as u32)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let pf = t.packet_frames as u64;
        let goal = if to >= t.length() { t.length() } else { to / pf * pf };
        if self.a.mode == Some(Mode::Qt) && goal < t.length() {
            let k = (goal / (128 * pf)).min(self.marks.len().saturating_sub(1) as u64) as usize;
            self.history = self.marks.get(k).copied().unwrap_or_default();
            self.at = k as u64 * 128 * pf;
            if goal - self.at > 64 * 2097152 {
                return Err(Error::TooBig);
            }
            while self.at < goal {
                self.next(s, t, &mut [0; 256])?;
            }
        }
        self.at = goal;
        Ok(goal)
    }
}
/// PCM in pieces: (place, bytes) of each
pub(crate) fn pieces(f: Format, bits: u8, rate: u32, spans: Vec<(u64, u64)>, total: Option<u64>) -> Res<Track> {
    let size = spans.iter().map(|s| s.1).sum();
    let mut a = Sound { rate, ch: f.channels as u32, bits: f.bytes as u32 * 8, kind: Some(f.kind), ..Sound::default() };
    (a.big, a.total, a.spans) = (f.big_endian, total, spans);
    // `size` counts what is in the pieces: none of them reaches beyond the file
    let mut t = a.finish_sized(size)?;
    t.0.bits = bits;
    Ok(t)
}
fn wave(s: File) -> Res<Track> {
    let mut a = Sound::default();
    let first = read::<4>(s, 0)?;
    let wide = &first == b"riff";
    let ai = &first == b"FORM";
    let mut p = if wide { 40 } else { 12 };
    let (mut xma, mut frames) = (None, false);
    for _ in 0..1024 {
        if p + 8 > s.len() {
            break;
        }
        let key = read::<4>(s, p)?;
        let size = if wide {
            let n = u64::from_le_bytes(read(s, p + 16)?);
            p += 24;
            n.checked_sub(24).ok_or(Error::Short)?
        } else {
            let b = read(s, p + 4)?;
            p += 8;
            (if ai { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) }) as u64
        };
        // A copy that was broken off is as long as it is.
        let size = size.min(s.len().saturating_sub(p));
        match &key {
            b"fmt " => {
                let b = bytes(s, p, size.min(256), 256)?;
                let mut r = Rd::new(&b);
                let mut tag = r.u16le()?;
                if tag == 0x165 {
                    xma = Some(b);
                    p += size.next_multiple_of(2);
                    continue;
                }
                a.ch = r.u16le()? as u32;
                a.rate = r.u32le()?;
                r.skip(4)?;
                a.align = r.u16le()? as u32;
                a.bits = r.u16le()? as u32;
                let ext = b.get(18..).unwrap_or(&[]);
                if tag == 65534 && ext.get(8..12) == Some(&[0, 0, 0, 0]) {
                    tag = u16::from_le_bytes([ext[6], ext[7]])
                }
                match tag {
                    2 if a.ch <= 2 => a.mode = Some(Mode::Ms),
                    17 if a.ch <= 2 && a.bits == 4 => a.mode = Some(Mode::Wav),
                    1 => a.kind = Some(if a.bits == 8 { Kind::Unsigned } else { Kind::Int }),
                    3 => a.kind = Some(Kind::Float),
                    6 => a.kind = Some(Kind::ALaw),
                    7 => a.kind = Some(Kind::MuLaw),
                    0x166 => {
                        xma = Some(b);
                    }
                    0x2000 | 0x2001 => frames = true,
                    _ => {
                        // The rate for G.726 tells how wide its samples are.
                        if matches!(tag, 0x45 | 0x14 | 0x40 | 0x64) {
                            a.bits = u32::from_le_bytes([b[8], b[9], b[10], b[11]]).saturating_mul(8) / a.rate.max(1)
                        }
                        a.even = Some(crate::even::tagged(tag, a.ch, a.align, a.bits, ext)?)
                    }
                }
            }
            b"XMA2" => xma = Some(bytes(s, p, size.min(256), 256)?),
            b"COMM" if size >= 22 => {
                let b = read::<22>(s, p)?;
                let mut r = Rd::new(&b);
                a.ch = r.u16be()? as u32;
                let count = r.u32be()?;
                r.skip(2)?;
                let exp = r.u16be()? as u32;
                let mant = r.u64be()?;
                a.rate = mant.checked_shr(16446u32.saturating_sub(exp)).unwrap_or(0) as u32;
                let id = r.array::<4>()?;
                if matches!(&id, b"SDX2" | b"CBD2") {
                    a.total = Some(count as u64);
                }
                if &id != b"ima4" {
                    a.even = Some(crate::quick::apple(&id, a.ch).ok_or(Error::Unsupported("AIFC encoding"))?);
                } else {
                    a.mode = Some(Mode::Qt);
                    a.align = 34 * a.ch;
                    a.total = Some(count as u64 * 64)
                }
            }
            b"fact" if size >= 4 => {
                let b = bytes(s, p, size.min(12), 12)?;
                let word = |at: usize| b.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
                a.total = word(0).map(u64::from).filter(|&n| n > 0);
                // How many frames came out of the encoder before the first real one, only Sony writes down.
                if a.even.as_ref().is_some_and(|k| matches!(k.codec, Codec::Atrac3 | Codec::Atrac3p | Codec::Atrac9)) {
                    a.start = word(8).or(word(4)).filter(|&n| n < 16384).unwrap_or(0)
                }
            }
            b"data" => {
                a.data = p;
                a.size = size
            }
            b"SSND" if size >= 8 => {
                let skip = 8 + u32::from_be_bytes(read(s, p)?) as u64;
                a.data = p + skip;
                a.size = size.checked_sub(skip).ok_or(Error::Short)?
            }
            _ => {}
        }
        p += size.next_multiple_of(if wide { 8 } else { 2 });
    }
    let end = a.data + a.size;
    if let Some(x) = xma {
        return crate::xma::parse(s, &x, a.data, end);
    }
    if frames {
        return crate::ac3::within(s, a.data, end, None);
    }
    a.finish(s)
}
fn au(s: File) -> Res<Track> {
    let h = read::<24>(s, 0)?;
    let mut r = Rd::new(&h[4..]);
    let data = r.u32be()? as u64;
    let mut size = r.u32be()? as u64;
    if data < 24 || data > s.len() {
        return Err(Error::Short);
    }
    size = size.min(s.len() - data);
    let code = r.u32be()?;
    let g726 = |bits| Some(crate::even::Kind { codec: Codec::G726Le, ..crate::even::g726(bits) });
    let even = match code {
        23 => g726(4),
        24 => Some(crate::even::g722(1)),
        25 => g726(3),
        26 => g726(5),
        _ => None,
    };
    if let Some(k) = even {
        let (rate, ch) = (r.u32be()?, r.u32be()?);
        return if ch == 1 {
            k.track(rate, 1, &[(data, size)], 0, None)
        } else {
            Err(Error::Unsupported("AU encoding"))
        };
    }
    let (kind, bits) = match code {
        1 => (Kind::MuLaw, 8),
        2 => (Kind::Int, 8),
        3 => (Kind::Int, 16),
        4 => (Kind::Int, 24),
        5 => (Kind::Int, 32),
        6 => (Kind::Float, 32),
        7 => (Kind::Float, 64),
        27 => (Kind::ALaw, 8),
        _ => return Err(Error::Unsupported("AU encoding")),
    };
    Sound { data, size, bits, kind: Some(kind), big: true, rate: r.u32be()?, ch: r.u32be()?, ..Default::default() }
        .finish(s)
}
fn voc(s: File) -> Res<Track> {
    let mut a = Sound::default();
    if &read::<20>(s, 0)? != b"Creative Voice File\x1a" {
        return Err(Error::Bad("VOC header"));
    }
    let mut p = u16::from_le_bytes(read(s, 20)?) as u64;
    let mut ext = None;
    // FFmpeg puts 16 KB into a block: twenty minutes
    for _ in 0..1 << 14 {
        // one read for each, whatever kind it is
        let mut b = [0; 16];
        let mut have = 0;
        while p < s.len() && have < b.len() {
            match s.read_at(p + have as u64, &mut b[have..])? {
                0 => break,
                n => have += n,
            }
        }
        let mut r = Rd::new(&b[4.min(have)..have]);
        if b[0] == 0 {
            break;
        }
        p += 4;
        let n = u32::from_le_bytes([b[1], b[2], b[3], 0]) as u64;
        let end = (p + n).min(s.len());
        let code = match b[0] {
            1 if n >= 2 => {
                let (speed, c) = (r.u8()?, r.u8()?);
                p += 2;
                let (rate, ch) = ext.take().unwrap_or((1000000 / (256 - speed as u32), 1));
                Some((rate, ch, c as u16))
            }
            8 if n >= 4 => {
                let tc = r.u16le()?;
                r.skip(1)?;
                let ch = 1 + r.u8()? as u32;
                ext = Some((256000000 / (65536 - tc as u32) / ch, ch));
                p = end;
                continue;
            }
            9 if n >= 12 => {
                p += 12;
                let rate = r.u32le()?;
                r.skip(1)?;
                Some((rate, r.u8()? as u32, r.u16le()?))
            }
            2 if a.ch != 0 => None,
            3 | 6 | 7 => return Err(Error::Unsupported("VOC silence or repeats")),
            _ => {
                p = end;
                continue;
            }
        };
        if let Some((rate, ch, code)) = code {
            let (kind, bits) = match code {
                0 => (Kind::Unsigned, 8),
                4 => (Kind::Int, 16),
                6 => (Kind::ALaw, 8),
                7 => (Kind::MuLaw, 8),
                // Creative's own, of 4, 2.6 and 2 bits, and the later one: they have to be continued from block to block.
                1..=3 | 0x200 if ch == 1 || ch == 2 && code == 0x200 => {
                    let (kind, frames) = [(3, 2), (14, 2), (13, 3), (12, 4)][code as usize % 512];
                    let block = if code == 0x200 { ch } else { 1 };
                    let even = crate::even::Kind::stream(kind, 4, block, frames);
                    if a.even.as_ref().is_some_and(|k| k.adpcm != kind) || a.ch != 0 && a.even.is_none() {
                        return Err(Error::Bad("VOC format change"));
                    }
                    let lost = if code == 0x200 { 0 } else { frames - 1 };
                    a.even = Some(crate::even::Kind { lost, ..even });
                    (Kind::Unsigned, 8)
                }
                _ => return Err(Error::Unsupported("VOC encoding")),
            };
            if !(1..=8).contains(&ch) || a.ch != 0 && (rate != a.rate || ch != a.ch || a.kind != Some(kind)) {
                return Err(Error::Bad("VOC format change"));
            }
            a.ch = ch;
            a.rate = rate;
            a.kind = Some(kind);
            a.bits = bits;
        }
        if p < end {
            if a.even.is_none() && !(end - p).is_multiple_of((a.ch * a.bits / 8) as u64) {
                return Err(Error::Bad("VOC block"));
            }
            a.size += end - p;
            a.spans.try_reserve(1).map_err(|_| Error::NoMemory)?;
            a.spans.push((p, end - p))
        }
        p = end;
    }
    a.finish(s)
}
struct Compressed {
    data: u64,
    offsets: Vec<u32>,
    index: usize,
}
impl Reader for Compressed {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let k = self.index;
        let Some(&end) = self.offsets.get(k + 1) else { return Ok(None) };
        let pos = self.offsets[k];
        let len = (end - pos) as usize;
        s.read_full(self.data + pos as u64, out.get_mut(..len).ok_or(Error::Short)?)?;
        self.index += 1;
        packet(len, k as u64 * t.packet_frames as u64, t.packet_frames)
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        let pf = t.packet_frames as u64;
        self.index = (to / pf).min((self.offsets.len() - 1) as u64) as usize;
        match t.codec {
            Codec::Aac => self.index = self.index.saturating_sub(2),
            Codec::Opus => self.index = self.index.saturating_sub(3840 / pf.max(120) as usize),
            _ => {}
        }
        Ok(self.index as u64 * pf)
    }
}
fn num(r: &mut Rd) -> Res<u32> {
    let mut n = 0u32;
    for _ in 0..5 {
        let b = r.u8()?;
        if n > 0x1ffffff {
            return Err(Error::TooBig);
        }
        n = n * 128 + (b & 127) as u32;
        if b < 128 {
            return Ok(n);
        }
    }
    Err(Error::Bad("CAF number"))
}
fn cookie(codec: Codec, b: &[u8]) -> Res<Vec<u8>> {
    if codec == Codec::Flac {
        // the first block of the file that it was
        let k =
            b.windows(4).position(|w| w[0] & 127 == 0 && w[1..] == [0, 0, 34]).ok_or(Error::Bad("CAF FLAC cookie"))?;
        return Ok(b.get(k + 4..k + 38).ok_or(Error::Short)?.to_vec());
    }
    if codec == Codec::Alac {
        if b.len() == 24 {
            return Ok(b.to_vec());
        }
        // the last one: an atom that only names the kind may stand before it
        let k = b.windows(4).rposition(|s| s == b"alac").ok_or(Error::Bad("CAF ALAC cookie"))?;
        return Ok(b.get(k + 8..k + 32).ok_or(Error::Short)?.to_vec());
    }
    // MPEG-4 DecoderSpecificInfo within the ES descriptor.
    for (j, x) in b.iter().enumerate() {
        if *x == 5 {
            let mut r = Rd::new(&b[j + 1..]);
            if let Ok(n @ 2..=128) = num(&mut r) {
                if let Ok(data) = r.take(n as usize) {
                    return Ok(data.to_vec());
                }
            }
        }
    }
    if (2..=5).contains(&b.len()) {
        return Ok(b.to_vec());
    }
    Err(Error::Bad("CAF AAC cookie"))
}
fn caf(s: File, mut i: Option<&mut Info>) -> Res<Track> {
    let mut a = Sound::default();
    let mut codec = Codec::Pcm;
    let mut pf = 0;
    let mut magic = Vec::new();
    let mut table = None;
    let mut p = 8;
    for _ in 0..1024 {
        if p + 12 > s.len() {
            break;
        }
        let key = read::<4>(s, p)?;
        let mut n = u64::from_be_bytes(read(s, p + 4)?);
        p += 12;
        // Not known when the file was begun, or the copy was broken off
        n = n.min(s.len() - p);
        match &key {
            b"desc" if n == 32 => {
                let b = read::<32>(s, p)?;
                let mut r = Rd::new(&b);
                a.rate = f64::from_bits(r.u64be()?) as u32;
                let id = r.take(4)?;
                let flags = r.u32be()?;
                a.align = r.u32be()?;
                pf = r.u32be()?;
                a.ch = r.u32be()?;
                a.bits = r.u32be()?;
                match id {
                    b"lpcm" => {
                        a.kind = Some(if flags & 1 == 1 { Kind::Float } else { Kind::Int });
                        a.big = flags & 2 == 0
                    }
                    b"alaw" => {
                        a.kind = Some(Kind::ALaw);
                        a.bits = 8
                    }
                    b"ulaw" => {
                        a.kind = Some(Kind::MuLaw);
                        a.bits = 8
                    }
                    b"ima4" => a.mode = Some(Mode::Qt),
                    b"alac" => codec = Codec::Alac,
                    b"aac " | b"aach" | b"aacp" | b"aacl" | b"aace" => codec = Codec::Aac,
                    b"opus" if a.ch <= 2 => codec = Codec::Opus,
                    b"flac" => codec = Codec::Flac,
                    b"ac-3" => codec = Codec::Ac3,
                    b"ilbc" if a.ch == 1 => a.even = Some(crate::even::Kind::new(Codec::Ilbc, a.align, pf).warm(6)),
                    b"ms\0\x02" | b"ms\0\x11" | b"ms\0\x31" => {
                        a.even = Some(crate::even::tagged(id[3] as u16, a.ch, a.align, 4, &[])?)
                    }
                    _ => {
                        let id = id.first_chunk().ok_or(Error::Short)?;
                        a.even = Some(crate::quick::apple(id, a.ch).ok_or(Error::Unsupported("CAF codec"))?)
                    }
                }
            }
            b"data" if n >= 4 => {
                a.data = p + 4;
                a.size = n - 4
            }
            b"kuki" => magic = bytes(s, p, n, 4096)?,
            b"pakt" if n >= 24 => table = Some((p, n)),
            b"info" if (4..=32768).contains(&n) => {
                if let Some(i) = i.as_deref_mut() {
                    let b = bytes(s, p, n, 32768)?;
                    let mut fields = b[4..].split(|&c| c == 0);
                    while let (Some(k), Some(v)) = (fields.next(), fields.next()) {
                        if let (Ok(k), Ok(v)) = (core::str::from_utf8(k), core::str::from_utf8(v)) {
                            crate::apev2::field_value(i, k, v)
                        }
                    }
                }
            }
            _ => {}
        }
        p += n;
    }
    if codec == Codec::Pcm {
        return a.finish(s);
    }
    if codec == Codec::Ac3 {
        return crate::ac3::within(s, a.data, a.data + a.size, None);
    }
    if a.size == 0 || pf == 0 || pf > 65536 {
        return Err(Error::Bad("CAF layout"));
    }
    let mut extra = if codec == Codec::Opus { Vec::new() } else { cookie(codec, &magic)? };
    let (count, valid, skip, entries) = if let Some((p, n)) = table {
        let b = read::<24>(s, p)?;
        let mut r = Rd::new(&b);
        let count = r.u64be()?;
        let valid = r.u64be()?;
        let skip = r.u32be()?;
        let entries = if a.align == 0 && i.is_none() { bytes(s, p + 24, n - 24, 524288)? } else { Vec::new() };
        (count, valid, skip, entries)
    } else if a.align != 0 {
        (a.size / a.align as u64, 0, 0, Vec::new())
    } else {
        return Err(Error::Bad("CAF packet table"));
    };
    if !(1..=131072).contains(&count) || valid > count * pf as u64 || skip as u64 >= count * pf as u64 {
        return Err(Error::Bad("CAF packet count"));
    }
    let bits = match codec {
        Codec::Alac => extra[5],
        Codec::Flac => ((extra[12] & 1) << 4 | extra[13] >> 4) + 1,
        _ => 0,
    };
    if codec == Codec::Opus {
        if a.rate != 48_000 {
            return Err(Error::Unsupported("CAF Opus at another rate"));
        }
        extra = [b"OpusHead\x01", &[a.ch as u8][..], &(skip as u16).to_le_bytes(), &48_000u32.to_le_bytes(), &[0; 3]]
            .concat();
    }
    let mut t = stream(codec, a.rate, a.ch, bits, (valid != 0).then_some(valid), pf, 1)?;
    t.guess = count * pf as u64 - skip as u64;
    t.start = skip;
    t.extra = extra;
    let mut offsets = Vec::new();
    if i.is_none() {
        let mut r = Rd::new(&entries);
        let mut offset = 0u32;
        offsets.try_reserve_exact(count as usize + 1).map_err(|_| Error::NoMemory)?;
        offsets.push(0);
        for _ in 0..count {
            let n = if a.align == 0 { num(&mut r)? } else { a.align };
            offset = offset.checked_add(n).ok_or(Error::TooBig)?;
            if n == 0 || n > 1 << 20 {
                return Err(Error::Bad("CAF packet"));
            }
            if offset as u64 > a.size {
                break;
            }
            t.packet_bytes = t.packet_bytes.max(n);
            offsets.push(offset)
        }
    }
    Ok((t, Box::new(Compressed { data: a.data, offsets, index: 0 })))
}
pub(super) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    match &read::<4>(s, 0)? {
        b"caff" => caf(s, i),
        b".snd" => au(s),
        b"Crea" => voc(s),
        _ => wave(s),
    }
}
