// SPDX-License-Identifier: MIT
//! MP4, M4A, M4B and QuickTime files: boxes in boxes. The index ("moov") tells where every packet ("sample") of the sound
//! lies; its tables stay in the file and are read a piece at a time, since a long audio book has more than a million packets.
//! In fragmented files every few seconds of sound bring a small index of their own ("moof").
use crate::flac::{self, approach, READ};
use crate::ogg::opus_frames;
use crate::quick::Old;
use crate::vorbis_comment::{Tags, TEXT};
use crate::{field, second, Codec, Demux, Info, Packet, Place, Stream, Wrapping};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{Error, Rd, Res, Source, Window};
use ft_text::{charset, Charset};

#[path = "mhas/iso.rs"]
mod mpegh;

/// FFmpeg's decoder puts out the high band later than the low one, and encoders do not count that delay (iTunes, fdkaac).
pub(crate) const SBR_DELAY: u32 = 962;
pub(crate) fn core_start(start: u64) -> u64 {
    let delay = SBR_DELAY as u64 / 2;
    if start >= delay && (start - delay).is_multiple_of(64) {
        start - delay
    } else {
        start
    }
}

#[derive(Clone, Copy)]
struct Atom {
    kind: [u8; 4],
    /// The contents
    at: u64,
    end: u64,
}
/// The box that begins at `at`, inside something that ends at `end`.
fn atom<S: Source>(w: &mut Window<S>, at: u64, end: u64) -> Res<Option<Atom>> {
    if at.saturating_add(8) > end {
        return Ok(None);
    }
    let b = w.get(at, 8)?;
    let kind = [b[4], b[5], b[6], b[7]];
    let (head, len) = match u32::from_be_bytes([b[0], b[1], b[2], b[3]]) {
        0 => (8, end - at),
        1 => (16, number(w, at + 8, 8)?),
        n => (8, n as u64),
    };
    if len < head || at + head > end {
        return Ok(None);
    }
    Ok(Some(Atom { kind, at: at + head, end: at.saturating_add(len).min(end) }))
}

/// The number in the `n` bytes at `at`
fn number<S: Source>(w: &mut Window<S>, at: u64, n: usize) -> Res<u64> {
    Ok(w.get(at, n)?.iter().fold(0, |v, &b| v << 8 | b as u64))
}

/// Numbers in a row in the file, of which only a piece is in memory.
#[derive(Default)]
struct Table {
    at: u64,
    rows: u32,
    /// Bytes of a row
    wide: u32,
    kept: Vec<u8>,
    from: u32,
}
impl Table {
    /// The table behind the number of its rows at `at`.
    fn new<S: Source>(w: &mut Window<S>, at: u64, wide: u32) -> Res<Self> {
        Ok(Table { at: at + 4, rows: number(w, at, 4)? as u32, wide, ..Default::default() })
    }
    fn row(&mut self, src: &mut dyn Source, i: u32) -> Res<Rd<'_>> {
        if i >= self.rows {
            return Err(Error::Short);
        }
        let have = self.kept.len() as u32 / self.wide;
        if i < self.from || i - self.from >= have {
            // A little for a jump, more for a walk
            let walk = have > 0 && i == self.from + have;
            let some = if walk { READ as u32 } else { 4096 } / self.wide;
            self.from = if walk { i } else { i / some * some };
            let n = some.min(self.rows - self.from) * self.wide;
            self.kept.clear();
            self.kept.resize(n as usize, 0);
            let at = self.at + self.from as u64 * self.wide as u64;
            if let Err(e) = src.read_full(at, &mut self.kept) {
                self.kept.clear();
                return Err(e);
            }
        }
        let at = ((i - self.from) * self.wide) as usize;
        Ok(Rd::new(&self.kept[at..at + self.wide as usize]))
    }
}
/// Number `k` in a row of a table that is read only once
fn cell<S: Source>(w: &mut Window<S>, t: &Table, row: u32, k: u32, n: u32) -> Res<u64> {
    if row >= t.rows {
        return Err(Error::Short);
    }
    number(w, t.at + row as u64 * t.wide as u64 + (k * n) as u64, n as usize)
}

/// So many times the same: `n` steps, each of them `step.0` packets and `step.1` of something else long.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Run {
    /// The sums of everything before
    from: [u64; 2],
    step: [u64; 2],
    n: u64,
}
/// A table of runs: `stts` (packets and time) or `stsc` (packets and chunks). Places are sums over everything before, so on
/// the way some of the sums are written down.
#[derive(Default)]
struct Runs {
    table: Table,
    /// For `stsc`: how many chunks there are
    chunks: Option<u32>,
    row: u32,
    run: Run,
    marks: Vec<[u64; 2]>,
}
impl Runs {
    fn read(&mut self, src: &mut dyn Source, row: u32, from: [u64; 2]) -> Res<()> {
        let mut r = self.table.row(src, row)?;
        let (a, b) = (r.u32be()? as u64, r.u32be()? as u64);
        let (step, n) = match self.chunks {
            None => ([1, b], a),
            Some(all) => {
                let more = row + 1 < self.table.rows;
                let next = if more { self.table.row(src, row + 1)?.u32be()? as u64 } else { all as u64 + 1 };
                ([b, 1], next.checked_sub(a).ok_or(Error::Bad("chunks out of order"))?)
            }
        };
        (self.row, self.run) = (row, Run { from, step, n });
        Ok(())
    }
    /// The run in which the sum `by` reaches beyond `to`. `None` behind the end.
    fn find(&mut self, src: &mut dyn Source, by: usize, to: u64) -> Res<Option<Run>> {
        // At most about a thousand marks
        let every = self.table.rows / 1024 + 16;
        if self.marks.is_empty() {
            if self.table.rows == 0 {
                return Ok(None);
            }
            // The mark says that the first run was read, so it comes after that: the card may say no.
            self.read(src, 0, [0, 0])?;
            self.marks.push([0, 0]);
        }
        let i = self.marks.partition_point(|m| m[by] <= to).max(1) - 1;
        if to < self.run.from[by] || i as u32 * every > self.row {
            self.read(src, i as u32 * every, self.marks[i])?;
        }
        loop {
            let r = self.run;
            let end = [0, 1].map(|i| r.step[i].checked_mul(r.n).and_then(|n| n.checked_add(r.from[i])));
            let [Some(a), Some(b)] = end else { return Err(Error::Bad("table of times")) };
            if [a, b][by] > to {
                return Ok(Some(r));
            }
            let row = self.row + 1;
            if row >= self.table.rows {
                return Ok(None);
            }
            self.read(src, row, [a, b])?;
            if row == self.marks.len() as u32 * every {
                self.marks.push([a, b]);
            }
        }
    }
}

