// SPDX-License-Identifier: MIT
//! Computed music: chiptunes, trackers, MIDI. A packet only names frames, the decoder interprets the file.
use super::*;
use ft_text::charset::{decode, Charset};

/// N64 programs have a dedicated memory budget and require the New family. Keep this
/// number in step with RND_USF. Shared .usflib data must never count as another song.
pub const USF: u8 = 10;
pub const ATARI: u8 = 11;
pub const QSF: u8 = 12;
pub const SSF: u8 = 13;
pub const DREAMCAST: u8 = 14;
pub const PSF2: u8 = 15;
pub fn new_kind(kind: u8) -> bool {
    matches!(kind, USF | QSF | SSF | DREAMCAST | PSF2)
}
pub fn new_ending(ext: &str) -> bool {
    // A .dsf may also be a DSD recording on either generation.
    usf_ending(ext)
        || ["qsf", "miniqsf", "ssf", "minissf", "minidsf", "psf2", "minipsf2"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
}
pub fn usf_ending(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("usf") || ext.eq_ignore_ascii_case("miniusf")
}

/// Endings as numbers: thousands of files are asked for theirs at each look through the card.
const TYPES: [[u64; 80]; PSF2 as usize] = [
    keys(b"mod xm s3m it mtm 669 med stm amf gdm ult uni asy imf okt stx far ptm dbm mmd nst wow psm mdl umx rtm liq mmd0 mmd1 mmd2 mmd3 sfx dsm mt2 ahx hvl ims digi dtm mptm mo3 plm c67 dmf ams gt2 j2b symmod fc fc13 fc14 smod hip hipc mdat tfx oxm m15 stk ice st26 sfx2 mms pt36 mmcmp pp pp20 xpk cba etx gmc xmf gtk dsym itp puma ftm"),
    keys(b"mid midi rmi kar rcp r36 g36 g18 mus xmi hmi hmp"),
    keys(b"nsf nsfe gbs spc hes ay sap kss"),
    keys(b"667 fmt vgm vgz gym s98 mdx ym vtx sndh sc68 pt3 ts psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr rad hsc wlf lds a2m amd mad dfm rol d00 mkj ksm rix mkf xad dro cmf"),
    keys(b"sid psid rsid"),
    // 6 is not used: streams are not computed
    keys(b""),
    keys(b"sdat sseq ssar ncsf minincsf 2sf mini2sf"),
    keys(b"gsf minigsf"),
    keys(b"psf minipsf"),
    keys(b"usf miniusf"),
    keys(b"cmc cm3 cmr cms dmc dlt mpt mpd rmt tmc tm8 tm2 md1 md2"),
    keys(b"qsf miniqsf"),
    keys(b"ssf minissf"),
    keys(b"minidsf"),
    keys(b"psf2 minipsf2"),
];
/// The unused places at the end are 0, which no ending is.
const fn keys(list: &[u8]) -> [u64; 80] {
    let (mut all, mut n, mut i) = ([0; 80], 0, 0);
    while i < list.len() {
        if list[i] == b' ' {
            n += 1
        } else {
            all[n] = all[n] << 8 | list[i] as u64
        }
        i += 1;
    }
    all
}
pub fn kind(ext: &str) -> Option<u8> {
    if ext.is_empty() || ext.len() > 8 {
        return None;
    }
    let key = ext.bytes().fold(0, |k, c| k << 8 | c.to_ascii_lowercase() as u64);
    TYPES.iter().position(|t| key != 0 && t.contains(&key)).map(|n| n as u8 + 1)
}

pub fn split(name: &str) -> Option<(&str, u16)> {
    match name.rsplit_once('*') {
        Some((base, s)) if !base.contains('*') && s.bytes().all(|c| c.is_ascii_digit()) => {
            let n = s.parse().ok()?;
            (n != 0).then_some((base, n))
        }
        Some(_) => None,
        None => Some((name, 0)),
    }
}

/// The kind and the number of the song. `head` is the beginning of the file, `HEAD` bytes if it has them: it decides, because
/// files come with wrong endings. The ending decides for the kinds that do not say who they are.
pub fn identify(name: &str, head: &[u8]) -> Option<(u8, u16)> {
    let (path, song) = split(name)?;
    if path.rsplit_once('.').is_some_and(|(_, e)| {
        ["usflib", "qsflib", "ssflib", "dsflib", "psf2lib"].iter().any(|lib| e.eq_ignore_ascii_case(lib))
    }) {
        return None;
    }
    if path.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("ftm")) {
        return (head.starts_with(b"FTMN\x03") && head.get(13).is_some_and(|v| v & !2 == 1)).then_some((1, song));
    }
    if path.rsplit_once('.').is_some_and(|(_, e)| e == "667") {
        return head.starts_with(b"gf").then_some((4, song));
    }
    // Binary Atari modules begin with a load range. FF FF can look like MPEG audio.
    if matches!(head, [0xFF, 0xFF, _, _, _, _, ..] | [0, 0, _, _, _, _, ..])
        && path.rsplit_once('.').and_then(|(_, ext)| kind(ext)) == Some(ATARI)
    {
        return Some((ATARI, song));
    }
    // A gzip wrapper can also carry an XMIDI sequence. The player unpacks it on open.
    if head.starts_with(b"\x1f\x8b\x08") && path.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case("xmi")) {
        return Some((2, song));
    }
    // An MDX title is unrestricted text, even when it starts with another format's signature.
    if path.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("mdx")) && !recorded(head) {
        return Some((4, song));
    }
    let named = || {
        let ext = path.rsplit_once('.')?.1;
        if ext.eq_ignore_ascii_case("rol") && !head.starts_with(b"\0\0\x04\0") {
            return None;
        }
        if ext.eq_ignore_ascii_case("rix") && !head.starts_with(b"\xaa\x55") {
            return None;
        }
        if ext.eq_ignore_ascii_case("mkf") && !matches!(head, [_, _, 0, 0, ..]) {
            return None;
        }
        kind(ext).filter(|_| {
            ![
                "fmt", "fc", "fc13", "fc14", "smod", "hip", "hipc", "sndh", "sc68", "mdat", "tfx", "dmf", "ams", "rad",
                "mad", "amd", "a2m", "dfm", "mkj", "xad", "ts",
            ]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
                && !recorded(head)
        })
    };
    Some((signed(head).or_else(named)?, song))
}
/// Enough of a file for `identify`
pub const HEAD: usize = 48;

