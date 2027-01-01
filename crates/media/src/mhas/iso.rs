// SPDX-License-Identifier: MIT
//! A single MPEG-H LC configuration in a regular ISO BMFF sample table.
//! mha1 stores raw frames. mhm1 stores one MHAS access unit in each sample.
use super::{atom, number, Atom, Mp4, Sample, Track};
use crate::{mhas, Codec, Packet, Stream};
use alloc::vec::Vec;
use ft_base::{Error, Res, Source, Window};

const BAD: Error = Error::Bad("MPEG-H sample table");
const MODE: Error = Error::Unsupported("MPEG-H sample entry");
const N: u64 = 1024;

#[derive(Default)]
pub(super) struct State {
    framed: bool,
    declared: u16,
    profile: u8,
    layout: u8,
    debt: u32,
    tables: u8,
    invalid: bool,
    media: Vec<(u64, u64)>,
}

impl State {
    pub(super) fn contains(&self, place: u64, len: u32) -> bool {
        let i = self.media.partition_point(|&(_, end)| end <= place);
        self.media.get(i).is_some_and(|&(start, end)| place >= start && u64::from(len) <= end - place)
    }
}

impl Track {
    // The legacy MP4 reader tolerates damaged tables. Only MPEG-H requires
    // a single set of complete tables wholly contained in their own boxes.
    pub(super) fn mpeg_bound(&mut self, a: Atom) {
        let (bit, t, inline) = match &a.kind {
            b"stts" => (1, &self.times.table, false),
            b"stsc" => (2, &self.chunks.table, false),
            b"stco" | b"co64" => (4, &self.places, false),
            b"stsz" | b"stz2" => (8, &self.sizes, self.fixed != 0),
            b"stsd" | b"mdhd" | b"elst" => {
                let bit = if &a.kind == b"stsd" {
                    16
                } else if &a.kind == b"mdhd" {
                    32
                } else {
                    64
                };
                self.mh.invalid |= self.mh.tables & bit != 0;
                self.mh.tables |= bit;
                return;
            }
            b"ctts" => {
                self.mh.invalid = true;
                return;
            }
            _ => return,
        };
        let need = if inline { 0 } else { u64::from(t.rows) * u64::from(t.wide) };
        self.mh.invalid |= self.mh.tables & bit != 0 || t.at.checked_add(need) != Some(a.end);
        self.mh.tables |= bit;
    }

    pub(super) fn mpeg_entry<S: Source>(
        &mut self,
        w: &mut Window<S>,
        e: Atom,
        version: u16,
        declared: u16,
        mut s: Stream,
    ) -> Res<Stream> {
        if version != 0 || e.end < e.at + 28 || number(w, e.at + 6, 2)? != 1 {
            return Err(MODE);
        }
        let mut state = State {
            framed: &e.kind == b"mhm1",
            declared,
            tables: self.mh.tables,
            invalid: self.mh.invalid,
            ..State::default()
        };
        let mut at = e.at + 28;
        let mut boxes = 0;
        while at < e.end {
            let a = atom(w, at, e.end)?.ok_or(BAD)?;
            boxes += 1;
            if boxes > 32 {
                return Err(MODE);
            }
            match &a.kind {
                b"mhaC" => {
                    if state.profile != 0 || !(5..=81).contains(&(a.end - a.at)) {
                        return Err(BAD);
                    }
                    let b = w.get(a.at, (a.end - a.at) as usize)?;
                    if b[0] != 1
                        || !matches!(b[1], 0x0b | 0x0c)
                        || usize::from(u16::from_be_bytes([b[3], b[4]])) != b.len() - 5
                    {
                        return Err(MODE);
                    }
                    state.profile = b[1];
                    state.layout = b[2];
                    s.extra.extend_from_slice(&b[5..]);
                }
                b"btrt" | b"free" | b"skip" => {}
                // The Ittiam reference writer emits a four-byte placeholder here.
                b"m4ds" if a.end - a.at == 4 && w.get(a.at, 4)? == b"NULL" => {}
                _ => return Err(MODE),
            }
            at = a.end;
        }
        if !state.framed && s.extra.is_empty() {
            return Err(BAD);
        }
        self.mh = state;
        self.every = N as u32;
        s.codec = Codec::Mpegh;
        Ok(s)
    }

    pub(super) fn mpeg_tables(&mut self, src: &mut dyn Source) -> Res<u64> {
        if self.mh.invalid
            || self.mh.tables & 63 != 63
            || self.packets == 0
            || self.places.rows == 0
            || self.packets != self.sizes.rows
            || !matches!(self.size_bits, 8 | 16 | 32)
            || !(1..=4096).contains(&self.chunks.table.rows)
            || !(1..=1024).contains(&self.times.table.rows)
        {
            return Err(BAD);
        }
        let mut units = 0u64;
        for i in 0..self.times.table.rows {
            let mut row = self.times.table.row(src, i)?;
            let count = u64::from(row.u32be()?);
            if count == 0 || row.u32be()? != N as u32 {
                return Err(MODE);
            }
            units += count;
        }
        if units != u64::from(self.packets) {
            return Err(BAD);
        }
        // Every chunk uses the same description, including those after a seek.
        let mut first = 1;
        let mut count = 0u64;
        let mut total = 0u64;
        for i in 0..self.chunks.table.rows {
            let mut row = self.chunks.table.row(src, i)?;
            let chunk = row.u32be()?;
            let n = row.u32be()?;
            if n == 0
                || row.u32be()? != 1
                || chunk > self.places.rows
                || (if i == 0 { chunk != 1 } else { chunk <= first })
            {
                return Err(BAD);
            }
            total += u64::from(chunk - first) * count;
            first = chunk;
            count = u64::from(n);
        }
        total += u64::from(self.places.rows - first + 1) * count;
        if total != units {
            return Err(BAD);
        }
        Ok(units * N)
    }
}

