// SPDX-License-Identifier: MIT
//! A frame window over one losslessly addressable PCM stream. Only packet
//! boundaries need alignment. Small repeat ranges are cached in source format.
use super::*;
use parse::{Loop, Time};

impl Edits {
    pub(super) fn apply(&self, mut inner: Box<dyn Demux>) -> Res<Box<dyn Demux>> {
        if !self.any() {
            return Ok(inner);
        }
        if inner.stream().codec != Codec::Pcm || inner.stream().start != 0 {
            return Err(MORE);
        }
        let original = inner.stream().loop_points();
        if self.single_pass || self.exact_body || self.passes.is_some() {
            inner.single_pass()?;
        }
        let input = inner.stream();
        let f = input.pcm.filter(pcm::known).ok_or(MORE)?;
        if input.loop_points().is_some() || input.channels != f.channels || input.packet_frames == 0 {
            // A pre-rendered repeat includes a fade. Do not stretch or trim
            // that fade when no exact finite replacement has been requested.
            return Err(MORE);
        }
        let stride = u32::from(f.bytes) * u32::from(f.channels);
        let room = (input.packet_bytes / stride).min(input.packet_frames);
        if room == 0 {
            return Err(BAD);
        }
        let rate = self.rate.unwrap_or(input.rate);
        let samples = |v: Option<Time>| v.map_or(0, |t| t.frames(rate));
        let original_len = input.frames.ok_or(MORE)?;
        let mut length = original_len;
        if let Some((back, time)) = self.trim {
            let n = time.frames(rate);
            if n == 0 {
                return Err(BAD);
            }
            length = if back { length.checked_sub(n).ok_or(BAD)? } else { length.min(n) };
        }
        let points = match self.points {
            Some(Loop::Whole) => Some((0, length)),
            Some(Loop::IfMissing) => Some(original.unwrap_or((0, length))),
            Some(Loop::Points(a, b)) => Some((a.frames(rate), b.map_or(original_len, |v| v.frames(rate)))),
            None if self.single_pass => None,
            None => original,
        };
        let mut body = self.body.map_or(length, |t| t.frames(rate));
        let mut repeat = None;
        if let Some((a, b)) = points {
            if b > original_len || a >= b.min(length) {
                return Err(BAD);
            }
            let b = b.min(length);
            let until = if let Some(n) = self.passes {
                // #l N #F plays intro + N passes + the original post-loop tail.
                let total = (b - a).checked_mul(u64::from(n)).and_then(|p| a.checked_add(p)).ok_or(BAD)?;
                body = total.checked_add(length - b).ok_or(BAD)?;
                total
            } else if self.exact_body {
                // #B stops at the requested instant, even within a pass.
                body
            } else {
                return Err(MORE);
            };
            if until > b {
                let cache = if b - a <= u64::from(room.min(16384 / stride)) {
                    zeros((b - a) as usize * stride as usize)?
                } else {
                    Vec::new()
                };
                repeat = Some(Repeat { a, b, until, cache, ready: false });
            }
        } else if self.passes.is_some() {
            return Err(MORE);
        }

        let first = samples(self.cut[0]);
        let end = body.checked_sub(samples(self.cut[1])).ok_or(BAD)?;
        let audible = if points.is_some() { end } else { end.min(length) };
        if first >= audible {
            return Err(BAD);
        }
        let begin = samples(self.pad[0]);
        let total = begin.checked_add(end - first).and_then(|n| n.checked_add(samples(self.pad[1]))).ok_or(BAD)?;
        if total > u64::from(rate) * 86_400 || total > i32::MAX as u64 {
            return Err(Error::TooBig);
        }
        let stop = begin + (audible - first);
        let mut stream = input.clone();
        stream.rate = rate;
        stream.frames = Some(total);
        stream.guess = total;
        // Reinterpret the same samples at the requested clock. Preserve
        // packet layout, endianness, valid bits and channel count.
        let silence = match f.kind {
            pcm::Kind::Unsigned => 0x80,
            pcm::Kind::MuLaw => 0xff,
            pcm::Kind::ALaw if begin > 0 || stop < total => return Err(MORE), // no exact zero code
            _ => 0,
        };
        Ok(Box::new(Window {
            source: Input { inner, next: 0, stride: stride as usize },
            stream,
            repeat,
            first,
            begin,
            stop,
            here: 0,
            room: u64::from(room),
            silence,
        }))
    }
}

