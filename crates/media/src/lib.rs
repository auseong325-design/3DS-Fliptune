// SPDX-License-Identifier: MIT
//! Sound files: what they say about themselves, and their packets one after another. PCM and block ADPCM are unpacked here.
//!
//! Positions are counted in frames (one value for every channel) of the decoded sound. A decoder puts out some frames before
//! the first real one; `Stream::start` says how many. "Decoded position" counts from the decoder's first frame, "song
//! position" from the first real one: song = decoded - start.
//! Nothing is ever cut by guessing: without written numbers `start` is what the format itself fixes, and the end is the end.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use ft_base::{Error, Res, Source};

mod ac3;
mod adpcm;
pub mod adts;
mod ape;
pub mod apev2;
pub mod asf;
mod atari;
mod chapters;
mod chips;
pub mod cue;
pub mod disc;
mod dosfm;
mod dsd;
mod dst;
mod even;
pub mod field;
pub mod film;
pub mod flac;
mod flow;
mod framed;
mod frames;
pub mod id3;
mod latm;
mod lc3;
#[cfg(test)]
mod made;
mod mhas;
pub mod mka;
mod mobilescore;
mod more;
pub mod mp3;
pub mod mp4;
mod mpc;
mod odd;
pub mod ogg;
mod old;
pub mod packed;
pub mod pcm;
mod phone;
mod portable;
mod quick;
#[cfg(test)]
mod rare;
mod real;
pub mod render;
mod ring;
mod sdat;
mod second;
mod sony;
pub mod stream;
mod tak;
mod tta;
mod txtp;
mod umx;
mod usac;
pub mod vorbis_comment;
pub mod wav;
mod wavpack;
mod work;
mod xll;
mod xma;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Codec {
    /// Layer 1, 2 and 3
    Mp3 = 1,
    /// AAC Main, LC, LTP, and HE-AAC (LC core in the public build). `extra` is the AudioSpecificConfig; empty for ADTS
    Aac = 2,
    /// `extra` is the 34 bytes of STREAMINFO
    Flac = 4,
    /// `extra` is OpusHead
    Opus = 5,
    /// `extra` is the three header packets, each with its length (u32 LE) before it
    Vorbis = 6,
    /// `extra` is the ALAC magic cookie (24 or more bytes, without the atom header)
    Alac = 7,
    /// See `Stream::pcm`
    Pcm = 8,
    Tta = 9,
    WavPack,
    Ape,
    Mpc7,
    Mpc8,
    Tak,
    Ac3,
    Eac3,
    Dts,
    AmrNb,
    AmrWb,
    Speex,
    DsdLsbfPlanar,
    DsdMsbfPlanar,
    DsdMsbf,
    Wma1,
    Wma2,
    WmaPro,
    WmaLossless,
    WmaVoice,
    // From here on `extra` begins with three words for the decoder: `even::Kind::setup`
    TrueHd,
    Mlp,
    Atrac1,
    Atrac3,
    Atrac3p,
    Atrac9,
    Hca,
    Xma1,
    Xma2,
    Als,
    Shorten,
    Ra144,
    Ra288,
    Cook,
    Sipr,
    Ralf,
    Qdm2,
    Qdmc,
    Mace3,
    Mace6,
    Qcelp,
    TwinVq,
    Gsm,
    GsmMs,
    G722,
    G7231,
    G726,
    G726Le,
    G728,
    G729,
    Ilbc,
    Evrc,
    TrueSpeech,
    Dss,
    /// Pieces of an image of a CD, each packed in its own way: see `disc::chd`
    Disc = 63,
    Render = 64,
    Nellymoser,
    Sbc,
    AptX,
    AptXHd,
    Qoa,
    Osq,
    Rka,
    WavArc,
    Bonk,
    Dfpwm,
    MsnSiren = 76,
    /// Interplay's, not the one of Windows
    Acm,
    /// All kinds that `adpcm` does not know: the second byte of the second word tells which
    Adpcm,
    Sdx2,
    Cbd2,
    Snd1,
    Imc,
    Iac,
    /// Length-prefixed LC3 or LC3plus frames. Existing identifiers stay unchanged.
    Lc3 = 84,
    Usac = 85,
    Xll = 86,
    Mpegh = 87,
}
pub const ALL_CODECS: bool = cfg!(ft_all_codecs);
/// HE-AAC (including Parametric Stereo) and WMA Pro/Lossless in the two local editions.
pub const EXTENDED_AUDIO: bool = cfg!(ft_audio_codecs);

