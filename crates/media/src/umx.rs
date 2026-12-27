// SPDX-License-Identifier: MIT
//! Unreal music packages. Keep each export inside its own Source, including
//! recorded songs which the tracker loader cannot play.
use super::*;

const BAD: Error = Error::Bad("UMX");
pub(crate) const MAGIC: &[u8] = b"\xc1\x83\x2a\x9e";

struct Reader<'a> {
    buf: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Res<u8> {
        let v = *self.buf.get(self.at).ok_or(BAD)?;
        self.at += 1;
        Ok(v)
    }
    // FCompactIndex uses one sign bit, then groups of 6, 7, 7, 7 and 4 bits.
    fn index(&mut self) -> Res<i32> {
        let first = self.byte()?;
        let mut value = i32::from(first & 63);
        if first & 64 != 0 {
            for shift in [6, 13, 20, 27] {
                let b = self.byte()?;
                if shift == 27 && b > 15 {
                    return Err(BAD);
                }
                value |= i32::from(b & 127) << shift;
                if b & 128 == 0 {
                    break;
                }
            }
        }
        Ok(if first & 128 == 0 { value } else { -value })
    }
    fn positive(&mut self) -> Res<u64> {
        self.index()?.try_into().map_err(|_| BAD)
    }
}

#[derive(Clone, Copy)]
struct Song {
    at: u64,
    len: u64,
    name: &'static str,
}

fn payload(src: &mut dyn Source, version: u16, at: u64, len: u64) -> Res<Song> {
    let mut h = [0; 40];
    let take = len.min(40) as usize;
    src.read_full(at, &mut h[..take])?;
    let mut r = Reader {
        buf: &h[..take],
        at: if version < 40 {
            24
        } else if version < 60 {
            16
        } else {
            0
        },
    };
    r.index()?;
    r.positive()?;
    if version > 61 {
        r.at += 4;
    }
    let size = r.positive()?;
    if size < 12 || size + r.at as u64 > len {
        return Err(BAD);
    }
    let at = at + r.at as u64;
    let mut sign = [0; 48];
    let take = size.min(48) as usize;
    src.read_full(at, &mut sign[..take])?;
    let name = match &sign[..take] {
        b if b.starts_with(b"IMPM") => "song.it",
        b if b.starts_with(b"Extended Module: ") => "song.xm",
        b if b.get(44..48) == Some(b"SCRM") => "song.s3m",
        b if matches!(sniff(b), Some(Form::Wav)) => "song.wav",
        b if b.starts_with(b"OggS") => "song.ogg",
        [255, b, ..] if b & 0xf6 == 0xf4 => "song.mp2",
        _ if size >= 1084 => {
            let mut marker = [0; 4];
            src.read_full(at + 1080, &mut marker)?;
            if !matches!(&marker, b"M.K." | b"M!K!" | b"4CHN" | b"6CHN" | b"8CHN" | b"FLT4" | b"FLT8") {
                return Err(BAD);
            }
            "song.mod"
        }
        _ => return Err(BAD),
    };
    Ok(Song { at, len: size, name })
}

fn songs(src: &mut dyn Source) -> Res<Vec<Song>> {
    let mut h = [0; 36];
    src.read_full(0, &mut h)?;
    let num = |at: usize| u32::from_le_bytes(h[at..at + 4].try_into().unwrap());
    let version = num(4) as u16;
    let count = num(20);
    let mut at = u64::from(num(24));
    if !h.starts_with(MAGIC) || !(35..=83).contains(&version) || !(1..=256).contains(&count) || at < 36 {
        return Err(BAD);
    }
    let mut list = Vec::new();
    list.try_reserve_exact(count as usize).map_err(|_| Error::NoMemory)?;
    for _ in 0..count {
        let mut b = [0; 36];
        let n = src.len().saturating_sub(at).min(36) as usize;
        src.read_full(at, &mut b[..n])?;
        let mut r = Reader { buf: &b[..n], at: 0 };
        r.index()?;
        r.index()?;
        if version >= 60 {
            r.at += 4;
        }
        r.index()?;
        r.at += 4;
        let size = r.positive()?;
        if size != 0 {
            let pos = r.positive()?;
            if pos >= 36 && pos + size <= src.len() {
                if let Ok(song) = payload(src, version, pos, size) {
                    if !list.iter().any(|s: &Song| s.at == song.at) {
                        list.push(song);
                    }
                }
            }
        }
        at += r.at as u64;
    }
    if list.is_empty() {
        return Err(BAD);
    }
    Ok(list)
}

