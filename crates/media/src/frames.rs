// SPDX-License-Identifier: MIT
//! Files that are nothing but a row of frames, each with a short header that tells its length: MP3 and ADTS.
//!
//! Nothing in such a file says where frame 10,000 lies. If all frames are of one size (checked at the end of the file), a
//! multiplication finds it. Otherwise the places of frames that went by are remembered, from the beginning on ("front") and,
//! when the number of frames is known, from the end backwards ("back"). A place near these is reached by walking from header
//! to header; one far from both is taken from the table of the file or by proportion, and is then only as exact as these. Such a
//! table may be wrong by half a minute in a song of two hours. What is counted from there on ("isle") is wrong by the same,
//! until `study` has counted the front up to there while the song plays.
use crate::{adts, flac, id3, mp3, sniff, Codec, Demux, Form, Info, Packet, Stream, Study};
use alloc::{boxed::Box, vec::Vec};
use ft_base::{Error, Pane, Res, Source, Window};

/// So many bytes are walked through for an exact answer, or for the end of a damaged place: 0.8 s at 5 MB/s.
const NEAR: u32 = 4 << 20;
const READ: usize = 32 << 10;
/// One of so many frames is remembered, more rarely in long files.
const GAP: u32 = 32;
const MARKS: usize = 32 << 10;
/// How close to the end an estimated number is checked
const SETTLE: u32 = 256 << 10;
/// Where `survey` looks
const PLACES: u32 = 8;
/// Junk before the first frame, beyond what tags explain
const JUNK: u64 = 1 << 20;

/// What a header says
#[derive(Clone, Copy, Debug)]
pub(crate) struct Head {
    /// Bytes of the whole frame
    pub len: u32,
    /// The bits that are the same in every frame of a song
    pub same: u32,
    pub rate: u32,
    pub channels: u8,
    /// Frames of sound it becomes (the word has two meanings here)
    pub frames: u32,
    /// 0: not said
    pub kbps: u32,
}
/// Bytes that `head` wants to see
const HEAD: usize = 8;
fn head(b: &[u8]) -> Option<Head> {
    // the two bits of the layer are 0 in ADTS, never in MP3
    mp3::head(b).or_else(|| adts::head(b))
}

/// Can a frame end at `at`? Another one follows, or a tag, or the end.
fn fits<S: Source>(w: &mut Window<S>, at: u64, end: u64, same: u32) -> Res<bool> {
    if at >= end {
        return Ok(at == end);
    }
    let b = w.peek(at, HEAD)?;
    Ok(head(b).is_some_and(|h| h.same == same)
        || [&b"TAG"[..], b"ID3", b"APETAGEX", b"LYRICSBE"].iter().any(|t| b.starts_with(t)))
}
/// Do `chain` frames follow the one at `at`? Fewer are enough before a tag or the end.
fn chained<S: Source>(w: &mut Window<S>, mut at: u64, h: &Head, end: u64, chain: u32) -> Res<bool> {
    let mut len = h.len;
    for _ in 0..chain {
        at += len as u64;
        if !fits(w, at, end, h.same)? {
            return Ok(false);
        }
        let Some(next) = head(w.peek(at, HEAD)?) else { break };
        len = next.len;
    }
    Ok(true)
}
/// The first frame that begins in `from..until`, with `chain` others behind it.
fn search<S: Source>(
    w: &mut Window<S>,
    from: u64,
    until: u64,
    end: u64,
    same: Option<u32>,
    chain: u32,
) -> Res<Option<(u64, Head)>> {
    let mut at = from;
    while at < until {
        let b = w.peek(at, 512 + HEAD)?;
        let near = b.len().min(512).min((until - at) as usize);
        if near == 0 {
            break;
        }
        let Some(i) = b[..near].iter().position(|&x| x == 0xFF) else {
            at += near as u64;
            continue;
        };
        let h = head(&b[i..]).filter(|h| same.is_none_or(|s| s == h.same));
        at += i as u64;
        if let Some(h) = h {
            if chained(w, at, &h, end, chain)? {
                return Ok(Some((at, h)));
            }
        }
        at += 1;
    }
    Ok(None)
}

