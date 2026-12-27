// SPDX-License-Identifier: MIT
//! Pull packets on the reader thread. All times are signed microseconds.
#![no_std]
extern crate alloc;
use alloc::{string::String, vec::Vec};
use ft_base::{Error, Res, Source};
use ft_media::pcm;
pub use ft_media::Codec as Audio;
mod audio;
pub use audio::Music;
mod asf;
mod avi;
pub mod can;
mod game;
mod mkv;
mod mp4;
mod mpeg;
mod ogg;
pub mod reel;
mod rm;
mod row;
mod sound;
mod sync;
mod tags;
mod words;
pub use sound::Sound;
pub use sync::*;
pub use words::*;
const BAD: Error = Error::Bad("film");
const MAX: usize = 1024 * 1024;

/// The numbers are those of codec/video/video.c.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Video {
    Mpeg4 = 1,
    H264,
    H263,
    Mpeg1,
    Mpeg2,
    Vp8,
    Divx3,
    Mjpeg,
    Flv1,
    Msmpeg4v1,
    Msmpeg4v2,
    Wmv1,
    Wmv2,
    Wmv3,
    Vc1,
    Rv10,
    Rv20,
    Rv30,
    Rv40,
    Theora,
    Vp3,
    Vp5,
    Vp6,
    Vp6f,
    Vp6a,
    Cinepak,
    Indeo2,
    Indeo3,
    Indeo4,
    Indeo5,
    Svq1,
    Svq3,
    MsVideo1,
    MsRle,
    Rpza,
    Smc,
    Qtrle,
    EightBps,
    Huffyuv,
    Ffvhuff,
    Dv,
    H261,
    MjpegB,
    Amv,
    Mobiclip,
    Thp,
    Smacker,
    Bink,
    Roq,
    IdCin,
    Cdxl,
    Flic,
    Vp4,
    Vp7,
    Mdec,
    Zmbv,
    Tscc,
    Cscd,
    FlashSv,
    FlashSv2,
    Mszh,
    Zlib,
    Vqa,
    Interplay,
    TrueMotion1,
    TrueMotion2,
    Xan,
    FourXm,
    Vmd,
    Cmv,
    Mad,
    Tgq,
    Tgv,
    Tqi,
    Escape124,
    Escape130,
    Delphine,
    Anm,
}
impl Video {
    pub fn software(self) -> bool {
        ft_media::ALL_CODECS || !matches!(self, Self::H264 | Self::Wmv3 | Self::Vc1 | Self::Mobiclip)
    }