pub(crate) fn head_amd(h: &[u8]) -> bool {
    matches!(h, b"<o\xefQU\xeeRoR" | b"MaDoKaN96")
}

fn signed(h: &[u8]) -> Option<u8> {
    const SIGNS: [(&[u8], u8); 70] = [
        (b"FMTracker\x01\x01", 4),
        (b"TFMX-SONG", 1),
        (b"TFMX ", 1),
        (b"TFMX-MOD", 1),
        (b"TFHD", 1),
        (b"FC14", 1),
        (b"SMOD", 1),
        (b"COSO", 1),
        (b"TFMX\0", 1),
        (b"SymM\0\0\0\x01", 1),
        (b"MUSE\xde\xad\xbe\xaf", 1),
        (b"MUSE\xde\xad\xba\xbe", 1),
        (b"GT2", 1),
        (b"DDMF", 1),
        (b"PLM\x1a", 1),
        (b"Extreme", 1),
        (b"MO3", 1),
        (b"XAD!", 4),
        (b"MKJamz", 4),
        (b"JCH\x26\x02\x66", 4),
        (b"MAD+", 4),
        (b"DFM\x1a", 4),
        (b"_A2module_", 4),
        (b"RAD by REALiTY!!", 4),
        (b"Extended Module: ", 1),
        (b"IMPM", 1),
        (b"MT20", 1),
        (b"HVL", 1),
        (b"THX", 1),
        (b"MTM\x10", 1),
        (b"MMD0\0", 1),
        (b"MMD1\0", 1),
        (b"MMD2\0", 1),
        (b"MMD3\0", 1),
        (b"OKTASONG", 1),
        (b"DBM0", 1),
        (b"FAR\xFE", 1),
        (b"GDM\xFE", 1),
        (b"PSM\xFE", 1),
        (b"\xC1\x83\x2A\x9E", 1),
        (b"RTMM", 1),
        (b"Liquid Module:", 1),
        (b"MAS_UTrack_V00", 1),
        (b"MThd\0\0\0", 2),
        (b"RCM-PC98V", 2),
        (b"COME ON MUSIC RECOMPOSER", 2),
        (b"NESM\x1A", 3),
        (b"GYMX", 4),
        (b"GBS\x01", 3),
        (b"SNES-SPC700 Sound", 3),
        (b"HESM\0", 3),
        (b"ZXAYEMUL", 3),
        (b"SAP\r\n", 3),
        (b"SAP\n", 3),
        (b"KSCC", 3),
        (b"KSSX", 3),
        (b"PSID\0", 5),
        (b"RSID\0", 5),
        (b"SDAT\xFF\xFE", 7),
        (b"SSEQ\xFF\xFE", 7),
        (b"SSAR\xFF\xFE", 7),
        (b"PSF\x24", 7),
        (b"PSF\x25", 7),
        (b"PSF\x22", 8),
        (b"PSF\x01", 9),
        (b"PSF\x21", USF),
        (b"PSF\x41", QSF),
        (b"PSF\x11", SSF),
        (b"PSF\x12", DREAMCAST),
        (b"PSF\x02", PSF2),
    ];
    if h.starts_with(b"ziRCONia")
        || h.starts_with(b"PP20")
        || h.starts_with(b"XPKF") && h.get(8..12) == Some(b"SQSH")
        || matches!(h.get(..4), Some(b"Ice!" | b"ICE!")) && h.len() >= 12
    {
        return Some(1);
    }
    if head_amd(h.get(1062..1071).unwrap_or_default()) {
        return Some(4);
    }
    let vgm = h.starts_with(b"Vgm ") && matches!(h.get(9..12), Some([1..=2, 0, 0])) || h.starts_with(b"\x1F\x8B\x08");
    match SIGNS.iter().find(|s| h.starts_with(s.0)) {
        Some(s) => Some(s.1),
        // A little-endian chunk length lies between the signature and the first chunk name.
        None if h.starts_with(b"NSFE") && h.get(8..12) == Some(b"INFO") => Some(3),
        None if h.get(12..16) == Some(b"SNDH") || h.starts_with(b"SC68 M") => Some(4),
        None if vgm
            || h.starts_with(b"ProTracker 3.")
            || h.starts_with(b"Vortex Tracker II")
            || h.starts_with(b"PSG\x1a")
            || h.starts_with(b"CTMF")
            || h.starts_with(b"DBRAWOPL")
            || matches!(h, [b'S', b'9', b'8', b'1'..=b'3', ..]) =>
        {
            Some(4)
        }
        None if is_xmi(h) => Some(2),
        None if h.starts_with(b"MUS\x1a") || h.starts_with(b"HMI-MIDISONG") || h.starts_with(b"HMIMIDIP") => Some(2),
        None if h.starts_with(b"RIFF") && matches!(h.get(8..12), Some(b"AMFF" | b"AM  ")) => Some(1),
        None if h.starts_with(b"RIFF") && h.get(8..12) == Some(b"RMID") => Some(2),
        None if h.get(44..48) == Some(b"SCRM") => Some(1),
        None => None,
    }
}
pub(super) fn is_xmi(h: &[u8]) -> bool {
    (h.starts_with(b"FORM") && matches!(h.get(8..12), Some(b"XMID" | b"XDIR")))
        || (h.starts_with(b"CAT ") && h.get(8..12) == Some(b"XMID"))
}