/// What a look at the beginning and the end of a file tells
struct Found {
    first: u32,
    end: u32,
    head: Head,
    sign: Option<mp3::Sign>,
    /// Of a few frames at the beginning: bytes, how many, all of the same bit rate
    bytes: u32,
    count: u32,
    steady: bool,
    sbr: bool,
}
impl Found {
    /// Frames of sound in one frame
    fn each(&self) -> u32 {
        self.head.frames << self.sbr as u32
    }
    /// How many frames the file has. True: that is written in it, and the file is as long as it was then.
    fn total(&self) -> (u32, bool) {
        let size = self.end - self.first;
        let guess = part(size, self.count, self.bytes);
        let Some(s) = self.sign.as_ref().filter(|s| s.frames > 0) else { return (guess, false) };
        if s.bytes == 0 {
            let likely = s.frames / 4 <= guess && guess / 4 <= s.frames;
            return if likely { (s.frames, true) } else { (guess, false) };
        }
        // Some writers count the tag in front as well.
        if [size, self.end].iter().any(|n| n.abs_diff(s.bytes) <= 4096) {
            (s.frames, true)
        } else {
            (part(s.frames, size, s.bytes), false)
        }
    }
    /// Decoded frames of sound before the song, and in it
    fn song(&self) -> (u32, u64) {
        let (total, written) = self.total();
        let all = total as u64 * self.each() as u64;
        let trim = self.sign.as_ref().and_then(|s| s.trim);
        let Some((before, behind)) = trim.filter(|&(a, b)| all > (a + b) as u64) else { return (0, all) };
        // What the decoder holds back at the end never comes out. With an estimated end only that is sure.
        let behind = if written { behind.max(mp3::DECODER_DELAY) } else { mp3::DECODER_DELAY };
        (before + mp3::DECODER_DELAY, all.saturating_sub((before + behind) as u64))
    }
}
// Reuse the window that skipped ID3, including when the tag spans a large picture.
enum Input {
    Frames(Found),
    Flac,
    Other(u64),
}
fn find(src: &mut dyn Source, mut tags: Option<&mut id3::Tags>) -> Res<Input> {
    let mut w = Window::new(src, 16 << 10);
    // what FAT can hold
    let len = w.len().min(u32::MAX as u64);
    let from = id3::front(&mut w, 0, tags.as_deref_mut())?;
    let prefix = w.peek(from, 12)?;
    if let Some(Form::Flac) = sniff(prefix) {
        return Ok(Input::Flac);
    }
    if from > 0 && crate::second::known(prefix, "") {
        return Ok(Input::Other(from));
    }
    let mut place = search(&mut w, from, from + JUNK, len, None, 2)?;
    if place.is_none() && from > 10 {
        // The tag claims too much.
        place = search(&mut w, 10, 10 + JUNK, len, None, 2)?;
    }
    let Some((mut at, mut head)) = place else {
        let free = mp3::free(w.peek(from, 4)?);
        return Err(if free { Error::Unsupported("free format") } else { Error::Bad("no frames") });
    };
    let mut sign = mp3::sign(w.peek(at, head.len as usize)?);
    // where the sound ends if the file says so, which counts from this very frame
    let stop = sign.as_ref().filter(|s| s.frames > 0 && s.bytes > 0).map_or(u64::MAX, |s| at + s.bytes as u64);
    if let Some(s) = &mut sign {
        s.table.iter_mut().for_each(|t| t.1 = t.1.saturating_add(at as u32));
        at += head.len as u64;
        head = self::head(w.peek(at, HEAD)?).filter(|h| h.same == head.same).unwrap_or(head);
    }
    let first = at;
    let (mut count, mut sbr, mut steady) = (0, 0, true);
    while count < 32 && at - first < 8192 {
        let Some(h) = self::head(w.peek(at, HEAD)?).filter(|h| h.same == head.same) else { break };
        if crate::EXTENDED_AUDIO && h.kbps == 0 && count < 8 {
            let b = w.peek(at, h.len as usize)?;
            sbr += b.get(adts::start(b)..).and_then(adts::sbr).is_some() as u32;
        }
        steady &= h.kbps == head.kbps && h.kbps > 0;
        count += 1;
        at += h.len as u64;
    }
    let bytes = (at - first) as u32;
    let sbr = sbr > count.min(8) * 3 / 4;
    let mut end = match tags {
        Some(t) if t.complete() => len,
        t => id3::back(&mut w, t)?.min(len),
    };
    if stop > first && stop.saturating_add(4096) < end {
        // Zeros or unknown things behind the sound, unless another song was joined to this one
        let old = w.peek(stop, 3)? == b"TAG";
        let next = id3::front(&mut w, stop + if old { 128 } else { 0 }, None)?;
        if search(&mut w, next, next + JUNK / 16, end, Some(head.same), 2)?.is_none() {
            end = stop;
        }
    }
    Ok(Input::Frames(Found { first: first as u32, end: end.max(first) as u32, head, sign, bytes, count, steady, sbr }))
}

/// Frame `n` begins at `off`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mark {
    n: u32,
    off: u32,
}
/// The last mark whose number is not above `n`
fn near(marks: &[Mark], n: u32) -> Option<Mark> {
    marks[..marks.partition_point(|m| m.n <= n)].last().copied()
}
/// a * b / c, for sizes and numbers of frames
fn part(a: u32, b: u32, c: u32) -> u32 {
    (a as u64 * b as u64 / c.max(1) as u64).min(u32::MAX as u64) as u32
}

pub(crate) struct Frames {
    w: Window<Box<dyn Source>>,
    stream: Stream,
    same: u32,
    /// Frames of sound in one frame
    each: u32,
    begin: Mark,
    end: u32,
    /// Frames in the file: written down, counted, or else a guess
    count: u32,
    counted: bool,
    /// So many bytes hold about so many frames. Never changes, so that damaged places always count the same.
    mean: (u32, u32),
    /// So many bytes hold so many frames, everywhere: the size of every frame is known.
    even: Option<(u32, u32)>,
    /// Places by the file's own table, or by measuring here and there
    table: Vec<Mark>,
    /// Every `gap`th frame from the first one to `known`
    front: Vec<Mark>,
    known: Mark,
    gap: u32,
    /// The same from somewhere to the end
    back: Vec<Mark>,
    /// The same around the place of the last jump into the unknown. These numbers are estimates that agree with each other: a
    /// piece that is repeated, or ten seconds back, has to come out where it was heard.
    isle: Vec<Mark>,
    /// The frame behind them
    shore: Mark,
    /// The next frame
    here: Mark,
    /// The number of `here` is an estimate.
    rough: bool,
    /// Frames before this one only prepare the decoder.
    sound: u32,
    /// The memory for counting ahead, beside the one that the song is read through. `None`: there is nothing to count.
    pane: Option<Pane>,
}

/// SYLT timestamps can count MPEG frames. Use the same header as playback, even after junk or a long tag.
pub(crate) fn time_base(src: &mut dyn Source) -> Res<Head> {
    match find(src, None)? {
        Input::Frames(f) => Ok(f.head),
        _ => Err(Error::Bad("SYLT time base")),
    }
}

pub(crate) fn open(mut src: Box<dyn Source>, name: &str) -> Res<Box<dyn Demux>> {
    match find(&mut *src, None)? {
        Input::Frames(f) => Ok(Box::new(Frames::new(src, f)?)),
        Input::Flac => flac::open(src, name),
        Input::Other(at) => {
            let len = src.len() - at;
            crate::second::open(Box::new(crate::Part { src, at, len }), name)
        }
    }
}

pub(crate) fn probe(src: &mut dyn Source, name: &str) -> Res<Info> {
    probe_in(src, name, &mut None)
}
pub(crate) fn probe_in(src: &mut dyn Source, name: &str, nearby: &mut Option<ft_text::Charset>) -> Res<Info> {
    let mut tags = id3::Tags::default();
    let f = match find(src, Some(&mut tags))? {
        Input::Frames(f) => f,
        Input::Flac => return flac::probe(src, name),
        Input::Other(at) => {
            let len = src.len() - at;
            let mut i = crate::second::probe(&mut crate::Part { src, at, len }, name)?;
            if i.cover.len > 0 {
                i.cover.at += at;
            }
            if i.lyrics.len > 0 {
                i.lyrics.at += at;
            }
            if tags.gain == crate::Gain::default() {
                tags.gain = i.gain;
            }
            tags.finish_in(&mut i, nearby);
            return Ok(i);
        }
    };
    let rate = f.head.rate << f.sbr as u32;
    let ms = |frames: u64| (frames * 1000 / rate as u64).min(u32::MAX as u64) as u32;
    let mut len = ms(f.song().1);
    if let (Some(t), (_, false), false) = (tags.ms(), f.total(), f.steady) {
        // A few frames from the beginning say little about the rest: somebody else may know better.
        if t / 4 <= len && len / 4 <= t {
            len = t;
        }
    }
    let mean = part(f.end - f.first, 8, len);
    tags.gain.track = tags.gain.track.or(f.sign.as_ref().and_then(|s| s.gain));
    let mut info = Info {
        ms: len,
        codec: Some(if f.head.kbps > 0 { Codec::Mp3 } else { Codec::Aac }),
        rate,
        channels: f.head.channels,
        kbps: if f.steady && mean.abs_diff(f.head.kbps) < 3 { f.head.kbps } else { mean }.min(65535) as u16,
        ..Info::default()
    };
    tags.finish_in(&mut info, nearby);
    Ok(info)
}

