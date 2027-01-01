// SPDX-License-Identifier: MIT
//! Monophonic phone formats. Parse once, no interpreter or memory growth while playing.
//! A ringing device, light or vibrator command never has a hardware side effect.
use super::*;
use ft_base::room::zeros;
mod ott;
mod text;
const RATE: u32 = 32728;
const BATCH: u32 = 1024;
const MAX_STEPS: usize = 4096;
const BAD: Error = Error::Bad("ringtone");
const LIMIT: u32 = 10 * 60 * RATE;

pub(super) fn known(path: &str) -> bool {
    let Some((_, ext)) = path.rsplit_once('.') else { return false };
    ending(ext)
}

pub(super) fn ending(ext: &str) -> bool {
    ["rtttl", "rttl", "rtx", "imy", "imelody", "emy", "ott"].iter().any(|s| ext.eq_ignore_ascii_case(s))
}
#[derive(Clone, Copy)]
struct Step {
    end: u32,
    held: u32,
    pitch: u8, // semitones above C-1
    volume: u8,
}

struct Score {
    title: String,
    author: String,
    steps: Vec<Step>,
    clock: u64, // samples in Q16, rounded only at event boundaries
    bpm: u16,
    volume: u8,
    style: u8,
}
impl Score {
    fn position(&self) -> u32 {
        ((self.clock + 32768) >> 16) as u32
    }
    fn push(&mut self, pitch: Option<i16>, duration: u8, modifier: u8) -> Res<()> {
        if self.steps.len() >= MAX_STEPS {
            return Err(Error::TooBig);
        }
        if !(20..=900).contains(&self.bpm) || duration > 6 || pitch.is_some_and(|p| !(12..=131).contains(&p)) {
            return Err(BAD);
        }
        let (mul, div) = match modifier {
            0 => (1, 1),
            1 => (3, 2),
            2 => (7, 4),
            3 => (2, 3),
            _ => return Err(BAD),
        };
        let denominator = self.bpm as u64 * (1u64 << duration) * div;
        let from = self.position();
        self.clock += ((RATE as u64 * 240 * mul << 16) + denominator / 2) / denominator;
        let end = self.position();
        if end <= from || end > LIMIT {
            return Err(Error::TooBig);
        }
        let n = end - from;
        let held = match self.style {
            0 => n * 20 / 21,
            1 => n,
            2 => n / 2,
            _ => return Err(BAD),
        };
        self.steps.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.steps.push(Step { end, held, pitch: pitch.unwrap_or(0) as u8, volume: self.volume });
        Ok(())
    }
    fn read(s: &mut dyn Source, path: &str) -> Res<Self> {
        let n = s.len();
        let data = second::bytes(s, 0, n, 32 << 10)?;
        let mut score = Self {
            title: String::new(),
            author: String::new(),
            steps: Vec::new(),
            clock: 0,
            bpm: 120,
            volume: 12,
            style: 0,
        };
        let ext = path.rsplit_once('.').ok_or(BAD)?.1;
        if ext.eq_ignore_ascii_case("ott") {
            ott::read(&data, &mut score)?;
        } else {
            text::read(&data, ext, &mut score)?;
        }
        if score.steps.is_empty() {
            return Err(BAD);
        }
        Ok(score)
    }
    fn stream(&self) -> Res<Stream> {
        let mut t = second::stream(Codec::Pcm, RATE, 1, 32, Some(self.position() as u64), BATCH, BATCH * 4)?;
        t.pcm = Some(pcm::Format { kind: pcm::Kind::Int, bytes: 4, channels: 1, big_endian: false });
        Ok(t)
    }
}
pub(super) fn probe(s: &mut dyn Source, name: &str) -> Res<Info> {
    let mut score = Score::read(s, name)?;
    let mut info = second::told(&score.stream()?, 0, Info::default());
    info.title = core::mem::take(&mut score.title);
    info.artist = core::mem::take(&mut score.author);
    Ok(info)
}