/// A sound file under the name of a song. Songs without a sign begin with their title, so letters alone prove nothing.
fn recorded(h: &[u8]) -> bool {
    let odd = |h: &[u8]| h.iter().any(|&c| c < b' ');
    match sniff(h) {
        Some(Form::Mp4) => h[0] == 0,
        Some(_) => true,
        None if h.starts_with(b"Crea") => h.get(19) == Some(&0x1A),
        None if second::known(h, "") || h.starts_with(b"ID3") => odd(&h[..h.len().min(8)]),
        None => matches!(h, [0xFF, 0xE0..=0xFF, ..]),
    }
}

/// Opens files beside a song. Asked by the decoder, in its thread, while it opens the song.
pub trait Beside: Send + Sync {
    /// `name` is a file in the folder of the song or in one below it, or one of the two below.
    fn open(&self, name: &str) -> Res<Box<dyn Source>>;
    /// Called now and then by whoever has a lot to compute before a song begins, so that others get their turn: `done` of
    /// `all` is over. An error means that nobody waits for the song any more.
    fn rest(&self, _done: u64, _all: u64) -> Res<()> {
        Ok(())
    }
    /// Only the console opening this song can grant the extra memory and faster CPU.
    fn new_console(&self) -> bool {
        false
    }
    /// Polled by a running interpreter on the decoder thread, without holding an I/O lock.
    fn cancelled(&self) -> bool {
        false
    }
    /// Where a song of a packed file leaves its unpacker for the next one
    fn left(&self) -> Option<&crate::packed::Left> {
        None
    }
}
/// What the name of a library may be, as a song from another country and system spells it: whichever is there is the right one.
/// Nothing leads out of the folder of the song.
pub fn names(raw: &[u8]) -> impl Iterator<Item = String> + '_ {
    let sets: &[Charset] = match raw {
        _ if core::str::from_utf8(raw).is_ok() => &[Charset::Utf8],
        _ => &[Charset::Cp932, Charset::Cp949, Charset::Gbk, Charset::Cp1252],
    };
    sets.iter().filter_map(|&set| {
        let mut name = String::new();
        for part in decode(raw, set).split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".") {
            if part == ".." || part.contains(['\u{FFFD}', ':']) {
                return None;
            }
            name.extend([if name.is_empty() { "" } else { "/" }, part]);
        }
        (!name.is_empty()).then_some(name)
    })
}
/// The bank of instruments for MIDI files, part of the app
pub const BANK: &str = "*bank";
/// The song itself
pub const SELF: &str = "*self";