impl Frames {
    fn new(src: Box<dyn Source>, mut f: Found) -> Res<Self> {
        let (count, written) = f.total();
        let (start, frames) = f.song();
        let adts = f.head.kbps == 0;
        let begin = Mark { n: 0, off: f.first };
        let mut s = Frames {
            w: Window::new(src, READ),
            stream: Stream {
                codec: if adts { Codec::Aac } else { Codec::Mp3 },
                rate: f.head.rate << f.sbr as u32,
                channels: f.head.channels,
                bits: 0,
                extra: Vec::new(),
                start,
                frames: written.then_some(frames),
                guess: frames,
                packet_frames: if adts { 2048 } else { f.head.frames },
                packet_bytes: if adts { 8191 } else { mp3::most(&f.head.same.to_be_bytes()) },
                pcm: None,
                whole: None,
            },
            same: f.head.same,
            each: f.each(),
            begin,
            end: f.end,
            count,
            counted: written,
            mean: (f.end - f.first, count),
            even: None,
            table: Vec::new(),
            front: alloc::vec![begin],
            known: begin,
            gap: GAP,
            back: Vec::new(),
            isle: Vec::new(),
            shore: begin,
            here: begin,
            rough: false,
            sound: 0,
            pane: None,
        };
        if f.steady {
            s.level(&f)?;
        }
        if s.even.is_none() {
            match f.sign.take() {
                Some(sign) if written && !sign.table.is_empty() => {
                    s.table = sign.table.iter().map(|&(n, off)| Mark { n, off }).collect();
                }
                _ if written => s.table.push(begin),
                _ => s.survey()?,
            }
            s.table.push(Mark { n: s.count, off: s.end });
        }
        s.recount();
        // In a smaller one every place is found by counting from one of its ends.
        s.pane = (s.even.is_none() && s.end - s.begin.off > 2 * NEAR).then(Pane::default);
        Ok(s)
    }
    /// The length, once the number of frames is known better than the file says.
    fn recount(&mut self) {
        if self.stream.frames.is_none() {
            self.stream.guess = (self.count as u64 * self.each as u64).saturating_sub(self.stream.start as u64);
        }
    }
    /// Are all frames of one size? Then the last ones lie exactly where a multiplication says.
    fn level(&mut self, f: &Found) -> Res<()> {
        let h = &f.head;
        let (first, end) = (self.begin.off, self.end);
        // by the bit rate, or without the padding that some encoders leave out
        for even in [(h.frames / 8 * h.kbps * 1000, h.rate), (h.len, 1)] {
            if part(f.count, even.0, even.1).abs_diff(f.bytes) > 4 {
                // Not even at the beginning: a frame at the right place at the end would be chance.
                continue;
            }
            self.even = Some(even);
            let all = part(end - first, even.1, even.0);
            let few = all.saturating_sub(8);
            // from the lowest place on, so that one read is enough
            self.w.peek(self.place(few).saturating_sub(4) as u64, 1)?;
            for n in (few..=all).rev() {
                let there = self.place(n);
                for off in [there, there + 1, there.saturating_sub(1), there + 4, there.saturating_sub(4)] {
                    if off >= end {
                        continue;
                    }
                    let Some(l) = head(self.w.peek(off as u64, HEAD)?) else { continue };
                    let to = off as u64 + l.len as u64;
                    if l.same == h.same && l.kbps == h.kbps && fits(&mut self.w, to, end as u64, h.same)? {
                        (self.count, self.counted) = (n + 1, true);
                        return Ok(());
                    }
                }
            }
        }
        self.even = None;
        Ok(())
    }
    /// No table: looks at a few places how large the frames are there.
    fn survey(&mut self) -> Res<()> {
        let (first, size, end) = (self.begin.off, self.end - self.begin.off, self.end as u64);
        // In a small file the pieces meet, and every frame is counted.
        let piece = (size / PLACES).min(16 << 10) as u64;
        let mut n = 0;
        for k in 0..PLACES {
            self.table.push(Mark { n, off: first + part(size, k, PLACES) });
            let from = first as u64 + part(size, k, PLACES) as u64;
            let until = end.min(from + 2 * READ as u64);
            let from = search(&mut self.w, from, until, end, Some(self.same), 1)?.map_or(end, |f| f.0);
            let (mut at, mut count) = (from, 0);
            while at - from < piece {
                let Some(h) = head(self.w.peek(at, HEAD)?).filter(|h| h.same == self.same) else { break };
                at += h.len as u64;
                count += 1;
            }
            let (bytes, count) = if count > 0 { ((at - from) as u32, count) } else { self.mean };
            // rounded to the nearest
            n += part(size / PLACES * 2, count, bytes).div_ceil(2);
        }
        self.count = n;
        self.mean.1 = n;
        Ok(())
    }

    /// Where frame `n` begins, or about where.
    fn place(&self, n: u32) -> u32 {
        if let Some((bytes, frames)) = self.even {
            return self.begin.off.saturating_add(part(n, bytes, frames)).min(self.end);
        }
        let i = self.table.partition_point(|m| m.n <= n);
        match (self.table.get(i.wrapping_sub(1)), self.table.get(i)) {
            (Some(a), Some(b)) => a.off + part(b.off.saturating_sub(a.off), n - a.n, b.n - a.n),
            (None, _) => self.begin.off,
            _ => self.end,
        }
        .clamp(self.begin.off, self.end)
    }