    /// Every picture is one for itself, so that any of them can be left out.
    pub fn alone(self) -> bool {
        use Video::*;
        matches!(self, Mjpeg | MjpegB | Amv | Thp | Dv | Huffyuv | Ffvhuff | Cdxl | Indeo2 | Mdec | Mszh | Zlib)
    }
    /// The decoder can leave out every second point and every second line from the start: a larger film for less work.
    pub fn halves(self) -> bool {
        use Video::*;
        matches!(self, Mpeg4 | Mpeg1 | Mpeg2 | H263 | Flv1 | Msmpeg4v1 | Msmpeg4v2 | Divx3 | Wmv1 | Rv10 | Rv20 | H261)
            || matches!(self, Mjpeg | MjpegB | Dv)
    }
    /// The four letters in AVI, and in files that came out of AVI
    fn named(mut code: [u8; 4]) -> Option<Self> {
        code.make_ascii_uppercase();
        Some(match &code {
            b"DIV3" | b"DIV4" | b"DVX3" | b"MP43" | b"MPG3" => Self::Divx3,
            b"XVID" | b"DIVX" | b"DX50" | b"FMP4" | b"MP4V" | b"MP4S" | b"M4S2" | b"3IV2" | b"RMP4" | b"DIVF"
            | b"SEDG" | b"BLZ0" | b"ZMP4" | b"UMP4" | b"SMP4" | b"GMP4" | b"QMP4" | b"WV1F" | b"XVIX" | b"SIPP"
            | b"SM4V" | b"DM4V" | b"PM4V" | b"HDX4" | b"M4CC" => Self::Mpeg4,
            b"H264" | b"X264" | b"AVC1" => Self::H264,
            b"MPG1" => Self::Mpeg1,
            b"MPG2" | b"MPEG" => Self::Mpeg2,
            b"H263" | b"X263" | b"T263" | b"M263" | b"U263" | b"S263" | b"I263" => Self::H263,
            b"DIV1" | b"MPG4" | b"MP41" => Self::Msmpeg4v1,
            b"DIV2" | b"MP42" => Self::Msmpeg4v2,
            b"DIV5" | b"DIV6" | b"AP41" | b"COL0" | b"COL1" => Self::Divx3,
            b"WMV1" => Self::Wmv1,
            b"WMV2" => Self::Wmv2,
            b"WMV3" => Self::Wmv3,
            b"WVC1" | b"WMVA" => Self::Vc1,
            b"RV10" => Self::Rv10,
            b"RV20" => Self::Rv20,
            b"RV30" => Self::Rv30,
            b"RV40" => Self::Rv40,
            b"THEO" | b"THRA" => Self::Theora,
            b"DUCK" => Self::TrueMotion1,
            b"TM20" => Self::TrueMotion2,
            b"XXAN" => Self::Xan,
            b"VP40" => Self::Vp4,
            b"VP70" | b"VP71" => Self::Vp7,
            b"ZMBV" => Self::Zmbv,
            b"TSCC" => Self::Tscc,
            b"CSCD" => Self::Cscd,
            b"MSZH" => Self::Mszh,
            b"ZLIB" => Self::Zlib,
            b"VP30" | b"VP31" => Self::Vp3,
            b"VP50" => Self::Vp5,
            b"VP60" | b"VP61" | b"VP62" => Self::Vp6,
            b"VP6F" | b"FLV4" => Self::Vp6f,
            b"VP6A" => Self::Vp6a,
            b"CVID" => Self::Cinepak,
            b"RT21" => Self::Indeo2,
            b"IV31" | b"IV32" => Self::Indeo3,
            b"IV41" => Self::Indeo4,
            b"IV50" => Self::Indeo5,
            b"SVQ1" | b"SVQI" => Self::Svq1,
            b"SVQ3" => Self::Svq3,
            b"MSVC" | b"CRAM" | b"WHAM" => Self::MsVideo1,
            [0..=2, 0, 0, 0] | b"MRLE" | b"RLE4" | b"RLE8" => Self::MsRle,
            b"RPZA" | b"AZPR" => Self::Rpza,
            b"SMC " => Self::Smc,
            b"RLE " => Self::Qtrle,
            b"8BPS" => Self::EightBps,
            b"HFYU" => Self::Huffyuv,
            b"FFVH" => Self::Ffvhuff,
            b"DVSD" | b"DV25" | b"DVC " | b"DVCP" | b"DVPP" | b"DVIS" | b"CDVC" | b"DV5N" | b"DV5P" => Self::Dv,
            b"H261" => Self::H261,
            b"MJPB" => Self::MjpegB,
            b"MJPG" | b"MJPA" | b"AVRN" | b"JPEG" | b"DMB1" => Self::Mjpeg,
            b"FLV1" => Self::Flv1,
            b"VP80" => Self::Vp8,
            _ => return None,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subtitle {
    Text,
    Ass,
    Tx3g,
    Vtt,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Picture(Video),
    Sound(Audio),
    /// Sound that nothing here can play
    Mute,
    Words(Subtitle),
}
#[derive(Debug)]
pub struct Track {
    pub kind: Kind,
    pub language: String,
    pub extra: Vec<u8>,
    pub rate: u32,
    pub channels: u16,
    pub pcm: Option<pcm::Format>,
    /// Blocks of ADPCM: the kind of Microsoft or that of IMA, and their bytes
    pub blocks: Option<(bool, u16)>,
    /// Pictures: bits for each point, for those that have colours by number
    pub bits: u8,
    /// MPEG-4: whose encoder it was, by the four letters in AVI and ASF (`Track::letters`)
    maker: u8,
    /// Sound of the kinds that `ft_media::film` knows
    own: Option<ft_media::film::Sound>,
    /// Sound that `ft_media` takes out of the file for itself
    lent: bool,
    id: u64,
}
impl Track {
    pub(crate) fn new(id: u64, kind: Kind) -> Self {
        let (language, extra) = (String::new(), Vec::new());
        let (pcm, blocks, own) = (None, None, None);
        Self { kind, id, language, extra, rate: 0, channels: 0, pcm, blocks, bits: 0, maker: 0, own, lent: false }
    }
    /// Encoders of MPEG-4 have made mistakes that the decoder makes good if it knows whose the film is. What none of them has
    /// written into the pictures only the letters of the file tell. The numbers are those of `ftv_open`.
    fn letters(&mut self, mut four: [u8; 4]) {
        four.make_ascii_uppercase();
        self.maker = match &four {
            b"XVID" | b"RMP4" | b"ZMP4" | b"SIPP" => 1,
            b"DIVX" => 2,
            // the size in the pictures is wrong, that of the file right
            b"MP4S" => 3,
            b"XVIX" => 4,
            b"UMP4" => 5,
            b"WV1F" => 6,
            _ => 0,
        }
    }
    fn lend(&mut self, codec: Audio) {
        self.kind = Kind::Sound(codec);
        // which it is `ft_media` finds out
        (self.rate, self.channels, self.lent) = (44_100, 2, true);
    }
    fn own(&mut self, s: ft_media::film::Sound) {
        self.kind = Kind::Sound(s.stream.codec);
        (self.rate, self.channels) = (s.stream.rate, s.stream.channels as u16);
        self.own = Some(s);
    }
    /// Sound as plain values. A kind that nobody can read makes it `Kind::Mute`.
    fn plain(&mut self, kind: pcm::Kind, bytes: u8, big_endian: bool) {
        let f = pcm::Format { kind, bytes, big_endian, channels: self.channels.min(9) as u8 };
        self.pcm = Some(f).filter(pcm::known);
        self.kind = if self.pcm.is_some() { Kind::Sound(Audio::Pcm) } else { Kind::Mute };
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stereo {
    #[default]
    Flat,
    Side(bool),
    Stack(bool),
}
impl Stereo {
    pub fn named(name: &str) -> Self {
        for part in name.rsplit('/').next().unwrap_or("").rsplit(|c: char| !c.is_ascii_alphanumeric()) {
            if ["sbs", "hsbs", "3d"].iter().any(|s| part.eq_ignore_ascii_case(s)) {
                return Self::Side(false);
            }
            if part.eq_ignore_ascii_case("tab") {
                return Self::Stack(false);
            }
        }
        Self::Flat
    }
    /// x, y, width, height. The flag in Side/Stack swaps the eyes.
    pub fn eye(self, right: bool, w: u16, h: u16) -> [u16; 4] {
        match self {
            Self::Flat => [0, 0, w, h],
            Self::Side(r) => [if right ^ r { w - w / 2 } else { 0 }, 0, w / 2, h],
            Self::Stack(r) => [0, if right ^ r { h - h / 2 } else { 0 }, w, h / 2],
        }
    }
}
#[derive(Debug, Default)]
pub struct Info {
    pub width: u16,
    pub height: u16,
    pub sar: (u32, u32),
    pub fps: (u32, u32),
    pub duration: i64,
    pub stereo: Stereo,
    /// The track with the pictures for the right eye, if they are not part of the others
    pub other: Option<usize>,
    /// Only half of the points are decoded each way, and `width` and `height` are those that remain. This is how large it is.
    pub whole: Option<(u16, u16)>,
    pub tracks: Vec<Track>,
}
impl Info {
    pub fn video(&self) -> Option<Video> {
        self.tracks.iter().find_map(|t| match t.kind {
            Kind::Picture(v) => Some(v),
            _ => None,
        })
    }
    /// Turns to half of the points each way (`Limit::half`).
    fn halve(&mut self) {
        if self.whole.is_none() {
            self.whole = Some((self.width, self.height));
            (self.width, self.height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        }
    }
    /// What `ftv_open` wants to know of this track with pictures: the kind, and the size in the file
    pub fn code(&self, t: &Track) -> (u32, u16, u16) {
        let Kind::Picture(v) = t.kind else { return (0, 0, 0) };
        let (w, h) = self.whole.unwrap_or((self.width, self.height));
        let more = if v == Video::Mpeg4 { t.maker } else { t.bits };
        (v as u32 | (more as u32) << 8 | (self.whole.is_some() as u32) << 16, w, h)
    }
    /// Does a jump go by this track? By the pictures; for somebody who only listens by the sound, which may stand in the file
    /// long before the pictures that belong to it.
    fn leads(&self, want: u16, i: usize) -> bool {
        let picture = |i: usize| matches!(self.tracks[i].kind, Kind::Picture(_)) && self.other != Some(i);
        want >> i & 1 != 0 && (picture(i) || !(0..self.tracks.len()).any(|k| want >> k & 1 != 0 && picture(k)))
    }
    /// Sound that is not read here
    fn lend(&mut self, codec: Audio) -> Res<()> {
        let mut t = Track::new(u64::MAX, Kind::Mute);
        t.lend(codec);
        self.add(t).map(|_| ())
    }
    fn add(&mut self, t: Track) -> Res<usize> {
        if self.tracks.len() >= 12 {
            return Err(Error::TooBig);
        }
        self.tracks.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.tracks.push(t);
        Ok(self.tracks.len() - 1)
    }
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Packet {
    pub track: usize,
    pub pts: i64,
    pub dts: i64,
    pub duration: i64,
    pub key: bool,
}
fn us(t: u64, scale: u32) -> i64 {
    (t.saturating_mul(1_000_000) / scale.max(1) as u64).min(i64::MAX as u64) as i64
}
fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |v, &x| v << 8 | x as u64)
}
fn le(b: &[u8]) -> u32 {
    b.iter().rev().fold(0, |v, &x| v << 8 | x as u32)
}
fn le64(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |v, &x| v << 8 | x as u64)
}
fn fill(buf: &mut Vec<u8>, n: usize) -> Res<()> {
    if n > MAX {
        return Err(Error::TooBig);
    }
    buf.clear();
    buf.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    buf.resize(n, 0);
    Ok(())
}
// Independent table and payload pages keep interleaved reads sequential.
const PAGE: usize = 32768;
#[derive(Default)]
struct Page {
    at: u64,
    data: Vec<u8>,
    used: u64,
}
struct Input<S> {
    src: S,
    pages: [Page; 10],
    clock: u64,
    end: u64,
    /// What stood packed in the file, as if it were behind the end of it
    tail: Vec<u8>,
    /// One bit for each track: the packets of the others are not even read
    want: u16,
}
impl<S> Input<S> {
    fn wants(&self, track: usize) -> bool {
        self.want >> track & 1 != 0
    }
}
impl<S: Source> Input<S> {
    fn get(&mut self, at: u64, n: usize) -> Res<&[u8]> {
        if n > PAGE || at.saturating_add(n as u64) > self.end {
            return Err(Error::Short);
        }
        self.clock += 1;
        let mut slot = 0;
        for (i, p) in self.pages.iter().enumerate() {
            if p.at <= at && at + n as u64 <= p.at + p.data.len() as u64 {
                slot = i;
                break;
            }
            if p.used < self.pages[slot].used {
                slot = i
            }
        }
        let p = &mut self.pages[slot];
        p.used = self.clock;
        if p.at > at || at + n as u64 > p.at + p.data.len() as u64 {
            p.data.clear();
            let file = self.end - self.tail.len() as u64;
            let own = at.checked_sub(file).and_then(|at| self.tail.get(at as usize..));
            let len = own.map_or(file.saturating_sub(at), |b| b.len() as u64).min(PAGE as u64) as usize;
            if len < n {
                return Err(Error::Short);
            }
            fill(&mut p.data, len)?;
            p.at = at;
            if let Some(own) = own {
                p.data.copy_from_slice(&own[..len]);
            } else if let Err(e) = self.src.read_full(at, &mut p.data) {
                p.data.clear();
                return Err(e);
            }
        }
        let i = (at - p.at) as usize;
        Ok(&p.data[i..i + n])
    }
    fn num(&mut self, at: u64, n: usize) -> Res<u64> {
        Ok(be(self.get(at, n)?))
    }
    fn copy(&mut self, mut at: u64, n: u64, out: &mut Vec<u8>) -> Res<()> {
        if n > MAX as u64 || at.saturating_add(n) > self.end {
            return Err(Error::Short);
        }
        fill(out, n as usize)?;
        for chunk in out.chunks_mut(PAGE) {
            chunk.copy_from_slice(self.get(at, chunk.len())?);
            at += chunk.len() as u64
        }
        Ok(())
    }
}
// Keep the reader inline; no second heap allocation on open.
#[allow(clippy::large_enum_variant)]
enum Reader {
    Mp4(mp4::Reader),
    Avi(avi::Reader),
    Mpeg(mpeg::Reader),
    Mkv(mkv::Reader),
    Tags(tags::Reader),
    Asf(row::Reader<asf::Asf>),
    Real(row::Reader<rm::Real>),
    Ogg(row::Reader<ogg::Ogg>),
    Game(row::Reader<game::Game>),
}
pub struct Film<S> {
    input: Input<S>,
    info: Info,
    reader: Reader,
    /// Time of the first picture. Transport and program streams begin anywhere.
    base: i64,
}
impl<S: Source> Film<S> {
    pub fn open(src: S, name: &str) -> Res<Self> {
        let end = src.len();
        if end > 1 << 40 {
            return Err(Error::TooBig);
        }
        let mut input = Input { src, end, pages: Default::default(), clock: 0, tail: Vec::new(), want: !0 };
        let mut info = Info { sar: (1, 1), stereo: Stereo::named(name), ..Default::default() };
        let sign = *input.get(0, 4)?.as_array().ok_or(Error::Short)?;
        let reader = match sign {
            [0x1a, 0x45, 0xdf, 0xa3] => Reader::Mkv(mkv::open(&mut input, &mut info)?),
            [b'D', b'P', b'G', b'0'..=b'4'] | [0, 0, 1, 0xba] | [71, _, _, _] => {
                Reader::Mpeg(mpeg::open(&mut input, &mut info)?)
            }
            [0x30, 0x26, 0xb2, 0x75] => Reader::Asf(asf::open(&mut input, &mut info)?),
            [b'.', b'R', b'M', b'F'] => Reader::Real(rm::open(&mut input, &mut info)?),
            [b'O', b'g', b'g', b'S'] => Reader::Ogg(ogg::open(&mut input, &mut info)?),
            [b'R', b'I', b'F', b'F'] if !matches!(input.get(8, 4)?, b"AMV " | b"CDXA" | b"4XMV") => {
                Reader::Avi(avi::open(&mut input, &mut info)?)
            }
            [b'D', b'K', b'I', b'F'] | [b'F', b'L', b'V', 1] => Reader::Tags(tags::open(&mut input, &mut info)?),
            _ => match game::open(&mut input, &mut info, name, sign)? {
                Some(game) => Reader::Game(game),
                None => Reader::Mp4(mp4::open(&mut input, &mut info)?),
            },
        };
        if info.video().is_none() || info.width == 0 || info.height == 0 {
            return Err(Error::Unsupported("video"));
        }
        for t in &mut info.tracks {
            if let Kind::Sound(codec) = t.kind {
                if !codec.available() {
                    t.kind = Kind::Mute;
                } else if codec == Audio::Aac && !t.extra.is_empty() && !ft_media::ALL_CODECS {
                    if let Some((rate, channels)) = ft_media::aac(&t.extra) {
                        (t.rate, t.channels) = (rate, channels);
                    } else {
                        t.kind = Kind::Mute;
                    }
                }
            }
        }
        let mut film = Self { input, info, reader, base: 0 };
        film.want(!0);
        if let Reader::Mpeg(_) = film.reader {
            let mut data = Vec::new();
            let picture = film.info.tracks.iter().position(|t| matches!(t.kind, Kind::Picture(_)));
            for _ in 0..2_000 {
                match film.packet(&mut data)? {
                    Some(p) if Some(p.track) != picture => {}
                    p => {
                        film.base = p.map_or(0, |p| p.pts.max(0));
                        break;
                    }
                }
            }
            film.reader = Reader::Mpeg(mpeg::open(&mut film.input, &mut Info::default())?);
        }
        Ok(film)
    }
    /// From now on only the packets of these tracks (one bit for each), so that of the others nothing is read that need not be.
    pub fn want(&mut self, tracks: u16) {
        // A torn file can speak later on of a track that it did not name at its beginning. Nobody wants that one.
        self.input.want = tracks & ((1 << self.info.tracks.len()) - 1);
    }
    /// Turns to half of the points each way, where `Info::plan` says so.
    pub fn halve(&mut self) {
        self.info.halve()
    }
    pub fn info(&self) -> &Info {
        &self.info
    }
    /// `None` at the end, which is also where a file is torn or broken off.
    pub fn packet(&mut self, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        loop {
            let next = match self.any(out) {
                Err(Error::Short | Error::Bad(_)) => None,
                next => next?,
            };
            match next {
                Some(p) if !self.input.wants(p.track) => {}
                Some(p) => return Ok(Some(Packet { pts: p.pts - self.base, dts: p.dts - self.base, ..p })),
                None => return Ok(None),
            }
        }
    }
    fn any(&mut self, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        out.clear();
        match &mut self.reader {
            Reader::Mp4(m) => m.next(&mut self.input, out),
            Reader::Avi(m) => m.next(&mut self.input, &self.info, out),
            Reader::Mpeg(m) => m.next(&mut self.input, &self.info, out),
            Reader::Mkv(m) => m.next(&mut self.input, &self.info, out),
            Reader::Tags(m) => m.next(&mut self.input, &self.info, out),
            Reader::Asf(m) => m.next(&mut self.input, &self.info, out),
            Reader::Real(m) => m.next(&mut self.input, &self.info, out),
            Reader::Ogg(m) => m.next(&mut self.input, &self.info, out),
            Reader::Game(m) => m.next(&mut self.input, &self.info, out),
        }
    }
    /// Returns the key time. Discard decoded preroll through the requested time.
    pub fn seek(&mut self, to: i64) -> Res<i64> {
        let to = to.max(0).saturating_add(self.base);
        let key = match &mut self.reader {
            Reader::Mp4(m) => m.seek(&mut self.input, to),
            Reader::Avi(m) => m.seek(&mut self.input, &self.info, to),
            Reader::Mpeg(m) => m.seek(&mut self.input, &self.info, to),
            Reader::Mkv(m) => m.seek(&mut self.input, &self.info, to),
            Reader::Tags(m) => m.seek(&mut self.input, &self.info, to),
            Reader::Asf(m) => m.seek(&mut self.input, &self.info, to),
            Reader::Real(m) => m.seek(&mut self.input, &self.info, to),
            Reader::Ogg(m) => m.seek(&mut self.input, &self.info, to),
            Reader::Game(m) => m.seek(&mut self.input, &self.info, to),
        };
        key.map(|k| (k - self.base).max(0))
    }
}

#[test]
fn last_key_with_a_nonzero_origin() {
    let bytes = include_bytes!("../tests/old/wmv2.wmv");
    let mut f = Film::open(&bytes[..], "a.wmv").unwrap();
    let end = f.seek(i64::MAX).unwrap();
    f.base = 1_000;
    assert_eq!(f.seek(i64::MAX).unwrap(), (end - 1_000).max(0));
}
