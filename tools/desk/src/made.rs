// SPDX-License-Identifier: GPL-3.0-only
//! Songs that say where they are, and an ear that understands them.
//!
//! The two sides are the hands of a clock: sine and cosine of an angle that turns once in T seconds. Every song has its own T,
//! so the speed of the hand tells the song and its angle the place, through any change of rate, volume or fade. There are two
//! ways to write that down:
//!
//!   plain   the sides are the two values themselves, made up as they are read. The place is exact to a small part of a
//!           frame, but no lossy codec keeps such slow waves.
//!   coded   the values are how much louder one tone is than another beside it (`songs.py`), in files of every kind. The
//!           place is exact to a few milliseconds.
use crate::cost::PIECE;
use crate::shelf::{Data, Shelf};
use ft_dsp::{resample::Resampler, Rate};
use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};
use std::path::Path;

const LOUD: f64 = 16_000.0;

/// The rules of one way
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    /// So many songs can be told apart, each takes this much longer for a turn than the one before.
    pub voices: u32,
    step: f64,
    /// Pieces that are needed to know a song, how far they may lie from one line, and how far its turn from the nearest song
    window: usize,
    bent: f64,
    unlike: f64,
    /// Share of the newest piece in what counts as being off
    smooth: f64,
    pub exact: bool,
}
pub const PLAIN: Way =
    Way { voices: 100, step: 1.01, window: 4, bent: 0.00005, unlike: 0.003, smooth: 1.0, exact: true };
pub const CODED: Way =
    Way { voices: 12, step: 1.15, window: 128, bent: 0.3, unlike: 0.05, smooth: 1.0 / 32.0, exact: false };
impl Way {
    /// Seconds for one turn
    pub fn turn(&self, voice: u32) -> f64 {
        self.step.powi((voice % self.voices) as i32)
    }
    /// So many seconds off are a break: half a frame (the rate changer runs up to 115 parts in a million fast or slow, a
    /// tenth of a frame here), or a small part of a turn.
    pub fn off(&self, voice: u32) -> f64 {
        if self.exact {
            0.5 / 32728.0
        } else {
            0.015 * self.turn(voice)
        }
    }
    /// The angle in one piece of sound, if it is loud enough to tell
    fn angle(&self, x: &[[i16; 2]]) -> Option<f64> {
        let n = x.len() as f64;
        if self.exact {
            let (s, c) = x.iter().fold((0.0, 0.0), |(s, c), f| (s + f[0] as f64, c + f[1] as f64));
            return (s * s + c * c > (n * 30.0).powi(2)).then(|| s.atan2(c));
        }
        // the strength of 5 and of 6 waves in this piece, for each side
        let mut sum = [[0.0f64; 4]; 2];
        let steps = [5.0, 6.0].map(|k| (TAU * k / n).sin_cos());
        let mut at = [(0.0f64, 1.0f64); 2];
        for f in x {
            for (k, (s, c)) in at.iter_mut().enumerate() {
                for (side, v) in f.iter().enumerate() {
                    sum[side][k * 2] += *v as f64 * *s;
                    sum[side][k * 2 + 1] += *v as f64 * *c;
                }
                let (ds, dc) = steps[k];
                (*s, *c) = (*s * dc + *c * ds, *c * dc - *s * ds);
            }
        }
        let [l, r] = sum.map(|a| {
            let (moving, even) = (a[0].hypot(a[1]), a[2].hypot(a[3]));
            (even > n * 20.0).then_some((moving / even - 1.0) / 0.6)
        });
        Some(l?.atan2(r?))
    }
}