    /// The length of the frame at `at`, if there is a whole one.
    fn frame(&mut self, at: u32) -> Res<Option<u32>> {
        let (at, end) = (at as u64, self.end as u64);
        let Some(h) = head(self.w.peek(at, HEAD)?).filter(|h| h.same == self.same) else { return Ok(None) };
        let to = at + h.len as u64;
        if to > end {
            return Ok(None);
        }
        // together, so that the frame stays in the window
        self.w.peek(at, h.len as usize + HEAD)?;
        if !fits(&mut self.w, to, end, self.same)? {
            // The next one is damaged, or this one lies about its length: then another begins inside.
            if search(&mut self.w, at + 1, to, end, Some(self.same), 1)?.is_some() {
                return Ok(None);
            }
        }
        Ok(Some(h.len))
    }
    /// Finds the next good frame behind a damaged place, and its number. Nobody waits for one that is too far away: a file
    /// may be nothing but zeros from its middle on.
    fn again(&mut self, from: Mark, within: u32) -> Res<Option<(Mark, u32)>> {
        let (mut at, end) = (from.off as u64, self.end as u64);
        // Tags in the middle come from joining files. They are not lost sound.
        while at < end {
            match id3::len(self.w.peek(at, 32)?) {
                0 => break,
                n => at += n as u64,
            }
        }
        let until = end.min(at + within as u64);
        let Some((off, h)) = search(&mut self.w, at, until, end, Some(self.same), 1)? else { return Ok(None) };
        let half = |a: u64, b: u32, c: u32| ((a * b as u64 + c as u64 / 2) / c.max(1) as u64) as u32;
        let n = match self.even {
            Some((bytes, frames)) => half(off - self.begin.off as u64, frames, bytes).max(from.n),
            None => from.n.saturating_add(half(off - at, self.mean.1, self.mean.0)),
        };
        Ok(Some((Mark { n, off: off as u32 }, h.len)))
    }
    /// The next frame and its length. Goes on behind it.
    fn step(&mut self) -> Res<Option<(Mark, u32)>> {
        self.step_within(NEAR)
    }
    /// The same, if a damaged place is not longer than that.
    fn step_within(&mut self, within: u32) -> Res<Option<(Mark, u32)>> {
        let from = self.here;
        let found = match self.frame(from.off)? {
            Some(len) => Some((from, len)),
            None => self.again(from, within)?,
        };
        let new = from == self.known && self.even.is_none();
        let Some((m, len)) = found else {
            if new && !self.counted && self.end - from.off <= within {
                (self.count, self.counted) = (from.n, true);
                self.recount();
            }
            return Ok(None);
        };
        self.here = Mark { n: m.n + 1, off: m.off + len };
        if from == self.shore && !self.isle.is_empty() && self.isle.len() < MARKS {
            self.shore = self.here;
            if self.isle.last().is_some_and(|l| m.n - l.n >= GAP) {
                self.isle.push(m);
            }
        }
        if new {
            self.known = self.here;
            if self.front.last().is_none_or(|l| m.n - l.n >= self.gap) {
                if self.front.len() >= MARKS || self.front.try_reserve(1).is_err() {
                    // Half as many are enough.
                    self.gap *= 2;
                    let mut i = 0;
                    self.front.retain(|_| {
                        i += 1;
                        i % 2 == 1
                    });
                }
                self.front.push(m);
            }
        }
        Ok(Some((m, len)))
    }

    /// Counts on from where the counted front ends, through one window full. Returns the number of the frame at `spot`, once it
    /// comes by, and whether there is more.
    fn count_on(&mut self, spot: u32) -> Res<(Option<u32>, bool)> {
        self.here = self.known;
        let (from, mut number) = (self.known.off, None);
        while self.here.off - from < READ as u32 - (8 << 10) {
            // Whoever plays the song may search longer for the next frame. This is only a help.
            let Some((m, _)) = self.step_within(NEAR / 64)? else { return Ok((number, false)) };
            if number.is_none() && m.off >= spot {
                number = Some(m.n);
            }
        }
        Ok((number, true))
    }

    /// Goes to a frame whose number is not above `n`. When only the table could tell, the number is an estimate.
    fn locate(&mut self, n: u32) -> Res<()> {
        self.rough = false;
        let there = self.place(n);
        if self.even.is_some() {
            // Encoders round in different ways: the search finds the frame a few bytes earlier or later.
            self.here = Mark { n, off: there.saturating_sub(4).max(self.begin.off) };
            return Ok(());
        }
        if let Some(m) = if n < self.known.n { near(&self.front, n) } else { near(&self.back, n) } {
            self.here = m;
            return Ok(());
        }
        // The table may be a little wrong: then the second try begins earlier.
        for early in [0, NEAR / 8, NEAR / 4] {
            let there = there.saturating_sub(early);
            if there.saturating_sub(self.known.off) <= NEAR {
                self.here = self.known;
                return Ok(());
            }
            if self.counted && self.end - there <= NEAR && self.measure(there)? {
                if let Some(m) = near(&self.back, n) {
                    self.here = m;
                    return Ok(());
                }
            }
        }
        self.rough = true;
        if self.sail(n, there)? {
            return Ok(());
        }
        let (end, until) = (self.end as u64, self.end.min(there.saturating_add(NEAR)) as u64);
        let off = search(&mut self.w, there as u64, until, end, Some(self.same), 1)?.map_or(self.end, |f| f.0 as u32);
        self.here = Mark { n: n.min(self.count), off };
        (self.isle, self.shore) = (alloc::vec![self.here], self.here);
        Ok(())
    }
    /// The same from the last place that was estimated, if frame `n`, by the table at `there`, is near it.
    fn sail(&mut self, n: u32, there: u32) -> Res<bool> {
        let Some(&first) = self.isle.first() else { return Ok(false) };
        if n > self.shore.n {
            self.here = self.shore;
            return Ok(there.saturating_sub(self.place(self.shore.n)) <= NEAR / 4);
        }
        let away = self.place(first.n).saturating_sub(there);
        if n < first.n && away <= NEAR / 4 {
            // frames may be larger here than the table thinks
            let from = first.off.saturating_sub(away + away / 4 + READ as u32).max(self.begin.off);
            if let Some(mut marks) = self.number(from, first)? {
                marks.append(&mut self.isle);
                self.isle = marks;
            }
        }
        let m = near(&self.isle, n);
        self.here = m.unwrap_or(self.here);
        Ok(m.is_some())
    }
    /// Counts the frames between `there` and what is known of the end. That gives all of them their numbers.
    fn measure(&mut self, there: u32) -> Res<bool> {
        let stop = self.back.first().copied().unwrap_or(Mark { n: self.count, off: self.end });
        let Some(mut marks) = self.number(there, stop)? else { return Ok(false) };
        marks.append(&mut self.back);
        self.back = marks;
        Ok(true)
    }
    /// Counts the frames from `there` to `stop`, whose number tells theirs. `None`: there are more than it says.
    fn number(&mut self, there: u32, stop: Mark) -> Res<Option<Vec<Mark>>> {
        let mut marks: Vec<Mark> = Vec::new();
        self.here = Mark { n: 0, off: there };
        while self.here.off < stop.off {
            let Some((m, _)) = self.step()? else { break };
            if marks.last().is_none_or(|l| m.n - l.n >= GAP) {
                marks.push(m);
            }
        }
        let Some(before) = stop.n.checked_sub(self.here.n) else { return Ok(None) };
        marks.iter_mut().for_each(|m| m.n += before);
        Ok(Some(marks))
    }
    /// Close to the end an estimated number is put right, if it is too high: the last seconds would be taken for silence behind
    /// the song. One that is too low does no harm.
    fn settle(&mut self) -> Res<()> {
        let at = self.here;
        if !self.counted || self.end - at.off > SETTLE || at.n < self.sound {
            return Ok(());
        }
        self.rough = false;
        if self.back.first().is_none_or(|m| m.off > at.off) && !self.measure(at.off)? {
            self.here = at;
            return Ok(());
        }
        self.isle = Vec::new(); // its numbers were estimates
        self.here = self.back[..self.back.partition_point(|m| m.off <= at.off)].last().copied().unwrap_or(at);
        while self.here.off < at.off && self.step()?.is_some() {}
        if self.here.off != at.off || self.here.n >= at.n {
            self.here = at;
        }
        self.sound = self.here.n;
        Ok(())
    }

