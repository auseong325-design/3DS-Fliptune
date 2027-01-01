// SPDX-License-Identifier: GPL-3.0-only
//! What a song of the library is to the engine and to the screens.
use crate::Os;
use alloc::{boxed::Box, format, string::String, sync::Arc};
use ft_base::{files, Error, Res, Source};
use ft_engine::{Opener, Patience, Track};
use ft_library::Song;
use ft_media::{packed::Left, render, Codec, Demux, Gain};

/// Between the path of a film and the number of its sound track. No name of a file has such a letter in it.
pub const FILM: &str = "*film";
/// Opens songs on the card for the engine.
pub struct Door {
    os: Arc<dyn Os>,
    patience: Option<Patience>,
    /// What the last song of a packed file has left for the next one, and which file that was
    left: Arc<Left>,
    last: String,
}
impl Door {
    pub fn new(os: Arc<dyn Os>) -> Self {
        Door { os, patience: None, left: Arc::default(), last: String::new() }
    }
}
impl Opener for Door {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        if let Some(name) = t.path.strip_prefix("*credits/") {
            self.forget();
            if !crate::encore::FILES.contains(&name) {
                return Err(Error::Missing);
            }
            let data = self.os.rom().open(&format!("/assets/credits/{name}"))?;
            return ft_media::open_with(data, name, None);
        }
        if let Some((path, n)) = t.path.split_once(FILM) {
            self.forget();
            let sound = ft_video::Sound::open(self.os.card().open(path)?, files::name(path), n.parse().unwrap_or(0))?;
            return Ok(sound);
        }
        let path = file(&t.path);
        if self.last != path {
            self.left.clear();
            self.last = path.into();
        }
        let (patience, left) = (self.patience.clone().map_or(Wait::Never, Wait::For), self.left.clone());
        let beside = Arc::new(Near { os: self.os.clone(), path: path.into(), patience, left });
        recording(&self.os, &t.path, beside)
    }
    fn heed(&mut self, p: Patience) {
        self.patience = Some(p)
    }
    fn forget(&mut self) {
        self.left.clear();
        self.last.clear();
    }
}
fn recording(os: &Arc<dyn Os>, source: &str, beside: Arc<Near>) -> Res<Box<dyn Demux>> {
    let song = ft_media::open_with(os.card().open(file(source))?, files::name(source), Some(beside))?;
    if song.stream().too_heavy(os.console().new) {
        return Err(Error::TooHeavy);
    }
    Ok(song)
}
/// Why this song of the library cannot be played.
pub fn fault(os: &Arc<dyn Os>, source: &str) -> Error {
    let path = file(source);
    let beside = Near { os: os.clone(), path: path.into(), patience: Wait::Never, left: Arc::default() };
    match recording(os, source, Arc::new(beside)) {
        Ok(_) | Err(Error::Stopped) => Error::Bad("song"),
        Err(e) => e,
    }
}
/// What computed music reads beside its own file: libraries that several songs share, the user's SoundFont, the player's own
/// instruments.
struct Near {
    os: Arc<dyn Os>,
    path: String,
    patience: Wait,
    left: Arc<Left>,
}
/// For a song that has to be unpacked first
enum Wait {
    /// As long as somebody wants to hear it
    For(Patience),
    /// Who has begun to unpack it has found nothing wrong so far, and only wanted to know that.
    Never,
}
/// Bytes. How far a shorter way has got is not told: it would only make the number jump.
const WORTH: u64 = 512 << 10;
impl render::Beside for Near {
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        let card = self.os.card();
        let at = |folder: &str| card.open(&files::join(folder, name));
        let folder = files::folder(&self.path);
        match name {
            render::BANK => self.os.rom().open("/assets/midi.bank"),
            render::SELF => card.open(&self.path),
            // lists of the songs in a file: the library has counted them without
            _ if files::ext(name) == "m3u" => Err(Error::Missing),
            // one for all songs, here or where the DSi edition has it
            "soundfont.sf2" | "soundfont.sf3" => [folder, ft_library::HOME, "/_dsimusic", "/"]
                .into_iter()
                .map(at)
                .find(Result::is_ok)
                .unwrap_or(Err(Error::Missing)),
            // the list of lengths of the collection these songs come from, which has it in a folder of its own
            "Songlengths.md5" => {
                let mut up = folder;
                loop {
                    let found = at(up).or_else(|_| at(&files::join(up, "DOCUMENTS")));
                    if found.is_ok() || up.len() <= 1 {
                        break found;
                    }
                    up = files::folder(up);
                }
            }
            // a file without a name of its own: the first with this ending, or the second
            _ if name.starts_with('*') => {
                let (mut left, mut found) = (name.as_bytes().get(1).map_or(0, |c| c.wrapping_sub(b'0')), None);
                card.list(folder, &mut |e| {
                    let same = !e.dir && files::ext(e.name) == files::ext(name);
                    if same && left == 0 {
                        found = Some(files::join(folder, e.name));
                    }
                    left = left.wrapping_sub(same as u8);
                    found.is_none()
                })?;
                card.open(&found.ok_or(Error::Missing)?)
            }
            _ => at(folder),
        }
    }
    fn new_console(&self) -> bool {
        self.os.console().new
    }
    fn cancelled(&self) -> bool {
        matches!(&self.patience, Wait::For(p) if p.decoder_cancelled())
    }
    fn rest(&self, done: u64, all: u64) -> Res<()> {
        let Wait::For(p) = &self.patience else { return Err(Error::Stopped) };
        self.os.pause();
        let part = (all >= WORTH).then(|| (done * 100 / all).min(99) as u8);
        if p.tell(part) {
            Ok(())
        } else {
            Err(Error::Stopped)
        }
    }
    fn left(&self) -> Option<&Left> {
        Some(&self.left)
    }
}
/// The file of a song: `*3` behind its name means the third one in it.
pub fn file(source: &str) -> &str {
    source.split('*').next().unwrap_or(source)
}