fn one(src: &mut dyn Source, song: Song) -> Res<Info> {
    let mut part = Part { src, at: song.at, len: song.len };
    let mut info = match song.name {
        "song.wav" => wav::probe(&mut part, song.name)?,
        "song.mp2" => frames::probe(&mut part, song.name)?,
        "song.ogg" => ogg::probe(&mut part, song.name)?,
        _ => chips::probe(&mut part, 1, song.name)?,
    };
    if info.cover.len != 0 {
        info.cover.at += song.at;
    }
    Ok(info)
}

pub(crate) fn probe(src: &mut dyn Source) -> Res<Info> {
    let list = songs(src)?;
    if list.len() == 1 {
        return one(src, list[0]);
    }
    let mut info = Info::default();
    info.pieces.try_reserve_exact(list.len()).map_err(|_| Error::NoMemory)?;
    for song in list {
        // Avoid repeatedly scanning compressed streams just for an album list.
        let item = if matches!(song.name, "song.mp2" | "song.ogg") { Info::default() } else { one(src, song)? };
        info.pieces.push(Piece { title: item.title, ms: item.ms });
    }
    Ok(info)
}

pub(crate) fn open(mut src: Box<dyn Source>, song: u16) -> Res<Box<dyn Demux>> {
    let s = *songs(&mut *src)?.get((song.max(1) - 1) as usize).ok_or(BAD)?;
    let mut part = Part { src, at: s.at, len: s.len };
    match s.name {
        "song.wav" => wav::open(Box::new(part), s.name),
        "song.mp2" => frames::open(Box::new(part), s.name),
        "song.ogg" => ogg::open(Box::new(part), s.name),
        _ => Ok(Box::new(render::RenderDemux::open(&mut part, (1, 0), s.name, None)?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn index(mut v: usize, dst: &mut Vec<u8>) {
        dst.push((v & 63) as u8 | if v > 63 { 64 } else { 0 });
        v >>= 6;
        while v > 0 {
            dst.push((v & 127) as u8 | if v > 127 { 128 } else { 0 });
            v >>= 7;
        }
    }
    fn package(inputs: &[&[u8]]) -> Vec<u8> {
        let mut bytes = vec![0; 256];
        bytes[..4].copy_from_slice(MAGIC);
        bytes[4] = 69;
        bytes[12] = 1;
        bytes[16] = 64;
        bytes[20] = inputs.len() as u8;
        bytes[24] = 96;
        bytes[32] = 80;
        bytes[64..69].copy_from_slice(b"\x04WAV\0");
        let mut list = Vec::new();
        for &input in inputs {
            let mut body = vec![0; 6];
            index(input.len(), &mut body);
            body.extend_from_slice(input);
            list.extend_from_slice(&[0; 11]);
            index(body.len(), &mut list);
            index(bytes.len(), &mut list);
            bytes.extend(body);
        }
        bytes[96..96 + list.len()].copy_from_slice(&list);
        bytes
    }

    #[test]
    fn umx_album() {
        let mut wave =
            b"RIFF\x24\x02\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\0\x02\0\0"
                .to_vec();
        for n in 0..256 {
            wave.extend_from_slice(&((n * 127) as i16).to_le_bytes());
        }
        let mut mp2 = vec![0; 384 * 8];
        for frame in mp2.chunks_mut(384) {
            frame[..4].copy_from_slice(&[255, 253, 132, 0]);
        }
        let song = package(&[&wave, &mp2]);
        assert_eq!(crate::probe(&mut &song[..], "a.umx").unwrap().pieces.len(), 2);
        for (name, codec) in [("a.umx*1", Codec::Pcm), ("a.umx*2", Codec::Mp3)] {
            let mut d = crate::open(Box::new(Arc::new(song.clone())), name).unwrap();
            assert_eq!(d.stream().codec, codec);
            let mut packet = vec![0; 65536];
            assert!(d.next(&mut packet).unwrap().is_some());
            assert_eq!(d.seek(0).unwrap(), 0);
        }
        assert!(crate::open(Box::new(Arc::new(song.clone())), "a.umx*3").is_err());
        for n in 0..2500 {
            let mut b = song.clone();
            b[(n * 47) % 300] ^= 1 << (n % 8);
            b.truncate(1 + n * 179 % b.len());
            let _ = songs(&mut &b[..]);
        }
    }

    #[test]
    fn umx_tracker_signs() {
        for (at, sign, ext) in
            [(0, &b"IMPM"[..], "it"), (0, b"Extended Module: ", "xm"), (44, b"SCRM", "s3m"), (1080, b"M.K.", "mod")]
        {
            let mut module = vec![0; 1084];
            module[at..at + sign.len()].copy_from_slice(sign);
            let bytes = package(&[&module]);
            let found = songs(&mut &bytes[..]).unwrap();
            assert_eq!(found[0].name.rsplit('.').next(), Some(ext));
            assert_eq!(&bytes[found[0].at as usize..], module);
        }
    }
}