pub struct Tune<'a> {
    pub number: u32,
    pub rate: u32,
    pub frames: u32,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub track: u32,
}
impl Tune<'_> {
    /// As a WAV file
    pub fn wav(&self) -> Data {
        let mut list = b"INFO".to_vec();
        let track = self.track.to_string();
        for (id, text) in [(b"INAM", self.title), (b"IART", self.artist), (b"IPRD", self.album), (b"ITRK", &track[..])]
        {
            let mut t = text.as_bytes().to_vec();
            t.push(0);
            list.extend(id);
            list.extend((t.len() as u32).to_le_bytes());
            t.resize(t.len().next_multiple_of(2), 0);
            list.extend(t);
        }
        let sound = self.frames * 4;
        let mut h = b"RIFF".to_vec();
        h.extend((4 + 24 + 8 + list.len() as u32 + 8 + sound).to_le_bytes());
        h.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        h.extend(self.rate.to_le_bytes());
        h.extend((self.rate * 4).to_le_bytes());
        h.extend(b"\x04\0\x10\0LIST");
        h.extend((list.len() as u32).to_le_bytes());
        h.extend(list);
        h.extend(b"data");
        h.extend(sound.to_le_bytes());
        let step = TAU / (PLAIN.turn(self.number) * self.rate as f64);
        Data::bytes(h).then(Data::made(sound as u64, move |at, out| samples(step, at, out)))
    }
}
fn samples(step: f64, at: u64, out: &mut [u8]) {
    let first = at / 4;
    let (mut s, mut c) = (first as f64 * step).sin_cos();
    let (ds, dc) = step.sin_cos();
    let mut byte = (at % 4) as usize;
    let mut left = out;
    while !left.is_empty() {
        let [a, b] = [s, c].map(|v| ((v * LOUD).round() as i16).to_le_bytes());
        let frame = [a[0], a[1], b[0], b[1]];
        let n = left.len().min(4 - byte);
        let (now, rest) = left.split_at_mut(n);
        now.copy_from_slice(&frame[byte..byte + n]);
        (byte, left) = (0, rest);
        (s, c) = (s * dc + c * ds, c * dc - s * ds);
    }
}