    /// What a frame needs of those before it. Layer 3: bytes of its data that lie there, and bytes that it holds itself.
    /// AAC with SBR: 1 if it brings the settings of SBR.
    fn needs(&mut self, m: Mark, len: u32) -> Res<(u32, u32)> {
        let b = self.w.peek(m.off as u64, len as usize)?;
        Ok(match self.stream.codec {
            Codec::Aac if crate::EXTENDED_AUDIO && self.each == 2048 => {
                ((b.get(adts::start(b)..).and_then(adts::sbr) == Some(true)) as u32, 0)
            }
            Codec::Aac => (0, 0),
            _ => mp3::reservoir(b).unwrap_or((0, 0)),
        })
    }
    /// Which of these frames the decoder has to begin with, so that the last one comes out right. `None`: with an earlier one.
    fn warm(&self, past: &[(Mark, (u32, u32))]) -> Option<usize> {
        let last = past.len() - 1;
        if self.each == 2048 {
            let settings = (0..last.saturating_sub(1)).rev().take(32).find(|&i| past[i].1 .0 == 1);
            return settings.or((last >= 32).then(|| last - 2));
        }
        // The sound of a frame overlaps with the one before; short frames reach back over two.
        let begin = last.checked_sub(if self.each < 1024 { 2 } else { 1 })?;
        let mut first = begin;
        for i in begin..=last {
            let (mut j, mut missing) = (i, past[i].1 .0);
            while missing > 0 {
                j = j.checked_sub(1)?;
                missing = missing.saturating_sub(past[j].1 .1);
            }
            first = first.min(j);
        }
        Some(first)
    }
}