impl<S: Source> Mp4<S> {
    pub(super) fn mpeg_prepare(&mut self, scale: u32) -> Res<()> {
        // Locate media extents by jumping over payloads. A sample may not
        // cross a box boundary or read bytes from an index or cover image.
        let mut at = 0;
        let file = self.w.len();
        for _ in 0..1024 {
            if at == file {
                break;
            }
            let a = atom(&mut self.w, at, file)?.ok_or(BAD)?;
            let size = match number(&mut self.w, at, 4)? {
                0 => file - at,
                1 => number(&mut self.w, at + 8, 8)?,
                n => n,
            };
            if size != a.end - at {
                return Err(BAD);
            }
            match &a.kind {
                b"moof" => return Err(Error::Unsupported("fragmented MPEG-H")),
                b"mdat" => {
                    if self.t.mh.media.len() == 64 {
                        return Err(Error::TooBig);
                    }
                    self.t.mh.media.try_reserve(1).map_err(|_| Error::NoMemory)?;
                    self.t.mh.media.push((a.at, a.end));
                }
                _ => {}
            }
            at = a.end;
        }
        if at != file {
            return Err(Error::TooBig);
        }
        let first = self.sample()?.ok_or(BAD)?;
        if first.size as usize > mhas::MAX {
            return Err(Error::TooHeavy);
        }
        let desc = &self.t.mh;
        let extra = &self.stream.extra;
        let mut stream = if extra.is_empty() && desc.framed {
            // mhm1 can omit mhaC when the first sample carries the configuration.
            mhas::configured(self.w.get(first.place, first.size as usize)?)?.0
        } else if desc.framed && extra.starts_with(b"\xc0\x01\xa5") {
            let (s, used) = mhas::configured(extra)?;
            if used != extra.len() {
                return Err(BAD);
            }
            s
        } else {
            mhas::setup(extra)?
        };
        if desc.profile != 0 && desc.profile != stream.extra[0]
            || desc.layout != 0 && desc.layout != stream.channels
            || !matches!(desc.declared, 0 | 2) && desc.declared != u16::from(stream.channels)
            || self.stream.rate != 0 && self.stream.rate != stream.rate
            || self.t.scale != stream.rate
            || self.t.time != self.end
        {
            return Err(MODE);
        }
        // The reference MHA1/MHM1 writer marks the complete coded duration
        // with media_time=1600. Its reference decoder applies only the speaker
        // delay, as for standalone MHAS. Other edits require a separate clock.
        if let Some((length, from)) = self.t.edit {
            if scale == 0
                || u128::from(length) * u128::from(stream.rate) != u128::from(self.end) * u128::from(scale)
                || !matches!(from, 0 | 1600) && from != u64::from(stream.start)
            {
                return Err(Error::Unsupported("MPEG-H edit list"));
            }
        }
        stream.guess = self.end - u64::from(stream.start);
        stream.frames = Some(stream.guess);
        self.stream = stream;
        self.mpeg_body(&first, None)?;
        for _ in 1..self.t.packets.min(8) {
            let sample = self.sample()?.ok_or(BAD)?;
            self.mpeg_body(&sample, None)?;
        }
        self.mpeg_reset(0);
        Ok(())
    }

    fn mpeg_body(&mut self, s: &Sample, out: Option<&mut [u8]>) -> Res<(usize, bool)> {
        if s.size as usize > mhas::MAX {
            return Err(Error::TooHeavy);
        }
        let data = self.w.get(s.place, s.size as usize)?;
        let state = &mut self.t.mh;
        let (body, independent, next) = mhas::sample(&self.stream, state.framed, data, s.at == 0, state.debt)?;
        if let Some(out) = out {
            out.get_mut(..body.len()).ok_or(Error::Short)?.copy_from_slice(body);
        }
        state.debt = next;
        Ok((body.len(), independent))
    }

    fn mpeg_reset(&mut self, i: u32) {
        self.next = i;
        self.left = 0;
        self.due = None;
        self.t.mh.debt = 0;
    }

    pub(super) fn mpeg_next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let sample = match self.due.take() {
            Some(s) => s,
            None => match self.sample()? {
                Some(s) => s,
                None => return Ok(None),
            },
        };
        match self.mpeg_body(&sample, Some(out)) {
            Ok((len, _)) => {
                Ok(Some(Packet { len, at: sample.at, frames: N as u32, warm_up: sample.at + N <= self.target }))
            }
            Err(e) => {
                self.due = Some(sample);
                Err(e)
            }
        }
    }

    pub(super) fn mpeg_seek(&mut self, to: u64) -> Res<u64> {
        self.target = to;
        if to >= self.end {
            self.mpeg_reset(self.t.packets);
            return Ok(self.end);
        }
        // Inspect a bounded window immediately before the required history.
        // The bitstream's independence flags also work without an stss box.
        let want = (to.saturating_sub(mhas::warm(&self.stream)) / N) as u32;
        let mut anchor = 0;
        if want > 0 {
            self.mpeg_reset(want.saturating_sub(64));
            while self.next <= want {
                let sample = self.sample()?.ok_or(BAD)?;
                if self.mpeg_body(&sample, None)?.1 {
                    anchor = self.next - 1;
                }
            }
        }
        self.mpeg_reset(anchor);
        Ok(u64::from(anchor) * N)
    }
}

#[cfg(all(test, ft_all_codecs))]
#[path = "iso_tests.rs"]
mod tests;