/// What the index says about one track.
#[derive(Default)]
struct Track {
    id: u32,
    sound: bool,
    picture: bool,
    /// Units of time in a second, and the length in them
    scale: u32,
    time: u64,
    /// From the edit list: the length in the time of the whole film, 0 when unclear, and the beginning in our own time
    edit: Option<(u64, u64)>,
    /// What is inside, or why it cannot be played
    stream: Option<Res<Stream>>,
    /// Frames in every packet. 0: the table of times has to tell
    every: u32,
    /// HE-AAC: the high band is coded separately and doubles the rate
    sbr: bool,
    /// Average bits per second, 0 when nobody says
    speed: u32,
    times: Runs,
    chunks: Runs,
    places: Table,
    packets: u32,
    /// All packets have the size `fixed`. If that is 0, a table with so many bits for each
    fixed: u32,
    sizes: Table,
    size_bits: u32,
    /// Packets that the decoder needs before the one to be heard, when the file says so
    roll: u32,
    /// The track whose texts are the chapters of this one, 0 if there is none
    chapters: u32,
    /// The index counts frames, not packets.
    old: Option<Old>,
    mh: mpegh::State,
}
impl Track {
    /// Reads one box of the track.
    fn part<S: Source>(&mut self, w: &mut Window<S>, a: Atom) -> Res<()> {
        let long = matches!(&a.kind, b"tkhd" | b"mdhd" | b"elst") && number(w, a.at, 1)? == 1;
        match &a.kind {
            b"tkhd" => self.id = number(w, a.at + if long { 20 } else { 12 }, 4)? as u32,
            b"mdhd" => (self.scale, self.time) = clock(w, a.at)?,
            b"hdlr" => {
                let kind = w.get(a.at + 8, 4)?;
                self.sound |= kind == b"soun";
                self.picture |= kind == b"vide";
            }
            b"elst" => {
                let n = if long { 8 } else { 4 };
                for i in 0..number(w, a.at + 4, 4)?.min(64) {
                    let at = a.at + 8 + i * (2 * n + 4);
                    let (len, from) = (number(w, at, n as usize)?, number(w, at + n, n as usize)?);
                    // -1: nothing for a while, to keep in step with a picture
                    if from >> (n * 8 - 1) != 0 {
                        continue;
                    }
                    // Several pieces: only the beginning is taken seriously.
                    self.edit = Some(self.edit.map_or((len, from), |(_, first)| (0, first)));
                }
            }
            b"stsd" => {
                let mut at = a.at + 8;
                while let Some(e) = atom(w, at, a.end)?.filter(|_| !matches!(self.stream, Some(Ok(_)))) {
                    if crate::ALL_CODECS
                        && matches!(&e.kind, b"mha1" | b"mhm1")
                        && (at != a.at + 8 || e.end != a.end || number(w, a.at + 4, 4)? != 1)
                    {
                        self.stream = Some(Err(Error::Unsupported("multiple MPEG-H sample descriptions")));
                        break;
                    }
                    self.stream = Some(self.entry(w, e).and_then(|s| {
                        s.codec.require()?;
                        Ok(s)
                    }));
                    at = e.end;
                }
            }
            b"tref" => {
                let mut at = a.at;
                while let Some(b) = atom(w, at, a.end)? {
                    if &b.kind == b"chap" {
                        self.chapters = number(w, b.at, 4)? as u32;
                    }
                    at = b.end;
                }
            }
            b"stts" => self.times.table = Table::new(w, a.at + 4, 8)?,
            b"stsc" => self.chunks.table = Table::new(w, a.at + 4, 12)?,
            b"stco" => self.places = Table::new(w, a.at + 4, 4)?,
            b"co64" => self.places = Table::new(w, a.at + 4, 8)?,
            b"stsz" | b"stz2" => {
                let first = number(w, a.at + 4, 4)? as u32;
                (self.fixed, self.size_bits) = if &a.kind == b"stsz" { (first, 32) } else { (0, first & 0xFF) };
                self.sizes = Table::new(w, a.at + 8, (self.size_bits / 8).max(1))?;
                // Not more than the file can hold
                let most = if self.fixed > 0 {
                    w.len() / self.fixed as u64
                } else {
                    w.len() * 8 / self.size_bits.max(1) as u64
                };
                self.packets = self.sizes.rows.min(most.min(u32::MAX as u64) as u32);
                if self.size_bits == 4 {
                    self.sizes.rows = self.sizes.rows.div_ceil(2);
                }
            }
            b"sgpd" if w.get(a.at + 4, 4)? == b"roll" && number(w, a.at, 1)? == 1 => {
                // Version 1: the length of an entry comes first, or before each when that is 0.
                let at = a.at + if number(w, a.at + 8, 4)? == 0 { 20 } else { 16 };
                let back = if at + 2 <= a.end { number(w, at, 2)? as u16 as i16 } else { 0 };
                self.roll = back.saturating_neg().clamp(0, 64) as u32;
            }
            _ => {}
        }
        if crate::ALL_CODECS {
            self.mpeg_bound(a);
        }
        Ok(())
    }

    /// Reads the packets of a track with texts: each is the name of a chapter.
    fn names<S: Source>(&self, w: &mut Window<S>, tags: &mut Tags) -> Res<()> {
        let (mut time, mut same, mut step, mut run) = (0, 0, 0, 0);
        let (mut at, mut left, mut per, mut chunk, mut row) = (0, 0, 0, 0, 0);
        for i in 0..self.packets {
            if same == 0 {
                (same, step) = (cell(w, &self.times.table, run, 0, 4)?, cell(w, &self.times.table, run, 1, 4)?);
                run += 1;
            }
            if left == 0 {
                let chunks = &self.chunks.table;
                if row < chunks.rows && cell(w, chunks, row, 0, 4)? == chunk as u64 + 1 {
                    per = cell(w, chunks, row, 1, 4)?;
                    row += 1;
                }
                at = cell(w, &self.places, chunk, 0, self.places.wide)?;
                (left, chunk) = (per, chunk + 1);
            }
            if same == 0 || left == 0 {
                break;
            }
            let size = if self.fixed > 0 { self.fixed as u64 } else { cell(w, &self.sizes, i, 0, self.sizes.wide)? };
            let len = number(w, at, 2)?.min(size.saturating_sub(2)).min(TEXT as u64);
            let name = match w.get(at + 2, len as usize)? {
                [0xFE, 0xFF, b @ ..] => charset::decode(b, Charset::Utf16Be),
                [0xFF, 0xFE, b @ ..] => charset::decode(b, Charset::Utf16Le),
                b => String::from_utf8_lossy(b).into_owned(),
            };
            if !tags.chapters.add(time, self.scale as u64, &name) {
                break;
            }
            (time, same) = (time.saturating_add(step), same - 1);
            (at, left) = (at.saturating_add(size), left - 1);
        }
        Ok(())
    }

    /// Frames in every packet of DTS, from the first one: the times are rounded when the file was made from another.
    fn dts(&mut self, src: &mut dyn Source) -> Option<u32> {
        let mut row = self.places.row(src, 0).ok()?;
        let place = if row.data.len() == 8 { row.u64be().ok()? } else { row.u32be().ok()? as u64 };
        let b = second::read::<6>(src, place).ok().filter(|b| b.starts_with(&[0x7F, 0xFE, 0x80, 1]))?;
        Some(((b[4] as u32 & 1) << 6 | b[5] as u32 >> 2) * 32 + 32)
    }

    // The sample entry may name a DTS-HD stream whose extension is lossy.
    // Only select XLL if a validated access unit fills a whole MP4 sample.
    fn lossless(&mut self, src: &mut dyn Source, new: bool) -> Res<Option<crate::xll::Frame>> {
        if !crate::ALL_CODECS || self.packets == 0 {
            return Ok(None);
        }
        let mut row = self.places.row(src, 0)?;
        let pos = if row.data.len() == 8 { row.u64be()? } else { u64::from(row.u32be()?) };
        let size = self.size(src, 0)?;
        let end = pos.checked_add(u64::from(size)).filter(|&n| n <= src.len()).ok_or(Error::Short)?;
        let core = self.every != 0;
        // A legacy core sample can be packetized by the container. Do not
        // require a complete standalone DTS header unless this sample could
        // also carry EXSS (at least a 96-byte core and a 12-byte header).
        if core && size <= 96 + 12 {
            return Ok(None);
        }
        let first = match crate::xll::inspect(src, pos, end) {
            Ok(Some(x)) => x,
            Ok(None) => return Ok(None),
            Err(Error::Unsupported(_) | Error::Bad("DTS-HD checksum")) if core => return Ok(None),
            Err(e) => return Err(e),
        };
        if first.len != size {
            return if core { Ok(None) } else { Err(Error::Unsupported("packed XLL samples")) };
        }
        if first.core_len != 0 && crate::work::xll_cost(first.rate, first.channels) > if new { 245 } else { 85 } {
            return Ok(None);
        }
        Ok(Some(first))
    }
    /// Sound that needs no description: each packet tells all.
    fn bare(&mut self, codec: Codec, s: &mut Stream) -> Res<()> {
        s.codec = codec;
        (self.every, s.packet_bytes) = match codec {
            Codec::Dts => (0, 65536),
            Codec::Ac3 | Codec::Eac3 => (1536, 16384),
            Codec::TrueHd => (crate::ac3::unit(s.rate), 8192),
            _ => (160, 64),
        };
        s.packet_frames = if self.every == 0 { 4096 } else { self.every };
        if matches!(codec, Codec::TrueHd | Codec::Qcelp | Codec::Evrc) {
            s.extra = alloc::vec![0; 12];
            s.channels = if codec == Codec::TrueHd { 2 } else { 1 };
        }
        Ok(())
    }

