// SPDX-License-Identifier: MIT
//! Matroska and WebM: the first track with sound. `.webm` is what the net gives, `.mka` and `.mkv` what people make of it.
//!
//! A file is a tree of elements, each with a number and a length. Sound lies in clusters of a few seconds, and only a block
//! has a time, mostly in whole milliseconds. That is too coarse to play without gaps, so the frames of the packets are
//! counted, and a time only tells where counting begins after a jump: it is rounded to the place where a packet can begin.
//! The elements inside a cluster have other numbers than those around it. Reading therefore just goes on from one to the
//! next, and clusters of unknown length (recorded live) need nothing special.
use crate::mp4::{alac, warm, Aac, SBR_DELAY};
use crate::vorbis_comment::{Tags, TEXT};
use crate::{ac3, flac, mp3, ogg, pcm, Codec, Demux, Info, Packet, Place, Stream, Wrapping};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{Error, Res, Source, Window};

const SEGMENT: u32 = 0x1853_8067;
const SEEK_HEAD: u32 = 0x114D_9B74;
const INFO: u32 = 0x1549_A966;
const TRACKS: u32 = 0x1654_AE6B;
const CUES: u32 = 0x1C53_BB6B;
const TAGS: u32 = 0x1254_C367;
const FILES: u32 = 0x1941_A469;
const CHAPTERS: u32 = 0x1043_A770;
const CLUSTER: u32 = 0x1F43_B675;
const TIME: u32 = 0xE7;
const GROUP: u32 = 0xA0;
const BLOCK: u32 = 0xA1;
const SIMPLE: u32 = 0xA3;
const DISCARD: u32 = 0x75A2;

/// How far behind a damaged place the next cluster is looked for, and how much is read at most to find the exact end
const FAR: u64 = 4 << 20;
/// Bytes at the beginning of a packet that tell how long it is
const HEAD: usize = flac::HEADER;

#[derive(Clone, Copy)]
struct Elem {
    id: u32,
    at: u64,
    /// `None`: nobody knew it when this was written
    end: Option<u64>,
}
/// A number with its length in the leading zeros, and how many bytes it takes
fn vint(b: &[u8]) -> Option<(u64, usize)> {
    let n = b.first()?.leading_zeros() as usize + 1;
    let v = b.get(..n)?.iter().fold(0, |v, &b| v << 8 | b as u64);
    (n <= 8).then(|| (v & ((1 << (7 * n)) - 1), n))
}
/// The element at `at`. `None` at the end of the file.
fn elem<S: Source>(w: &mut Window<S>, at: u64) -> Res<Option<Elem>> {
    const BAD: Error = Error::Bad("Matroska element");
    let b = w.peek(at, 12)?;
    let Some(first) = b.first() else { return Ok(None) };
    let n = first.leading_zeros() as usize + 1;
    if n > 4 {
        return Err(BAD);
    }
    let id = b.get(..n).ok_or(Error::Short)?.iter().fold(0, |v, &b| v << 8 | b as u32);
    let (len, m) = vint(&b[n..]).ok_or(BAD)?;
    let at = at + (n + m) as u64;
    Ok(Some(Elem { id, at, end: (len != (1 << (7 * m)) - 1).then_some(at + len) }))
}
/// The next element inside something that ends at `end`
fn child<S: Source>(w: &mut Window<S>, at: &mut u64, end: u64) -> Res<Option<(u32, u64, u64)>> {
    if *at >= end {
        return Ok(None);
    }
    let Some(e) = elem(w, *at)? else { return Ok(None) };
    *at = e.end.unwrap_or(end);
    if *at > end {
        return Err(Error::Bad("Matroska length"));
    }
    Ok(Some((e.id, e.at, *at)))
}
/// The next of its kind in there: check sums and other things may stand between them.
fn next_of<S: Source>(w: &mut Window<S>, id: u32, at: &mut u64, end: u64) -> Res<Option<(u64, u64)>> {
    while let Some((kind, at, end)) = child(w, at, end)? {
        if kind == id {
            return Ok(Some((at, end)));
        }
    }
    Ok(None)
}
fn number<S: Source>(w: &mut Window<S>, at: u64, end: u64) -> Res<u64> {
    if end - at > 8 {
        return Err(Error::Bad("Matroska number"));
    }
    Ok(w.get(at, (end - at) as usize)?.iter().fold(0, |v, &b| v << 8 | b as u64))
}
fn real<S: Source>(w: &mut Window<S>, at: u64, end: u64) -> Res<f64> {
    let v = number(w, at, end)?;
    let v = if end - at == 4 { f32::from_bits(v as u32) as f64 } else { f64::from_bits(v) };
    Ok(if v.is_finite() { v.max(0.0) } else { 0.0 })
}
fn text<S: Source>(w: &mut Window<S>, at: u64, end: u64) -> Res<Vec<u8>> {
    let b = w.get(at, (end - at).min(TEXT as u64) as usize)?;
    let b = b.split(|&c| c == 0).next().unwrap_or(&[]);
    // Not half a letter at the end
    Ok(match core::str::from_utf8(b) {
        Err(e) if e.error_len().is_none() => b[..e.valid_up_to()].to_vec(),
        _ => b.to_vec(),
    })
}