/// `FLAC 24/96`, `MP3 320k`, `DSD64`
pub fn format(s: &Song) -> String {
    let name = match s.codec {
        // One bit, so many times as often as the samples of a CD. The rate here counts bytes.
        Some(Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf) => {
            return format!("DSD{}", 8 << (s.rate / 44_100).max(1).ilog2());
        }
        Some(Codec::Mp3) => "MP3".into(),
        Some(Codec::Aac) => "AAC".into(),
        Some(Codec::Mpegh) => "MPEG-H".into(),
        Some(Codec::Usac) => "xHE-AAC".into(),
        Some(Codec::Xll) => "DTS-HD MA".into(),
        Some(Codec::Flac) => "FLAC".into(),
        Some(Codec::Opus) => "Opus".into(),
        Some(Codec::Vorbis) => "Vorbis".into(),
        Some(Codec::Alac) => "ALAC".into(),
        Some(Codec::Render) if files::ext(s.file) == "minipsf2" => "miniPSF2".into(),
        Some(Codec::Render) if files::ext(s.file) == "minidsf" => "miniDSF".into(),
        Some(Codec::Render) if files::ext(s.file) == "minissf" => "miniSSF".into(),
        Some(Codec::Render) if files::ext(s.file) == "miniqsf" => "miniQSF".into(),
        Some(Codec::Render) if files::ext(s.file) == "miniusf" => "miniUSF".into(),
        // these come in files of other kinds, too, whose endings say nothing about the sound
        Some(Codec::Ac3) => "AC3".into(),
        Some(Codec::Eac3) => "EAC3".into(),
        Some(Codec::AmrNb | Codec::AmrWb) => "AMR".into(),
        Some(Codec::Speex) => "Speex".into(),
        Some(Codec::Dts) => "DTS".into(),
        Some(Codec::TrueHd) => "TrueHD".into(),
        Some(Codec::Atrac1 | Codec::Atrac3 | Codec::Atrac3p | Codec::Atrac9) => "ATRAC".into(),
        Some(Codec::Als) => "ALS".into(),
        Some(Codec::Tta) => "TTA".into(),
        Some(Codec::WavPack) => "WV".into(),
        _ => files::ext(s.file).to_ascii_uppercase(),
    };
    match (s.bits, s.kbps) {
        (0, 0) => name,
        (0, kbps) => format!("{name} {kbps}k"),
        (bits, _) => format!("{name} {bits}/{}", s.rate / 1000),
    }
}