    /// The description of the sound.
    fn entry<S: Source>(&mut self, w: &mut Window<S>, e: Atom) -> Res<Stream> {
        if let Some(s) = self.ancient(w, &e)? {
            return Ok(s);
        }
        match &e.kind {
            b"dtsc" | b"dtsh" | b"dtsl" | b"DTS " | b"mlpa" | b"sqcp" | b"sevc" | b".mp2" => {}
            b"mp4a" | b"alac" | b"Opus" | b"fLaC" | b".mp3" | b"ms\0U" | b"samr" | b"sawb" | b"ac-3" | b"ec-3" => {}
            b"mha1" | b"mhm1" if crate::ALL_CODECS => {}
            b"drms" | b"enca" => return Err(Error::Unsupported("protected music")),
            _ => return Err(Error::Unsupported("this kind of sound in MP4")),
        }
        let mut b = Rd::new(w.get(e.at, 28)?);
        b.skip(8)?;
        let version = b.u16be()?;
        b.skip(6)?;
        let channels = b.u16be()?;
        b.skip(6)?;
        let mut s = Stream {
            codec: Codec::Mp3,
            rate: b.u32be()? >> 16,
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
        if crate::ALL_CODECS && matches!(&e.kind, b"mha1" | b"mhm1") {
            return self.mpeg_entry(w, e, version, channels, s);
        }
        if matches!(&e.kind, b".mp3" | b".mp2" | b"ms\0U") {
            self.mp3(&mut s)?;
            return Ok(s);
        }
        if matches!(&e.kind, b"samr" | b"sawb") {
            // What phones record: mono, and up to a second of it in a packet
            (s.codec, s.rate) = if &e.kind == b"samr" { (Codec::AmrNb, 8000) } else { (Codec::AmrWb, 16000) };
            return Ok(Stream { channels: 1, packet_frames: s.rate, packet_bytes: 4096, ..s });
        }
        let own = match &e.kind {
            b"dtsc" | b"dtsh" | b"dtsl" | b"DTS " => Some(Codec::Dts),
            b"mlpa" => Some(Codec::TrueHd),
            b"sqcp" => Some(Codec::Qcelp),
            b"sevc" => Some(Codec::Evrc),
            _ => None,
        };
        if let Some(codec) = own {
            self.bare(codec, &mut s)?;
            return Ok(s);
        }
        // QuickTime has longer descriptions, and may put the interesting box into one named `wave`.
        let mut at = e.at + [28, 44, 64][version.min(2) as usize];
        let mut end = e.end;
        while let Some(a) = atom(w, at, end)? {
            at = a.end;
            let long = (a.end - a.at) as usize;
            match &a.kind {
                b"wave" => (at, end) = (a.at, a.end),
                b"esds" => {
                    let b = w.get(a.at, long.min(1024))?.to_vec();
                    self.esds(Rd::new(&b), &mut s)?;
                    return Ok(s);
                }
                b"alac" if long >= 28 => {
                    let (s, every, speed) = alac(w.get(a.at + 4, (long - 4).min(1024))?, s)?;
                    (self.every, self.speed) = (every, speed);
                    return Ok(s);
                }
                b"dOps" if long >= 11 => {
                    // The same as OpusHead, but the numbers the other way round
                    let b = w.get(a.at, long.min(11 + 257))?;
                    s.extra.extend_from_slice(b"OpusHead\x01");
                    s.extra.extend([b[1], b[3], b[2], b[7], b[6], b[5], b[4], b[9], b[8]]);
                    s.extra.extend_from_slice(&b[10..]);
                    let start = u16::from_be_bytes([b[2], b[3]]) as u32;
                    let channels = b[1].max(1);
                    return Ok(Stream {
                        codec: Codec::Opus,
                        rate: 48000,
                        channels,
                        start,
                        packet_frames: 5760,
                        packet_bytes: 61440,
                        ..s
                    });
                }
                // Bits: 2 rate, 5 version, 3 purpose, 3 layout, 1 low effects; the newer one has 16 in front and 2 between
                b"dac3" | b"dec3" if long >= 3 => {
                    let new = &a.kind == b"dec3";
                    let layout = match (new, w.get(a.at, long.min(4))?) {
                        (false, b) => u16::from_be_bytes([b[1], b[2]]) >> 10,
                        (true, &[_, _, _, b]) => b as u16,
                        _ => return Err(Error::Short),
                    };
                    if s.rate == 0 {
                        return Err(Error::Bad("rate of Dolby Digital"));
                    }
                    self.every = 1536;
                    return Ok(Stream {
                        codec: if new { Codec::Eac3 } else { Codec::Ac3 },
                        channels: [2, 1, 2, 3, 3, 4, 4, 5][(layout >> 1 & 7) as usize] + (layout & 1) as u8,
                        packet_frames: 1536,
                        packet_bytes: 16384,
                        ..s
                    });
                }
                b"dfLa" if long >= 42 => {
                    let h = flac::Head::in_container(w.get(a.at + 8, 34)?)?;
                    return Ok(h.stream());
                }
                _ => {}
            }
        }
        Err(Error::Bad("no description of the sound"))
    }
    fn als(&mut self, a: Als, s: &mut Stream) -> Res<()> {
        (s.codec, s.rate, s.channels, s.bits, s.packet_frames) = (Codec::Als, a.rate, a.channels, a.bits, a.frame);
        s.extra.splice(0..0, [0; 12]);
        s.packet_bytes = a.frame * a.channels as u32 * (a.bits as u32 / 8 + 1) + 1024;
        // Without places to begin at, a jump begins at the beginning.
        (self.every, self.roll) = (a.frame, if a.begins > 0 { a.begins } else { (1 << 30) / a.frame });
        Ok(())
    }
    /// Sound that old films have
    fn ancient<S: Source>(&mut self, w: &mut Window<S>, e: &Atom) -> Res<Option<Stream>> {
        let head = w.get(e.at, (e.end - e.at).min(64) as usize)?.to_vec();
        let mut at = e.at + if head.get(9) == Some(&1) { 44 } else { 28 };
        let mut wave = Vec::new();
        if matches!(&e.kind, b"QDM2" | b"QDMC" | b"in24" | b"in32" | b"fl32" | b"fl64") {
            while let Some(a) = atom(w, at, e.end)? {
                at = a.end;
                if &a.kind == b"wave" {
                    wave = w.get(a.at, (a.end - a.at).min(1024) as usize)?.to_vec();
                }
            }
        }
        let Some((old, rate, ch)) = crate::quick::kind(&e.kind, &head, &wave)? else { return Ok(None) };
        let s = second::stream(if let Old::Blocks(k) = &old { k.codec } else { Codec::Pcm }, rate, ch, 0, None, 1, 1)?;
        self.old = Some(old);
        Ok(Some(s))
    }
    /// A song out of the places of its chunks
    fn chunks(&mut self, old: Old, src: &mut dyn Source, s: &Stream) -> Res<second::Track> {
        let (per, block) = old.unit();
        if per == 0 || block == 0 {
            return Err(Error::Bad("block size"));
        }
        let (mut spans, mut i, file) = (Vec::<(u64, u64)>::new(), 0, src.len());
        while i < self.places.rows {
            let r = self.chunks.find(src, 1, i as u64)?.ok_or(Error::Short)?;
            let n = r.step[0];
            // Nearly always it counts frames; if every one of them is as large as a block, blocks.
            let blocks = if per > 1 && block > 1 && self.fixed == block { n } else { n / per as u64 };
            let len = blocks.checked_mul(block as u64).ok_or(Error::TooBig)?;
            for _ in 0..r.n.min(self.places.rows as u64) {
                if i >= self.places.rows {
                    break;
                }
                let mut row = self.places.row(src, i)?;
                let at = if row.data.len() == 8 { row.u64be()? } else { row.u32be()? as u64 };
                let len = len.min(file.saturating_sub(at));
                if spans.len() >= 1 << 16 {
                    return Err(Error::TooBig);
                }
                match spans.last_mut() {
                    Some(l) if l.0 + l.1 == at && l.1.is_multiple_of(block as u64) => l.1 += len,
                    _ if len == 0 => {}
                    _ => {
                        spans.try_reserve(1).map_err(|_| Error::NoMemory)?;
                        spans.push((at, len))
                    }
                }
                i += 1;
            }
        }
        let total = Some(self.time).filter(|&n| n > 0 && self.scale == s.rate);
        old.track(s.rate, s.channels as u32, spans, total)
    }
    fn mp3(&mut self, s: &mut Stream) -> Res<()> {
        // the only kind of sound whose description does not say it again
        if s.rate == 0 {
            return Err(Error::Bad("rate of MP3"));
        }
        self.every = if s.rate > 24000 { 1152 } else { 576 };
        (s.packet_frames, s.packet_bytes) = (1152, 4096);
        Ok(())
    }
    /// Descriptions in descriptions: MPEG-4 part 1, 7.2.6
    fn esds(&mut self, mut b: Rd, s: &mut Stream) -> Res<()> {
        b.skip(4)?;
        loop {
            let kind = b.u8()?;
            let mut len = 0;
            for _ in 0..4 {
                let c = b.u8()? as usize;
                len = len << 7 | c & 0x7F;
                if c & 0x80 == 0 {
                    break;
                }
            }
            match kind {
                3 => {
                    b.skip(2)?;
                    let flags = b.u8()?;
                    b.skip(if flags & 0x80 != 0 { 2 } else { 0 })?;
                    if flags & 0x40 != 0 {
                        let n = b.u8()?;
                        b.skip(n as usize)?;
                    }
                    b.skip(if flags & 0x20 != 0 { 2 } else { 0 })?;
                }
                4 => {
                    let object = b.u8()?;
                    b.skip(8)?;
                    self.speed = b.u32be()?;
                    match object {
                        0x40 | 0x66..=0x68 => {}
                        0x69 | 0x6B => return self.mp3(s),
                        // what others than MPEG had numbers given to
                        0xA0 => return self.bare(Codec::Evrc, s),
                        0xA5 => return self.bare(Codec::Ac3, s),
                        0xA6 => return self.bare(Codec::Eac3, s),
                        0xA9..=0xAB => return self.bare(Codec::Dts, s),
                        0xE1 => return self.bare(Codec::Qcelp, s),
                        _ => return Err(Error::Unsupported("this kind of sound in MP4")),
                    }
                }
                5 => {
                    s.extra = b.take(len.min(b.left()))?.to_vec();
                    if let Some(a) = Als::read(&s.extra) {
                        return self.als(a?, s);
                    }
                    if crate::usac::matches(&s.extra) {
                        let c = crate::usac::read(&s.extra)?;
                        self.every = c.frame;
                        self.sbr = false;
                        (s.codec, s.rate, s.channels, s.packet_frames, s.packet_bytes) =
                            (Codec::Usac, c.rate, c.channels, c.frame, 8192);
                        return Ok(());
                    }
                    let a = Aac::read(&s.extra)?;
                    self.sbr = a.sbr;
                    self.every = a.frame << (a.sbr && crate::EXTENDED_AUDIO) as u32;
                    (s.codec, s.rate, s.packet_frames, s.packet_bytes) = (Codec::Aac, a.rate, 2048, 8192);
                    s.channels = if a.channels > 0 { a.channels } else { s.channels };
                    return Ok(());
                }
                _ => b.skip(len)?,
            }
        }
    }

    /// A length in our own time as frames
    fn frames(&self, time: u64, rate: u32) -> u64 {
        if self.scale == rate {
            time
        } else {
            time.saturating_mul(rate as u64) / self.scale.max(1) as u64
        }
    }
    fn size(&mut self, src: &mut dyn Source, i: u32) -> Res<u32> {
        if self.fixed > 0 {
            return Ok(self.fixed);
        }
        match self.size_bits {
            32 => self.sizes.row(src, i)?.u32be(),
            16 => Ok(self.sizes.row(src, i)?.u16be()? as u32),
            8 => Ok(self.sizes.row(src, i)?.u8()? as u32),
            4 => Ok(self.sizes.row(src, i / 2)?.u8()? as u32 >> (4 * (1 - i % 2)) & 15),
            _ => Err(Error::Bad("table of sizes")),
        }
    }
}
/// Units per second and length, out of `mvhd` or `mdhd`
fn clock<S: Source>(w: &mut Window<S>, at: u64) -> Res<(u32, u64)> {
    let (at, n) = if number(w, at, 1)? == 1 { (at + 20, 8) } else { (at + 12, 4) };
    let time = number(w, at + 4, n)?;
    // All ones: unknown
    Ok((number(w, at, 4)? as u32, if time == u64::MAX >> (64 - 8 * n) { 0 } else { time }))
}

/// ALAC's own description, `b`: also returns the frames in a packet and the average bits per second. Also for Matroska.
pub(crate) fn alac(b: &[u8], s: Stream) -> Res<(Stream, u32, u32)> {
    let mut r = Rd::new(b);
    let every = r.u32be()?;
    let (_, bits) = (r.u8()?, r.u8()?);
    r.skip(3)?;
    let channels = r.u8()?;
    r.skip(6)?;
    let speed = r.u32be()?;
    let rate = r.u32be()?;
    if !(1..=16384).contains(&every) || !(1..=8).contains(&channels) || !(8..=32).contains(&bits) || rate == 0 {
        return Err(Error::Bad("ALAC description"));
    }
    let frame = channels as u32 * bits.div_ceil(8) as u32;
    let (packet_frames, packet_bytes) = (every, every * frame + 256);
    let s = Stream { codec: Codec::Alac, rate, channels, bits, extra: b.to_vec(), packet_frames, packet_bytes, ..s };
    Ok((s, every, speed))
}
/// Frames in front of a target that the decoder needs, for packets of `every` frames
pub(crate) fn warm(s: &Stream, every: u32, sbr: bool) -> u32 {
    match s.codec {
        // Encoders repeat the numbers for the high band every half second. Low rates may have one without saying so.
        Codec::Aac if sbr || s.rate <= 24000 => (s.rate / 2 / every + 2) * every,
        Codec::Aac => match s.extra.first().map_or(2, |b| b >> 3) {
            // Main and its relative with long prediction: every part of the spectrum is told anew within 240 packets, and what
            // was taken from the sound before fades slowly.
            1 => 240 * every,
            4 | 19 => 64 * every,
            // Low delay: one window covers four packets.
            31 => 4 * every,
            _ => every,
        },
        // A packet uses up to 511 bytes of those before it: enough for 32 kbit/s
        Codec::Mp3 => 9 * every,
        Codec::Opus => 3840,
        Codec::Ac3 | Codec::Eac3 | Codec::Dts | Codec::Xll => 4096,
        Codec::AmrNb | Codec::AmrWb | Codec::Qcelp | Codec::Evrc => s.rate / 2,
        Codec::TrueHd | Codec::Mlp => 128 * every,
        _ => 0,
    }
}

/// AudioSpecificConfig: MPEG-4 part 3, 1.6.2.1
pub(crate) struct Aac {
    /// At the output of the selected decoder
    pub rate: u32,
    pub channels: u8,
    pub frame: u32,
    pub sbr: bool,
}
impl Aac {
    pub fn read(b: &[u8]) -> Res<Aac> {
        let mut at = 0;
        let mut get = |n: usize| {
            let v = (at..at + n).fold(0, |v, i| v << 1 | (b.get(i / 8).map_or(0, |b| b >> (7 - i % 8)) & 1) as u32);
            at += n;
            v
        };
        const RATES: [u32; 13] =
            [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350];
        let object = |get: &mut dyn FnMut(usize) -> u32| match get(5) {
            31 => 32 + get(6),
            n => n,
        };
        let rate = |get: &mut dyn FnMut(usize) -> u32| match get(4) {
            15 => get(24),
            n => RATES.get(n as usize).copied().unwrap_or(0),
        };
        let mut kind = object(&mut get);
        let core = rate(&mut get);
        let channels = get(4);
        let (mut high, mut stereo) = (0, kind == 29);
        if kind == 5 || kind == 29 {
            high = rate(&mut get);
            kind = object(&mut get);
        }
        if !crate::ALL_CODECS && !matches!(kind, 1 | 2 | 4) {
            return Err(Error::Unsupported("this kind of AAC"));
        }
        let frame = match kind {
            1 | 2 | 4 | 17 | 19 => [1024, 960][get(1) as usize],
            // for talking to each other
            23 | 39 => [512, 480][get(1) as usize],
            42 => return Err(Error::Unsupported("xHE-AAC")),
            _ => return Err(Error::Unsupported("this kind of AAC")),
        };
        if get(1) == 1 {
            get(14);
        }
        get(1);
        // The high band may also be announced behind everything else, where old decoders do not look. With a channel
        // table (channels = 0) in between nobody does that.
        if high == 0 && channels > 0 && get(11) == 0x2B7 && object(&mut get) == 5 && get(1) == 1 {
            high = rate(&mut get);
            stereo = get(11) == 0x548 && get(1) == 1;
        }
        if core == 0 {
            return Err(Error::Bad("rate of AAC"));
        }
        let sbr = high > core;
        let channels = [0, if stereo && crate::EXTENDED_AUDIO { 2 } else { 1 }, 2, 3, 4, 5, 6, 8]
            .get(channels as usize)
            .copied()
            .unwrap_or(0);
        Ok(Aac { rate: core << (sbr && crate::EXTENDED_AUDIO) as u32, channels, frame, sbr })
    }
}

/// The lossless codec of MPEG-4. Its own description follows that of all: part 3, 11.6.1.
struct Als {
    rate: u32,
    channels: u8,
    bits: u8,
    frame: u32,
    /// Every so many frames one stands for itself
    begins: u32,
}
impl Als {
    /// `None` if it is something else
    fn read(b: &[u8]) -> Option<Res<Als>> {
        // object 36
        if b.len() < 2 || u16::from_be_bytes([b[0], b[1]]) >> 5 != 0x7C4 {
            return None;
        }
        let read = || {
            let at = b.windows(4).take(16).position(|w| w == b"ALS\0").ok_or(Error::Bad("ALS setup"))?;
            let mut r = Rd::new(&b[at + 4..]);
            let rate = r.u32be()?;
            r.skip(4)?;
            let (ch, v) = (r.u16be()?, r.u8()?);
            let (frame, begins) = (r.u16be()? as u32 + 1, r.u8()? as u32);
            if ch > 7 || rate == 0 || v >> 2 & 7 > 3 {
                return Err(Error::Unsupported("this kind of ALS"));
            }
            Ok(Als { rate, channels: ch as u8 + 1, bits: 8 * ((v >> 2 & 7) + 1), frame, begins })
        };
        Some(read())
    }
}
/// The chapters as Nero writes them: tenths of a microsecond and a name
fn list<S: Source>(w: &mut Window<S>, a: Atom, tags: &mut Tags) -> Res<()> {
    let mut at = a.at + if number(w, a.at, 1)? > 0 { 8 } else { 4 };
    let n = number(w, at, 1)?;
    at += 1;
    for _ in 0..n {
        let (start, len) = (number(w, at, 8)?, number(w, at + 8, 1)?);
        at += 9 + len;
        if at > a.end {
            break;
        }
        let name = String::from_utf8_lossy(w.get(at - len, len as usize)?).into_owned();
        tags.chapters.add(start, 10_000_000, &name);
    }
    Ok(())
}
/// The whole index
struct Movie {
    scale: u32,
    track: Track,
    /// iTunes' numbers for playing without gaps: frames to skip, frames at the end that are not real, real frames
    gapless: Option<[u64; 3]>,
    /// Where the fragments begin, if there are any
    fragments: Option<u64>,
    /// Length of all fragments, 0 when not known
    long: u64,
    /// Frames and bytes of packets in fragments for which nothing else is said
    usual: (u32, u32),
    /// Bytes of the file that are not the index
    bytes: u64,
}
const PACKED: Error = Error::Bad("packed index");
fn movie<S: Source>(w: &mut Window<S>, tags: &mut Tags) -> Res<Movie> {
    let (file, mut at) = (w.len(), 0);
    let mut moov = None;
    // Every step may cost a read.
    for _ in 0..1000 {
        match atom(w, at, file)? {
            Some(a) if &a.kind == b"moov" => moov = Some(a),
            Some(a) => at = a.end,
            None => break,
        }
        if moov.is_some() {
            break;
        }
    }
    let moov = moov.ok_or(Error::Bad("no index"))?;
    if atom(w, moov.at, moov.end)?.is_some_and(|a| &a.kind == b"cmov") {
        return Err(PACKED);
    }
    let (mut scale, mut long, mut gapless, mut fragments) = (0, 0, None, None);
    let mut usual = Vec::new();
    let mut tracks: Vec<Track> = Vec::new();
    // The ends of the boxes around the present place
    let mut around = alloc::vec![moov.end];
    at = moov.at;
    for _ in 0..100_000 {
        let Some(&end) = around.last() else { break };
        let a = match atom(w, at, end) {
            Ok(Some(a)) => a,
            Ok(None) | Err(Error::Short) => {
                around.pop();
                at = end;
                continue;
            }
            Err(e) => return Err(e),
        };
        at = a.end;
        let done = match &a.kind {
            b"trak" | b"mdia" | b"minf" | b"stbl" | b"edts" | b"mvex" | b"udta" if around.len() < 8 => {
                match &a.kind {
                    b"trak" => tracks.push(Track::default()),
                    b"mvex" => fragments = Some(moov.end),
                    _ => {}
                }
                around.push(a.end);
                at = a.at;
                Ok(())
            }
            b"mvhd" => clock(w, a.at).map(|c| scale = c.0),
            b"mehd" => number(w, a.at + 4, if a.end - a.at >= 12 { 8 } else { 4 }).map(|n| long = n),
            b"trex" => w.get(a.at + 4, 16).map(|b| {
                let word = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                usual.push((word(0), (word(8), word(12))));
            }),
            b"meta" if around.len() <= 2 => meta(w, a, tags, &mut gapless),
            [0xA9, ..] if around.len() == 2 => old_text(w, a, tags),
            b"chpl" if around.len() == 2 => list(w, a, tags),
            _ => tracks.last_mut().map_or(Ok(()), |t| t.part(w, a)),
        };
        // Something damaged is no reason not to try. What is really missing shows when it is needed.
        if let Err(e @ Error::Io(_)) = done {
            return Err(e);
        }
        if tracks.len() > 64 || usual.len() > 64 {
            return Err(Error::Bad("too many tracks"));
        }
    }
    let only = tracks.len() == 1;
    tags.info.film = tracks.iter().any(|t| t.picture);
    let chapters = tracks.iter().find(|t| t.sound && t.chapters > 0).map(|t| t.chapters);
    if let Some(t) = tracks.iter().find(|t| Some(t.id) == chapters).filter(|_| !tags.chapters.any()) {
        if let Err(e @ Error::Io(_)) = t.names(w, tags) {
            return Err(e);
        }
    }
    // The first sound that can be played, otherwise the first one, with the reason why it cannot
    tracks.retain(|t| t.sound && t.stream.is_some());
    if tracks.is_empty() {
        return Err(Error::Unsupported("an MP4 without sound"));
    }
    let i = tracks.iter().position(|t| matches!(t.stream, Some(Ok(_)))).unwrap_or(0);
    let mut track = tracks.swap_remove(i);
    track.chunks.chunks = Some(track.places.rows);
    let usual = usual.iter().find(|u| u.0 == track.id).map_or((0, 0), |u| u.1);
    let bytes = if only { file - (moov.end - moov.at) } else { 0 };
    Ok(Movie { scale, track, gapless, fragments, long, usual, bytes })
}

/// The words of iTunes that say the same as Vorbis comments
pub(crate) fn name(kind: &[u8; 4]) -> &'static str {
    match kind {
        b"\xA9nam" => "TITLE",
        b"\xA9ART" => "ARTIST",
        b"aART" => "ALBUMARTIST",
        b"\xA9alb" => "ALBUM",
        b"sonm" => "TITLESORT",
        b"soar" => "ARTISTSORT",
        b"soal" => "ALBUMSORT",
        b"soaa" => "ALBUMARTISTSORT",
        b"\xA9gen" => "GENRE",
        b"\xA9wrt" => "COMPOSER",
        b"\xA9day" => "DATE",
        _ => "",
    }
}
/// Text straight in the user data, as QuickTime has it: length, language, letters
fn old_text<S: Source>(w: &mut Window<S>, a: Atom, tags: &mut Tags) -> Res<()> {
    let n = number(w, a.at, 2)?.min((a.end - a.at).saturating_sub(4)).min(TEXT as u64);
    if !name(&a.kind).is_empty() {
        tags.add(name(&a.kind), w.get(a.at + 4, n as usize)?.to_vec());
    }
    Ok(())
}
fn meta<S: Source>(w: &mut Window<S>, a: Atom, tags: &mut Tags, gapless: &mut Option<[u64; 3]>) -> Res<()> {
    // MP4 has a version here, QuickTime has not.
    let mut at = if w.get(a.at + 4, 4)? == b"hdlr" { a.at } else { a.at + 4 };
    let list = loop {
        match atom(w, at, a.end)? {
            Some(b) if &b.kind == b"ilst" => break b,
            Some(b) => at = b.end,
            None => return Ok(()),
        }
    };
    at = list.at;
    while let Some(b) = atom(w, at, list.end)? {
        item(w, b, tags, gapless)?;
        at = b.end;
    }
    Ok(())
}
fn item<S: Source>(w: &mut Window<S>, item: Atom, tags: &mut Tags, gapless: &mut Option<[u64; 3]>) -> Res<()> {
    let mut at = item.at;
    // The names of free-form items
    let mut key = String::new();
    while let Some(a) = atom(w, at, item.end)? {
        let start = at;
        at = a.end;
        let long = a.end - a.at;
        if &a.kind == b"name" && long > 4 {
            key = String::from_utf8_lossy(w.get(a.at + 4, (long - 4).min(40) as usize)?).into_owned();
        }
        if &a.kind != b"data" || long <= 8 {
            continue;
        }
        let kind = number(w, a.at, 4)? & 0xFF_FFFF;
        let place = Place { at: a.at + 8, len: (long - 8) as u32, kind: Wrapping::Plain };
        let b = w.get(place.at, TEXT.min(place.len as usize))?;
        let byte = |i: usize| b.get(i).copied().unwrap_or(0);
        let info = &mut tags.info;
        match &item.kind {
            b"covr" => tags.picture(place, 3),
            b"\xA9lyr" if kind < 2 => info.lyrics = place,
            // Keep the data box so the lyrics reader can tell UTF-16BE without a BOM from legacy text.
            b"\xA9lyr" if kind == 2 && a.at == start + 8 => {
                info.lyrics = Place { at: start, len: (a.end - start) as u32, ..place };
            }
            b"trkn" => {
                let n = |i| Some(u16::from_be_bytes([byte(i), byte(i + 1)])).filter(|&n| n < 10_000).unwrap_or(0);
                (info.track, info.tracks) = (n(2), n(4))
            }
            b"disk" => (info.disc, info.discs) = (byte(3), byte(5)),
            b"cpil" => info.compilation = b.iter().any(|&b| b != 0),
            b"gnre" => {
                if let Some(g) = byte(1).checked_sub(1).and_then(field::genre_name) {
                    tags.add("GENRE", g.as_bytes().to_vec());
                }
            }
            b"----" if key.eq_ignore_ascii_case("iTunSMPB") => {
                // Hexadecimal words, the first one without a meaning
                let text = String::from_utf8_lossy(b);
                let mut n =
                    text.split_whitespace().skip(1).map(|x| u64::from_str_radix(x, 16).ok().filter(|&n| n < 1 << 40));
                if let (Some(Some(skip)), Some(Some(pad)), Some(Some(real))) = (n.next(), n.next(), n.next()) {
                    *gapless = Some([skip, pad, real]);
                }
            }
            b"----" => _ = field::loudness(&mut info.gain, &key, &String::from_utf8_lossy(b)),
            k if !name(k).is_empty() => {
                let text = match kind {
                    2 => char::decode_utf16(b.as_chunks().0.iter().map(|&c| u16::from_be_bytes(c)))
                        .map(|c| c.unwrap_or('\u{FFFD}'))
                        .collect::<String>()
                        .into_bytes(),
                    _ => b.to_vec(),
                };
                tags.add(name(k), text);
            }
            _ => {}
        }
    }
    Ok(())
}

