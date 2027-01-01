// SPDX-License-Identifier: MIT
//! Additional containers. Probing borrows the same parser without buying a decoder or a packet buffer.
pub(super) use crate::{field, Codec, Demux, Info, Packet, Place, Stream};
pub(super) use alloc::{boxed::Box, vec::Vec};
pub(super) use ft_base::{Error, Rd, Res, Source};
pub(crate) type File<'a> = &'a mut dyn Source;

pub(super) fn read<const N: usize>(s: File, at: u64) -> Res<[u8; N]> {
    let mut b = [0; N];
    s.read_full(at, &mut b)?;
    Ok(b)
}
pub(super) fn bytes(s: File, at: u64, n: u64, limit: u32) -> Res<Vec<u8>> {
    if n > limit as u64 {
        return Err(Error::TooBig);
    }
    if n > s.len().saturating_sub(at) {
        return Err(Error::Short);
    }
    let mut v = Vec::new();
    v.try_reserve_exact(n as usize).map_err(|_| Error::NoMemory)?;
    v.resize(n as usize, 0);
    s.read_full(at, &mut v)?;
    Ok(v)
}
pub(super) fn stream(codec: Codec, rate: u32, ch: u32, bits: u8, frames: Option<u64>, pf: u32, pb: u32) -> Res<Stream> {
    codec.require()?;
    if !(1..=8).contains(&ch) || !crate::valid_rate(codec, rate) || pf == 0 || pb == 0 || frames == Some(0) {
        return Err(Error::Bad("audio parameters"));
    }
    if pf > 1048576 || pb > 2 << 20 {
        return Err(Error::TooBig);
    }
    Ok(Stream {
        codec,
        rate,
        channels: ch as u8,
        bits,
        frames,
        guess: 0,
        packet_frames: pf,
        packet_bytes: pb,
        pcm: None,
        whole: None,
        extra: Vec::new(),
        start: 0,
    })
}
pub(super) fn packet(len: usize, at: u64, frames: u32) -> Res<Option<Packet>> {
    Ok(Some(Packet { len, at, frames, warm_up: false }))
}
pub(crate) trait Reader: Send {
    fn single_pass(&mut self, _: &mut Stream) -> Res<()> {
        Err(Error::Unsupported("single pass"))
    }
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>>;
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64>;
}
pub(crate) type Track = (Stream, Box<dyn Reader>);
// Tiny frame headers share the same read as their payload on the card.
struct Cache(ft_base::Window<Box<dyn Source>>);
impl Source for Cache {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&mut self, at: u64, b: &mut [u8]) -> Res<usize> {
        let n = self.0.len().saturating_sub(at).min(b.len() as u64) as usize;
        if n > 0 {
            self.0.copy(at, &mut b[..n])?
        }
        Ok(n)
    }
}
struct Song(Box<dyn Source>, Stream, Box<dyn Reader>, u64);
impl Demux for Song {
    fn single_pass(&mut self) -> Res<()> {
        if self.1.loop_points().is_some() {
            self.2.single_pass(&mut self.1)?;
        }
        Ok(())
    }
    fn stream(&self) -> &Stream {
        &self.1
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let limit = self.1.packet_bytes as usize;
        let room = limit.min(out.len());
        let mut p = self.2.next(&mut self.0, &self.1, &mut out[..room])?;
        if p.is_some_and(|p| p.len == 0 || p.len > limit || p.frames > self.1.packet_frames) {
            return Err(Error::Bad("packet limits"));
        }
        if let Some(v) = &mut p {
            v.warm_up = v.frames != 0 && v.at.saturating_add(v.frames as u64) <= self.3;
        }
        Ok(p)
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        let at = self.2.seek(&mut self.0, &self.1, to)?;
        self.3 = to;
        Ok(at)
    }
}
pub(super) fn cached(s: Box<dyn Source>) -> Box<dyn Source> {
    let size = s.len().clamp(64, 32768) as usize;
    Box::new(Cache(ft_base::Window::new(s, size)))
}
pub(crate) fn owned(s: Box<dyn Source>, t: Stream, r: Box<dyn Reader>) -> Box<dyn Demux> {
    let s: Box<dyn Source> = if !t.extra.starts_with(b"GAME")
        && matches!(
            t.codec,
            Codec::Ac3
                | Codec::Eac3
                | Codec::Dts
                | Codec::AmrNb
                | Codec::AmrWb
                | Codec::Mpc7
                | Codec::Mpc8
                | Codec::WavPack
                | Codec::Tak
                | Codec::Opus
                | Codec::Pcm
        )
        || t.codec as u8 >= Codec::TrueHd as u8
        // A 512x mono DSF can ask for 689 card transactions per second.
        // Use the same 32 KiB reads as the card, leaving packet and plane
        // boundaries intact. DST also reads a header and optional frame CRC.
        || matches!(t.codec, Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf)
            && (t.extra.starts_with(b"DST1") || t.rate > 705_600 && t.packet_bytes < 32_768)
    {
        cached(s)
    } else {
        s
    };
    crate::stream::compressed::apply(Box::new(Song(s, t, r, 0)))
}
pub(crate) fn open(mut s: Box<dyn Source>, name: &str) -> Res<Box<dyn Demux>> {
    if let Some(at) = inner(&mut s)? {
        let len = s.len().saturating_sub(at);
        return crate::frames::open(Box::new(crate::Part { src: s, at, len }), name);
    }
    let (t, r) = parse(&mut s, name, None)?;
    Ok(owned(s, t, r))
}
/// MP3 in the wrapping of another
fn inner(s: File) -> Res<Option<u64>> {
    let mut h = [0; 3];
    s.read_at(0, &mut h)?;
    if h.eq_ignore_ascii_case(b"ea3") {
        return crate::sony::mp3(s);
    }
    Ok(None)
}
pub(crate) fn probe(s: File, name: &str) -> Res<Info> {
    if let Some(at) = inner(s)? {
        let len = s.len().saturating_sub(at);
        return crate::frames::probe(&mut crate::Part { src: s, at, len }, name);
    }
    let mut i = Info::default();
    match parse(s, name, Some(&mut i)) {
        Ok((t, _)) => Ok(told(&t, s.len(), i)),
        // it stays a film if it has no sound, or one that nobody knows
        Err(_) if i.film => Ok(i),
        Err(e) => Err(e),
    }
}
/// What is known of a song after opening it; `size` bytes hold its sound.
pub(crate) fn told(t: &Stream, size: u64, mut i: Info) -> Info {
    i.codec = Some(t.codec);
    i.channels = t.channels;
    i.bits = t.bits;
    i.rate = t.rate;
    i.ms = (t.length().saturating_mul(1000) / t.rate as u64).min(u32::MAX as u64) as u32;
    if i.ms > 0 && i.kbps == 0 {
        i.kbps = (size.saturating_mul(8) / i.ms as u64).min(65535) as u16
    }
    if t.track_count() > 1 {
        i.pieces = alloc::vec![crate::Piece { ms: i.ms, ..Default::default() }; t.track_count() as usize];
    }
    i
}
pub(super) fn tags(s: File, at: u64, i: &mut Info) -> Res<()> {
    if at >= s.len() {
        return Ok(());
    }
    let mut tags = crate::id3::Tags::default();
    tags.gain = i.gain;
    crate::id3::front(&mut ft_base::Window::new(s, 16384), at, Some(&mut tags))?;
    tags.finish(i);
    Ok(())
}
/// Fields of old files, whose letters are those of the country they come from: judged together
pub(super) fn words(i: &mut Info, fields: &[(&str, &[u8])]) {
    use ft_text::charset;
    let all = fields.iter().flat_map(|f| f.1.iter().copied().chain(*b" ")).collect::<Vec<u8>>();
    let kind = charset::guess(&all);
    for (key, b) in fields {
        let b = b.split(|&c| c == 0).next().unwrap_or(&[]);
        crate::apev2::field_value(i, key, &charset::decode(b, kind));
    }
}
/// The one kind without a sign: any other sign counts for more than its name.
fn dsp(h: &[u8], name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("dsp"))
        && crate::sniff(h).is_none()
        && !matches!(h, [b'I', b'D', b'3', ..] | [0xFF, 0xE0..=0xFF, ..])
}
fn game(h: &[u8], name: &str) -> bool {
    matches!(
        h.get(..4),
        Some(
            b"RSTM"
                | b"CSTM"
                | b"FSTM"
                | b"RWAV"
                | b"CWAV"
                | b"FWAV"
                | b"BWAV"
                | b"STRM"
                | b"SWAV"
                | b"STRG"
                | b"GRTS"
                | b"MRTS"
                | b"VAGp"
                | b"VAGi"
                | b"VAG1"
                | b"VAG2"
        )
    ) || h.starts_with(&[128, 0]) && matches!(h.get(4), Some(2..=4))
        || h.get(..4).is_some_and(crate::stream::other)
        || ["lopus", "opus"].iter().any(|e| name.rsplit('.').next().is_some_and(|x| x.eq_ignore_ascii_case(e)))
            && !h.starts_with(b"OggS")
            && [8, 16].iter().any(|&p| h.get(p..p + 4) == Some(b"\x01\0\0\x80"))
        || dsp(h, name)
}
/// What came with FFmpeg's rarer decoders
fn new(h: &[u8], name: &str) -> bool {
    let ending =
        |all: &[&str]| name.rsplit_once('.').is_some_and(|(_, e)| all.iter().any(|x| e.eq_ignore_ascii_case(x)));
    matches!(
        h.get(..4),
        Some(
            b"DTSH"
                | b"\x1F\xFF\xE8\0"
                | b"\xFF\x1F\0\xE8"
                | b"dX %"
                | b"ajkg"
                | b"OSQ "
                | b"RKA7"
                | b"TWIN"
                | b"\0BON"
                | b"\x97\x28\x03\x01"
                | b"\0\x08\0\0"
                | b".RMF"
                | b".ra\xFD"
                | b"qoaf"
        )
    ) || h.starts_with(b"ea3")
        || h.starts_with(b"EA3")
        || h.get(..4).is_some_and(|h| h == b"HCA\0" || h == b"\xC8\xC3\xC1\0")
        || matches!(h.get(4..8), Some(b"\xF8\x72\x6F\xBA" | b"\xF8\x72\x6F\xBB"))
        || matches!(h.first(), Some(0x9C | 0xAD)) && ending(&["sbc", "msbc"])
        || crate::flow::arc(h)
        || ending(&["bonk"])
        || crate::phone::known(h, name)
        || crate::odd::known(h, name)
        || h.starts_with(b"RIFF") && h.get(8..12) == Some(b"XWMA")
}
pub(crate) fn known(h: &[u8], name: &str) -> bool {
    game(h, name)
        || crate::stream::recordings::known(h, name)
        || h.starts_with(b"TTA1")
        || matches!(h.get(..4), Some(b"caff" | b"riff" | b".snd" | b"Crea"))
        || matches!(h.get(..4), Some(b"0\x26\xb2u"))
        || matches!(h.get(..4), Some(b"tBaK"))
        || matches!(h.get(..4), Some(b"DSD " | b"FRM8"))
        || h.starts_with(&[11, 119])
        || matches!(h.get(..4), Some(b"#!AM" | b"\x7f\xfe\x80\x01" | b"\xfe\x7f\x01\x80"))
        || matches!(h.get(..4), Some(b"MAC "))
        || matches!(h.get(..4), Some(b"wvpk"))
        || matches!(h.get(..4), Some(b"MPCK" | b"MP+\x07" | b"MP+\x17"))
        || new(h, name)
}
pub(crate) fn playable(ext: &str) -> bool {
    matches!(
        ext,
        "tta"
            | "lopus"
            | "nop"
            | "idsp"
            | "hps"
            | "bns"
            | "mca"
            | "str"
            | "ads"
            | "ss2"
            | "vgs"
            | "msf"
            | "xvag"
            | "ktss"
            | "kns"
            | "rwsd"
            | "brwsd"
            | "thp"
            | "brstm"
            | "bcstm"
            | "bfstm"
            | "brwav"
            | "bcwav"
            | "bfwav"
            | "bwav"
            | "strm"
            | "swav"
            | "dsp"
            | "adx"
            | "vag"
            | "ast"
            | "w64"
            | "caf"
            | "au"
            | "snd"
            | "voc"
            | "spx"
            | "asf"
            | "wma"
            | "wmv"
            | "tak"
            | "dsf"
            | "dff"
            | "ac3"
            | "eac3"
            | "ec3"
            | "amr"
            | "awb"
            | "mpc"
            | "mpp"
            | "mp+"
            | "wv"
            | "ape"
            | "mac"
            | "dts"
            | "dtshd"
            | "thd"
            | "truehd"
            | "mlp"
            | "oma"
            | "aa3"
            | "at3"
            | "at9"
            | "aea"
            | "hca"
            | "xma"
            | "xwma"
            | "xwm"
            | "shn"
            | "osq"
            | "rka"
            | "wa"
            | "bonk"
            | "acm"
            | "vqf"
            | "qoa"
            | "sbc"
            | "msbc"
            | "ra"
            | "rm"
            | "rmvb"
            | "gsm"
            | "g722"
            | "g723"
            | "g723_1"
            | "tco"
            | "rco"
            | "g728"
            | "g729"
            | "vox"
            | "lbc"
            | "ilbc"
            | "qcp"
            | "dss"
            | "aptx"
            | "aptxhd"
            | "nist"
            | "sph"
            | "pvf"
            | "paf"
            | "fap"
            | "wve"
            | "iss"
            | "xa"
            | "xai"
            | "8svx"
            | "svx"
            | "16sv"
            | "ircam"
            | "htk"
            | "avr"
            | "hcom"
            | "aud"
            | "adp"
            | "mdsp"
            | "ste"
            | "mpdsp"
            | "ddsp"
            | "dspw"
            | "iadp"
            | "csmp"
            | "g1l"
            | "dtk"
            | "svag"
            | "kwa"
            | "itl"
            | "lstm"
            | "mcadpcm"
            | "ndp"
            | "adpcmx"
            | "wsd"
            | "was"
            | "isws"
            | "trk"
            | "switch_audio"
            | "sad"
            | "sadl"
            | "bms"
    )
}
fn arc(s: File) -> Res<bool> {
    let mut h = [0; 264];
    let n = s.read_at(0, &mut h)?;
    Ok(crate::flow::arc(&h[..n]))
}
fn parse(s: File, name: &str, i: Option<&mut Info>) -> Res<Track> {
    if s.len() > 1 << 44 {
        return Err(Error::TooBig);
    }
    let mut h = [0; 132];
    let n = s.read_at(0, &mut h)?;
    if crate::stream::recordings::known(&h[..n], name) {
        return crate::stream::recordings::parse(s, name);
    }
    if game(&h[..n], name) {
        return crate::stream::parse(s, i);
    }
    match &read::<4>(s, 0)? {
        b"TTA1" => crate::tta::parse(s, i),
        _ if crate::phone::known(&h[..n], name) => crate::phone::parse(s, name, i),
        _ if crate::odd::known(&h[..n], name) => crate::odd::parse(s, name, i),
        b"RIFF" if &read::<4>(s, 8)? == b"XWMA" => crate::xma::xwma(s),
        b"RIFF" | b"FORM" => crate::more::parse(s, i),
        b"caff" | b"riff" | b".snd" | b"Crea" => crate::more::parse(s, i),
        b"0\x26\xb2u" => crate::asf::parse(s, i),
        b"tBaK" => crate::tak::parse(s, i),
        b"DSD " | b"FRM8" => crate::dsd::parse(s, i),
        [11, 119, _, _] | b"DTSH" | b"dX %" | [0x1F, 0xFF, 0xE8, 0] | [0xFF, 0x1F, 0, 0xE8] => crate::ac3::parse(s, i),
        [0x9C | 0xAD, ..] => crate::ac3::parse(s, i),
        [b'e', b'a', b'3', _] | [b'E', b'A', b'3', _] => crate::sony::oma(s, i),
        [0, 8, 0, 0] => crate::sony::aea(s, i),
        b"HCA\0" | b"\xC8\xC3\xC1\0" => crate::sony::hca(s),
        b".RMF" | b".ra\xFD" => crate::real::parse(s, i),
        b"qoaf" => crate::even::qoa(s),
        _ if matches!(&h[4..8], [0xF8, 0x72, 0x6F, 0xBA | 0xBB]) => crate::ac3::parse(s, i),
        b"ajkg" | b"OSQ " | b"RKA7" | b"TWIN" | b"\0BON" | b"\x97\x28\x03\x01" => crate::flow::parse(s, i),
        _ if arc(s)? => crate::flow::parse(s, i),
        b"#!AM" | b"\x7f\xfe\x80\x01" | b"\xfe\x7f\x01\x80" => crate::ac3::parse(s, i),
        b"MPCK" | b"MP+\x07" | b"MP+\x17" => crate::mpc::parse(s, i),
        b"wvpk" => crate::wavpack::parse(s, i),
        b"MAC " => crate::ape::parse(s, i),
        _ if crate::odd::is(name, "bonk") => crate::flow::bonk(s, i),
        _ => Err(Error::Unsupported("container")),
    }
}

#[test]
fn leading_tag() {
    let mut b = b"ID3\x03\0\0\0\0\0\x0fTIT2\0\0\0\x05\0\0\x03Song#!AMR\n".to_vec();
    b.resize(b.len() + 13, 0);
    let i = crate::probe(&mut &b[..], "x.amr").unwrap();
    assert_eq!(i.title, "Song");
    assert_eq!(i.codec, Some(Codec::AmrNb));
    let mut d = crate::open(Box::new(alloc::sync::Arc::new(b)), "").unwrap();
    assert_eq!(d.next(&mut [0; 32]).unwrap().unwrap().len, 13);
}