impl Demux for Frames {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.rough {
            self.settle()?;
        }
        let Some((m, len)) = self.step()? else { return Ok(None) };
        let out = out.get_mut(..len as usize).ok_or(Error::TooBig)?;
        self.w.copy(m.off as u64, out)?;
        let at = m.n as u64 * self.each as u64;
        Ok(Some(Packet { len: len as usize, at, frames: self.each, warm_up: m.n < self.sound }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        let each = self.each as u64;
        let n = (to / each).min(u32::MAX as u64) as u32;
        let mut reach = 16;
        loop {
            let from = n.saturating_sub(reach);
            self.locate(from)?;
            let mut past = Vec::new();
            while past.last().is_none_or(|(m, _): &(Mark, _)| m.n < n) {
                let Some((m, len)) = self.step()? else {
                    // behind the last frame
                    return Ok((self.here.n as u64 * each).min(to));
                };
                if m.n >= from {
                    past.push((m, self.needs(m, len)?));
                }
            }
            let begin = self.warm(&past);
            // Behind a damaged place there is nothing to begin earlier with.
            if begin.is_some() || from == 0 || reach >= 1024 || past.len() < 2 {
                self.here = past[begin.unwrap_or(0)].0;
                self.sound = n;
                return Ok((self.here.n as u64 * each).min(to));
            }
            reach *= 4;
        }
    }
    fn study(&mut self) -> Res<Study> {
        let Some(mut pane) = self.pane.take() else { return Ok(Study::default()) };
        let (here, counted) = (self.here, self.counted);
        self.w.exchange(&mut pane);
        let found = self.count_on(if self.rough { here.off } else { u32::MAX });
        self.w.exchange(&mut pane);
        self.here = here;
        let (number, more) = found?;
        self.pane = more.then_some(pane);
        let mut moved = 0;
        if let Some(n) = number {
            (self.rough, self.isle) = (false, Vec::new());
            self.sound = n.saturating_add(self.sound.saturating_sub(here.n));
            self.here.n = n;
            moved = (n as i64 - here.n as i64) * self.each as i64;
        }
        let length = (self.counted && !counted).then_some(self.stream.guess);
        Ok(Study { more, moved, length })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::{adts, damaged, same_everywhere, seven, walk, Counted, Row};
    use crate::{at_place, open, probe};
    use ft_base::Rng;

    fn join(parts: &[&[u8]]) -> Counted {
        Counted::new(parts.concat())
    }
    fn even(head: [u8; 4], rate: u8, count: u32) -> Row {
        let mut row = Row::with(head);
        for i in 0..count {
            row.frame(rate, (i % 400) as u16);
        }
        row
    }
    /// The frames that went in came out, in order.
    fn complete(all: &[(Packet, Vec<u8>)], row: &Row, each: u32) {
        assert_eq!(all.len(), row.count as usize);
        for (i, (p, b)) in all.iter().enumerate() {
            let from = row.at[i] as usize;
            assert!(p.at == (i as u32 * each) as u64 && b[..] == row.data[from..from + b.len()], "{i}");
        }
    }

    #[test]
    fn every_layer_and_rate() {
        for version in [0u8, 2, 3] {
            for layer in 1..=3u8 {
                for speed in 0..3 {
                    let head = [0xFF, 0xE1 | version << 3 | (4 - layer) << 1, speed << 2, 0];
                    let row = even(head, 5, 300);
                    let each = [384, 1152, if version == 3 { 1152 } else { 576 }][layer as usize - 1];
                    complete(&same_everywhere(&join(&[&row.data]), 40), &row, each);
                }
            }
        }
    }
    #[test]
    fn variable_with_every_kind_of_tag_around() {
        let mut row = Row::varied(3000, 1);
        let sign = row.sign(b"Xing", Some((576, 1000)));
        let v1 = [&b"TAG"[..], &[b' '; 125]].concat();
        let ape = [&b"APETAGEX\xD0\x07\0\0\x20\0\0\0\0\0\0\0\0\0\0\0"[..], &[0; 8]].concat();
        let lyrics = b"LYRICSBEGININD0000200000021LYRICS200";
        let front = [&b"ID3\x04\0\0\0\0\x02\0"[..], &[0; 256]].concat();
        for file in [
            join(&[&sign, &row.data]),
            join(&[&front, &sign, &row.data, &v1]),
            join(&[&front, &front, &[0; 777], &sign, &row.data, &ape, &v1]),
            join(&[&ape, &ape, b"some junk \xFF\xFB\x90", &sign, &row.data, lyrics, &v1]),
            join(&[&row.data, &ape]),
            // the last frame is cut off
            join(&[&row.data, &row.data[..200], &v1]),
        ] {
            complete(&same_everywhere(&file, 60), &row, 1152);
            let m = file.open().unwrap();
            let s = m.stream();
            assert!(s.packet_bytes == 1045 && s.packet_frames == 1152 && s.rate == 44100 && s.channels == 2);
            if s.frames.is_some() {
                assert_eq!((s.start, s.frames), (576 + 529, Some(3000 * 1152 - 1576)));
            } else {
                assert_eq!(s.start, 0);
            }
        }
    }
    #[test]
    fn without_a_length_it_is_measured() {
        // even: exact at once
        let row = even([0xFF, 0xFB, 0, 0], 9, 5000);
        let m = join(&[&row.data]).open().unwrap();
        assert_eq!((m.stream().frames, m.stream().guess, m.stream().start), (None, 5000 * 1152, 0));
        // encoders that never fill up
        let mut row = Row::new();
        for _ in 0..5000 {
            row.rest = 0;
            row.frame(9, 0);
        }
        let file = join(&[&row.data]);
        assert_eq!(file.open().unwrap().stream().guess, 5000 * 1152);
        complete(&same_everywhere(&file, 30), &row, 1152);
        // changing: near, and exact once the end was seen
        let row = Row::varied(5000, 3);
        let mut m = join(&[&row.data]).open().unwrap();
        assert!((m.stream().guess as i64 - 5000 * 1152).abs() < 5000 * 1152 / 10, "{}", m.stream().guess);
        walk(&mut *m);
        assert_eq!(m.stream().guess, 5000 * 1152);
    }
    #[test]
    fn the_table_of_fraunhofer() {
        let row = Row::varied(3000, 4);
        let mut sign = [&row.data[..4], &[0; 32], b"VBRI\0\x01\0\0\0\x4B"].concat();
        sign[2] = 14 << 4; // the longest frame, 1,044 bytes
        sign.extend(((1044 + row.data.len()) as u32).to_be_bytes());
        // 300 entries of 10 frames, bytes in units of 2
        sign.extend([0, 0, 0x0B, 0xB8, 1, 0x2C, 0, 2, 0, 2, 0, 10]);
        let place = |n: usize| row.at.get(n).map_or(row.data.len() as u32, |&at| at) + 1044;
        for i in 0..300 {
            let from = if i == 0 { 0 } else { place(i * 10) };
            sign.extend((((place(i * 10 + 10) - from) / 2) as u16).to_be_bytes());
        }
        sign.resize(1044, 0);
        let table = mp3::sign(&sign).unwrap().table;
        assert_eq!((table.len(), table[1].0), (100, 30));
        assert!(table[1..].iter().all(|&(n, off)| off.abs_diff(place(n as usize)) <= n / 10));
        let file = join(&[&sign, &row.data]);
        complete(&same_everywhere(&file, 50), &row, 1152);
        let s = file.open().unwrap().stream().clone();
        assert_eq!((s.start, s.frames), (0, Some(3000 * 1152)));
        assert_eq!(probe(&mut file.clone(), "").unwrap().ms, (3000 * 1152 * 10 / 441) as u32);
    }
    #[test]
    fn what_else_the_writer_knows() {
        // LAME measured the loudness: -6.4 dB, automatically, for the song
        let mut row = Row::varied(600, 6);
        let mut sign = row.sign(b"Info", Some((576, 100)));
        sign[4 + 32 + 120 + 15..][..2].copy_from_slice(&(1 << 13 | 3 << 10 | 1 << 9 | 64u16).to_be_bytes());
        let file = join(&[&sign, &row.data]);
        assert_eq!(probe(&mut file.clone(), "").unwrap().gain.track, Some(-640));
        // padding that is less than what the decoder holds back
        assert_eq!(file.open().unwrap().stream().frames, Some(600 * 1152 - 576 - 529));
        // TLEN helps where the frames only allow a guess, unless it is nonsense
        let guess = probe(&mut join(&[&row.data]), "").unwrap().ms;
        for (written, want) in [("15000", 15000), ("3", guess)] {
            let text = [b"TLEN\0\0\0", &[written.len() as u8 + 1, 0, 0, 0][..], written.as_bytes()].concat();
            let mut file = join(&[b"ID3\x03\0\0", &seven(text.len()), &text, &row.data]);
            assert_eq!(probe(&mut file, "").unwrap().ms, want);
        }
    }
    #[test]
    fn lost_frames_are_counted() {
        for variable in [false, true] {
            let row = if variable { Row::varied(1000, 9) } else { even([0xFF, 0xFB, 0, 0], 9, 1000) };
            let mut data = row.data.clone();
            // one header gone, a hole of about three frames, some bytes missing, a tag from joining two files
            data[row.at[100] as usize] = 0;
            data[row.at[300] as usize..row.at[303] as usize].fill(0x55);
            let file = join(&[&data]);
            let all = same_everywhere(&file, 200);
            assert_eq!(all.len(), 996);
            assert_eq!(all[99].0.at, 99 * 1152);
            let at = [100, 298, 299, 995].map(|i| all[i].0.at / 1152);
            // of changing size: how many are gone is only an estimate
            assert!(if variable { at[3].abs_diff(999) < 4 } else { at == [101, 299, 303, 999] }, "{at:?}");
        }
        let a = Row::varied(500, 2);
        let tag = [&b"TAG"[..], &[0; 125], b"ID3\x03\0\0\0\0\0\x20", &[0; 32]].concat();
        let file = join(&[&a.data, &tag, &a.data]);
        let all = same_everywhere(&file, 100);
        assert_eq!((all.len(), all[999].0.at), (1000, 999 * 1152));
    }
    #[test]
    fn a_wrong_bit_rate_in_one_header() {
        let mut row = even([0xFF, 0xFB, 0, 0], 9, 400);
        let at = row.at[200] as usize + 2;
        row.data[at] = row.data[at] & 15 | 14 << 4;
        let all = same_everywhere(&join(&[&row.data]), 100);
        assert_eq!((all.len(), all[199].0.at, all[200].0.at), (399, 199 * 1152, 201 * 1152));
    }
    #[test]
    fn a_file_shorter_or_longer_than_it_says() {
        let mut row = Row::varied(2000, 5);
        let sign = row.sign(b"Xing", Some((576, 600)));
        let half = &row.data[..row.at[1000] as usize];
        let file = join(&[&sign, half]);
        let s = file.open().unwrap().stream().clone();
        assert_eq!((s.start, s.frames), (1105, None));
        assert!((s.guess as i64 - 1000 * 1152).abs() < 1000 * 80, "{}", s.guess);
        assert_eq!(same_everywhere(&file, 50).len(), 1000);
        let file = join(&[&sign, &row.data, &row.data]);
        assert_eq!(file.open().unwrap().stream().frames, None);
        assert_eq!(walk(&mut *file.open().unwrap()).len(), 4000);
    }
    #[test]
    fn junk_behind_the_sound() {
        let mut row = Row::new();
        for _ in 0..400 {
            row.frame(9, 0);
        }
        let song = [row.sign(b"Info", Some((576, 1000))), row.data.clone()].concat();
        let frames = Some(400 * 1152 - 1576);
        // Zeros, or what no reader knows
        for junk in [alloc::vec![0; 50_000], alloc::vec![0x37; 9000]] {
            let f = Counted::new([&song[..], &junk].concat());
            let s = f.open().unwrap().stream().clone();
            assert_eq!((s.start, s.frames), (1105, frames));
            assert_eq!(same_everywhere(&f, 50).len(), 400);
        }
        // Another song joined to it is played, also when its cover lies between.
        let tag = [&b"TAG"[..], &[0; 125], b"ID3\x03\0\0", &seven(90_000), &[0; 90_000]].concat();
        for between in [&[][..], &tag] {
            let f = Counted::new([&song[..], between, &song].concat());
            assert_eq!(same_everywhere(&f, 50).len(), 801);
        }
    }
    #[test]
    fn far_jumps_in_a_long_file() {
        // 15 MB, quiet at the beginning and loud at the end, so that proportion alone would be far off
        let (mut row, mut r) = (Row::new(), Rng::new(4));
        const N: u32 = 40_000;
        for i in 0..N {
            row.frame(3 + (i * 8 / N) as u8 + r.below(4) as u8, r.below(400) as u16);
        }
        let sign = row.sign(b"Xing", Some((576, 1200)));
        let file = join(&[&sign, &row.data]);

        let mut buf = [0; 1500];
        for share in [1, 5, 12, 88, 95, 99] {
            let mut m = file.open().unwrap();
            file.cost();
            let to = N as u64 * 1152 * share / 100;
            let at = m.seek(to).unwrap();
            let (_, bytes) = file.cost();
            assert!(bytes < 5 << 20, "{bytes}");
            m.next(&mut buf).unwrap();
            assert_eq!(Row::number(&buf), at / 1152, "{share}");
        }
        // from the middle, where only the table helps, to the end: not a single frame too few
        for share in [55, 60, 70] {
            let mut m = file.open().unwrap();
            file.cost();
            let to = N as u64 * 1152 * share / 100;
            let at = m.seek(to).unwrap();
            let (reads, bytes) = file.cost();
            assert!(bytes < 1 << 20 && at <= to && to - at < 200 * 1152, "{share}: {reads} {bytes} {at} {to}");
            m.next(&mut buf).unwrap();
            assert!(Row::number(&buf).abs_diff(at / 1152) < 400, "{share}");
            let all = walk(&mut *m);
            let last = all.last().unwrap();
            assert!(Row::number(&last.1) == N as u64 - 1 && last.0.at < N as u64 * 1152, "{:?}", last.0);
            assert!(!last.0.warm_up);
        }
        // From a place that was only estimated on, the numbers stay the same: a piece that is repeated, ten seconds back and on.
        let mut m = file.open().unwrap();
        let far = m.seek(N as u64 * 1152 * 60 / 100).unwrap() / 1152;
        let mut heard = Vec::new();
        for i in 0..3000 {
            let p = m.next(&mut buf).unwrap().unwrap();
            assert_eq!(p.at / 1152, far + i);
            heard.push(Row::number(&buf));
        }
        for n in [1000u64, 40, 2990, 3500, 0, 2000] {
            file.cost();
            let at = m.seek((far + n) * 1152).unwrap() / 1152;
            assert!(file.cost().1 < 1 << 20);
            m.next(&mut buf).unwrap();
            let wanted = heard[0] + at - far;
            assert!(at <= far + n && at + 12 > far + n && Row::number(&buf) == wanted, "{n}: {at} {far}");
        }
        for n in [400, 1500, 900] {
            m.seek((far - n) * 1152).unwrap();
            let p = m.next(&mut buf).unwrap().unwrap();
            assert_eq!(heard[0] - Row::number(&buf), far - p.at / 1152, "{n} before it");
        }
        // While that place is heard the front is counted up to there: the numbers become right, the frames stay as they are.
        for sign in [&sign[..], &[]] {
            let file = join(&[sign, &row.data]);
            let mut m = file.open().unwrap();
            m.seek(N as u64 * 1152 * 60 / 100).unwrap();
            m.next(&mut buf).unwrap();
            let (mut next, mut moved, mut length, mut turns) = (Row::number(&buf) + 1, 0, None, 0);
            loop {
                file.cost();
                let s = m.study().unwrap();
                assert!(file.cost().0 <= 1);
                (moved, length, turns) = (moved + s.moved, length.or(s.length), turns + 1);
                if turns % 50 == 0 {
                    let p = m.next(&mut buf).unwrap().unwrap();
                    assert!(Row::number(&buf) == next && (moved == 0 || p.at == next * 1152), "{turns}: {moved}");
                    next += 1;
                }
                if !s.more {
                    break;
                }
            }
            assert!(moved != 0 && turns < 700, "{turns}");
            assert_eq!(length, sign.is_empty().then_some(N as u64 * 1152));
            for share in [90, 3, 50] {
                file.cost();
                let at = m.seek(N as u64 * 1152 * share / 100).unwrap();
                assert!(file.cost().1 < 1 << 20);
                m.next(&mut buf).unwrap();
                assert_eq!(Row::number(&buf), at / 1152);
            }
        }
        // back in known ground: exact again
        let mut m = file.open().unwrap();
        m.seek(N as u64 * 576).unwrap();
        let at = m.seek(5000 * 1152 + 7).unwrap();
        m.next(&mut buf).unwrap();
        assert_eq!(Row::number(&buf), at / 1152);
    }
    #[test]
    fn aac_frames() {
        let mut r = Rng::new(3);
        let frames: Vec<Vec<u8>> = (0..2000).map(|i| adts(100 + r.below(500) as usize, i)).collect();
        let file = join(&[b"ID3\x04\0\0\0\0\0\x05hello", &frames.concat(), &frames[7][..50]]);
        let all = same_everywhere(&file, 60);
        assert!(all.iter().zip(&frames).all(|(a, f)| a.1 == *f) && all.len() == 2000);
        let s = file.open().unwrap().stream().clone();
        assert_eq!((s.codec, s.rate, s.channels, s.packet_frames), (Codec::Aac, 44100, 2, 2048));
        assert!((s.guess as i64 - 2000 * 1024).abs() < 100 * 1024 && s.extra.is_empty());
        let i = probe(&mut file.clone(), "x.aac").unwrap();
        assert!((i.ms as i64 - 46440).abs() < 4000 && i.codec == Some(Codec::Aac), "{i:?}");
    }
    #[test]
    fn a_probe_steps_over_the_cover() {
        let mut row = Row::varied(4000, 8);
        let sign = row.sign(b"Xing", Some((576, 600)));
        let text = b"TIT2\0\0\0\x06\0\0\0Title";
        let mut cover = b"APIC\0\x03\x0D\x4E\0\0\0image/jpeg\0\x03\0\xFF\xD8\xFF".to_vec();
        cover.resize(10 + 0x30D4E, 1);
        let late = b"TPE1\0\0\0\x05\0\0\0Name";
        let head = [&b"ID3\x03\0\0"[..], &seven(text.len() + cover.len() + late.len() + 1000)].concat();
        let file = join(&[&head, text, &cover, late, &[0; 1000], &sign, &row.data, b"TAG", &[0; 125]]);
        let i = probe(&mut file.clone(), "").unwrap();
        let (reads, bytes) = file.cost();
        assert!(reads <= 3 && bytes <= 48 << 10, "{reads} {bytes}");
        assert_eq!(
            (&i.title[..], &i.artist[..], i.ms),
            ("Title", "Name", ((4000 * 1152 - 1176) * 1000u64 / 44100) as u32)
        );
        assert_eq!((i.codec, i.rate, i.channels, i.bits), (Some(Codec::Mp3), 44100, 2, 0));
        assert_eq!(i.kbps as usize, row.data.len() * 8 / i.ms as usize);
        let mut c = at_place(Box::new(file.clone()), i.cover).unwrap();
        let mut b = [0; 4];
        assert_eq!((c.len(), c.read_at(0, &mut b), b), (0x30D4E - 14, Ok(4), [0xFF, 0xD8, 0xFF, 1]));
        // even, without any number: also three
        let row = even([0xFF, 0xFB, 0, 0], 9, 2000);
        let file = join(&[&row.data]);
        let i = probe(&mut file.clone(), "").unwrap();
        assert!(file.cost().0 <= 3 && i.kbps == 128 && i.ms.abs_diff(2000 * 1152 * 10 / 441) < 30, "{i:?}");
    }
    #[test]
    fn what_cannot_be_played_says_why() {
        let err = |b: &[u8]| open(Box::new(Counted::new(b.to_vec())), "x.mp3").err();
        assert_eq!(err(b""), Some(Error::Bad("no frames")));
        assert_eq!(err(b"<html>not a song</html>"), Some(Error::Bad("no frames")));
        assert_eq!(err(&[0xFF, 0xFB, 0x02, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9]), Some(Error::Unsupported("free format")));
        assert!(!crate::playable("exe") && crate::playable("mp3"));
        // a single frame is a song
        let row = even([0xFF, 0xFB, 0, 0], 9, 1);
        assert_eq!(walk(&mut *join(&[&row.data]).open().unwrap()).len(), 1);
    }
    #[test]
    fn a_card_that_fails_loses_nothing() {
        struct Shaky(Counted, Rng);
        impl Source for Shaky {
            fn len(&self) -> u64 {
                self.0.len()
            }
            fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
                if self.1.below(3) == 0 {
                    return Err(Error::Io(1));
                }
                self.0.read_at(at, buf)
            }
        }
        let row = Row::varied(3000, 7);
        let mut r = Rng::new(1);
        let mut m = loop {
            match open(Box::new(Shaky(join(&[&row.data]), Rng::new(r.next()))), "") {
                Ok(m) => break m,
                Err(e) => assert_eq!(e, Error::Io(1)),
            }
        };
        let (mut buf, mut n) = ([0; 1500], 0);
        while n < 3000 {
            match m.next(&mut buf) {
                Ok(p) => {
                    assert_eq!(p.unwrap().at, n * 1152);
                    n += 1;
                }
                Err(e) => assert_eq!(e, Error::Io(1)),
            }
        }
    }

    #[test]
    fn damaged_files() {
        let mut row = Row::varied(60, 1);
        let sign = row.sign(b"Xing", Some((576, 1000)));
        let tag = b"ID3\x03\0\0\0\0\0\x30TIT2\0\0\0\x06\0\0\0TitleAPIC\0\0\0\x12\0\0\0image/png\0\x03\0\x89PNG";
        let low = even([0xFF, 0xF3, 0, 0xC0], 4, 100);
        let aac: Vec<u8> = (0..60).flat_map(|i| adts(30 + i as usize * 7 % 50, i)).collect();
        let files = [
            [&tag[..], &[0; 10], &sign, &row.data].concat(),
            [&row.data[..], b"TAG", &[b'x'; 125]].concat(),
            low.data,
            aac,
        ];
        damaged(&files, "", 11, 20_000);
    }
}