/// Packets of a fragment that lie one behind the other.
struct Piece {
    /// A row has up to four numbers. Which of them are the time and the bytes of the packet?
    table: Table,
    time: Option<usize>,
    size: Option<usize>,
    /// Where the first packet lies, if not right behind the piece before
    place: Option<u64>,
    /// Time and bytes when the row does not tell
    usual: (u32, u32),
}
impl Piece {
    fn row(&mut self, src: &mut dyn Source, i: u32) -> Res<(u32, u32)> {
        let (time, size) = (self.time, self.size);
        if time.or(size).is_none() {
            return Ok(self.usual);
        }
        let r = self.table.row(src, i)?;
        let word = |i: usize| Rd { at: i * 4, ..r }.u32be();
        Ok((time.map_or(Ok(self.usual.0), word)?, size.map_or(Ok(self.usual.1), word)?))
    }
}
/// The pieces of one fragment that belong to track `id`, and the time at which they begin. `start` is where the box begins.
fn moof<S: Source>(
    w: &mut Window<S>,
    a: Atom,
    start: u64,
    id: u32,
    usual: (u32, u32),
) -> Res<(Vec<Piece>, Option<u64>)> {
    let (mut pieces, mut begin) = (Vec::new(), None);
    let mut at = a.at;
    while let Some(traf) = atom(w, at, a.end)? {
        at = traf.end;
        if &traf.kind != b"traf" {
            continue;
        }
        let (mut ours, mut base, mut usual, mut part) = (false, start, usual, traf.at);
        while let Some(b) = atom(w, part, traf.end)? {
            part = b.end;
            let flags = number(w, b.at, 4)?;
            let mut at = b.at + 4;
            // The next number, if the flag says that it is there
            let mut some = |w: &mut Window<S>, flag: u64, n: usize| {
                if flag != 0 && flags & flag == 0 {
                    return Ok(None);
                }
                at += n as u64;
                number(w, at - n as u64, n).map(Some)
            };
            match &b.kind {
                b"tfhd" => {
                    ours = some(w, 0, 4)? == Some(id as u64);
                    base = some(w, 1, 8)?.unwrap_or(start);
                    some(w, 2, 4)?;
                    usual.0 = some(w, 8, 4)?.map_or(usual.0, |n| n as u32);
                    usual.1 = some(w, 16, 4)?.map_or(usual.1, |n| n as u32);
                }
                b"tfdt" if ours => begin = begin.or(some(w, 0, if flags >> 24 == 1 { 8 } else { 4 })?),
                b"trun" if ours && pieces.len() < 1000 => {
                    let rows = some(w, 0, 4)?.unwrap_or(0) as u32;
                    let place = some(w, 1, 4)?.map(|n| base.wrapping_add_signed(n as u32 as i32 as i64));
                    some(w, 4, 4)?;
                    let there = [0x100, 0x200, 0x400, 0x800].map(|f| flags & f != 0);
                    let wide = 4 * there.iter().filter(|&&t| t).count() as u32;
                    let place = place.or(pieces.is_empty().then_some(base));
                    // Without a table nothing but the size of the file limits the number.
                    let most = if wide > 0 { u64::MAX } else { w.len() / usual.1.max(1) as u64 };
                    let table = Table { at, rows: most.min(rows as u64) as u32, wide, ..Default::default() };
                    let size = there[1].then_some(there[0] as usize);
                    pieces.push(Piece { table, time: there[0].then_some(0), size, place, usual });
                }
                _ => {}
            }
        }
    }
    Ok((pieces, begin))
}