impl Codec {
    /// Keep the file numbers stable even when a decoder is absent.
    pub fn available(self) -> bool {
        use Codec::*;
        match self {
            WmaPro | WmaLossless => EXTENDED_AUDIO,
            Eac3 | Atrac9 | Xma1 | Xma2 | Als | Lc3 | Usac | Xll | Mpegh => ALL_CODECS,
            _ => true,
        }
    }

    fn require(self) -> Res<()> {
        self.available().then_some(()).ok_or(Error::Unsupported("sound"))
    }

    /// All of them, so that a number kept in a file finds its codec again. New ones belong here too.
    pub const ALL: [Codec; 85] = {
        use Codec::*;
        [
            Mp3,
            Aac,
            Flac,
            Opus,
            Vorbis,
            Alac,
            Pcm,
            Tta,
            WavPack,
            Ape,
            Mpc7,
            Mpc8,
            Tak,
            Ac3,
            Eac3,
            Dts,
            AmrNb,
            AmrWb,
            Speex,
            DsdLsbfPlanar,
            DsdMsbfPlanar,
            DsdMsbf,
            Wma1,
            Wma2,
            WmaPro,
            WmaLossless,
            WmaVoice,
            Disc,
            Render,
            TrueHd,
            Mlp,
            Atrac1,
            Atrac3,
            Atrac3p,
            Atrac9,
            Hca,
            Xma1,
            Xma2,
            Als,
            Shorten,
            Ra144,
            Ra288,
            Cook,
            Sipr,
            Ralf,
            Qdm2,
            Qdmc,
            Mace3,
            Mace6,
            Qcelp,
            TwinVq,
            Gsm,
            GsmMs,
            G722,
            G7231,
            G726,
            G726Le,
            G728,
            G729,
            Ilbc,
            Evrc,
            TrueSpeech,
            Dss,
            Nellymoser,
            Sbc,
            AptX,
            AptXHd,
            Qoa,
            Osq,
            Rka,
            WavArc,
            Bonk,
            Dfpwm,
            MsnSiren,
            Acm,
            Adpcm,
            Sdx2,
            Cbd2,
            Snd1,
            Imc,
            Iac,
            Lc3,
            Usac,
            Xll,
            Mpegh,
        ]
    };
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub codec: Codec,
    /// Of the decoded sound, after SBR when the file says that it has it. The decoder may correct it.
    pub rate: u32,
    /// In the file. Decoders always deliver two.
    pub channels: u8,
    /// Bits that carry something, 0 for lossy codecs
    pub bits: u8,
    pub extra: Vec<u8>,
    /// Decoded frames to throw away before the first real one
    pub start: u32,
    /// Real frames in the song, when the file says so
    pub frames: Option<u64>,
    /// The best guess of the same when it does not
    pub guess: u64,
    /// The most frames one packet can become, and the most bytes it can have. Limits for memory, true for every packet:
    /// a packet beyond them is an error of the file.
    pub packet_frames: u32,
    pub packet_bytes: u32,
    pub pcm: Option<pcm::Format>,
    /// Computed music (`Codec::Render`): the packets only name places, the decoder needs all of the file.
    pub whole: Option<Arc<render::Whole>>,
}
impl Stream {
    pub fn length(&self) -> u64 {
        self.frames.unwrap_or(self.guess)
    }
    /// The places of the packets are only rough, however far on: what the decoder has given is the time.
    pub fn untimed(&self) -> bool {
        matches!(self.codec, Codec::Shorten | Codec::Osq | Codec::WavArc | Codec::Bonk | Codec::Acm)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    /// Bytes written to the buffer
    pub len: usize,
    /// Decoded position of its first frame
    pub at: u64,
    /// Frames it becomes; 0 when only the decoder will know
    pub frames: u32,
    /// Decode it, but it only prepares the decoder: its sound counts as not there (the packets that `seek` steps back over)
    pub warm_up: bool,
}

/// What `Demux::study` found out
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Study {
    /// It is worth asking again
    pub more: bool,
    /// The next packet and all behind it lie so many frames later than was thought: the `at` of what came before was wrong by as much
    pub moved: i64,
    /// So long is the song, in frames
    pub length: Option<u64>,
}

/// Packets of one song, in order.
pub trait Demux: Send {
    fn stream(&self) -> &Stream;
    /// Before the first read, use the complete original recording without the automatic repeat or fade.
    fn single_pass(&mut self) -> Res<()> {
        if self.stream().loop_points().is_some() {
            return Err(Error::Unsupported("single pass"));
        }
        Ok(())
    }
    /// The next packet into `out`, which has room for `packet_bytes`. `None` at the end. Damaged places are stepped over
    /// where the format allows it; `at` of the next packet tells how much is missing.
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>>;
    /// Moves to decoded position `to` (or the end). The next packet is the first one the decoder needs, so that the frame at
    /// `to` comes out exactly as in one go. Returns the decoded position of that packet, at most `to`.
    /// Files without a table are searched by measuring, not by reading everything. In MP3 and ADTS files with frames of
    /// changing size a jump of more than 4 MB into the unknown may land a little beside `to`. If the number of frames is
    /// known, `at` is put right close to the end: that may be a step back, once, by a few packets.
    fn seek(&mut self, to: u64) -> Res<u64>;
    /// For the time when nothing else is to be read: looks at one more piece of the file (one read of the card), so that places
    /// that are only estimated until then become right. Does not touch what `next` gives, except for its numbers.
    fn study(&mut self) -> Res<Study> {
        Ok(Study::default())
    }
}

/// Opens a song. The contents decide; the name only helps when the contents leave a doubt. `a.nsf*3` as the name means the
/// third song in the file.
pub fn open(src: Box<dyn Source>, name: &str) -> Res<Box<dyn Demux>> {
    open_with(src, name, None)
}
/// The same for somebody who can also open the files that lie beside the song: some computed music wants them.
pub fn open_with(src: Box<dyn Source>, name: &str, beside: Option<Arc<dyn render::Beside>>) -> Res<Box<dyn Demux>> {
    if let Some((path, n)) = render::split(name) {
        if txtp::known(path) {
            if n > 1 {
                return Err(Error::Bad("song number"));
            }
            return txtp::open(src, path, beside);
        }
    }
    let song = demux(src, name, beside)?;
    song.stream().codec.require()?;
    Ok(song)
}

fn demux(mut src: Box<dyn Source>, name: &str, beside: Option<Arc<dyn render::Beside>>) -> Res<Box<dyn Demux>> {
    if packed::is(name) {
        return packed::open(src, name, beside);
    }
    let mut head = [0; if render::HEAD > 132 { render::HEAD } else { 132 }];
    let n = src.read_at(0, &mut head)?;
    let head = &head[..n];
    if let Some((path, num)) = render::split(name) {
        if path.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("wvc")) {
            return Err(Error::Unsupported("WVC companion"));
        }
        if ring::known(path) {
            if num > 1 {
                return Err(Error::Bad("song number"));
            }
            return ring::open(src, path);
        }
        if mhas::known(path) {
            Codec::Mpegh.require()?;
            if num > 1 {
                return Err(Error::Bad("song number"));
            }
            return mhas::open(src, beside);
        }
        if lc3::known(path) {
            if num > 1 {
                return Err(Error::Bad("song number"));
            }
            return lc3::open(src, beside);
        }
        if latm::known(path, head) {
            if num > 1 {
                return Err(Error::Bad("song number"));
            }
            return latm::open(src, beside);
        }
        if mobilescore::known(&mut *src, path)? {
            if num > 1 {
                return Err(Error::Bad("song number"));
            }
            return mobilescore::open(src, path, beside);
        }
        if let Some(form) = portable::detect(path, head) {
            if num > 1 {
                return Err(Error::Bad("song number"));
            }
            let (t, reader) = form.track(&mut *src, None)?;
            return Ok(second::owned(src, t, reader));
        }
        if stream::bank::known(head, path) {
            return stream::bank::open(src, path, num, beside.as_deref());
        }
    }
    if head.starts_with(umx::MAGIC) {
        let (_, song) = render::split(name).ok_or(Error::Bad("song number"))?;
        return umx::open(src, song);
    }
    // AMUSIC identifies itself after the instrument and order tables.
    let mut detected = render::identify(name, head);
    if detected.is_none() && src.len() >= 1072 {
        if let Some((path, song)) = render::split(name) {
            if path.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("amd")) {
                let mut marker = [0; 9];
                src.read_full(1062, &mut marker)?;
                if render::head_amd(&marker) {
                    detected = Some((4, song));
                }
            }
        }
    }
    if let Some(it @ (kind, song)) = detected {
        // the streams of an archive are not computed
        if kind == render::ARCHIVE {
            let songs = sdat::Songs::read(&mut *src, false)?;
            let one = songs.as_ref().and_then(|s| s.all.get(song.max(1) as usize - 1));
            if songs.is_some() && one.is_none() {
                return Err(Error::Missing);
            }
            if let Some((at, len)) = one.and_then(|s| s.stream) {
                return stream::open_track(Box::new(sdat::Part { src, at, len }), 0);
            }
        }
        return Ok(Box::new(render::RenderDemux::open(&mut *src, it, name, beside)?));
    }
    if disc::is(head, name) {
        return disc::open(src, name, beside);
    }
    let (name, piece) = render::split(name).unwrap_or((name, 0));
    if piece > 1 && odd::xa(head) {
        let (t, r) = odd::disc(&mut src, piece as usize - 1, None)?;
        return Ok(second::owned(src, t, r));
    }
    if piece > 1 {
        return stream::open_track(src, u8::try_from(piece - 1).map_err(|_| Error::Bad("song number"))?);
    }
    if ALL_CODECS
        && head.starts_with(b"wvpk")
        && name.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("wv"))
    {
        if let Some(b) = beside.as_deref() {
            return wavpack::open(src, name, b);
        }
    }
    if ALL_CODECS && xll::candidate(head) {
        return xll::open(src, beside.as_deref());
    }
    if second::known(head, name) {
        return Ok(stream::pair::join(second::open(src, name)?, name, beside.as_deref()));
    }
    match sniff(head) {
        Some(Form::Flac) => flac::open(src, name),
        Some(Form::Ogg) => ogg::open(src, name),
        Some(Form::Mp4) => mp4::open(src, beside.as_deref().is_none_or(|b| b.new_console())),
        Some(Form::Wav) => wav::open(src, name),
        Some(Form::Mka) => mka::open(src, name),
        None => frames::open(src, name),
    }
}
/// What is written in the file, for the library. Reads as little as possible: the console reads 20,000 of them.
pub fn probe(src: &mut dyn Source, name: &str) -> Res<Info> {
    probe_in(src, name, &mut None)
}