/// What there is to know of the songs of a card. Number n has voice n % voices.
#[derive(Clone, Debug)]
pub struct Tunes {
    pub way: Way,
    /// For each voice
    pub seconds: Vec<f64>,
    /// What the rate changer makes of a second, next to 1: it does not hit the rate exactly.
    pub fast: Vec<f64>,
}
impl Tunes {
    /// `n` made-up songs of `least` seconds up to three times that, one in five with another rate
    pub fn plain(n: u32, least: f64, odd: bool, out: Rate) -> (Tunes, Shelf) {
        let voices = 0..PLAIN.voices;
        let rate = |v: u32| [44_100, 44_100, 48_000, 44_100, 44_100][v as usize % 5];
        let secs = |v: u32| least * (1.0 + 2.0 * (v * 37 % PLAIN.voices) as f64 / PLAIN.voices as f64);
        let frames = |v: u32| (secs(v) * rate(v) as f64) as u32 + v;
        let fast = |hz: u32| Resampler::new(Rate::hz(hz), out).ratio() * hz as f64 / out.f64();
        let (a, b) = (fast(44_100), fast(48_000));
        let tunes = Tunes {
            way: PLAIN,
            seconds: voices.clone().map(|v| frames(v) as f64 / rate(v) as f64).collect(),
            fast: voices.map(|v| if rate(v) == 48_000 { b } else { a }).collect(),
        };
        let mut s = Shelf::default();
        for (number, p) in (0..n).map(|i| (i, Place::of(i, odd))) {
            let v = number % PLAIN.voices;
            let [title, artist, album] = if p.tags { [&p.title[..], &p.artist, &p.album] } else { [""; 3] };
            let t = Tune { number, rate: rate(v), frames: frames(v), title, artist, album, track: p.track };
            s.put(&p.path("wav"), t.wav());
        }
        (tunes, s)
    }
    /// `n` songs out of the twelve files of `songs.py`. MP3s have tags of their own, the others only names.
    pub fn coded(n: u32, odd: bool, folder: &Path) -> Result<(Tunes, Shelf), String> {
        let bad = |e: String| format!("{}: {e} (make it with tools/desk/songs.py)", folder.display());
        let list = std::fs::read_to_string(folder.join("list.txt")).map_err(|e| bad(e.to_string()))?;
        let files: Vec<(&str, f64)> = list
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter_map(|(name, secs)| Some((name, secs.parse().ok()?)))
            .collect();
        if files.len() != CODED.voices as usize {
            return Err(bad("not twelve songs".into()));
        }
        let host = |name: &str| {
            let path = folder.join(name);
            let len = std::fs::metadata(&path).map_err(|e| bad(format!("{name}: {e}")))?.len();
            Ok::<_, String>(Data::host(&path, len))
        };
        let mut s = Shelf::default();
        for (i, p) in (0..n).map(|i| (i, Place::of(i, odd))) {
            let name = files[(i % CODED.voices) as usize].0;
            let (_, end) = name.rsplit_once('.').unwrap_or(("", ""));
            let sound = host(name)?;
            s.put(&p.path(end), if end == "mp3" && p.tags { Data::bytes(p.id3()).then(sound) } else { sound });
            if p.track == 1 && i % 36 < 24 {
                s.put(&format!("{}/cover.jpg", p.folder()), host(&format!("{}.jpg", i / 12 % 12))?);
            }
        }
        let seconds: Vec<_> = files.iter().map(|f| f.1).collect();
        Ok((Tunes { way: CODED, fast: vec![1.0; seconds.len()], seconds }, s))
    }
    pub fn voice(&self, number: u32) -> u32 {
        number % self.way.voices
    }
}
/// Where song number n lies: twelve to an album, three albums to an artist
struct Place {
    title: String,
    artist: String,
    album: String,
    track: u32,
    tags: bool,
}
impl Place {
    /// `odd`: names from everywhere in the world, one album in four without tags and with long names of files
    fn of(n: u32, odd: bool) -> Place {
        let (album, track) = (n / 12, n % 12 + 1);
        if !odd {
            let artist = format!("가수 {:03}", album / 3);
            return Place {
                title: format!("노래 {n:04}"),
                artist,
                album: format!("앨범 {album:03}"),
                track,
                tags: true,
            };
        }
        let names: Vec<&str> =
            include_str!("../../../crates/draw/tests/names.txt").lines().filter_map(|l| l.split('\t').nth(1)).collect();
        // 37 and the number of names have no factor in common: neighbours come from different languages
        let name = |i: u32| names[i as usize * 37 % names.len()];
        let tags = album % 4 != 3;
        let title = match n % 5 {
            _ if !tags => format!("{0}_{0}-(official_audio)_[320kbps]__{n:04}", name(n)),
            4 => format!("{} {} feat. {} {n:04}", name(n), name(n + 1), name(n + 2)),
            _ => format!("{} {n:04}", name(n)),
        };
        // the names of albums say their number, too: two of the same name would be one
        Place {
            title,
            artist: name(album / 3 + 90).into(),
            album: format!("{} {album:03}", name(album + 50)),
            track,
            tags,
        }
    }
    fn folder(&self) -> String {
        format!("/Music/{}/{}", fat(&self.artist), fat(&self.album))
    }
    fn path(&self, end: &str) -> String {
        format!("{}/{:02} {}.{end}", self.folder(), self.track, fat(&self.title))
    }
    fn id3(&self) -> Vec<u8> {
        let long = |n: usize| [21, 14, 7, 0].map(|s| (n >> s & 127) as u8);
        let mut frames = vec![];
        let track = self.track.to_string();
        for (id, text) in [("TIT2", &self.title), ("TPE1", &self.artist), ("TALB", &self.album), ("TRCK", &track)] {
            frames.extend(id.bytes().chain(long(text.len() + 1)).chain([0, 0, 3]).chain(text.bytes()));
        }
        let mut tag = b"ID3\x04\0\0".to_vec();
        tag.extend(long(frames.len()));
        tag.extend(frames);
        tag
    }
}
/// Without the signs that no name of a file can have
fn fat(name: &str) -> String {
    name.chars().map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect()
}
/// The number at the end of a title
pub fn number(title: &str) -> Option<u32> {
    // four signs: a file that the hand has given another name says nothing about its voice
    let digits = title.trim_end().rsplit(|c: char| !c.is_ascii_digit()).next()?;
    (digits.len() >= 4).then(|| digits.parse().ok())?
}