/// The way through the fragments
#[derive(Default)]
struct Fragments {
    /// Where the first one lies (or the file ends), and where the next one is looked for
    first: u64,
    next: u64,
    /// The time at which everything begins, if the fragments tell their time
    zero: Option<u64>,
    /// The present fragment, and the next packet of it: piece and row, place in the file, decoded position
    pieces: Vec<Piece>,
    piece: usize,
    row: u32,
    place: u64,
    at: u64,
}
impl Fragments {
    /// The next fragment is the one at `place`, and it begins at `at` or later.
    fn go(&mut self, (place, at): (u64, u64)) {
        self.pieces.clear();
        (self.next, self.at, self.piece, self.row) = (place, at, 0, 0);
    }
}

struct Sample {
    place: u64,
    size: u32,
    at: u64,
    frames: u32,
}
struct Mp4<S: Source> {
    w: Window<S>,
    stream: Stream,
    t: Track,
    xll: Option<crate::xll::Frame>,
    /// Decoded frames of all packets in the index
    end: u64,
    /// The next packet, its place, and how many follow without a gap, itself included
    next: u32,
    place: u64,
    left: u32,
    /// The one that is due, because the card said no when it was to be read
    due: Option<Sample>,
    /// Places of some packets, for files whose chunks are very long
    sums: Vec<(u32, u64)>,
    /// What comes behind the packets in the index
    f: Fragments,
    usual: (u32, u32),
    /// Frames in front of a target that the decoder needs, and the last target
    warm: u32,
    target: u64,
}
impl<S: Source> Mp4<S> {
    /// Also returns how many bytes of sound there are.
    fn new(mut src: S, mut m: Movie, new: bool) -> Res<(Self, u64)> {
        let mut stream = m.track.stream.take().ok_or(Error::Bad("no description of the sound"))??;
        let mut xll = None;
        if stream.codec == Codec::Dts {
            m.track.every = m.track.dts(&mut src).unwrap_or(0);
            if m.fragments.is_none() {
                xll = m.track.lossless(&mut src, new)?;
                if let Some(f) = xll {
                    (stream.codec, stream.rate, stream.channels, stream.bits) =
                        (Codec::Xll, f.rate, f.channels, f.bits);
                    m.track.every = f.frames;
                    stream.packet_frames = f.frames;
                    stream.packet_bytes = 128 * 1024;
                    if f.core_len == 0 {
                        stream.extra.extend_from_slice(b"XLL0");
                    }
                }
            }
        }
        if stream.codec == Codec::Usac && m.fragments.is_some() {
            return Err(Error::Unsupported("fragmented USAC"));
        }
        let end = if crate::ALL_CODECS && stream.codec == Codec::Mpegh {
            if !new {
                return Err(Error::TooHeavy);
            }
            if m.fragments.is_some() {
                return Err(Error::Unsupported("fragmented MPEG-H"));
            }
            m.track.mpeg_tables(&mut src)?
        } else {
            m.lengths(&mut src, &mut stream)?
        };
        let t = m.track;
        let warm = warm(&stream, t.every.max(1), t.sbr).max(t.roll * t.every);
        let first = m.fragments.unwrap_or(src.len());
        let f = Fragments { first, next: first, at: end, ..Default::default() };
        let w = Window::new(src, READ);
        let (usual, sums) = (m.usual, Vec::new());
        let mut s =
            Mp4 { w, stream, t, xll, end, next: 0, place: 0, left: 0, due: None, sums, f, usual, warm, target: 0 };
        if crate::ALL_CODECS && s.stream.codec == Codec::Mpegh {
            s.mpeg_prepare(m.scale)?;
        }
        s.survey(m.long.saturating_mul(s.stream.rate as u64) / m.scale.max(1) as u64)?;
        let bytes = match s.t.speed {
            0 => m.bytes,
            n => (s.stream.length() / s.stream.rate as u64).saturating_mul(n as u64 / 8),
        };
        Ok((s, bytes))
    }