struct Input {
    inner: Box<dyn Demux>,
    next: u64,
    stride: usize,
}

impl Input {
    // Seeking may land before the selected frame. Check the actual packet,
    // then discard only complete, interleaved frames up to the desired point.
    fn read(&mut self, want: u64, limit: u64, out: &mut [u8]) -> Res<usize> {
        if self.next != want {
            self.next = self.inner.seek(want)?;
        }
        let p = self.inner.next(out)?.ok_or(Error::Short)?;
        let end = p.at.checked_add(u64::from(p.frames)).ok_or(BAD)?;
        let t = self.inner.stream();
        if p.warm_up
            || p.at > want
            || end <= want
            || p.len > out.len()
            || p.frames as usize > out.len() / self.stride
            || p.len != p.frames as usize * self.stride
            || p.frames > t.packet_frames
            || p.len > t.packet_bytes as usize
        {
            return Err(BAD);
        }
        self.next = end;
        let n = (end - want).min(limit) as usize;
        let skip = (want - p.at) as usize * self.stride;
        if skip != 0 {
            out.copy_within(skip..skip + n * self.stride, 0);
        }
        Ok(n)
    }
}

struct Repeat {
    a: u64,
    b: u64,     // half-open source interval
    until: u64, // virtual position where the tail resumes, or exact stop
    cache: Vec<u8>,
    ready: bool,
}

impl Repeat {
    fn read(&mut self, source: &mut Input, pos: u64, limit: u64, out: &mut [u8]) -> Res<usize> {
        if pos < self.a {
            return source.read(pos, limit.min(self.a - pos), out);
        }
        if pos >= self.until {
            return source.read(self.b + (pos - self.until), limit, out);
        }
        let period = self.b - self.a;
        let phase = (pos - self.a) % period;
        let limit = limit.min(self.until - pos);
        if self.cache.is_empty() {
            return source.read(self.a + phase, limit.min(period - phase), out);
        }
        let stride = source.stride;
        if !self.ready {
            let mut filled = 0;
            while filled < period {
                let frames = source.read(self.a + filled, period - filled, out)?;
                let start = filled as usize * stride;
                let bytes = frames * stride;
                self.cache[start..start + bytes].copy_from_slice(&out[..bytes]);
                filled += frames as u64;
            }
            self.ready = true;
        }
        // Emit an aligned first period, then double the available run. A
        // one-frame loop costs logarithmic copies and one source read in total.
        let n = limit as usize;
        let size = n * stride;
        let skip = phase as usize * stride;
        let first = size.min(self.cache.len() - skip);
        out[..first].copy_from_slice(&self.cache[skip..skip + first]);
        let mut done = size.min(self.cache.len());
        out[first..done].copy_from_slice(&self.cache[..done - first]);
        while done < size {
            let count = (size - done).min(done);
            out.copy_within(..count, done);
            done += count;
        }
        Ok(n)
    }
}

struct Window {
    source: Input,
    stream: Stream,
    repeat: Option<Repeat>,
    first: u64,
    begin: u64,
    stop: u64,
    here: u64,
    room: u64,
    silence: u8,
}

impl Demux for Window {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.here = to.min(self.stream.length());
        Ok(self.here)
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let at = self.here;
        if at == self.stream.length() {
            return Ok(None);
        }
        if out.len() < self.stream.packet_bytes as usize {
            return Err(Error::TooBig);
        }
        let frames = if at < self.begin || at >= self.stop {
            let end = if at < self.begin { self.begin } else { self.stream.length() };
            let n = (end - at).min(self.room) as usize;
            out[..n * self.source.stride].fill(self.silence);
            n
        } else {
            let pos = self.first + (at - self.begin);
            let limit = (self.stop - at).min(self.room);
            if let Some(ref mut repeat) = self.repeat {
                repeat.read(&mut self.source, pos, limit, out)?
            } else {
                self.source.read(pos, limit, out)?
            }
        };
        self.here += frames as u64;
        Ok(Some(Packet { at, len: frames * self.source.stride, frames: frames as u32, warm_up: false }))
    }
}