const WAVE: usize = 512;
const HARMONICS: usize = 8;
// Eight one-cycle tables, with upper partials removed for higher notes.
// Start phases are derived from the decoded position, including after a jump.
struct Synth {
    stream: Stream,
    steps: Vec<Step>,
    tables: Vec<i16>,
    notes: Vec<(u32, usize)>,
    pos: u32,
    current: usize,
}
pub(super) fn open(mut s: Box<dyn Source>, name: &str) -> Res<Box<dyn Demux>> {
    let score = Score::read(&mut *s, name)?;
    let stream = score.stream()?;
    let mut tables: Vec<i16> = zeros(WAVE * HARMONICS)?;
    for k in 0..WAVE {
        let phase = core::f64::consts::TAU * k as f64 / WAVE as f64;
        let mut sum = 0.;
        for j in 0..HARMONICS {
            let partial = (2 * j + 1) as f64;
            sum += libm::sin(phase * partial) / (partial * partial);
            // Sum of absolute partial weights is less than pi^2 / 8.
            tables[j * WAVE + k] = libm::round(sum * 25_500.) as i16;
        }
    }
    let mut notes: Vec<(u32, usize)> = zeros(132)?;
    for (n, slot) in notes.iter_mut().enumerate().skip(12) {
        let hz = 440. * libm::exp2((n as f64 - 69.) / 12.);
        let step = libm::round(hz * 4294967296. / RATE as f64) as u32;
        let last = (0..HARMONICS).take_while(|j| (2 * j + 1) as f64 * hz < 15000.).count().saturating_sub(1);
        *slot = (step, last * WAVE);
    }
    Ok(Box::new(Synth { stream, steps: score.steps, tables, notes, pos: 0, current: 0 }))
}
impl Demux for Synth {
    fn stream(&self) -> &Stream {
        &self.stream
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        let start = self.pos;
        let frames = (self.stream.length() as u32 - start).min(BATCH);
        if frames == 0 {
            return Ok(None);
        }
        let len = frames as usize * 4;
        let dst = out.get_mut(..len).ok_or(Error::Short)?;
        while self.pos < start + frames {
            let step = self.steps[self.current];
            let from = if self.current == 0 { 0 } else { self.steps[self.current - 1].end };
            let (delta, base) = self.notes[step.pitch as usize];
            let stop = step.end.min(start + frames);
            let begin = self.pos - start;
            let mut phase = delta.wrapping_mul(self.pos - from);
            let wave = &self.tables[base..base + WAVE];
            for bytes in dst[begin as usize * 4..(stop - start) as usize * 4].chunks_exact_mut(4) {
                let p = self.pos - from;
                let value = if step.pitch == 0 || p >= step.held || step.volume == 0 {
                    0
                } else {
                    // Interpolate with 12 fractional bits. A short ramp on each edge prevents clicks.
                    let i = (phase >> 23) as usize;
                    let a = wave[i] as i32;
                    let b = wave[(i + 1) & (WAVE - 1)] as i32;
                    let interp = a + (((b - a) * ((phase >> 11) & 4095) as i32) >> 12);
                    let rise = p.min(64) as i32;
                    let fall = (step.held - 1 - p).min(128) as i32;
                    let envelope = (rise * 2).min(fall);
                    interp * (step.volume as i32 * 32) * envelope
                };
                bytes.copy_from_slice(&value.to_le_bytes());
                self.pos += 1;
                phase = phase.wrapping_add(delta);
            }
            if self.pos == step.end {
                self.current += 1;
            }
        }
        second::packet(len, start as u64, frames)
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        self.pos = to.min(self.stream.length()) as u32;
        self.current = self.steps.partition_point(|s| s.end <= self.pos);
        Ok(self.pos as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{sync::Arc, vec};

    fn parse(bytes: &[u8], path: &str) -> Res<Score> {
        Score::read(&mut &bytes[..], path)
    }
    fn render(input: &[u8], name: &str) -> Vec<u8> {
        let info = crate::probe(&mut &input[..], name).unwrap();
        assert_eq!(info.rate, RATE);
        let mut reader = crate::open(Box::new(Arc::new(input.to_vec())), name).unwrap();
        let mut block = vec![0; reader.stream().packet_bytes as usize];
        let mut pcm = Vec::new();
        while let Some(p) = reader.next(&mut block).unwrap() {
            assert_eq!(p.at as usize, pcm.len() / 4);
            pcm.extend_from_slice(&block[..p.len]);
        }
        assert_eq!(Some(pcm.len() as u64 / 4), reader.stream().frames);
        for n in [0, 63, pcm.len() / 9, pcm.len() / 4 - 2, 1, pcm.len() / 4] {
            let pos = reader.seek(n as u64).unwrap();
            assert_eq!(pos, n as u64);
            if let Some(p) = reader.next(&mut block).unwrap() {
                assert_eq!(&block[..p.len], &pcm[n * 4..n * 4 + p.len]);
            } else {
                assert_eq!(n * 4, pcm.len());
            }
        }
        pcm
    }
    #[test]
    fn equal_pitch_and_duration_across_three_notations() {
        // An isolated diagnostic tone. Tests deliberately contain no song fragments.
        let a = render(b"Test:d=4,o=4,b=120:a", "test.RTTTL");
        let b = render(b"BEGIN:IMELODY\r\nVERSION:1.2\r\nBEAT:120\r\nMELODY:*3a2\r\nEND:IMELODY\r\n", "test.imy");
        let c = render(b"A", "test.emy");
        assert_eq!(a.len() / 4, RATE as usize / 2);
        assert!(a == b && a == c);
        let mono: Vec<_> = a.chunks_exact(4).map(|s| i32::from_le_bytes(s.try_into().unwrap())).collect();
        assert_eq!(mono[0], 0);
        assert!(mono.iter().all(|x| x.unsigned_abs() < i32::MAX as u32));
        let rises = mono.windows(2).filter(|x| x[0] <= 0 && x[1] > 0).count();
        assert!((209..=210).contains(&rises), "{rises}");
    }
    #[test]
    fn fractions_repeat_and_folding() {
        let i = parse(
            b"BEGIN:IMELODY\nNAME:Test\nSTYLE:S2\nBEAT:100\nMELODY: (vibeonr3;\n ledoff@2V-)\nEND:IMELODY",
            "x.imy",
        )
        .unwrap();
        assert_eq!((i.steps.len(), i.title.as_str()), (3, "Test"));
        assert_eq!(i.steps[2].volume, 10);
        assert_eq!(i.position(), (RATE * 3 + 2) / 5);
        let i = parse(b"Test:d=8,o=5,b=123:p.,p.", "x.rttl").unwrap();
        assert_eq!(i.position(), (RATE * 90 + 61) / 123);
        let i = parse(b"MELODY:*1a5a5", "x.imy").unwrap();
        assert_eq!((i.steps[0].pitch, i.steps[1].pitch), (45, 81));
    }
    fn binary(references: bool) -> Vec<u8> {
        let mut b = Vec::new();
        let mut cursor = 0;
        let mut push = |v: u8, n: u8| {
            for k in (0..n).rev() {
                if cursor % 8 == 0 {
                    b.push(0u8);
                }
                b[cursor / 8] |= (v >> k & 1) << (7 - cursor % 8);
                cursor += 1;
            }
        };
        for (v, n) in [
            (2, 8),
            (0x4a, 8),
            (0x1d, 7),
            (1, 3),
            (0, 4),
            (2, 8),
            (0, 3),
            (0, 2),
            (0, 4),
            (2, 8),
            (4, 3),
            (14, 5),
            (1, 3),
            (0, 4),
            (2, 3),
            (0, 2),
            (0, 3),
            (references as u8, 2),
            (0, 4),
            (0, 8),
        ] {
            push(v, n);
        }
        b.push(0);
        b
    }
    #[test]
    fn binary_pattern_reference_and_rejections() {
        let bytes = binary(false);
        let i = parse(&bytes, "test.ott").unwrap();
        assert_eq!(i.position(), (RATE * 120 + 62) / 125);
        assert_eq!(i.steps.len(), 2);
        for size in 0..bytes.len() {
            assert!(parse(&bytes[..size], "x.ott").is_err());
        }
        assert!(parse(&binary(true), "x.ott").is_err());
        assert!(parse(b"PK\x03\x04", "x.ott").is_err());
    }
    #[test]
    fn bad_commands_are_bounded() {
        for s in [
            b"MELODY:(r4@0)".as_slice(),
            b"MELODY:(r4@999)",
            b"MELODY:((*4a3@2)@5)",
            b"MELODY:vibeon",
            b"MELODY:*9c4",
            b"VOLUME:V16\nMELODY:r4",
            b"MELODY:r8",
            b"MELODY:(@1)",
        ] {
            assert!(parse(s, "x.imy").is_err(), "{s:?}");
        }
        for s in [b"r:d=0:p".as_slice(), b"r:o=18:p", b"r:b=0:p", b"r:l=999:p", b"r:d=4:oops"] {
            assert!(parse(s, "x.rtttl").is_err());
        }
        assert!(parse(&vec![b'p'; 4097], "x.emy").is_err());
    }
}