    /// The next packet, `None` at the end.
    fn sample(&mut self) -> Res<Option<Sample>> {
        let i = self.next;
        if i >= self.t.packets {
            return self.fragment_sample();
        }
        if self.left == 0 {
            self.find_chunk(i)?;
        }
        let size = self.t.size(&mut self.w.src, i)?;
        let rate = self.stream.rate;
        let (at, frames) = match self.t.every {
            0 => {
                let Some(r) = self.t.times.find(&mut self.w.src, 0, i as u64)? else { return Ok(None) };
                let at = r.from[1] + (i as u64 - r.from[0]) * r.step[1];
                (self.t.frames(at, rate), self.t.frames(r.step[1], rate) as u32)
            }
            n => (i as u64 * n as u64, n.min((self.end - i as u64 * n as u64) as u32)),
        };
        if self.stream.codec == Codec::Als && self.target > 0 && at + frames as u64 > self.stream.length() {
            // The decoder counts packets to know that this one is short. After a jump it does not, and it would make noise.
            return Ok(None);
        }
        if crate::ALL_CODECS && self.stream.codec == Codec::Mpegh && !self.t.mh.contains(self.place, size) {
            return Err(Error::Short);
        }
        let s = Sample { place: self.place, size, at, frames };
        self.place += size as u64;
        self.next += 1;
        self.left -= 1;
        Ok(Some(s))
    }
    /// Finds the place of packet `i`.
    fn find_chunk(&mut self, i: u32) -> Res<()> {
        let src = &mut self.w.src;
        let r = self.t.chunks.find(src, 0, i as u64)?.ok_or(Error::Short)?;
        let (chunk, inside) = ((i as u64 - r.from[0]) / r.step[0], (i as u64 - r.from[0]) % r.step[0]);
        let mut row = self.t.places.row(src, (r.from[1] + chunk) as u32)?;
        let chunk = if row.data.len() == 8 { row.u64be()? } else { row.u32be()? as u64 };
        let first = i - inside as u32;
        let (mut k, mut place) = (first, chunk);
        if self.t.fixed > 0 {
            (k, place) = (i, chunk.saturating_add(inside * self.t.fixed as u64));
        } else if let Some(s) = self.sums.iter().rev().find(|s| s.0 <= i).filter(|s| s.0 > first) {
            // Some files are one single chunk. Sums on the way make the next jump quick.
            (k, place) = *s;
        }
        while k < i {
            place = place.saturating_add(self.t.size(src, k)? as u64);
            k += 1;
            if k % 4096 == 0 && self.sums.last().is_none_or(|s| s.0 < k) {
                self.sums.push((k, place));
            }
        }
        (self.place, self.left) = (place, (r.step[0] - inside).min(u32::MAX as u64) as u32);
        Ok(())
    }