/// Like probe, sharing a weak ID3 encoding hint between files of a single folder.
pub fn probe_in(src: &mut dyn Source, name: &str, nearby: &mut Option<ft_text::Charset>) -> Res<Info> {
    probe_with(src, name, nearby, None)
}
/// The same for somebody who can open the files beside it: what describes the image of a disc has nothing but their names.
pub fn probe_with(
    src: &mut dyn Source,
    name: &str,
    nearby: &mut Option<ft_text::Charset>,
    beside: Option<&dyn render::Beside>,
) -> Res<Info> {
    if packed::is(name) {
        return packed::probe(src, name);
    }
    let (plain, number) = render::split(name).unwrap_or((name, 0));
    if txtp::known(plain) {
        if number > 1 {
            return Err(Error::Bad("song number"));
        }
        return txtp::probe(src, plain, nearby, beside);
    }
    let mut src = Kept::new(src)?;
    if plain.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("wvc")) {
        return Err(Error::Unsupported("WVC companion"));
    }
    if ring::known(plain) {
        return ring::probe(&mut src, plain);
    }
    if ALL_CODECS && mhas::known(plain) {
        return mhas::probe(&mut src);
    }
    if lc3::known(plain) {
        return lc3::probe(&mut src);
    }
    if latm::known(plain, &src.head) {
        return latm::probe(&mut src);
    }
    if mobilescore::known(&mut src, plain)? {
        return mobilescore::probe(&mut src, plain);
    }
    if let Some(form) = portable::detect(plain, &src.head) {
        let mut info = Info::default();
        let (t, _) = form.track(&mut src, Some(&mut info))?;
        return Ok(second::told(&t, src.len(), info));
    }
    if stream::bank::known(&src.head, name) {
        return stream::bank::probe(&mut src, name, beside);
    }
    if disc::is(&src.head, name) {
        return disc::probe(&mut src, name, beside);
    }
    if src.head.starts_with(umx::MAGIC) {
        return umx::probe(&mut src);
    }
    // .mad can also be a music module. A film announces itself with an EA key frame.
    if src.head.starts_with(b"MADk") {
        return Ok(Info { film: true, ..Info::default() });
    }
    if let Some((kind, _)) = render::identify(name, &src.head) {
        return chips::probe(&mut src, kind, name);
    }
    if src.head.starts_with(b"SCHl") && src.head.len() >= 8 {
        let at = u32::from_le_bytes(src.head[4..8].try_into().unwrap_or_default()) as usize;
        if at >= 8 && at <= src.head.len().saturating_sub(4) && &src.head[at..at + 4] == b"pIQT" {
            return Ok(Info { film: true, ..Info::default() });
        }
    }
    if (odd::xa(&src.head) || name.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("str")))
        && odd::has_picture(&mut src)?
    {
        return Ok(Info { film: true, ..Info::default() });
    }
    if second::known(&src.head, name) {
        return second::probe(&mut src, name);
    }
    match sniff(&src.head) {
        Some(Form::Flac) => flac::probe(&mut src, name),
        Some(Form::Ogg) => ogg::probe(&mut src, name),
        Some(Form::Mp4) => mp4::probe(&mut src, name),
        Some(Form::Wav) => wav::probe(&mut src, name),
        Some(Form::Mka) => mka::probe(&mut src, name),
        None => frames::probe_in(&mut src, name, nearby),
    }
}
/// Endings supported by this build.
pub fn playable(ext: &str) -> bool {
    !omitted(ext) && song_ending(ext)
}
fn omitted(ext: &str) -> bool {
    !ALL_CODECS && matches!(ext, "at9" | "xma" | "eac3" | "ec3" | "lc3" | "lc3plus" | "mhas" | "mha")
}
/// A New-only ending is distinct from a New-only profile of a common format.
pub fn new_ending(ext: &str) -> bool {
    render::new_ending(ext) || ext.eq_ignore_ascii_case("mhas") || ext.eq_ignore_ascii_case("mha")
}
/// Short files in these formats are often complete tracks, including untagged
/// phone recordings and ringtones. Do not treat their directory as game assets.
pub fn short_track(ext: &str) -> bool {
    new_ending(ext)
        || ring::ending(ext)
        || ["mmf", "mld", "mfi", "lc3", "lc3plus", "3gp", "3ga", "3g2", "txtp"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
}
/// Keep addresses, including the numbers inside archives, the same in both builds.
#[rustfmt::skip]
pub fn song_ending(ext: &str) -> bool {
    matches!(
        ext,
        "mp3" | "mp2" | "mp1" | "mpa" | "m2a" | "m1a" | "aac" | "adts" | "alac" | "m4a" | "m4b" | "m4r" | "mp4" | "mov" | "3ga" | "3gp" | "3g2" | "dfpwm" | "txtp" | "mmf" | "mld" | "mfi" | "latm" | "loas" | "lc3" | "lc3plus" | "mhas" | "mha"
            | "rtttl" | "rttl" | "rtx" | "imy" | "imelody" | "emy" | "ott"
            | "flac" | "ogg" | "oga" | "opus" | "wav" | "wave" | "aif" | "aiff" | "aifc" | "mka" | "mkv" | "webm" | "weba"
    )
        || second::playable(ext) || stream::bank::playable(ext)
        || render::kind(ext).is_some()
}

/// Endings of files that are an album by themselves if they have music in them, which only a look inside can tell
pub fn holds(ext: &str) -> bool {
    disc::known(ext) || packed::known(ext)
}

pub(crate) enum Form {
    Flac,
    Ogg,
    Mp4,
    Wav,
    Mka,
}
/// The formats that say who they are in their first 12 bytes. MP3 and ADTS do not, and ID3 can stand before several.
pub(crate) fn sniff(b: &[u8]) -> Option<Form> {
    let word = |at: usize| b.get(at..at + 4).unwrap_or(&[]);
    match (word(0), word(4), word(8)) {
        (b"fLaC", ..) => Some(Form::Flac),
        (b"OggS", ..) => Some(Form::Ogg),
        (b"\x1A\x45\xDF\xA3", ..) => Some(Form::Mka),
        (b"RIFF" | b"RF64" | b"BW64", _, b"WAVE") | (b"FORM", _, b"AIFF" | b"AIFC") => Some(Form::Wav),
        (_, b"ftyp" | b"moov" | b"mdat" | b"free" | b"skip" | b"wide" | b"pnot", _) => Some(Form::Mp4),
        _ => None,
    }
}

/// Remembers the beginning of a file, so that finding out the format costs no extra read.
struct Kept<'a> {
    src: &'a mut dyn Source,
    head: Vec<u8>,
}
impl<'a> Kept<'a> {
    fn new(src: &'a mut dyn Source) -> Res<Self> {
        let mut head = alloc::vec![0; src.len().min(16 << 10) as usize];
        let n = src.read_at(0, &mut head)?;
        head.truncate(n);
        Ok(Kept { src, head })
    }
}
impl Source for Kept<'_> {
    fn len(&self) -> u64 {
        self.src.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = (&self.head[..]).read_at(at, buf)?;
        if n == buf.len() {
            return Ok(n);
        }
        Ok(n + self.src.read_at(at + n as u64, &mut buf[n..])?)
    }
}