/// A stretch of one song as it was heard
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub voice: u32,
    /// Frames of the output at which the hand stood at 0: near the beginning of the stretch, and lately
    pub first: f64,
    pub zero: f64,
    /// Frames of the output, first and behind the last whole piece
    pub from: u64,
    pub to: u64,
}
/// Listens to the output, piece by piece.
pub struct Ear {
    way: Way,
    rate: f64,
    frames: u64,
    /// The angles of the last pieces, as one line without jumps
    last: VecDeque<f64>,
    off: f64,
    pub now: Option<Stretch>,
    /// Finished stretches since the last look
    pub done: Vec<Stretch>,
}
impl Ear {
    pub fn new(way: Way, out: Rate) -> Self {
        Ear { way, rate: out.f64(), frames: 0, last: VecDeque::new(), off: 0.0, now: None, done: vec![] }
    }
    pub fn hear(&mut self, x: &[[i16; 2]]) {
        let from = self.frames;
        self.frames += x.len() as u64;
        let Some(angle) = self.way.angle(x) else {
            self.last.clear();
            self.finish(from);
            return;
        };
        let near = |a: f64| (a + PI).rem_euclid(TAU) - PI;
        let middle = from as f64 + (x.len() as f64 - 1.0) / 2.0;
        if let Some(s) = &mut self.now {
            let t = self.way.turn(s.voice) * self.rate;
            let off = near(angle - (middle - s.zero) / t * TAU) * t / TAU;
            self.off += (off - self.off) * self.way.smooth;
            if self.off.abs() < self.way.off(s.voice) * self.rate {
                s.zero -= off * self.way.smooth * 0.1;
                if middle - s.zero > t {
                    s.zero += t;
                }
                s.to = self.frames;
                return;
            }
            self.finish(from);
            self.last.clear();
        }
        let angle = self.last.back().map_or(angle, |l| l + near(angle - l));
        self.last.push_back(angle);
        if self.last.len() < self.way.window {
            return;
        }
        self.now = self.know(middle, x.len());
        self.off = 0.0;
        self.last.pop_front();
    }
    /// A song, if the last angles lie on a line with the right slope
    fn know(&self, middle: f64, piece: usize) -> Option<Stretch> {
        let n = self.last.len();
        let part = n / 8 + 1;
        let mean = |a: usize| self.last.range(a..a + part).sum::<f64>() / part as f64;
        let (a, b) = (mean(0), mean(n - part));
        let slope = (b - a) / (n - part) as f64;
        let line = |i: usize| a + slope * (i as f64 - (part - 1) as f64 / 2.0);
        if self.last.iter().enumerate().any(|(i, v)| (v - line(i)).abs() > self.way.bent) || slope <= 0.0 {
            return None;
        }
        let secs = TAU / slope * piece as f64 / self.rate;
        let voice = (secs.ln() / self.way.step.ln()).round();
        if !(0.0..self.way.voices as f64).contains(&voice) {
            return None;
        }
        let voice = voice as u32;
        let t = self.way.turn(voice);
        if (secs / t - 1.0).abs() > self.way.unlike {
            return None;
        }
        // what the pieces say all together, for the middle of the window
        let angle = self.last.iter().sum::<f64>() / n as f64;
        let back = (n - 1) as f64 / 2.0 * piece as f64;
        let zero = middle - back - angle.rem_euclid(TAU) / TAU * t * self.rate;
        let from = self.frames - (n * piece) as u64;
        Some(Stretch { voice, first: zero, zero, from, to: self.frames })
    }
    fn finish(&mut self, to: u64) {
        if let Some(mut s) = self.now.take() {
            s.to = to;
            self.done.push(s);
        }
    }
    /// The song and its place at the end of what was heard: seconds within one turn of its hand, and that turn. A real file can
    /// be taken for its neighbour at first; that shows before it was heard twice as long.
    pub fn place(&self) -> Option<(u32, f64, f64)> {
        let s = self.now.filter(|s| self.way.exact || s.to - s.from >= 2 * (self.way.window * PIECE) as u64)?;
        let t = self.way.turn(s.voice);
        Some((s.voice, ((self.frames as f64 - s.zero) / self.rate).rem_euclid(t), t))
    }
}
impl Tunes {
    /// How many seconds are missing (below 0) or too many between the end of one song and the beginning of the next, or at a
    /// break in the middle of one. Tells it for joints less than half a turn wide.
    pub fn joint(&self, a: &Stretch, b: &Stretch, out: Rate) -> f64 {
        let near = |v: f64, t: f64| v - (v / t).round() * t;
        let (ta, tb) = (self.way.turn(a.voice), self.way.turn(b.voice));
        // seconds of the song from the end of the first stretch to the end of the song, and to the beginning of the next
        let left = near(self.seconds[a.voice as usize] - (a.to as f64 - a.zero) / out.f64(), ta);
        let next = near((b.first - a.to as f64) / out.f64(), tb);
        let joint = next - left * self.fast[a.voice as usize];
        // the same song again: it goes on after a break, or it is repeated
        let slip = near((b.first - a.zero) / out.f64(), ta);
        if a.voice == b.voice && slip.abs() < joint.abs() {
            slip
        } else {
            joint
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(songs: &[Tune], cut: std::ops::Range<usize>) -> (Vec<[i16; 2]>, f64) {
        let mut x = vec![];
        for t in songs {
            let d = t.wav().all().unwrap();
            let at = d.len() - t.frames as usize * 4;
            x.extend(d[at..].chunks(4).map(|b| [0, 2].map(|i| i16::from_le_bytes([b[i], b[i + 1]]) as f32 / 32768.0)));
        }
        x.drain(cut);
        let mut r = Resampler::new(Rate::hz(44100), Rate::NDSP);
        let mut out = vec![[0f32; 2]; x.len()];
        let (mut i, mut o) = (0, 0);
        loop {
            let (a, b) = r.run(&x[i..], &mut out[o..]);
            (i, o) = (i + a, o + b);
            if (a, b) == (0, 0) {
                break;
            }
        }
        let fast = r.ratio() * 44100.0 / Rate::NDSP.f64();
        (out[..o].iter().map(|f| f.map(|v| (v * 32768.0).round() as i16)).collect(), fast)
    }
    fn tune(number: u32, frames: u32) -> Tune<'static> {
        Tune { number, rate: 44100, frames, title: "여름", artist: "a", album: "b", track: 3 }
    }
    fn tunes(a: u32, secs: f64, fast: f64) -> Tunes {
        let mut t = Tunes { way: PLAIN, seconds: vec![0.0; 100], fast: vec![fast; 100] };
        t.seconds[a as usize] = secs;
        t
    }
    #[test]
    fn hears_the_song_the_place_and_the_joint() {
        for cut in [0, 1, 7, 400] {
            let (na, nb) = (70_001, 50_000);
            let from = na as usize - cut;
            let (out, fast) = play(&[tune(7, na), tune(38, nb)], from..na as usize);
            let mut ear = Ear::new(PLAIN, Rate::NDSP);
            out.chunks(160).for_each(|p| ear.hear(p));
            let (voice, at, t) = ear.place().unwrap();
            // the rate changer keeps a little back
            let want = (out.len() as f64 / Rate::NDSP.f64() - from as f64 / 44100.0).rem_euclid(t);
            assert_eq!((voice, ear.done.len()), (38, 1), "{:?}", ear.done);
            assert!((at - want).abs() < 0.0002, "{at} {want}");
            let gap = tunes(7, na as f64 / 44100.0, fast).joint(&ear.done[0], &ear.now.unwrap(), Rate::NDSP);
            let missing = -(cut as f64) / 44100.0;
            assert!((gap - missing).abs() < 0.00001, "{gap} for {missing}");
        }
    }
    #[test]
    fn a_missing_frame_in_the_middle_is_heard() {
        let (out, fast) = play(&[tune(50, 100_000)], 40_000..40_002);
        let mut ear = Ear::new(PLAIN, Rate::NDSP);
        out.chunks(160).for_each(|p| ear.hear(p));
        assert_eq!(ear.done.len(), 1);
        let gap = tunes(50, 100_000.0 / 44100.0, fast).joint(&ear.done[0], &ear.now.unwrap(), Rate::NDSP);
        assert!((gap * 44100.0 + 2.0).abs() < 0.4, "{gap}");
    }
    #[test]
    fn the_same_from_any_place() {
        let d = tune(3, 5000).wav();
        let all = d.all().unwrap();
        let mut b = [0; 777];
        for at in [0, 1, 45, 100, 101, 102, 103, 9999] {
            let n = d.read_at(at, &mut b).unwrap();
            let same = all[at as usize..].iter().zip(&b[..n]).filter(|(a, b)| a != b).count();
            assert!(same < 8, "{same}");
        }
    }
}
