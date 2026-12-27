// SPDX-License-Identifier: MIT
//! Estimates, not measured console throughput. See docs/VIDEO.md.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Mvd,
    Software,
    Skip,
    Refuse,
}
#[derive(Debug, Clone, Copy)]
pub struct Limit {
    pub plan: Plan,
    /// Even leaving out pictures cannot make the texture fit.
    pub too_large: bool,
    /// It goes only with half of its points each way, which `Reel` then asks for.
    pub half: bool,
    /// What would do in the same shape. `what`: how else it differs from the film (`MPEG-4`, `30 fps`, `MPEG-4 + MP3`), or nothing
    pub width: u16,
    pub height: u16,
    pub what: &'static str,
}
/// Points of the largest texture
const TEXTURE: (u32, u32) = (1024, 512);
/// Blocks of 16 x 16 in a second that the chip of the New ones is trusted with: 854 x 480 with 30 pictures
const CHIP: u32 = 54 * 30 * 30;
pub const PROFILES: [(Video, u16, u16, u32, u32); 10] = [
    (Video::Mpeg4, 320, 240, 24, 1168910),
    (Video::Mpeg4, 320, 240, 30, 1117278),
    (Video::Mpeg4, 400, 240, 24, 1439846),
    (Video::Mpeg4, 400, 240, 30, 1364990),
    (Video::Mpeg4, 800, 240, 30, 2585412),
    (Video::Mpeg4, 400, 480, 30, 2482132),
    (Video::H264, 256, 144, 24, 1469480),
    (Video::H264, 400, 224, 24, 2456373),
    (Video::H264, 320, 240, 30, 2179418),
    (Video::H264, 400, 240, 24, 2988653),
];
/// What is said of it, and what it is: out of an MP4, MPEG-4, at most so many pictures in a second, MP3
type Change = (&'static str, bool, bool, u32, bool);
/// What a film can be made into so that it can be seen, the smallest change first
const CHANGES: [Change; 10] = [
    ("", false, false, 60, false),
    ("30 fps", false, false, 30, false),
    ("24 fps", false, false, 24, false),
    ("MP4", true, false, 60, false),
    ("MP4 30 fps", true, false, 30, false),
    ("MPEG-4", false, true, 60, false),
    ("MPEG-4 30 fps", false, true, 30, false),
    ("MPEG-4 24 fps", false, true, 24, false),
    ("MPEG-4 + MP3", false, true, 60, true),
    ("MPEG-4 30 fps + MP3", false, true, 30, true),
];
/// All that `Limit::what` can say, for those who have to find room for it
pub fn changes() -> impl Iterator<Item = &'static str> {
    CHANGES.iter().map(|c| c.0)
}
/// All of a film that counts here
#[derive(Clone, Copy)]
struct Weight {
    codec: Option<Video>,
    sound: Option<Audio>,
    width: u16,
    height: u16,
    fps: u32,
    /// A stream of its own for the other eye
    two: bool,
    /// Half of the points each way
    half: bool,
    /// The video chip can read it; or could, if it came out of an MP4
    chip: (bool, bool),
}
impl Weight {
    fn of(i: &Info) -> Weight {
        let track = i.tracks.iter().find(|t| t.kind == Kind::Picture(Video::H264));
        let extra = track.map(|t| t.extra.as_slice());
        let fps = match i.fps {
            (0, _) | (_, 0) => 30,
            // 23.976 are 24
            (n, d) => (n as u64 + d as u64 / 2).div_euclid(d as u64).min(1_000) as u32,
        };
        Weight {
            codec: i.video(),
            sound: i.tracks.iter().find_map(|t| if let Kind::Sound(c) = t.kind { Some(c) } else { None }),
            width: i.whole.map_or(i.width, |w| w.0),
            height: i.whole.map_or(i.height, |w| w.1),
            half: false,
            fps,
            two: i.other.is_some(),
            chip: (
                matches!(extra, Some([1, 66 | 77 | 100, _, 0..=41, ..])),
                extra.is_some_and(|e| e.first() != Some(&1)),
            ),
        }
    }
    fn fits(&self) -> bool {
        let (w, h) = (self.width as u32, self.height as u32 * if self.two { 2 } else { 1 });
        w > 0 && h > 0 && w <= TEXTURE.0 << self.half as u32 && h <= TEXTURE.1 << self.half as u32
    }
    fn for_chip(&self) -> bool {
        self.codec == Some(Video::H264) && self.fits() && self.width.min(self.height) >= 48 && !self.two && self.chip.0
    }
    fn load(&self, new: bool) -> u64 {
        use Video::*;
        let sound = match self.sound {
            None => 0,
            Some(Audio::Pcm) => 2,
            Some(Audio::Adpcm | Audio::Mace3 | Audio::Mace6) => 8,
            Some(Audio::Cook) => 15,
            Some(Audio::Wma1 | Audio::Wma2) => 21,
            Some(Audio::Mp3) => 12,
            Some(Audio::Opus) => 22,
            _ => 36,
        };
        let counted = PROFILES
            .iter()
            .filter(|(c, w, h, f, _)| Some(*c) == self.codec && *w >= self.width && *h >= self.height && *f >= self.fps)
            .map(|x| x.4 as u64);
        let points = self.width as u64 * self.height as u64;
        let picture = counted.min().unwrap_or_else(|| {
            // codec/video/profile.py with films of that time, most of them with much to move
            points
                * match self.codec {
                    Some(Cdxl) => 162,
                    Some(TrueMotion2) => 119,
                    Some(Xan) => 47,
                    Some(Escape130) => 36,
                    Some(FourXm) => 40,
                    Some(Escape124) => 33,
                    Some(Cmv) => 29,
                    Some(Tgv) => 28,
                    Some(Tqi) => 25,
                    Some(Mad) => 21,
                    Some(Delphine) => 14,
                    Some(Interplay) => 11,
                    Some(Anm | Tgq) => 9,
                    Some(Vmd) => 8,
                    Some(Vqa) => 17,
                    Some(TrueMotion1) => 59,
                    Some(Vp4) => 84,
                    Some(FlashSv2) => 58,
                    Some(Zlib) => 53,
                    Some(Cscd) => 50,
                    Some(Zmbv | FlashSv) => 49,
                    Some(Mszh) => 45,
                    Some(Tscc) => 31,
                    // The VP7 input is a flat intra picture. Reserve at least as much as VP8.
                    Some(Vp7) => 30,
                    Some(Mdec) => 29,
                    Some(MjpegB) => 135,
                    Some(Vp6a) => 71,
                    Some(Indeo5) => 51,
                    Some(Mjpeg) => 39,
                    Some(Wmv3 | Vc1 | Rv40) => 38,
                    Some(H264 | Vp6 | Vp6f | Indeo4) => 36,
                    Some(Theora | Vp3 | MsVideo1 | Rpza | Qtrle | Amv) => 33,
                    Some(Vp8 | Dv | Thp) => 30,
                    Some(Cinepak | Rv30 | Vp5 | Huffyuv | Ffvhuff | Indeo2 | Smc | IdCin) => 27,
                    Some(Rv20 | Svq3 | Mobiclip | Bink) => 24,
                    Some(Wmv2 | Svq1 | Indeo3) => 20,
                    _ => 16,
                }
        });
        // Per point, the smallest examples cost much more. Keep their measured cost up to that size.
        let picture = match self.codec {
            Some(Wmv3) => picture.max((points * 55).min(4_180_000)),
            Some(Vp6f) => picture.max((points * 97).min(864_000)),
            _ => picture,
        };
        // a quarter of the points, but as many bits; and the pictures of both eyes hang together
        let picture = if self.half { picture * 2 / 3 } else { picture };
        let picture = if self.two && !self.codec.is_some_and(Video::alone) { picture * 2 } else { picture };
        (picture * self.fps as u64 * 200 / 268_000_000 + sound + 18) / if new { 3 } else { 1 }
    }
    fn plan(&self, new: bool, mvd_available: bool) -> Plan {
        let blocks = (self.width as u32).div_ceil(16) * (self.height as u32).div_ceil(16);
        if self.codec.is_none() || !self.fits() || self.fps > 60 {
            return Plan::Refuse;
        }
        if new && mvd_available && self.for_chip() && blocks * self.fps <= CHIP {
            return Plan::Mvd;
        }
        if !self.codec.is_some_and(Video::software) {
            return Plan::Refuse;
        }
        match self.load(new) {
            0..=72 => Plan::Software,
            73..=90 => Plan::Skip,
            // where every picture is one for itself, half of them may stay away
            91..=150 if self.codec.is_some_and(Video::alone) => Plan::Skip,
            _ => Plan::Refuse,
        }
    }
    /// So changed, or none if there is nothing to change like that
    fn made(mut self, (_, mp4, mpeg4, fps, mp3): Change) -> Option<Weight> {
        // An unlabelled change of frame rate would leave a fast film unplayable.
        if mp4 && !self.chip.1 || fps < 60 && self.fps <= fps || fps == 60 && self.fps > 60 {
            return None;
        }
        self.fps = self.fps.min(fps);
        self.chip.0 |= mp4;
        if mpeg4 {
            (self.codec, self.chip, self.two) = (Some(Video::Mpeg4), (false, false), false);
        }
        if mp3 {
            self.sound = Some(Audio::Mp3);
        }
        Some(self)
    }
}
impl Info {
    /// Can the video chip of the New consoles read this at all? It takes one stream of pictures at a time, so a film with one for
    /// each eye goes to the decoder.
    pub fn for_chip(&self) -> bool {
        Weight::of(self).for_chip()
    }
    /// Ask again with mvd_available=false if the service or its memory is unavailable.
    pub fn plan(&self, new: bool, mvd_available: bool) -> Limit {
        let it = Weight::of(self);
        let mut plan = it.plan(new, mvd_available);
        // what is no larger than the screen would not be worth looking at
        let large = it.width > 400 || it.height > 240;
        let half = plan == Plan::Refuse && large && !it.two && it.codec.is_some_and(Video::halves);
        if half {
            plan = Weight { half, ..it }.plan(new, false);
        }
        let (width, height) = match self.stereo {
            _ if it.two => (400, 240),
            Stereo::Side(_) => (800, 240),
            Stereo::Stack(_) => (400, 480),
            Stereo::Flat if new && it.codec == Some(Video::H264) && !mvd_available => (640, 360),
            Stereo::Flat if new => (854, 480),
            Stereo::Flat => (400, 240),
        };
        let small = self.width <= width && self.height <= height;
        let to = if small { it } else { Weight { width, height, ..it } };
        // What is told has to be true: made like that, the film would be taken. Better with all of its pictures than with some, and
        // better with its own sound.
        let would = |c: &Change| match to.made(*c)?.plan(new, mvd_available) {
            Plan::Refuse => None,
            plan => Some((c.4, plan == Plan::Skip, c.0)),
        };
        let best = CHANGES.iter().filter_map(would).min_by_key(|x| (x.0, x.1)).filter(|_| plan == Plan::Refuse);
        let too_large = !(Weight { half, ..it }).fits();
        Limit { plan, half, too_large, width, height, what: best.map_or("", |x| x.2) }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn film(codec: Video, (width, height): (u16, u16), fps: u32) -> Info {
        let mut i = Info { width, height, fps: (fps * 1000, 1001), stereo: Stereo::Flat, ..Info::default() };
        let mut t = Track::new(1, Kind::Picture(codec));
        if codec == Video::H264 {
            t.extra = alloc::vec![1, 77, 0, 31, 255, 225, 0];
        }
        i.add(t).unwrap();
        i.add(Track::new(2, Kind::Sound(Audio::Mp3))).unwrap();
        i
    }
    /// All sizes that people make, at 24, 30 and 60 pictures: M the chip, S all pictures, s some left out, - not at all
    #[test]
    fn a_slow_film_can_be_tried_but_a_picture_needs_room() {
        for new in [false, true] {
            let check = |v, w, h| film(v, (w, h), 30).plan(new, new).too_large;
            assert!(check(Video::Wmv3, 1280, 720));
            assert!(!check(Video::Wmv3, 1024, 512));
            assert!(!check(Video::Mpeg4, 1280, 720));
            assert!(check(Video::Mpeg4, 1920, 1080));
            let mut both = film(Video::Mjpeg, (480, u16::MAX), 20);
            both.other = Some(1);
            assert!(both.plan(new, new).too_large);
        }
    }
    #[test]
    fn the_costly_old_pictures() {
        let plan = |codec, size, fps, new| film(codec, size, fps).plan(new, false).plan;
        for v in [Video::Cdxl, Video::MjpegB] {
            assert_eq!(plan(v, (160, 120), 12, false), Plan::Software);
            assert_eq!(plan(v, (320, 240), 24, false), Plan::Refuse);
            assert_ne!(plan(v, (320, 240), 24, true), Plan::Refuse);
        }
        assert_eq!(plan(Video::Cdxl, (320, 240), 15, false), Plan::Refuse);
        assert_eq!(plan(Video::Indeo5, (240, 180), 15, false), Plan::Software);
        assert_eq!(plan(Video::Indeo5, (320, 240), 24, false), Plan::Refuse);
        if ft_media::ALL_CODECS {
            assert_eq!(plan(Video::Wmv3, (320, 240), 15, false), Plan::Skip);
            assert_eq!(plan(Video::Wmv3, (320, 240), 24, false), Plan::Refuse);
            assert_eq!(plan(Video::Wmv3, (320, 240), 24, true), Plan::Software);
            assert_eq!(plan(Video::Wmv3, (640, 480), 24, true), Plan::Skip);
        } else {
            for v in [Video::Wmv3, Video::Vc1, Video::Mobiclip] {
                assert_eq!(plan(v, (160, 120), 12, true), Plan::Refuse);
            }
        }
        assert_eq!(plan(Video::Vp6a, (300, 180), 4, false), Plan::Software);
        assert_eq!(plan(Video::Vp6a, (320, 240), 24, false), Plan::Refuse);
        let mut small = film(Video::Vp6f, (112, 80), 60);
        assert_eq!(small.plan(false, false).plan, Plan::Software);
        small.tracks[1].kind = Kind::Sound(Audio::Aac);
        assert_eq!(small.plan(false, false).plan, Plan::Refuse);
    }
    #[test]
    fn what_each_console_takes() {
        const SIZES: [(u16, u16); 7] =
            [(320, 240), (400, 240), (800, 240), (400, 480), (640, 360), (640, 480), (854, 480)];
        let all = |codec, new, chip| {
            let one = |size| {
                [24, 30, 60].map(|fps| match film(codec, size, fps).plan(new, chip).plan {
                    Plan::Mvd => 'M',
                    Plan::Software => 'S',
                    Plan::Skip => 's',
                    Plan::Refuse => '-',
                })
            };
            SIZES.map(|s| String::from_iter(one(s))).join(" ")
        };
        assert_eq!(all(Video::Mpeg4, false, false), "SSs SS- ss- ss- ss- s-- ---");
        assert_eq!(
            all(Video::H264, false, false),
            if ft_media::ALL_CODECS { "Ss- s-- --- --- --- --- ---" } else { "--- --- --- --- --- --- ---" }
        );
        assert_eq!(all(Video::Mpeg4, true, false), "SSS SSS SSS SSS SSS SSs SSs");
        assert_eq!(
            all(Video::H264, true, false),
            if ft_media::ALL_CODECS { "SSS SSS SS- SS- SS- s-- ---" } else { "--- --- --- --- --- --- ---" }
        );
        assert_eq!(all(Video::H264, true, true), "MMM MMM MMM MMM MM- MM- MM-");
    }
    #[test]
    fn what_would_do_instead() {
        let best = |i: &Info, new, chip| {
            let l = i.plan(new, chip);
            assert_eq!(l.plan, Plan::Refuse);
            (l.width, l.height, l.what)
        };
        let mut i = film(Video::H264, (1920, 1080), 24);
        assert_eq!(best(&i, true, true), (854, 480, ""));
        assert_eq!(best(&i, true, false), (640, 360, if ft_media::ALL_CODECS { "" } else { "MPEG-4" }));
        assert_eq!(best(&i, false, false), (400, 240, "MPEG-4"));
        i.stereo = Stereo::Side(false);
        assert_eq!(best(&i, true, true), (800, 240, ""));
        assert_eq!(best(&i, false, false), (800, 240, "MPEG-4"));
        i.stereo = Stereo::Stack(false);
        assert_eq!(best(&i, false, false), (400, 480, "MPEG-4"));
        assert_eq!(best(&film(Video::H264, (854, 480), 60), true, true), (854, 480, "30 fps"));
        assert_eq!(best(&film(Video::Mpeg4, (400, 240), 60), false, false), (400, 240, "30 fps"));
        // it has the right size: what is wrong with it is something else
        let mut i = film(Video::H264, (854, 480), 30);
        i.tracks[0].extra.clear();
        assert_eq!(best(&i, true, true), (854, 480, "MP4"));
        i.tracks[0].extra = alloc::vec![1, 110, 0, 31];
        assert_eq!(best(&i, true, true), (854, 480, "MPEG-4"));
        let mut i = film(Video::H264, (800, 240), 24);
        i.stereo = Stereo::Side(false);
        i.tracks[1].kind = Kind::Sound(Audio::Aac);
        assert_eq!(best(&i, false, false), (800, 240, "MPEG-4 + MP3"));
        assert_eq!(best(&film(Video::H264, (400, 240), 60), false, false), (400, 240, "MPEG-4 30 fps"));
    }
    /// Whatever is refused: what is told differs from the film, and the film made like that is taken.
    #[test]
    fn what_is_told_would_do() {
        let mut told = alloc::collections::BTreeSet::new();
        let sides = [(96, 96), (320, 240), (400, 240), (800, 240), (400, 480), (640, 360), (640, 480), (854, 480)];
        let more = [(720, 576), (1024, 512), (480, 854), (1280, 720), (1920, 1080), (4096, 40)];
        let codecs = [
            Video::Mpeg4,
            Video::H264,
            Video::Mjpeg,
            Video::Vp8,
            Video::H263,
            Video::Mpeg1,
            Video::MjpegB,
            Video::Cdxl,
            Video::Indeo5,
            Video::Rv40,
        ];
        let rates = [8, 15, 24, 25, 30, 50, 60, 120];
        let extras: [&[u8]; 4] = [&[1, 77, 0, 31], &[1, 110, 0, 31], &[1, 100, 0, 51], &[]];
        let sounds = [None, Some(Audio::Pcm), Some(Audio::Mp3), Some(Audio::Opus), Some(Audio::Aac)];
        let shapes = [Stereo::Flat, Stereo::Side(false), Stereo::Stack(false)];
        for n in 0..14 * codecs.len() * 4 * 5 * 3 * rates.len() * 4 * 2 {
            let mut left = n;
            let mut one = |of: usize| {
                let i = left % of;
                left /= of;
                i
            };
            let size = *sides.iter().chain(&more).nth(one(14)).unwrap();
            let codec = codecs[one(codecs.len())];
            let mut i = film(codec, size, rates[one(rates.len())]);
            i.tracks[0].extra = extras[one(4)].to_vec();
            match sounds[one(5)] {
                None => _ = i.tracks.pop(),
                Some(s) => i.tracks[1].kind = Kind::Sound(s),
            }
            i.stereo = shapes[one(3)];
            let (new, chip) = [(false, false), (true, false), (true, true), (true, true)][one(4)];
            i.other = (one(2) == 1).then_some(9);
            let l = i.plan(new, chip);
            if l.plan != Plan::Refuse {
                continue;
            }
            let small = i.width <= l.width && i.height <= l.height;
            assert!(!small || !l.what.is_empty(), "{i:?}: {l:?}");
            told.insert(l.what);
            // so somebody makes it anew
            if !small {
                (i.width, i.height) = (l.width, l.height);
            }
            for word in l.what.split("fps") {
                match word.trim().rsplit(' ').next().unwrap() {
                    "30" => i.fps = (30, 1),
                    "24" => i.fps = (24, 1),
                    _ => {}
                }
            }
            if l.what.contains("MPEG-4") {
                (i.tracks[0].kind, i.other) = (Kind::Picture(Video::Mpeg4), None);
            }
            if l.what.contains("MP4") {
                i.tracks[0].extra = extras[0].to_vec();
            }
            if l.what.contains("MP3") {
                i.tracks[1].kind = Kind::Sound(Audio::Mp3);
            }
            assert_ne!(i.plan(new, chip).plan, Plan::Refuse, "{i:?}: {l:?}");
        }
        assert_eq!(told.len(), CHANGES.len(), "{told:?}");
    }
    #[test]
    fn the_chip_takes_one_stream() {
        let mut i = film(Video::H264, (400, 240), 30);
        assert!(i.for_chip());
        i.other = Some(2);
        assert_eq!(
            (i.for_chip(), i.plan(true, true).plan),
            (false, if ft_media::ALL_CODECS { Plan::Software } else { Plan::Refuse })
        );
        i.height = 480;
        assert_eq!(i.plan(true, true).plan, Plan::Refuse, "two of them do not fit into a texture");
        assert!(!film(Video::Mpeg4, (400, 240), 30).for_chip());
    }
    #[test]
    fn older_discs_and_screen_recordings() {
        for (v, w, h, f, sound, old, new) in [
            (Video::Vp4, 608, 256, 24, None, Plan::Refuse, Plan::Skip),
            (Video::Mdec, 320, 160, 30, Some(Audio::Adpcm), Plan::Software, Plan::Software),
            (Video::FlashSv2, 320, 200, 15, None, Plan::Software, Plan::Software),
            (Video::Cscd, 300, 300, 28, Some(Audio::Mp3), Plan::Refuse, Plan::Software),
        ] {
            let mut i = film(v, (w, h), f);
            i.tracks[1].kind = sound.map_or(Kind::Mute, Kind::Sound);
            assert_eq!((i.plan(false, false).plan, i.plan(true, false).plan), (old, new));
        }
    }
    #[test]
    fn cameras() {
        let mut i = film(Video::Mjpeg, (320, 240), 20);
        i.tracks[1].kind = Kind::Sound(Audio::Pcm);
        assert_eq!(i.plan(false, false).plan, Plan::Software);
        i.fps = (60, 1);
        assert_eq!(i.plan(false, false).plan, Plan::Refuse);
        // too much for all of its pictures, but any of them can be left out
        (i.width, i.fps) = (400, (30, 1));
        assert_eq!(i.plan(false, false).plan, Plan::Skip);
    }
}