/// A piece of a file as a file of its own.
pub(crate) struct Part<S> {
    pub src: S,
    pub at: u64,
    pub len: u64,
}
impl<S: Source> Source for Part<S> {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = self.len.saturating_sub(at).min(buf.len() as u64) as usize;
        self.src.read_at(self.at + at.min(self.len), &mut buf[..n])
    }
}

/// Loudness as written in the file, ReplayGain or R128. Hundredths of a decibel; peaks 0 = unknown, 32768 = full scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gain {
    pub track: Option<i16>,
    pub album: Option<i16>,
    pub track_peak: u16,
    pub album_peak: u16,
}

/// Where in the file something lies that is read only when it is wanted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub at: u64,
    pub len: u32,
    pub kind: Wrapping,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Wrapping {
    /// The bytes as they are
    #[default]
    Plain = 0,
    /// ID3v2 with the zero bytes that hide false frame starts
    Unsync = 1,
    /// METADATA_BLOCK_PICTURE in base64, inside the pages of an Ogg stream
    OggBase64 = 2,
    /// Text in the character set that its first byte tells, as ID3v2 stores lyrics
    Id3Text = 3,
    /// The bytes as they are, but inside the pages of an Ogg stream
    Ogg = 4,
    /// A picture in an archive, packed by itself. `len` are the packed bytes.
    Deflate = 6,
    /// Member number `at` of an archive: a picture, or a song that has one
    Member = 7,
}
/// The contents of a place, as if it were a file of its own. Lyrics come out as UTF-8, those with times as LRC.
pub fn at_place(src: Box<dyn Source>, place: Place) -> Res<Box<dyn Source>> {
    let inside = place.at.checked_add(place.len as u64).is_some_and(|end| end <= src.len());
    if !inside && place.kind != Wrapping::Member {
        return Err(Error::Short);
    }
    match place.kind {
        Wrapping::Plain => Ok(Box::new(Part { src, at: place.at, len: place.len as u64 })),
        Wrapping::Unsync => id3::unsync(src, place),
        Wrapping::OggBase64 => vorbis_comment::picture(src, place),
        Wrapping::Id3Text => id3::lyrics(src, place),
        Wrapping::Ogg => Ok(Box::new(ogg::unpaged(src, place)?)),
        Wrapping::Deflate => packed::picture(src, place),
        Wrapping::Member => packed::member(src, place.at),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub said: Said,
    /// `; ` between several
    pub genre: String,
    pub composer: String,
    pub year: u16,
    pub track: u16,
    pub tracks: u16,
    pub disc: u8,
    pub discs: u8,
    pub ms: u32,
    pub codec: Option<Codec>,
    pub rate: u32,
    pub channels: u8,
    pub bits: u8,
    pub kbps: u16,
    pub gain: Gain,
    /// The front cover if there are several
    pub cover: Place,
    pub lyrics: Place,
    pub compilation: bool,
    /// There is a moving picture in it. When nothing here can play its sound, `codec` is `None`.
    pub film: bool,
    /// The songs in the file when there are several. `open` finds the third one as `name*3`. Title and artist above are then
    /// those of the file.
    pub pieces: Vec<Piece>,
    /// What the file says about each of them, when they are songs by several people or of several kinds. Else empty
    pub details: Vec<Info>,
    /// Where the songs or chapters begin in a file that is one long sound: more than one, in order, if there are any
    pub sheet: Option<Box<cue::Sheet>>,
}
/// How names are read, or under which words they are to be sorted, if the file says so: kana, Latin letters
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
}
/// One of several songs in a file
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    /// Empty if it has no name of its own
    pub title: String,
    /// 0 if nobody knows
    pub ms: u32,
}