    fn fragment_sample(&mut self) -> Res<Option<Sample>> {
        loop {
            let f = &mut self.f;
            let Some(p) = f.pieces.get_mut(f.piece) else {
                if !self.next_fragment()? {
                    return Ok(None);
                }
                continue;
            };
            if f.row >= p.table.rows {
                p.table.kept = Vec::new();
                (f.piece, f.row) = (f.piece + 1, 0);
                continue;
            }
            if let Some(place) = p.place.filter(|_| f.row == 0) {
                f.place = place;
            }
            let (time, size) = p.row(&mut self.w.src, f.row)?;
            let frames =
                if self.t.every > 0 { self.t.every } else { self.t.frames(time as u64, self.stream.rate) as u32 };
            let s = Sample { place: f.place, size, at: f.at, frames };
            f.row += 1;
            f.place = f.place.saturating_add(size as u64);
            f.at = f.at.saturating_add(frames as u64);
            return Ok(Some(s));
        }
    }
    /// Reads the next fragment with packets of our track. False at the end.
    fn next_fragment(&mut self) -> Res<bool> {
        let (f, file) = (&mut self.f, self.w.len());
        for _ in 0..1000 {
            let start = f.next;
            let Some(a) = atom(&mut self.w, start, file)? else { return Ok(false) };
            f.next = a.end;
            if &a.kind != b"moof" {
                continue;
            }
            let (pieces, time) = match moof(&mut self.w, a, start, self.t.id, self.usual) {
                Err(Error::Short) => return Ok(false),
                Err(e @ Error::Io(_)) => {
                    f.next = start; // again from there
                    return Err(e);
                }
                r => r?,
            };
            if pieces.is_empty() {
                continue;
            }
            if let Some(time) = time {
                let zero = *f.zero.get_or_insert(if self.end > 0 { 0 } else { time });
                // Never back: some writers begin at 0 with every fragment.
                f.at = f.at.max(self.t.whole(self.t.frames(time.saturating_sub(zero), self.stream.rate)));
            }
            (f.pieces, f.piece, f.row) = (pieces, 0, 0);
            return Ok(true);
        }
        Err(Error::Bad("nothing but empty fragments"))
    }
    /// The first fragment that begins between two places.
    fn find_fragment(&mut self, mut at: u64, to: u64) -> Res<Option<u64>> {
        const PIECE: usize = 4096;
        while at < to {
            let b = self.w.peek(at, PIECE)?;
            // The first box inside is the same everywhere.
            if let Some(i) = b.windows(16).position(|b| &b[4..8] == b"moof" && &b[12..] == b"mfhd") {
                return Ok(Some(at + i as u64).filter(|&at| at < to));
            }
            if b.len() < PIECE {
                break;
            }
            at += PIECE as u64 - 15;
        }
        Ok(None)
    }
    /// The last fragment that begins before `to`, looked for not too far back; otherwise the first
    fn last_fragment(&mut self, first: u64, to: u64) -> Res<u64> {
        for back in [128 << 10, 2 << 20] {
            let (mut last, mut at) = (first, first.max(to.saturating_sub(back)));
            while let Some(place) = self.find_fragment(at, to)? {
                (last, at) = (place, place + 8);
            }
            if last > first {
                return Ok(last);
            }
        }
        Ok(first)
    }
    /// Finds out how long everything is. `long`: what the index says about that, or 0
    fn survey(&mut self, long: u64) -> Res<()> {
        let (first, file) = (self.f.first, self.w.len());
        if first == file {
            return Ok(());
        }
        let mut all = long;
        if self.next_fragment()? && self.f.zero.is_some() {
            // The last fragment knows its time. If the file ends in its head, or it belongs to another track, the one before does.
            let mut to = file;
            for _ in 0..8 {
                let last = self.last_fragment(first, to)?;
                all = self.walk((last, self.end), u64::MAX)?;
                if all > 0 || last == first {
                    break;
                }
                to = last;
            }
        }
        self.stream.guess = all.saturating_sub(self.stream.start as u64);
        self.f.go((first, self.end));
        Ok(())
    }
    /// From the fragment at `from` to the packet with frame `to`. Returns the position of that packet, or of the end.
    fn walk(&mut self, from: (u64, u64), to: u64) -> Res<u64> {
        self.f.go(from);
        loop {
            let s = match self.fragment_sample() {
                Err(Error::Short) => None,
                s => s?,
            };
            let f = &mut self.f;
            match s {
                None => return Ok(f.at),
                Some(s) if f.at > to => {
                    // One step back
                    (f.row, f.place, f.at) = (f.row - 1, s.place, s.at);
                    return Ok(s.at);
                }
                _ => {}
            }
        }
    }
}
impl Track {
    /// To the nearest packet, for packets of the same length
    fn whole(&self, at: u64) -> u64 {
        match self.every as u64 {
            0 => at,
            n => (at + n / 2) / n * n,
        }
    }
}

impl Movie {
    /// Fills in where the real sound begins and ends. Returns the decoded length of the packets in the index.
    fn lengths(&mut self, src: &mut dyn Source, s: &mut Stream) -> Res<u64> {
        let t = &mut self.track;
        let (packets, time) = (t.packets as u64, t.frames(t.time, s.rate));
        let decoded = match t.every {
            0 => {
                let last = t.times.find(src, 0, packets.saturating_sub(1))?;
                last.map_or(time, |r| t.frames(r.from[1] + (packets - r.from[0]) * r.step[1], s.rate))
            }
            n => packets * n as u64,
        };
        if s.codec == Codec::Als && decoded < time {
            // Files made without places to begin at are one packet, as long as the song: more than fits into the memory.
            return Err(Error::Unsupported("ALS in one piece"));
        }
        // The time may count the last packet only as far as it is real.
        let written = if time < decoded && time + t.every as u64 > decoded { time } else { decoded };
        let more = self.fragments.is_some();
        let (mut start, mut real) = (s.start as u64, None);
        let itunes = self.gapless.filter(|_| s.codec == Codec::Aac).map(|[skip, pad, real]| {
            // HE-AAC is mostly counted without the high band, at half the rate. The sum tells.
            if t.sbr && !crate::EXTENDED_AUDIO && !more && skip + pad + real > decoded + t.every as u64 {
                return (skip / 2, real / 2);
            }
            let half = t.sbr && crate::EXTENDED_AUDIO && (more || (skip + pad + real) * 2 <= decoded + t.every as u64);
            (skip << half as u32, real << half as u32)
        });
        if let Some((skip, n)) = itunes.filter(|&(skip, n)| n > 0 && (more || skip + n <= decoded)) {
            (start, real) = (skip, Some(n));
        } else if let Some((long, from)) = t.edit {
            let from = t.frames(from, s.rate);
            // Opus says it twice, and not everybody writes both.
            start = if s.codec == Codec::Opus { from.max(start) } else { from };
            let scale = self.scale.max(1) as u64;
            let long = long.saturating_mul(s.rate as u64) / scale;
            // Often counted in milliseconds. If the end is about there, it is exactly there.
            let tail = written.saturating_sub(start);
            let long = if long.abs_diff(tail) <= s.rate as u64 / scale + 1 { tail } else { long };
            real = (long > 0).then_some(long);
        }
        if real.is_none() && !more && (written < decoded || !matches!(s.codec, Codec::Aac | Codec::Mp3)) {
            real = Some(written.saturating_sub(start));
        }
        // Whether the delay is in the number shows in the rest: encoders have delays of whole blocks.
        if t.sbr && !crate::EXTENDED_AUDIO {
            // Full-rate edits can already include the high band's filter delay.
            start = core_start(start);
        } else if t.sbr && start > 0 && (start < SBR_DELAY as u64 || (start - SBR_DELAY as u64) % 128 != 0) {
            start += SBR_DELAY as u64;
        }
        if !more {
            if start >= decoded {
                (start, real) = (0, None);
            }
            real = real.map(|n| n.min(decoded - start));
        }
        s.start = start as u32;
        s.frames = real;
        s.guess = real.unwrap_or(decoded.saturating_sub(start));
        Ok(if s.codec == Codec::Alac { written } else { decoded })
    }
}