/// Update once when the open decoder tells us more than the index can.
pub fn active_format(text: &mut String, mode: ft_engine::AudioPath) -> bool {
    use ft_engine::AudioPath::*;
    match mode {
        Corrected if text.starts_with("WV") && !text.starts_with("WV+WVC") => text.insert_str(2, "+WVC"),
        Wv if text.starts_with("WV+WVC") => text.replace_range(2..6, ""),
        DtsCore if text.starts_with("DTS-HD") => *text = "DTS core".into(),
        Xll if !text.starts_with("DTS-HD MA") => *text = "DTS-HD MA".into(),
        Dst if !text.starts_with("DST") => *text = "DST DSD64".into(),
        Lc3Hr if !text.starts_with("LC3plus HR") => *text = "LC3plus HR".into(),
        _ => return false,
    }
    true
}

/// For a song of which nobody knows how loud it is, so that it fits to those that are played softer: most of today's music
/// is 8 to 9 dB louder than what they are brought to.
pub const USUAL: f32 = 0.376;
/// How much louder or softer a song is played by these numbers. `level`: 1 all songs alike, 2 all albums alike. `None`: they
/// say nothing.
pub fn gain(level: i32, g: &Gain) -> Option<f32> {
    let (db, peak) = match (level, g.track, g.album) {
        (1, Some(db), _) | (2, Some(db), None) => (db, g.track_peak),
        (2, _, Some(db)) | (1, None, Some(db)) => (db, g.album_peak),
        _ => return None,
    };
    // louder only as far as it is known that nothing is cut off
    let most = if peak > 0 { 32_768.0 / peak as f32 } else { 1.0 };
    Some(ft_dsp::chain::gain(db as f32 / 100.0).min(most))
}

