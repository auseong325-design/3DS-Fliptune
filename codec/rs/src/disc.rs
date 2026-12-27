// SPDX-License-Identifier: GPL-3.0-only
//! Pieces of the image of a CD, each packed in its own way: `ft_media::disc::chd` says what a packet is.
use alloc::{boxed::Box, vec::Vec};
use ft_base::{room, Error, Res};
use ft_engine::{Decoder, Decoders};
use ft_media::disc::{self, chd};
use ft_media::{Codec, Stream};
use ft_pack::{lzma::Lzma, zstd::Zstd, In, Inflate, Unpack};

const SECTOR: usize = disc::SECTOR as usize;
/// How MAME packs with LZMA: these numbers are written nowhere.
const PROPS: u8 = 93;

struct Disc {
    /// Made when the first piece of that kind comes
    flac: Option<Box<dyn Decoder>>,
    stream: Stream,
    /// A piece that is unpacked, as bytes or as frames
    bytes: Vec<u8>,
    frames: Vec<[i32; 2]>,
    /// The higher byte comes first, as in the images that MAME makes, unless the sound itself says otherwise.
    big: Option<bool>,
}
pub fn decoder(s: &Stream, all: &mut dyn Decoders) -> Res<Box<dyn Decoder>> {
    let block: [u8; 4] = s.extra.get(..4).and_then(|b| b.try_into().ok()).ok_or(Error::Bad("disc"))?;
    let [low, high, ..] = block;
    let block = u32::from_le_bytes(block).clamp(16, 65_535);
    let mut extra = Vec::from([high, low, high, low, 0, 0, 0, 0, 0, 0]);
    // 44,100 Hz, two channels, 16 bits, nobody knows how long
    extra.extend_from_slice(&(44_100u64 << 44 | 1 << 41 | 15 << 36).to_be_bytes());
    extra.resize(34, 0);
    let stream = Stream { codec: Codec::Flac, packet_frames: block, extra, ..s.clone() };
    // it is needed for nearly every disc, and there may be no room for it later
    let flac = match all.make(&stream) {
        Err(Error::NoMemory) => return Err(Error::NoMemory),
        d => d.ok(),
    };
    Ok(Box::new(Disc { flac, stream, bytes: Vec::new(), frames: Vec::new(), big: None }))
}
impl Decoder for Disc {
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        let (h, body) = packet.split_at_checked(chd::HEAD).ok_or(Error::Short)?;
        let half = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]) as usize;
        let (kind, wide, skip, take, sectors) = (h[0], h[1] != 0, half(2), half(4), half(6));
        let out = out.get_mut(..take).ok_or(Error::TooBig)?;
        if kind == chd::FLAC {
            let flac = self.flac.as_mut().ok_or(Error::Unsupported("built without decoders"))?;
            if self.frames.is_empty() {
                self.frames = room::zeros(self.stream.packet_frames as usize)?;
            }
            let n = flac.decode(body, &mut self.frames)?;
            out.copy_from_slice(self.frames[..n].get(skip..skip + take).ok_or(Error::Short)?);
            return Ok(take);
        }
        let stride = if wide { chd::UNIT } else { SECTOR };
        let size = sectors * stride;
        let bytes = if kind == chd::PLAIN {
            body
        } else {
            if self.bytes.len() != size {
                self.bytes = Vec::new();
                self.bytes = room::zeros(size)?;
            }
            let input = In::of(body)?;
            match kind {
                chd::DEFLATE => Inflate::new(input)?.fill(&mut self.bytes)?,
                chd::LZMA => Lzma::new(input, PROPS, size as u32, Some(size as u64))?.fill(&mut self.bytes)?,
                chd::ZSTD => Zstd::new(input, size)?.fill(&mut self.bytes)?,
                _ => return Err(Error::Bad("disc")),
            }
            &self.bytes
        };
        if self.big.is_none() {
            self.big = bytes.chunks_exact(stride).find_map(|s| disc::higher_first(&s[..SECTOR]));
        }
        let big = self.big.unwrap_or(true);
        let (mut sector, mut inside) = (skip / (SECTOR / 4), skip % (SECTOR / 4) * 4);
        let mut done = 0;
        while done < take {
            let s = bytes.get(sector * stride..sector * stride + SECTOR).ok_or(Error::Short)?;
            for (o, f) in out[done..].iter_mut().zip(s[inside..].chunks_exact(4)) {
                *o = if big {
                    [i32::from_be_bytes([f[0], f[1], 0, 0]), i32::from_be_bytes([f[2], f[3], 0, 0])]
                } else {
                    [i32::from_be_bytes([f[1], f[0], 0, 0]), i32::from_be_bytes([f[3], f[2], 0, 0])]
                };
            }
            done += (SECTOR - inside) / 4;
            (sector, inside) = (sector + 1, 0);
        }
        Ok(take)
    }
    fn rate(&self) -> u32 {
        44_100
    }
    fn flush(&mut self) {
        if let Some(f) = &mut self.flac {
            f.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use alloc::{format, sync::Arc, vec};
    use std::path::{Path, PathBuf};

    /// As `tools/discs.py` makes it
    fn sound(first: usize, sectors: usize, plain: bool) -> Vec<[i32; 2]> {
        let one = |n: usize, k: usize| {
            let v = ((n * k) & 0xFFFF) as i32;
            let v = if v < 32768 { v - 16384 } else { 49151 - v };
            (v + if plain { 0 } else { (((n * n * 31) >> 7) & 7) as i32 }) << 16
        };
        let k = if plain { [512, 1536] } else { [97, 61] };
        (first * 588..(first + sectors) * 588).map(|n| k.map(|k| one(n, k))).collect()
    }
    /// Song `song` of an image, from a frame on. `None` where this program has no FLAC.
    fn heard(dir: &Path, name: &str, song: usize, from: u64) -> Option<Vec<[i32; 2]>> {
        let file = Arc::new(std::fs::read(dir.join(name)).unwrap());
        let mut demux = ft_media::open(Box::new(file), &format!("{name}*{song}")).unwrap();
        let mut d = crate::Libs.make(demux.stream()).unwrap();
        let mut packet = vec![0; demux.stream().packet_bytes as usize];
        let mut out = vec![[0; 2]; demux.stream().packet_frames as usize];
        let mut all = Vec::new();
        assert_eq!(demux.seek(from), Ok(from));
        while let Some(p) = demux.next(&mut packet).unwrap() {
            if packet[0] == chd::FLAC && !crate::NATIVE {
                return None;
            }
            assert_eq!(p.at - from, all.len() as u64);
            let n = d.decode(&packet[..p.len], &mut out).unwrap();
            assert_eq!(n, p.frames as usize);
            all.extend_from_slice(&out[..n]);
        }
        Some(all)
    }
    fn whole(dir: &Path, name: &str, plain: bool, songs: &[(usize, usize)]) {
        for (k, &(at, len)) in songs.iter().enumerate() {
            for from in [0, 1, 1176, 9001] {
                if let Some(all) = heard(dir, name, k + 1, from) {
                    assert!(all == sound(at, len, plain)[from as usize..], "{name} {k} {from}");
                }
            }
        }
    }
    const SONGS: [(usize, usize); 3] = [(0, 28), (28, 30), (58, 41)];
    #[test]
    fn every_song_to_the_last_value() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/media/tests/discs");
        whole(&dir, "cdfl.chd", false, &SONGS);
        for name in ["cdlz.chd", "cdzl.chd", "cdzs.chd"] {
            whole(&dir, name, true, &SONGS);
        }
    }
    /// All that `python3 tools/discs.py $CARGO_TARGET_DIR/discs` makes
    #[test]
    #[ignore]
    fn images_of_others() {
        let dir = PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("discs");
        for name in ["cdfl", "cdlz", "cdzl", "cdzs", "none", "lzma", "zlib", "zstd", "many-cue", "g-gdi"] {
            whole(&dir, &format!("{name}.chd"), false, &SONGS);
        }
        // the gap is not marked as being in the file: it is heard where it lies
        whole(&dir, "a-toc.chd", false, &[(0, 23), (23, 35), (58, 41)]);
        // MAME leaves the gap out here, and takes the third song from another place than the table says
        whole(&dir, "songs-nrg.chd", false, &[(0, 23), (28, 30)]);
    }
}