/// How long the packets are, in frames of sound
enum Length {
    /// All the same
    Each(u32),
    /// The last one may be shorter.
    Alac(u32),
    Mpeg,
    /// AC-3, E-AC-3, DTS
    Film,
    /// Bytes of a frame
    Pcm(u32),
    Ogg(ogg::Kind),
}
impl Length {
    /// `b` is the beginning of a packet of `len` bytes; `before` as in `ogg::Kind`.
    fn frames(&self, b: &[u8], len: u32, before: &mut u32) -> Option<u32> {
        match self {
            Length::Each(n) => Some(*n),
            Length::Alac(n) => {
                // 19 bits in front, one that says that the length is written, three about other things
                let short = b.get(2)? & 0x10 != 0;
                let v = b.get(2..7)?.iter().fold(0, |v, &b| v << 8 | b as u64);
                Some(if short { (v >> 1) as u32 } else { *n })
            }
            Length::Mpeg => mp3::head(b).map(|h| h.frames),
            Length::Film => ac3::frames(b),
            Length::Pcm(wide) => Some(len / wide),
            Length::Ogg(kind) => kind.frames(b, before),
        }
        .filter(|&n| n > 0 || matches!(self, Length::Ogg(_)))
    }
    fn vorbis(&self) -> Option<[u32; 2]> {
        match self {
            Length::Ogg(ogg::Kind::Vorbis { sizes, .. }) => Some(*sizes),
            _ => None,
        }
    }
}