/// What the decoder needs of the song.
pub struct Whole {
    pub kind: u8,
    /// Which one in the file, 0: it does not say
    pub song: u16,
    /// Without folders and number
    pub name: String,
    /// The file. Empty when it is not worth to be kept in memory: then the decoder takes what it needs from `SELF`.
    pub bytes: Vec<u8>,
    pub beside: Option<Arc<dyn Beside>>,
}
impl PartialEq for Whole {
    fn eq(&self, other: &Self) -> bool {
        (self.kind, self.song, &self.name, &self.bytes) == (other.kind, other.song, &other.name, &other.bytes)
    }
}
impl core::fmt::Debug for Whole {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "computed music {}, {} bytes", self.kind, self.bytes.len())
    }
}

/// Frames in a second: what the chips of the kind make, so that only the player itself changes the rate.
pub(crate) fn rate(kind: u8, ending: &str) -> u32 {
    match kind {
        9 | ATARI | SSF | DREAMCAST => 44_100,
        QSF => 24_038,
        PSF2 => 48_000,
        3 if ending.eq_ignore_ascii_case("spc") => 32_000,
        _ => 32_728,
    }
}
/// A larger song is not kept in memory: the old console has about 15 MB left for all that comes and goes.
pub(crate) const LARGEST: u64 = 8 << 20;
/// SDAT and PSF-family renderers can read a large file progressively.
pub(crate) const ARCHIVE: u8 = 7;
/// Frames in a packet
const PACKET: u32 = 1024;