impl<S: Source> Demux for Mp4<S> {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        if crate::ALL_CODECS && self.stream.codec == Codec::Mpegh {
            return self.mpeg_next(out);
        }
        for _ in 0..1000 {
            let strict = self.xll.is_some() || self.stream.codec == Codec::Usac;
            let s = match self.due.take().map_or_else(|| self.sample(), |s| Ok(Some(s))) {
                Ok(Some(s)) => s,
                // The file is cut off.
                Err(Error::Short) if strict => return Err(Error::Short),
                Ok(None) | Err(Error::Short) => return Ok(None),
                Err(e) => return Err(e),
            };
            let len = s.size as usize;
            if len == 0 || len > out.len() || s.frames > self.stream.packet_frames {
                if strict {
                    return Err(Error::Bad("MP4 audio packet"));
                }
                continue;
            }
            match self.w.copy(s.place, &mut out[..len]) {
                Err(Error::Short) if !strict => return Ok(None),
                Err(e) => {
                    self.due = Some(s);
                    return Err(e);
                }
                Ok(()) => {}
            }
            if let Some(first) = self.xll {
                let f = crate::xll::packet(&out[..len])?;
                if !first.compatible(f) {
                    return Err(Error::Bad("changed XLL layout"));
                }
            }
            // The last packet often has the time of its real part only.
            let frames =
                if self.stream.codec == Codec::Opus { opus_frames(&out[..len]).unwrap_or(0) } else { s.frames };
            return Ok(Some(Packet { len, at: s.at, frames, warm_up: s.at + frames as u64 <= self.target }));
        }
        Err(Error::Bad("nothing but broken packets"))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        if crate::ALL_CODECS && self.stream.codec == Codec::Mpegh {
            return self.mpeg_seek(to);
        }
        let need = to.saturating_sub(self.warm as u64);
        self.target = to;
        self.next = self.t.packets;
        (self.left, self.due) = (0, None);
        if need < self.end && (to < self.end || self.f.first < self.w.len()) {
            let found = match self.t.every {
                // Some encoders carry AudioPreRoll data which does not
                // reproduce the speech / eSBR history of continuous playback.
                // Feed the complete history, muted, and leave cancellation
                // and progress to the engine between individual packets.
                _ if self.stream.codec == Codec::Usac => Some(0),
                0 => {
                    let time = need * self.t.scale as u64 / self.stream.rate as u64;
                    let run = self.t.times.find(&mut self.w.src, 1, time)?;
                    run.map(|r| r.from[0] + (time - r.from[1]) / r.step[1])
                }
                n => Some(need / n as u64),
            };
            if let Some(i) = found {
                self.next = i as u32;
                self.f.go((self.f.first, self.end));
                let at = self.sample()?.map_or(self.end, |s| s.at);
                (self.next, self.left) = (i as u32, 0);
                return Ok(at.min(to));
            }
        }
        let mut from = (self.f.first, self.end);
        if self.f.zero.is_some() {
            let end = (self.w.len(), self.stream.start as u64 + self.stream.length());
            let near = (4096, 5 * self.stream.rate as u64);
            from = approach(from, end, need, near, 1 << 20, |mid, end| {
                let Some(place) = self.find_fragment(mid, end)? else { return Ok(None) };
                self.f.go((place, 0));
                Ok(self.next_fragment()?.then_some((place, self.f.at)))
            })?;
        }
        Ok(self.walk(from, need)?.min(to))
    }
}

/// QuickTime of 1999 to 2003 packed the index ("cmov"). Unpacked it goes on behind the end of the file; the packed one is hidden.
struct Unpacked<S> {
    src: S,
    /// Where the name of the packed index stands
    packed: u64,
    index: Vec<u8>,
}
/// No index of that time comes near this.
const INDEX: u64 = 4 << 20;
/// Where the packed index is, and the unpacked one
fn index(src: &mut dyn Source) -> Res<(u64, Vec<u8>)> {
    let w = &mut Window::new(src, 64);
    let (file, mut at) = (w.len(), 0);
    for _ in 0..1000 {
        let Some(a) = atom(w, at, file)? else { break };
        if &a.kind != b"moov" {
            at = a.end;
            continue;
        }
        let name = at + 4;
        let Some(c) = atom(w, a.at, a.end)?.filter(|c| &c.kind == b"cmov") else { break };
        let mut inner = c.at;
        while let Some(b) = atom(w, inner, c.end)? {
            if &b.kind == b"cmvd" && b.end >= b.at + 4 {
                let (len, n) = (number(w, b.at, 4)?, (b.end - b.at - 4).min(INDEX) as usize);
                let mut data = Vec::new();
                data.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
                data.resize(n, 0);
                w.src.read_full(b.at + 4, &mut data)?;
                return Ok((name, ft_image::zlib(&data, len.min(INDEX) as usize)?));
            }
            inner = b.end;
        }
        break;
    }
    Err(Error::Bad("no index"))
}
impl<S: Source> Source for Unpacked<S> {
    fn len(&self) -> u64 {
        self.src.len() + self.index.len() as u64
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        if let Some(from) = at.checked_sub(self.src.len()) {
            let b = self.index.get(from as usize..).unwrap_or(&[]);
            let n = b.len().min(buf.len());
            buf[..n].copy_from_slice(&b[..n]);
            return Ok(n);
        }
        let n = self.src.read_at(at, buf)?;
        for (i, b) in (self.packed..).zip(b"free") {
            if let Some(b2) = i.checked_sub(at).and_then(|i| buf[..n].get_mut(i as usize)) {
                *b2 = *b
            }
        }
        Ok(n)
    }
}
pub fn open(mut src: Box<dyn Source>, new: bool) -> Res<Box<dyn Demux>> {
    let mut m = match movie(&mut Window::new(&mut src, 8192), &mut Tags::default()) {
        Err(PACKED) => {
            let (packed, index) = index(&mut src)?;
            src = Box::new(Unpacked { src, packed, index });
            movie(&mut Window::new(&mut src, 8192), &mut Tags::default())?
        }
        m => m?,
    };
    if let Some(t) = ancient(&mut src, &mut m)? {
        return Ok(second::owned(src, t.0, t.1));
    }
    Ok(Box::new(Mp4::new(src, m, new)?.0))
}
fn ancient(src: &mut dyn Source, m: &mut Movie) -> Res<Option<second::Track>> {
    let (Some(old), Some(Ok(s))) = (m.track.old.take(), m.track.stream.clone()) else { return Ok(None) };
    m.track.chunks(old, src, &s).map(Some)
}
pub fn probe(src: &mut dyn Source, _name: &str) -> Res<Info> {
    match look(src) {
        Err(PACKED) => index(src).and_then(|(packed, index)| look(&mut Unpacked { src, packed, index })),
        r => r,
    }
}
fn look(src: &mut dyn Source) -> Res<Info> {
    let mut tags = Tags::default();
    let m = movie(&mut Window::new(&mut *src, 8192), &mut tags).and_then(|mut m| {
        if let Some((t, _)) = ancient(src, &mut m)? {
            let pcm = t.pcm.map_or(0, |f| f.bytes as u64 * f.channels as u64);
            let bytes = t.length() * if pcm > 0 { pcm } else { t.packet_bytes as u64 }
                / if pcm > 0 { 1 } else { t.packet_frames as u64 };
            return Ok(Err((t, bytes)));
        }
        Mp4::new(src, m, true).map(|m| Ok((m.0.stream, m.1)))
    });
    match m.map(|m| m.unwrap_or_else(|old| old)) {
        Ok((s, bytes)) => Ok(tags.finish(&s, bytes)),
        Err(Error::Io(e)) => Err(Error::Io(e)),
        Err(_) if tags.info.film => Ok(tags.info),
        Err(e) => Err(e),
    }
}