/// Estimated work, see `ft_media::work`. `ending` tells the kinds of computed music apart.
pub fn cost(codec: Option<Codec>, ending: &str, rate: u32, channels: u8, kbps: u32) -> u8 {
    match codec {
        // Counted (codec/render/README.md): programs of a Game Boy Advance or a PlayStation need up to 98. Most are light, but
        // nobody knows before it is too late: with the fast clock, and nothing is said. The others need less than half of it.
        Some(Codec::Render)
            if matches!(render::kind(ending), Some(8 | 9)) || render::new_ending(ending) || ending == "dsf" =>
        {
            crate::MUCH
        }
        Some(Codec::Render) => 50,
        _ => ft_media::work(codec, rate, channels, kbps),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soundfonts_beside_the_song_and_on_the_card() {
        use crate::tests::Bench;
        use ft_base::Mem;
        use render::Beside;

        let bench = Bench::on(Mem::new());
        let near = Near {
            os: bench.p.ui.os.clone(),
            path: "/Music/song.mid".into(),
            patience: Wait::Never,
            left: Arc::default(),
        };
        assert!(matches!(near.open("soundfont.sf2"), Err(Error::Missing)));
        for (i, path) in
            ["/soundfont.sf2", "/_dsimusic/soundfont.sf2", "/3ds/Fliptune/soundfont.sf2", "/Music/soundfont.sf2"]
                .iter()
                .enumerate()
        {
            bench.fake.mem.put(path, vec![0; i + 1]);
            assert_eq!(near.open("soundfont.sf2").unwrap().len(), i as u64 + 1);
        }
        bench.fake.mem.put("/3ds/Fliptune/soundfont.sf3", vec![0; 32]);
        assert_eq!(near.open("soundfont.sf3").unwrap().len(), 32);
        bench.fake.mem.put("/Music/song.sf2", vec![0; 8]);
        assert_eq!(near.open("song.sf2").unwrap().len(), 8);
    }

    #[test]
    fn loudness() {
        let g = Gain { track: Some(-600), album: Some(600), track_peak: 0, album_peak: 16_384 };
        let at = |level, g: Gain| gain(level, &g).unwrap();
        assert!((at(1, g) - 0.501).abs() < 0.01);
        assert!((at(2, g) - 1.995).abs() < 0.01, "not above the peak");
        assert_eq!(at(2, Gain { album_peak: 32_768, ..g }), 1.0);
        assert_eq!(at(1, Gain { track: Some(300), ..Gain::default() }), 1.0, "nobody knows the peak");
        assert!((at(2, Gain { album: None, ..g }) - 0.501).abs() < 0.01);
        assert_eq!((gain(1, &Gain::default()), gain(2, &Gain::default())), (None, None));
    }
    #[test]
    fn labels() {
        let label = |file, codec, bits, rate, kbps| {
            format(&Song { file, codec: Some(codec), bits, rate, kbps, ..Default::default() })
        };
        assert_eq!(label("a.ape", Codec::Ape, 16, 44_100, 700), "APE 16/44");
        assert_eq!(label("a.wma", Codec::WmaPro, 0, 44_100, 192), "WMA 192k");
        assert_eq!(label("a.m4a", Codec::Ac3, 0, 48_000, 384), "AC3 384k");
        assert_eq!(label("a.mka", Codec::WavPack, 24, 96_000, 2_500), "WV 24/96");
        assert_eq!(label("a.dsf", Codec::DsdLsbfPlanar, 1, 352_800, 5644), "DSD64");
        assert_eq!(label("a.dff", Codec::DsdMsbf, 1, 705_600, 11_289), "DSD128");
        assert_eq!(label("a.dff", Codec::DsdMsbf, 1, 768_000, 12_288), "DSD128");
    }
    #[test]
    fn labels_follow_the_decoder_when_the_card_moves_between_consoles() {
        use ft_engine::AudioPath::*;
        let mut label = String::from("WV 24/96");
        for (mode, expected) in [
            (Corrected, "WV+WVC 24/96"),
            (Wv, "WV 24/96"),
            (Xll, "DTS-HD MA"),
            (DtsCore, "DTS core"),
            (Dst, "DST DSD64"),
            (Lc3Hr, "LC3plus HR"),
        ] {
            assert!(active_format(&mut label, mode));
            assert_eq!(label, expected);
            assert!(!active_format(&mut label, mode));
        }
    }
    #[test]
    fn heavy_ones_need_the_fast_clock() {
        for (codec, rate, ch, kbps) in
            [(Codec::Mp3, 44_100, 2, 320), (Codec::Flac, 96_000, 2, 3_000), (Codec::Aac, 48_000, 2, 48)]
        {
            assert!(cost(Some(codec), "", rate, ch, kbps) < crate::FAST, "{codec:?}");
        }
        for (ending, heavy) in [
            ("gsf", true),
            ("minigsf", true),
            ("miniPSF", true),
            ("usf", true),
            ("miniUSF", true),
            ("miniPSF2", true),
            ("minissf", true),
            ("dsf", true),
            ("miniqsf", true),
            ("mod", false),
            ("spc", false),
            ("vgz", false),
        ] {
            assert_eq!(cost(Some(Codec::Render), ending, 32_728, 2, 0) > crate::FAST, heavy, "{ending}");
        }
        assert!(cost(Some(Codec::Flac), "", 192_000, 2, 6_000) > crate::FAST);
        assert!(cost(Some(Codec::Opus), "", 48_000, 6, 510) > crate::FAST);
        assert!(cost(Some(Codec::WmaLossless), "", 44_100, 2, 900) > crate::FAST);
        assert!(cost(Some(Codec::WmaPro), "", 44_100, 2, 192) < crate::FAST);
        cost(None, "", u32::MAX, 255, u32::MAX);
    }
}