pub struct RenderDemux {
    stream: Stream,
    pos: u64,
}

impl RenderDemux {
    pub fn open(
        src: &mut dyn Source,
        (kind, song): (u8, u16),
        name: &str,
        beside: Option<Arc<dyn Beside>>,
    ) -> Res<Self> {
        if new_kind(kind) && beside.as_deref().is_some_and(|b| !b.new_console()) {
            return Err(Error::TooHeavy);
        }
        let len = src.len();
        if len == 0 {
            return Err(Error::Short);
        }
        let mut bytes = Vec::new();
        if !(ARCHIVE..=9).contains(&kind) && !new_kind(kind) || beside.is_none() {
            if kind == ATARI && len > 65_000 {
                return Err(Error::TooBig);
            }
            if len > LARGEST {
                return Err(Error::TooBig);
            }
            bytes.try_reserve_exact(len as usize).map_err(|_| Error::NoMemory)?;
            bytes.resize(len as usize, 0);
            src.read_full(0, &mut bytes)?;
            if kind == 4 {
                old::unpack(&mut bytes, name)?;
            }
        }
        let name = name.split('*').next().unwrap_or(name);
        Ok(Self {
            stream: Stream {
                codec: Codec::Render,
                rate: rate(kind, name.rsplit('.').next().unwrap_or("")),
                channels: 2,
                bits: 0,
                extra: Vec::new(),
                start: 0,
                frames: None,
                guess: 0,
                packet_frames: PACKET,
                packet_bytes: 12,
                pcm: None,
                whole: Some(Arc::new(Whole { kind, song, name: name.into(), bytes, beside })),
            },
            pos: 0,
        })
    }
}
impl Demux for RenderDemux {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let at = self.pos;
        let end = self.stream.rate as u64 * 86400;
        let frames = end.saturating_sub(at).min(PACKET as u64) as u32;
        if frames == 0 {
            return Ok(None);
        }
        let packet = out.get_mut(..12).ok_or(Error::Short)?;
        packet[..8].copy_from_slice(&at.to_le_bytes());
        packet[8..].copy_from_slice(&frames.to_le_bytes());
        self.pos += u64::from(frames);
        Ok(Some(Packet { len: 12, at, frames, warm_up: false }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.pos = to.min(self.stream.rate as u64 * 86400);
        Ok(self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Input(u64);
    impl Source for Input {
        fn len(&self) -> u64 {
            self.0
        }
        fn read_at(&mut self, _: u64, b: &mut [u8]) -> Res<usize> {
            b.fill(55);
            Ok(b.len())
        }
    }
    #[test]
    fn endings() {
        for (ext, n) in [
            ("mod", 1),
            ("MT2", 1),
            ("669", 1),
            ("mmd3", 1),
            ("mid", 2),
            ("G18", 2),
            ("nsf", 3),
            ("ay", 3),
            ("gym", 4),
            ("miniNCSF", 7),
            ("UsF", USF),
            ("miniUSF", USF),
            ("miniSSF", SSF),
            ("miniDSF", DREAMCAST),
            ("miniPSF2", PSF2),
            ("2sf", 7),
        ] {
            assert_eq!(kind(ext), Some(n), "{ext}");
            assert!(crate::playable(ext));
        }
        for ext in ["", " ", "\0", "usflib", "USFLIB", "mp3", "mo", "modx", "jpg", "nsfe2", "모드", "m d"] {
            assert_eq!(kind(ext), None, "{ext}");
        }
        assert!(crate::playable("flac") && crate::playable("adx") && !crate::playable("jpg") && !crate::playable(""));
        assert_eq!(
            TYPES.map(|t| t.iter().filter(|&&k| k != 0).count()),
            [77, 12, 8, 41, 3, 0, 7, 2, 2, 2, 14, 2, 2, 1, 2]
        );
    }
    // Snapshot of the expanded DS and DSi registry. Include the bank formats
    // listed separately in the two guides, even in the public edition.
    #[test]
    fn ds_and_dsi_formats() {
        let endings =
            "mp3 flac mp2 mp1 mpa m2a m1a wav wave w64 aif aiff aifc au snd caf voc 8svx aud hcom nist sph ogg \
            oga opus spx mpc mpp mp+ m4a m4b alac m4r qoa weba mka lopus nop aac adts shn tta wv ape mac wma asf \
            mid midi rmi kar rcp r36 g36 g18 mus xmi hmi hmp mod xm s3m it mtm 669 med stm amf gdm ult uni asy \
            imf okt stx far ptm dbm mmd nst wow psm mdl umx rtm liq mmd0 mmd1 mmd2 mmd3 sfx dsm mt2 ims digi dtm \
            plm c67 dmf ams gt2 j2b symmod mptm ahx hvl nsf nsfe gbs spc hes ay sap kss gym sid psid rsid vgm \
            vgz s98 dro wlf ym vtx psg cmf mdx pt3 pt2 pt1 stc stp asc psc sqt ftc rad hsc lds rix brstm bcstm \
            bfstm brwav bcwav bfwav dsp strm swav adx vag bwav ast idsp hps bns mca rwsd brwsd ads ss2 vgs msf \
            xvag ktss sdat sseq ncsf minincsf 2sf mini2sf gsf minigsf psf minipsf";
        let mut seen = alloc::collections::BTreeSet::new();
        for ext in endings.split_ascii_whitespace() {
            assert!(seen.insert(ext) && crate::playable(ext), "{ext}");
        }
        assert_eq!(seen.len(), 176);
    }

    /// The base table and its additions are printed separately from the bank formats.
    #[test]
    fn nothing_is_lost() {
        const DSI: &str = "mp3 mp2 mp1 mpa m2a m1a m4a m4b aac adts ogg oga opus wma asf flac alac tta wv ape mac \
            wav wave w64 aif aiff aifc au snd caf voc mid midi rmi kar rcp r36 g36 g18 \
            mod xm s3m it mtm 669 med mmd mmd0 mmd1 mmd2 mmd3 stm amf gdm ult uni asy imf okt stx far ptm dbm nst wow psm \
            mdl umx rtm liq sfx dsm mt2 nsf nsfe gbs spc hes ay sap kss sid psid rsid vgm vgz gym \
            brstm bcstm bfstm brwav bcwav bfwav bwav dsp strm swav adx vag ast \
            sdat sseq ncsf minincsf 2sf mini2sf gsf minigsf psf minipsf";
        const EXTRA: &str =
            "cmf ims digi dtm mptm mo3 plm c67 dmf ams gt2 j2b symmod fc fc13 fc14 smod hip hipc mdat tfx ahx hvl mus xmi hmi hmp dro ym vtx sndh sc68 pt3 ts psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr rad hsc wlf lds a2m amd mad dfm rol d00 mkj ksm rix mkf xad mdx s98 m4r mp4 mov spx wmv tak mpc mp+ mpp dsf dff ac3 eac3 ec3 amr awb mka mkv webm weba usf miniusf";
        let mut names = alloc::collections::BTreeSet::new();
        for ext in DSI.split_ascii_whitespace().chain(EXTRA.split_ascii_whitespace()) {
            if matches!(ext, "eac3" | "ec3") {
                assert_eq!(crate::playable(ext), crate::ALL_CODECS);
                continue;
            }
            assert!(crate::playable(ext), "{ext}");
            assert!(names.insert(ext), "duplicate {ext}");
        }
        assert_eq!(DSI.split_ascii_whitespace().count(), 110);
        assert_eq!(names.len(), 192);
        let doc = include_str!("../../../docs/FORMATS.md");
        for start in ["| 종류 | 확장자 |", "| Kind | Endings |"] {
            let table = doc.split_once(start).unwrap().1.lines().skip(2).take_while(|s| s.starts_with('|'));
            let mut printed = alloc::collections::BTreeSet::new();
            for row in table {
                for ext in row.split('|').nth(2).unwrap().split_ascii_whitespace() {
                    assert!(printed.insert(ext), "duplicate in {start}: {ext}");
                }
            }
            assert_eq!(printed, names, "{start}");
        }
        // what has songs inside is told in a table of its own
        for start in ["| 한 파일이 앨범 | 확장자들 |", "| One file, one album | All endings |"] {
            let table = doc.split_once(start).unwrap().1.lines().skip(2).take_while(|s| s.starts_with('|'));
            let all: Vec<_> = table.flat_map(|r| r.split('|').nth(2).unwrap().split_ascii_whitespace()).collect();
            assert_eq!(all.len(), 28, "{start}");
            assert!(all.iter().all(|&e| (crate::holds(e) || e == "cue") && !names.contains(e)), "{start}");
        }
    }
    #[test]
    fn wrong_endings() {
        assert_eq!(identify("track", b"CAT \0\0\0\x04XMID"), Some((2, 0)));
        assert_eq!(identify("track", b"CAT \0\0\0\x04XDIR"), None);
        assert_eq!(identify("track", b"S982"), Some((4, 0)));
        assert_eq!(identify("packed.xmi*2", b"\x1f\x8b\x08"), Some((2, 2)));
        assert_eq!(identify("title.mdx", b"HVL that starts with a signature"), Some((4, 0)));
        assert_eq!(identify("a.dmf", b"ordinary"), None);
        assert_eq!(identify("a.ams", b"ordinary"), None);
        assert_eq!(identify("a.ams", b"Extreme\x01\x01"), Some((1, 0)));
        assert_eq!(identify("a.dmf", b"DDMF\x08"), Some((1, 0)));
        assert_eq!(identify("a.amd", b"ordinary"), None);
        assert_eq!(identify("a.mad", b"ordinary"), None);
        assert_eq!(identify("a.mad", b"MAD+"), Some((4, 0)));
        assert_eq!(identify("sky.rad", b"#?RADIANCE"), None);
        assert_eq!(identify("steps.rad", b"RAD by REALiTY!!"), Some((4, 0)));
        let kind = |name, head: &[u8]| identify(name, head).map(|k| k.0);
        for (head, n) in [
            (&b"Extended Module: a tune"[..], 1),
            (b"IMPMtitle", 1),
            (b"MThd\0\0\0\x06", 2),
            (b"RIFF\x10\0\0\0RMIDdata", 2),
            (b"NESM\x1A\x01", 3),
            (b"NSFE\x0A\0\0\0INFO", 3),
            (b"GYMXtitle", 4),
            (b"SNES-SPC700 Sound File Data", 3),
            (b"Vgm \0\x10\0\0\x50\x01\0\0", 4),
            (b"\x1F\x8B\x08\0", 4),
            (b"PSID\0\x02", 5),
            (b"SDAT\xFF\xFE\0\x01", 7),
            (b"PSF\x24", 7),
            (b"PSF\x22", 8),
            (b"PSF\x01", 9),
            (b"PSF\x21", USF),
            (b"PSF\x41", QSF),
            (b"PSF\x11", SSF),
            (b"PSF\x12", DREAMCAST),
            (b"PSF\x02", PSF2),
        ] {
            assert_eq!(kind("a.mp3", head), Some(n), "{head:?}");
            assert_eq!(kind("no ending", head), Some(n), "{head:?}");
        }
        for head in [
            &b"ID3\x03\0\0\0\0\0\0"[..],
            b"\xFF\xFB\x90\0",
            b"fLaC\0\0\0\x22",
            b"OggS\0\x02",
            b"RIFF\0\0\0\0WAVE",
            b"\0\0\0\x20ftypM4A ",
            b"0\x26\xB2\x75\x8E\x66\xCF\x11",
            b"MAC \x96\x0F\0\0",
            b"wvpk\x10\x20\0\0",
            b"Creative Voice File\x1A",
        ] {
            assert_eq!(kind("a.mod", head), None, "{head:?}");
        }
        // titles, not signs
        for title in
            [&b"Creative mind\0\0"[..], b"The free world\0", b"MAC attack\0", b"Vgm theme\0\0\0", b"ID3 rules ok\0"]
        {
            assert_eq!(kind("a.mod", title), Some(1), "{title:?}");
        }
    }
    #[test]
    fn libraries() {
        let all = |raw: &[u8]| names(raw).collect::<Vec<_>>();
        assert_eq!(all(b"x.gsflib"), ["x.gsflib"]);
        assert_eq!(all(b".\\libs\\x.gsflib"), ["libs/x.gsflib"]);
        assert_eq!(all("라이브러리/x".as_bytes()), ["라이브러리/x"]);
        // the second byte of this letter is the one of a backslash
        assert_eq!(all(b"\x83\x5c\x83\x93\x83\x4f.psflib")[0], "ソング.psflib");
        assert!(all(b"\xb0\xd4\xc0\xd3.psflib").contains(&"게임.psflib".into()));
        for bad in [&b""[..], b"/", b"..", b"../x", b"a\\..\\x", b"sdmc:/x"] {
            assert!(all(bad).is_empty(), "{bad:?}");
        }
    }
    #[test]
    fn usf_shared_files_stay_out_of_the_list_and_old_models_never_allocate() {
        struct Console(bool);
        impl Beside for Console {
            fn open(&self, _: &str) -> Res<Box<dyn Source>> {
                panic!("no companion read on probe")
            }
            fn new_console(&self) -> bool {
                self.0
            }
        }
        assert_eq!(identify("recording.dsf", b"DSD "), None);
        assert_eq!(identify("music.dsf", b"PSF\x12"), Some((DREAMCAST, 0)));
        assert_eq!(identify("music.minidsf", b"PSF\x12"), Some((DREAMCAST, 0)));
        assert_eq!(identify("tune.ssf", b"PSF\x11"), Some((SSF, 0)));
        assert_eq!(identify("bank.dsflib", b"PSF\x12"), None);
        assert_eq!(identify("bank.ssflib", b"PSF\x11"), None);
        assert_eq!(identify("score.USFLIB", b"PSF\x21"), None);
        assert!(!crate::song_ending("usflib"));
        assert_eq!(identify("song.miniusf", b"PSF\x21"), Some((USF, 0)));
        let open = |new| RenderDemux::open(&mut Input(12 << 20), (USF, 0), "set.usf", Some(Arc::new(Console(new))));
        assert!(matches!(open(false), Err(Error::TooHeavy)));
        let d = open(true).unwrap();
        assert!(d.stream().whole.as_ref().unwrap().bytes.is_empty());
        assert!(d.stream().too_heavy(false));
        assert!(!d.stream().too_heavy(true));
    }
    #[test]
    fn packets() {
        assert!(identify("a.xm*65536", &[]).is_none());
        assert!(identify("a.xm*0", &[]).is_none());
        assert!(matches!(RenderDemux::open(&mut Input(LARGEST + 1), (1, 0), "a.xm", None), Err(Error::TooBig)));
        let mut d = RenderDemux::open(&mut Input(1), (1, 7), "a.XM*7", None).unwrap();
        let whole = d.stream().whole.clone().unwrap();
        assert_eq!((whole.kind, whole.song, &whole.name[..], &whole.bytes[..]), (1, 7, "a.XM", &[55][..]));
        d.seek(99).unwrap();
        assert_eq!(d.next(&mut [0; 11]), Err(Error::Short));
        let mut p = [0; 12];
        assert_eq!(d.next(&mut p).unwrap().unwrap().at, 99);
        assert_eq!(p, [99, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0]);
        d.seek(u64::MAX).unwrap();
        assert_eq!(d.next(&mut p), Ok(None));
    }
}