struct Track {
    number: u64,
    stream: Stream,
    length: Length,
    /// Bytes that every packet begins with and that are therefore left out
    prefix: Vec<u8>,
    /// Frames in front of a target that the decoder needs
    warm: u32,
}
/// `None`: no sound.
fn is_picture<S: Source>(w: &mut Window<S>, mut at: u64, end: u64) -> Res<bool> {
    while let Some((id, at, end)) = child(w, &mut at, end)? {
        if id == 0x83 {
            return Ok(number(w, at, end)? == 1);
        }
    }
    Ok(false)
}
fn track<S: Source>(w: &mut Window<S>, mut at: u64, end: u64) -> Res<Option<Track>> {
    let (mut no, mut kind, mut delay) = (0, 0, 0);
    let (mut codec, mut prefix, mut private) = (Vec::new(), Vec::new(), (0, 0));
    let (mut rate, mut out, mut channels, mut bits) = (8000, 0, 1, 0);
    while let Some((id, mut at, end)) = child(w, &mut at, end)? {
        match id {
            0xD7 => no = number(w, at, end)?,
            0x83 => kind = number(w, at, end)?,
            0x86 => codec = text(w, at, end)?,
            0x63A2 => private = (at, end),
            0x56AA => delay = number(w, at, end)?,
            0xE1 => {
                while let Some((id, at, end)) = child(w, &mut at, end)? {
                    match id {
                        0xB5 => rate = real(w, at, end)? as u32,
                        0x78B5 => out = real(w, at, end)? as u32,
                        0x9F => channels = number(w, at, end)?,
                        0x6264 => bits = number(w, at, end)?,
                        _ => {}
                    }
                }
            }
            0x6D80 => prefix = packing(w, at, end)?,
            _ => {}
        }
    }
    if kind != 2 {
        return Ok(None);
    }
    let len = private.1 - private.0;
    if len > 256 << 10 {
        return Err(Error::TooBig);
    }
    let mut extra = Vec::new();
    extra.try_reserve_exact(len as usize).map_err(|_| Error::NoMemory)?;
    extra.resize(len as usize, 0);
    w.copy(private.0, &mut extra)?;
    let mut stream = Stream {
        codec: Codec::Mp3,
        rate,
        channels: channels.clamp(1, 8) as u8,
        bits: 0,
        extra: Vec::new(),
        start: 0,
        frames: None,
        guess: 0,
        packet_frames: 0,
        packet_bytes: 0,
        pcm: None,
        whole: None,
    };
    let s = &mut stream;
    let mut sbr = false;
    let codec = core::str::from_utf8(&codec).unwrap_or("");
    let length = match codec {
        "A_OPUS" if extra.len() >= 19 => {
            s.start = u16::from_le_bytes([extra[10], extra[11]]) as u32;
            (s.codec, s.rate, s.channels, s.extra) = (Codec::Opus, 48000, extra[9].max(1), extra);
            (s.packet_frames, s.packet_bytes) = (5760, 61440);
            Length::Ogg(ogg::Kind::Opus)
        }
        "A_VORBIS" => {
            let [id, _, setup] = headers(&extra).ok_or(Error::Bad("Vorbis headers"))?;
            Length::Ogg(ogg::vorbis(id, setup, s)?)
        }
        "A_FLAC" => {
            let mut h = flac::Head::read(extra.get(8..).unwrap_or(&[]))?;
            h.block = if h.block == 0 { 65535 } else { h.block };
            *s = h.stream();
            Length::Ogg(ogg::Kind::Flac(h))
        }
        "A_ALAC" => {
            let (new, frames, _) = alac(&extra, s.clone())?;
            *s = new;
            Length::Alac(frames)
        }
        _ if codec.starts_with("A_AAC") => {
            if extra.is_empty() {
                extra = old_aac(codec, rate, channels);
            }
            let a = Aac::read(&extra)?;
            sbr = a.sbr || out == a.rate * 2;
            s.rate = if a.sbr || !crate::EXTENDED_AUDIO { a.rate } else { a.rate << sbr as u32 };
            s.channels = if a.channels > 0 { a.channels } else { s.channels };
            (s.codec, s.extra, s.packet_frames, s.packet_bytes) = (Codec::Aac, extra, 2048, 8192);
            Length::Each(a.frame << (sbr && crate::EXTENDED_AUDIO) as u32)
        }
        "A_MPEG/L1" | "A_MPEG/L2" | "A_MPEG/L3" => {
            (s.packet_frames, s.packet_bytes) = (1152, 4096);
            Length::Mpeg
        }
        "A_TRUEHD" | "A_MLP" => {
            // two channels are decoded, whatever is there
            s.codec = if codec == "A_MLP" { Codec::Mlp } else { Codec::TrueHd };
            (s.channels, s.extra) = (2, alloc::vec![0; 12]);
            s.packet_frames = ac3::unit(rate);
            s.packet_bytes = 8192;
            Length::Each(s.packet_frames)
        }
        "A_AC3" | "A_EAC3" | "A_DTS" | "A_AC3/BSID9" | "A_AC3/BSID10" => {
            s.codec = match codec {
                "A_EAC3" => Codec::Eac3,
                "A_DTS" => Codec::Dts,

                _ => Codec::Ac3,
            };
            (s.packet_frames, s.packet_bytes) = (4096, 16384);
            Length::Film
        }
        "A_PCM/INT/LIT" | "A_PCM/INT/BIG" | "A_PCM/FLOAT/IEEE" => {
            let kind = match (codec, bits) {
                ("A_PCM/FLOAT/IEEE", _) => pcm::Kind::Float,
                (_, 8) => pcm::Kind::Unsigned,
                _ => pcm::Kind::Int,
            };
            let f = pcm::Format {
                kind,
                bytes: (bits / 8).min(9) as u8,
                big_endian: codec.ends_with("BIG"),
                channels: s.channels,
            };
            if bits % 8 != 0 || !pcm::known(&f) {
                return Err(Error::Unsupported("this kind of PCM"));
            }
            let wide = f.bytes as u32 * f.channels as u32;
            (s.codec, s.pcm, s.bits) = (Codec::Pcm, Some(f), bits as u8);
            s.packet_frames = 32768 / wide;
            s.packet_bytes = s.packet_frames * wide;
            Length::Pcm(wide)
        }
        _ => return Err(Error::Unsupported("this kind of sound in Matroska")),
    };
    s.codec.require()?;
    if !(1..=768_000).contains(&s.rate) {
        return Err(Error::Bad("rate in Matroska"));
    }
    if s.codec != Codec::Opus {
        s.start = span(delay, s.rate).min(1 << 20) as u32;
        // Written by those who count without the high band
        if sbr && !crate::EXTENDED_AUDIO {
            s.start = crate::mp4::core_start(s.start as u64) as u32;
        } else if sbr && s.start > 0 && (s.start < SBR_DELAY || !(s.start - SBR_DELAY).is_multiple_of(128)) {
            s.start += SBR_DELAY;
        }
        if s.start == 0 && codec == "A_MPEG/L3" {
            s.start = mp3::DECODER_DELAY;
        }
    }
    let warm = match length {
        Length::Each(n) => warm(s, n, sbr),
        Length::Mpeg => warm(s, 1152, false),
        Length::Film => 4096,
        Length::Ogg(ogg::Kind::Opus) => ogg::OPUS_WARM as u32,
        _ => 0,
    };
    Ok(Some(Track { number: no, stream, length, prefix, warm }))
}
/// What is left out at the beginning of every packet. Other ways to pack them are not for sound.
fn packing<S: Source>(w: &mut Window<S>, mut at: u64, end: u64) -> Res<Vec<u8>> {
    let mut prefix = Vec::new();
    while let Some((mut at, end)) = next_of(w, 0x6240, &mut at, end)? {
        let (mut scope, mut kind) = (1, 0);
        while let Some((id, mut at, end)) = child(w, &mut at, end)? {
            match id {
                0x5032 => scope = number(w, at, end)?,
                0x5035 => return Err(Error::Unsupported("protected music")),
                0x5034 => {
                    while let Some((id, at, end)) = child(w, &mut at, end)? {
                        match id {
                            0x4254 => kind = number(w, at, end)?,
                            0x4255 => prefix = w.get(at, (end - at).min(64) as usize)?.to_vec(),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        if scope & 1 == 0 {
            prefix.clear();
        } else if kind != 3 {
            return Err(Error::Unsupported("packed Matroska"));
        }
    }
    Ok(prefix)
}
/// The three headers of Vorbis: how many less one, the lengths of the first two, then all of them
fn headers(b: &[u8]) -> Option<[&[u8]; 3]> {
    let mut b = b.strip_prefix(&[2])?;
    let mut sizes = [0; 2];
    for n in &mut sizes {
        loop {
            let (&x, rest) = b.split_first()?;
            (b, *n) = (rest, *n + x as usize);
            if x < 255 {
                break;
            }
        }
    }
    let (a, b) = b.split_at_checked(sizes[0])?;
    let (b, c) = b.split_at_checked(sizes[1])?;
    Some([a, b, c])
}
/// Files from before 2006 have the AudioSpecificConfig in the name of the codec: `A_AAC/MPEG4/LC/SBR`.
pub fn old_aac(codec: &str, rate: u32, channels: u64) -> Vec<u8> {
    const RATES: [u32; 12] = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000];
    let kind = if codec.contains("/MAIN") {
        1
    } else if codec.contains("/LTP") {
        4
    } else {
        2
    };
    let index = |rate| RATES.iter().position(|&r| r == rate).unwrap_or(4) as u16;
    let mut b = (kind << 11 | index(rate) << 7 | (channels.min(7) as u16) << 3).to_be_bytes().to_vec();
    if codec.ends_with("/SBR") {
        b.extend([0x56, 0xE5, 0x80 | (index(rate * 2) as u8) << 3]);
    }
    b
}
/// Nanoseconds as frames
fn span(ns: u64, rate: u32) -> u64 {
    ((ns as u128 * rate as u128 + 500_000_000) / 1_000_000_000).min(1 << 62) as u64
}

/// What stands in front of the sound, or is found from there
struct Movie {
    /// Nanoseconds of a unit of time, and the length in such units
    scale: u64,
    time: f64,
    /// The first track with sound that can be played, or why there is none
    track: Res<Track>,
    /// There is a picture that moves.
    film: bool,
    /// Where places in `CUES` count from
    base: u64,
    cues: Option<(u64, u64)>,
    first: u64,
}
fn movie<S: Source>(w: &mut Window<S>, tags: &mut Tags) -> Res<Movie> {
    let e = elem(w, 0)?.ok_or(Error::Short)?;
    let s = elem(w, e.end.ok_or(Error::Bad("Matroska head"))?)?.ok_or(Error::Short)?;
    if s.id != SEGMENT {
        return Err(Error::Bad("Matroska segment"));
    }
    let none = Err(Error::Unsupported("Matroska without sound"));
    let mut m = Movie { scale: 1_000_000, time: 0.0, track: none, film: false, base: s.at, cues: None, first: 0 };
    let mut title = Vec::new();
    // Everything up to the first cluster, then what the table of contents names behind it
    let (mut later, mut at) = (Vec::new(), s.at);
    for _ in 0..200 {
        let e = match elem(w, at) {
            Ok(Some(e)) if m.first == 0 || e.id != CLUSTER => e,
            Err(e @ Error::Io(_)) => return Err(e),
            // A lost index is no reason not to play.
            _ if m.first == 0 => return Err(Error::Bad("Matroska without clusters")),
            _ => match later.pop() {
                Some(next) => {
                    at = next;
                    continue;
                }
                None => break,
            },
        };
        let end = match e.end {
            _ if e.id == CLUSTER => {
                m.first = at;
                later.retain(|&p| p > at);
                at = w.len();
                continue;
            }
            Some(end) => end.min(w.len()),
            None if m.first > 0 => {
                at = w.len();
                continue;
            }
            None => return Err(Error::Bad("Matroska length")),
        };
        let again = m.first > 0;
        match e.id {
            SEEK_HEAD if !again => {
                let mut at = e.at;
                while let Some((mut at, end)) = next_of(w, 0x4DBB, &mut at, end)? {
                    let (mut id, mut place) = (0, 0);
                    while let Some((kind, at, end)) = child(w, &mut at, end)? {
                        match kind {
                            0x53AB => id = number(w, at, end)? as u32,
                            0x53AC => place = number(w, at, end)?,
                            _ => {}
                        }
                    }
                    if matches!(id, CUES | TAGS | FILES | CHAPTERS) && later.len() < 16 {
                        later.push(s.at.saturating_add(place));
                    }
                }
            }
            INFO => {
                let mut at = e.at;
                while let Some((id, at, end)) = child(w, &mut at, end)? {
                    match id {
                        0x2AD7B1 => m.scale = number(w, at, end)?.clamp(1, 1_000_000_000),
                        0x4489 => m.time = real(w, at, end)?,
                        0x7BA9 => title = text(w, at, end)?,
                        _ => {}
                    }
                }
            }
            TRACKS => {
                let mut at = e.at;
                while let Some((at, end)) = next_of(w, 0xAE, &mut at, end)? {
                    tags.info.film |= is_picture(w, at, end)?;
                    match track(w, at, end).transpose() {
                        None => m.film = true,
                        Some(t) if m.track.is_err() => m.track = t,
                        _ => {}
                    }
                }
            }
            CUES => m.cues = Some((e.at, end)),
            // Damaged words are no reason not to play.
            TAGS | FILES | CHAPTERS => {
                let r = match e.id {
                    TAGS => names(w, e.at, end, tags),
                    FILES => pictures(w, e.at, end, tags),
                    _ => chapters(w, e.at, end, tags),
                };
                if let Err(e @ Error::Io(_)) = r {
                    return Err(e);
                }
            }
            _ => {}
        }
        // One from the table of contents leads on to nothing but the next one.
        at = if again { w.len() } else { end };
    }
    if !title.is_empty() {
        tags.add("TITLE", title);
    }
    Ok(m)
}
/// Names are given for the whole album or for the song in it.
fn names<S: Source>(w: &mut Window<S>, mut at: u64, end: u64, tags: &mut Tags) -> Res<()> {
    while let Some((mut at, end)) = next_of(w, 0x7373, &mut at, end)? {
        let mut album = false;
        while let Some((id, mut at, end)) = child(w, &mut at, end)? {
            if id == 0x63C0 {
                while let Some((id, at, end)) = child(w, &mut at, end)? {
                    album |= id == 0x68CA && number(w, at, end)? >= 50;
                }
                continue;
            }
            if id != 0x67C8 {
                continue;
            }
            let (mut name, mut value) = (Vec::new(), (0, 0));
            while let Some((id, at, end)) = child(w, &mut at, end)? {
                match id {
                    0x45A3 => name = text(w, at, end)?,
                    0x4487 => value = (at, end),
                    _ => {}
                }
            }
            name.make_ascii_uppercase();
            let name = match (core::str::from_utf8(&name).unwrap_or(""), album) {
                ("TITLE", true) => "ALBUM",
                ("ARTIST", true) => "ALBUMARTIST",
                ("TOTAL_PARTS", true) => "TRACKTOTAL",
                ("REPLAYGAIN_GAIN", true) => "REPLAYGAIN_ALBUM_GAIN",
                ("REPLAYGAIN_PEAK", true) => "REPLAYGAIN_ALBUM_PEAK",
                // The number of the album in something larger
                ("PART_NUMBER", true) => continue,
                ("PART_NUMBER", false) => "TRACKNUMBER",
                ("REPLAYGAIN_GAIN", false) => "REPLAYGAIN_TRACK_GAIN",
                ("REPLAYGAIN_PEAK", false) => "REPLAYGAIN_TRACK_PEAK",
                ("LEAD_PERFORMER", _) => "ARTIST",
                ("DATE_RELEASED" | "DATE_RECORDED", _) => "DATE",
                ("LYRICS" | "UNSYNCEDLYRICS", _) => {
                    let len = (value.1 - value.0).min(u32::MAX as u64) as u32;
                    tags.info.lyrics = Place { at: value.0, len, kind: Wrapping::Plain };
                    continue;
                }
                (name, _) => name,
            };
            let value = text(w, value.0, value.1)?;
            tags.add(name, value);
        }
    }
    Ok(())
}
/// The first way to divide it, and of that only what does not lie inside of something else
fn chapters<S: Source>(w: &mut Window<S>, mut at: u64, end: u64, tags: &mut Tags) -> Res<()> {
    let Some((mut at, end)) = next_of(w, 0x45B9, &mut at, end)? else { return Ok(()) };
    tags.chapters = Default::default();
    while let Some((mut at, end)) = next_of(w, 0xB6, &mut at, end)? {
        let (mut start, mut name, mut hidden) = (0, Vec::new(), false);
        while let Some((id, mut at, end)) = child(w, &mut at, end)? {
            match id {
                0x91 => start = number(w, at, end)?,
                0x98 => hidden = number(w, at, end)? != 0,
                0x80 if name.is_empty() => {
                    if let Some((at, end)) = next_of(w, 0x85, &mut at, end)? {
                        name = text(w, at, end)?;
                    }
                }
                _ => {}
            }
        }
        if !hidden {
            tags.chapters.add(start, 1_000_000_000, &String::from_utf8_lossy(&name));
        }
    }
    Ok(())
}
fn pictures<S: Source>(w: &mut Window<S>, mut at: u64, end: u64, tags: &mut Tags) -> Res<()> {
    while let Some((mut at, end)) = next_of(w, 0x61A7, &mut at, end)? {
        let (mut name, mut kind, mut data) = (Vec::new(), Vec::new(), (0, 0));
        while let Some((id, at, end)) = child(w, &mut at, end)? {
            match id {
                0x466E => name = text(w, at, end)?,
                0x4660 => kind = text(w, at, end)?,
                0x465C => data = (at, end),
                _ => {}
            }
        }
        if kind.starts_with(b"image/") {
            let front = name.len() >= 6 && name[..6].eq_ignore_ascii_case(b"cover.");
            let len = (data.1 - data.0).min(u32::MAX as u64) as u32;
            tags.picture(Place { at: data.0, len, kind: Wrapping::Plain }, if front { 3 } else { 0 });
        }
    }
    Ok(())
}

/// A place between two packets
#[derive(Clone, Default)]
struct Spot {
    /// The next element, and the time of the cluster around it
    next: u64,
    time: u64,
    /// The packets of the present block: where the next one begins, and the lengths, the last one first
    place: u64,
    left: Vec<u32>,
    /// The time of the block, until its first packet is taken
    block: Option<u64>,
    /// Nanoseconds at the end of the block that are not real
    discard: u64,
    /// Decoded position of the next packet
    at: u64,
    /// `at` is certain.
    known: bool,
    /// Size of the block before (Vorbis)
    before: u32,
}
struct Mka<S: Source> {
    w: Window<S>,
    t: Track,
    scale: u64,
    base: u64,
    cues: Option<(u64, u64)>,
    first: u64,
    /// The time at which decoded position 0 lies, in frames
    zero: i64,
    /// Frames of an ordinary packet, and what the lengths of all packets are multiples of
    steps: [u32; 2],
    /// Decoded position behind the last packet
    end: Option<u64>,
    target: u64,
    s: Spot,
}
impl<S: Source> Mka<S> {
    /// `play`: also find out where exactly the song ends. Also returns how many bytes of sound there are.
    fn new(mut src: S, tags: &mut Tags, play: bool) -> Res<(Self, u64)> {
        let m = movie(&mut Window::new(&mut src, 8192), tags)?;
        let w = Window::new(src, if play { flac::READ } else { 8192 });
        let bytes = if m.film { 0 } else { w.len() - m.first };
        let mut s = Mka {
            w,
            t: m.track?,
            scale: m.scale,
            base: m.base,
            cues: m.cues,
            first: m.first,
            zero: 0,
            steps: [1; 2],
            end: None,
            target: 0,
            s: Spot::default(),
        };
        s.begin()?;
        let start = s.t.stream.start as u64;
        if s.t.stream.frames.is_none() {
            let long = span((m.time * m.scale as f64) as u64, s.t.stream.rate);
            s.t.stream.guess = long.saturating_sub(start);
            if play || long == 0 {
                s.finish(play)?;
            }
        }
        s.s = s.front();
        Ok((s, bytes))
    }
    fn front(&self) -> Spot {
        Spot { next: self.first, known: true, ..Spot::default() }
    }
    /// Looks at the first packets.
    fn begin(&mut self) -> Res<()> {
        self.s = self.front();
        let (mut every, mut first) = (0, None);
        while let Some(time) = self.block()? {
            let zero = *first.get_or_insert(self.frames(time));
            self.zero = zero;
            // The first packet of Vorbis has a time but makes no sound, so only the second block tells how both belong
            // together. Whole short steps, not to add up what both times were rounded by.
            if let Some([short, _]) = self.t.length.vorbis() {
                let (off, step) = (self.frames(time) - zero - self.s.at as i64, short as i64 / 4);
                self.zero += (off + step / 2).div_euclid(step) * step;
            }
            if self.t.length.vorbis().is_some() && self.s.before == 0 {
                while !self.s.left.is_empty() {
                    self.step()?;
                }
                continue;
            }
            every = self.step()?.map_or(0, |p| p.3);
            break;
        }
        self.steps = match &self.t.length {
            Length::Ogg(ogg::Kind::Opus) => [every, 120],
            Length::Ogg(ogg::Kind::Vorbis { sizes, .. }) => [sizes[0] / 4; 2],
            Length::Each(_) | Length::Mpeg => [every; 2],
            Length::Film => [every, 256],
            _ => [every, 1],
        }
        .map(|n| n.max(1));
        Ok(())
    }
    /// Finds the end by walking through the last cluster.
    fn finish(&mut self, play: bool) -> Res<()> {
        // The last cluster and the one before
        let (mut last, mut other) = (None, None);
        if let Some((mut at, end)) = self.cues {
            while let Ok(Some((at, end))) = next_of(&mut self.w, 0xBB, &mut at, end) {
                if let Ok(Some(c)) = self.cue(at, end) {
                    (other, last) = (last.filter(|l: &(u64, u64)| l.0 < c.0).or(other), Some(c));
                }
            }
        }
        for back in [64 << 10, 1 << 20, FAR] {
            let mut at = self.w.len().saturating_sub(back).max(self.first);
            if last.is_some() {
                break;
            }
            while let Some(c) = self.cluster(at, self.w.len())? {
                (other, last, at) = (last, Some(c), c.0 + 4);
            }
        }
        let Some((mut next, time)) = last.filter(|l| self.w.len() - l.0 <= FAR) else { return Ok(()) };
        if let Some((place, _)) = other.filter(|_| self.t.length.vorbis().is_some()) {
            // The last one may be a single block, and its time alone is not enough.
            next = place;
        }
        let s = &self.t.stream;
        if s.guess == 0 {
            self.t.stream.guess = self.position(time).saturating_sub(s.start as u64);
        }
        if !play {
            return Ok(());
        }
        self.s = if next <= self.first { self.front() } else { Spot { next, ..Spot::default() } };
        while self.step()?.is_some() {}
        if !self.s.known {
            return Ok(());
        }
        let s = &mut self.t.stream;
        let (start, end, cut) = (s.start as u64, self.s.at, span(self.s.discard, s.rate));
        if end <= start + cut {
            return Ok(());
        }
        self.end = Some(end);
        s.guess = end - start - cut;
        // What AAC and MP3 have behind the end is only known when it is written.
        if cut > 0 || !matches!(s.codec, Codec::Aac | Codec::Mp3) {
            s.frames = Some(s.guess);
        }
        Ok(())
    }

    /// Units of time as frames
    fn frames(&self, time: u64) -> i64 {
        span(time.saturating_mul(self.scale), self.t.stream.rate) as i64
    }
    /// The decoded position that is meant by a time
    fn position(&self, time: u64) -> u64 {
        let about = (self.frames(time) - self.zero).max(0) as u64;
        let near = self.doubt();
        let fit = |n: u32| (about + n as u64 / 2) / n as u64 * n as u64;
        self.steps.into_iter().map(fit).find(|p| p.abs_diff(about) <= near).unwrap_or(about)
    }
    /// How wrong a time can be, in frames
    fn doubt(&self) -> u64 {
        span(self.scale, self.t.stream.rate) + 2
    }

    /// The first cluster that begins between `at` and `to`: its place and its time.
    fn cluster(&mut self, mut at: u64, to: u64) -> Res<Option<(u64, u64)>> {
        const PIECE: usize = 4096;
        while at < to {
            let b = self.w.peek(at, PIECE)?;
            let last = b.len() < PIECE;
            let Some(i) = b.windows(4).position(|w| w == CLUSTER.to_be_bytes()) else {
                if last {
                    break;
                }
                at += PIECE as u64 - 3;
                continue;
            };
            let place = at + i as u64;
            at = place + 1;
            let Ok(Some(e)) = elem(&mut self.w, place) else { continue };
            let mut inside = e.at;
            // The time comes first, or right behind a check sum.
            for _ in 0..3 {
                match child(&mut self.w, &mut inside, u64::MAX) {
                    Ok(Some((TIME, at, end))) => match number(&mut self.w, at, end) {
                        Ok(time) if place < to => return Ok(Some((place, time))),
                        _ => break,
                    },
                    Ok(Some((0xBF | 0xEC, ..))) => {}
                    _ => break,
                }
            }
        }
        Ok(None)
    }
    /// The place of a cluster and a time in it
    fn cue(&mut self, mut at: u64, end: u64) -> Res<Option<(u64, u64)>> {
        let mut time = 0;
        while let Some((id, mut at, end)) = child(&mut self.w, &mut at, end)? {
            match id {
                0xB3 => time = number(&mut self.w, at, end)?,
                0xB7 => {
                    let mut place = None;
                    while let Some((id, at, end)) = child(&mut self.w, &mut at, end)? {
                        if id == 0xF1 {
                            place = Some(self.base.saturating_add(number(&mut self.w, at, end)?));
                        }
                    }
                    let place = place.filter(|p| (self.first..self.w.len()).contains(p));
                    if let Some(place) = place {
                        return Ok(Some((place, time)));
                    }
                }
                _ => {}
            }
        }
        Ok(None)
    }
    /// A cluster that begins at decoded position `to` or before, near to it if the file helps
    fn before(&mut self, to: u64) -> Res<u64> {
        let mut best = self.first;
        if let Some((mut at, end)) = self.cues {
            while let Ok(Some((at, end))) = next_of(&mut self.w, 0xBB, &mut at, end) {
                match self.cue(at, end) {
                    Ok(Some((_, time))) if self.position(time) > to => break,
                    Ok(Some((place, _))) => best = place,
                    _ => {}
                }
            }
            // An index that leads to something else is worth nothing.
            if elem(&mut self.w, best).is_ok_and(|e| e.is_some_and(|e| e.id == CLUSTER)) {
                return Ok(best);
            }
            self.cues = None;
        }
        let s = &self.t.stream;
        let hi = (self.w.len(), s.start as u64 + s.length());
        let near = (64 << 10, 5 * s.rate as u64);
        let found = flac::approach((self.first, 0), hi, to, near, FAR / 4, |mid, end| {
            Ok(self.cluster(mid, end)?.map(|(place, time)| (place, self.position(time))))
        })?;
        Ok(found.0)
    }

    fn packet(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let most = out.len().min(self.t.stream.packet_bytes as usize);
        let n = self.t.prefix.len();
        while let Some((place, len, at, frames)) = self.step()? {
            let whole = n + len as usize;
            if whole > most || len == 0 || frames > self.t.stream.packet_frames {
                continue;
            }
            out[..n].copy_from_slice(&self.t.prefix);
            self.w.copy(place, &mut out[n..whole])?;
            let warm_up = frames == 0 || at + frames as u64 <= self.target;
            return Ok(Some(Packet { len: whole, at, frames, warm_up }));
        }
        Ok(None)
    }
    /// Steps to the next block of the track. Returns its time, or `None` at the end.
    fn block(&mut self) -> Res<Option<u64>> {
        loop {
            let at = self.s.next;
            let e = match elem(&mut self.w, at) {
                Ok(Some(Elem { id: SEGMENT | CLUSTER, at, .. })) => {
                    self.s.next = at;
                    continue;
                }
                // Another film behind this one
                Ok(Some(Elem { id: 0x1A45_DFA3, .. })) | Ok(None) => return Ok(None),
                Err(e @ Error::Io(_)) => return Err(e),
                Ok(Some(e)) if known(e.id) => e.end.filter(|&end| end <= self.w.len()).map(|end| (e.id, e.at, end)),
                _ => None,
            };
            let Some((id, at, end)) = e else {
                let Some((place, _)) = self.cluster(at + 1, self.w.len().min(at + FAR))? else {
                    self.s.next = self.w.len();
                    return Ok(None);
                };
                self.s = Spot { next: place, at: self.s.at, ..Spot::default() };
                continue;
            };
            self.s.next = end;
            match id {
                GROUP => self.s.next = at,
                TIME => self.s.time = number(&mut self.w, at, end)?,
                DISCARD if end - at <= 8 && end > at => {
                    let v = (number(&mut self.w, at, end)? << (64 - 8 * (end - at))) as i64 >> (64 - 8 * (end - at));
                    self.s.discard = v.max(0) as u64;
                }
                BLOCK | SIMPLE => {
                    if let Some(time) = self.laces(at, end)? {
                        return Ok(Some(time));
                    }
                }
                _ => {}
            }
        }
    }
    /// Takes a block apart: track, time, flags, then one packet or several with their lengths before them.
    fn laces(&mut self, at: u64, end: u64) -> Res<Option<u64>> {
        // 255 lengths of up to four bytes are more than anybody writes.
        let b = self.w.peek(at, (end - at).min(1100) as usize)?;
        let Some((_, n)) = vint(b).filter(|v| v.0 == self.t.number) else { return Ok(None) };
        let Some(&[t0, t1, flags]) = b.get(n..n + 3) else { return Ok(None) };
        let time = self.s.time.saturating_add_signed(i16::from_be_bytes([t0, t1]) as i64);
        let left = &mut self.s.left;
        left.clear();
        let mut i = n + 3;
        let mode = flags >> 1 & 3;
        if mode != 0 {
            let Some(&more) = b.get(i) else { return Ok(None) };
            i += 1;
            let mut last = 0i64;
            for k in 0..more as usize {
                let size = match mode {
                    1 => {
                        let ones = b.get(i..).unwrap_or(&[]).iter().take_while(|&&c| c == 255).count();
                        i += ones + 1;
                        b.get(i - 1).map(|&c| ones as i64 * 255 + c as i64)
                    }
                    2 => Some((end - at - i as u64) as i64 / (more as i64 + 1)),
                    // The first as it is, the others as a difference to the one before
                    _ => b.get(i..).and_then(vint).map(|(v, n)| {
                        i += n;
                        if k == 0 {
                            v as i64
                        } else {
                            last + v as i64 - ((1 << (7 * n - 1)) - 1)
                        }
                    }),
                };
                let Some(size) = size.filter(|s| (0..=(end - at) as i64).contains(s)) else { return Ok(None) };
                last = size;
                left.push(size as u32);
            }
        }
        let place = at + i as u64;
        let sum: u64 = left.iter().map(|&n| n as u64).sum();
        let Some(rest) = end.checked_sub(place + sum).filter(|&n| n <= FAR) else { return Ok(None) };
        left.push(rest as u32);
        if let (Length::Pcm(wide), [size]) = (&self.t.length, &left[..]) {
            // Nobody limits the length of these.
            let (whole, most) = (size - size % wide, self.t.stream.packet_bytes);
            left.clear();
            left.extend((0..whole.div_ceil(most)).map(|i| (whole - i * most).min(most)));
        }
        left.reverse();
        (self.s.place, self.s.block, self.s.discard) = (place, Some(time), 0);
        Ok(Some(time))
    }
    /// The next packet: place and length in the file, decoded position, frames.
    fn step(&mut self) -> Res<Option<(u64, u32, u64, u32)>> {
        loop {
            let Some(len) = self.s.left.pop() else {
                if self.block()?.is_none() {
                    return Ok(None);
                }
                continue;
            };
            let place = self.s.place;
            self.s.place += len as u64;
            if let Some(time) = self.s.block.take() {
                let at = self.position(time);
                // A tenth of a second is no rounding: something is missing.
                let gap = self.s.at + self.t.stream.rate as u64 / 10 + self.t.stream.packet_frames as u64;
                if !self.s.known || at > gap {
                    self.s.at = self.s.at.max(at);
                    // The time of a block of Vorbis without the one before is that of sound that will not come.
                    self.s.known = self.t.length.vorbis().is_none() || self.s.before > 0;
                }
            }
            let mut b = [0; HEAD + 64];
            let n = self.t.prefix.len();
            b[..n].copy_from_slice(&self.t.prefix);
            let more = self.w.peek(place, (len as usize).min(HEAD))?;
            b[n..n + more.len()].copy_from_slice(more);
            let b = &b[..n + more.len()];
            let Some(frames) = self.t.length.frames(b, len, &mut self.s.before) else { continue };
            let at = self.s.at;
            self.s.at += frames as u64;
            return Ok(Some((place, len, at, frames)));
        }
    }
}
/// Elements that are met between and in clusters
fn known(id: u32) -> bool {
    matches!(id, TIME | GROUP | BLOCK | SIMPLE | DISCARD | SEEK_HEAD | INFO | TRACKS | CUES | TAGS | FILES)
        // Void, check sum, chapters, and what else a cluster or a group may hold
        || matches!(id, 0xEC | 0xBF | 0x1043_A770 | 0xA7 | 0xAB | 0x5854 | 0x9B | 0xFB | 0xFA | 0xFD | 0xA4 | 0x75A1 | 0x8E | 0xC8 | 0xAF)
}

impl<S: Source> Demux for Mka<S> {
    fn stream(&self) -> &Stream {
        &self.t.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        // When the card says no, the same packet is due again.
        let here = self.s.clone();
        let r = self.packet(out);
        if matches!(r, Err(Error::Io(_))) {
            self.s = here;
        }
        r
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.target = to;
        if let Some(end) = self.end.filter(|&end| to >= end) {
            self.s = Spot { next: self.w.len(), at: end, known: true, ..Spot::default() };
            return Ok(end);
        }
        let need = to.saturating_sub(self.t.warm as u64);
        // Vorbis: one packet alone is no sound, and only the time of the next block helps. Up to eight packets share one.
        let vorbis = self.t.length.vorbis();
        let back = need.saturating_sub(vorbis.map_or(0, |s| 10 * s[1] as u64) + self.doubt());
        let next = self.before(back)?;
        self.s = if next <= self.first { self.front() } else { Spot { next, ..Spot::default() } };
        let mut last = None;
        loop {
            let here = self.s.clone();
            let Some((.., at, n)) = self.step()? else { return Ok(self.s.at.min(to)) };
            if self.s.known && at + n as u64 > need {
                let (spot, at) = last.unwrap_or((here, at));
                self.s = spot;
                return Ok(at.min(to));
            }
            last = (vorbis.is_some() && self.s.known).then_some((here, at));
        }
    }
}

pub fn open(src: Box<dyn Source>, _name: &str) -> Res<Box<dyn Demux>> {
    Ok(Box::new(Mka::new(src, &mut Tags::default(), true)?.0))
}
pub fn probe(src: &mut dyn Source, _name: &str) -> Res<Info> {
    let mut tags = Tags::default();
    match Mka::new(src, &mut tags, false) {
        Ok((s, bytes)) => Ok(tags.finish(&s.t.stream, bytes)),
        Err(Error::Io(e)) => Err(Error::Io(e)),
        Err(_) if tags.info.film => Ok(tags.info),
        Err(e) => Err(e),
    }
}