/// The filter of the player that turns DSD into PCM is late by so many frames of 88.2 kHz: `Stream::start` of such a file.
pub const DSD_DELAY: u32 = 6;
/// DSD time is counted in bytes per channel, not in output PCM frames.
pub fn valid_rate(codec: Codec, rate: u32) -> bool {
    (1..=768_000).contains(&rate)
        || ALL_CODECS
            && matches!(codec, Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf)
            && matches!(rate, 1_411_200 | 2_822_400)
}

/// One complete MPEG audio or ADTS frame in a video stream.
/// Returns codec, byte count, sampling rate, channel count and decoded frame count.
pub fn movie_audio_header(bytes: &[u8]) -> Option<(Codec, u32, u32, u8, u32)> {
    let (codec, h) =
        mp3::head(bytes).map(|h| (Codec::Mp3, h)).or_else(|| adts::head(bytes).map(|h| (Codec::Aac, h)))?;
    Some((codec, h.len, h.rate, h.channels, h.frames))
}
/// The frame that begins here, if the head of one does: its bytes, and the frames of sound in it. MPEG, AC-3 and AMR.
pub fn movie_frame(codec: Codec, mut bytes: &[u8]) -> Option<(u32, u32)> {
    match codec {
        Codec::Mp3 => mp3::head(bytes).map(|h| (h.len, h.frames)),
        _ => ac3::header(&mut bytes, 0, Some(codec)).ok().filter(|h| h.codec == codec).map(|h| (h.len, h.frames)),
    }
}
/// Rate and channels in the setup of AAC
pub fn aac(config: &[u8]) -> Option<(u32, u16)> {
    mp4::Aac::read(config).ok().map(|a| (a.rate, a.channels.max(1) as u16))
}
/// A block of the ADPCM that AVI has, of Microsoft's kind or of IMA's, as values of 16 bits. Returns how many for each channel.
pub fn adpcm(microsoft: bool, block: &[u8], out: &mut [u8], channels: usize) -> Res<usize> {
    let mode = if microsoft { adpcm::Mode::Ms } else { adpcm::Mode::Wav };
    mode.decode(block, out, channels, &mut Default::default())
}
pub use mka::old_aac;
pub use work::work;

#[test]
fn audio_edition_capabilities() {
    // Explicit HE-AAC and PS, both with a 22.05 kHz mono LC core.
    let rate = if EXTENDED_AUDIO { 44100 } else { 22050 };
    assert_eq!(aac(&[0x2b, 0x8a, 0x08, 0x00]), Some((rate, 1)));
    assert_eq!(aac(&[0xeb, 0x8a, 0x08, 0x00]), Some((rate, if EXTENDED_AUDIO { 2 } else { 1 })));
    for codec in [Codec::WmaPro, Codec::WmaLossless] {
        assert_eq!(codec.available(), EXTENDED_AUDIO);
    }
    for codec in [Codec::Eac3, Codec::Atrac9, Codec::Xma1, Codec::Xma2, Codec::Als] {
        assert_eq!(codec.available(), ALL_CODECS);
    }
}
