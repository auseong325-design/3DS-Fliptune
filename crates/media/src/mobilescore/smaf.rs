// SPDX-License-Identifier: MIT
//! SMAF score tracks with an ordinary GM bank. Handset-specific patches,
//! mixed sampled audio and unsupported setup messages fail before playback.
use super::*;

fn crc(bytes: &[u8]) -> u16 {
    let mut state = 0xffffu16;
    for &byte in bytes {
        state ^= u16::from(byte) << 8;
        for _ in 0..8 {
            state = if state & 0x8000 == 0 { state << 1 } else { (state << 1) ^ 0x1021 };
        }
    }
    !state
}

struct Bits<'a> {
    bytes: &'a [u8],
    bit: usize,
}
impl Bits<'_> {
    fn bit(&mut self) -> Res<u16> {
        let v = self.bytes.get(self.bit >> 3).ok_or(Error::Short)?;
        let b = (v >> (7 - (self.bit & 7))) & 1;
        self.bit += 1;
        Ok(u16::from(b))
    }
}

/// The prefix tree is serialized in preorder. Keep both its nodes and the
/// pending branches off the hardware stack. No recursion or code generation.
fn inflate(raw: &[u8]) -> Res<Vec<u8>> {
    let mut r = Reader(raw);
    let size = r.long()?;
    if size == 0 || size > LIMIT {
        return Err(Error::TooBig);
    }
    let mut bits = Bits { bytes: r.0, bit: 0 };
    let mut nodes = Vec::<[u16; 2]>::new();
    let mut pending = Vec::<(usize, usize)>::new();
    nodes.try_reserve_exact(256).map_err(|_| Error::NoMemory)?;
    pending.try_reserve_exact(256).map_err(|_| Error::NoMemory)?;
    // Node zero is the top-level holder. Leaves are direct octets. All
    // internal nodes are numbered from 257 and only refer to newer nodes.
    nodes.push([0; 2]);
    pending.push((0, 0));
    while let Some((parent, branch)) = pending.pop() {
        if bits.bit()? == 0 {
            let mut byte = 0;
            for _ in 0..8 {
                byte = byte * 2 + bits.bit()?;
            }
            nodes[parent][branch] = byte;
        } else {
            if nodes.len() == 256 {
                return Err(BAD);
            }
            let next = nodes.len();
            nodes[parent][branch] = 256 + next as u16;
            nodes.push([0; 2]);
            pending.push((next, 1));
            pending.push((next, 0));
        }
    }
    let mut decoded = Vec::new();
    decoded.try_reserve_exact(size as usize).map_err(|_| Error::NoMemory)?;
    for _ in 0..size {
        let mut value = nodes[0][0];
        while value > 255 {
            value = nodes[usize::from(value - 256)][usize::from(bits.bit()?)];
        }
        decoded.push(value as u8);
    }
    if bits.bit.div_ceil(8) != bits.bytes.len() {
        return Err(BAD);
    }
    Ok(decoded)
}

fn ticks(r: &mut Reader<'_>, handy: bool) -> Res<u32> {
    if handy {
        let first = r.byte()?;
        if first < 128 {
            return Ok(u32::from(first));
        }
        return Ok(((u32::from(first & 127) + 1) << 7) | u32::from(r.seven()?));
    }
    let mut n = 0;
    for _ in 0..4 {
        let b = r.byte()?;
        n = (n << 7) | u32::from(b & 127);
        if b < 128 {
            return Ok(n);
        }
    }
    Err(BAD)
}
fn base(u: u8) -> Res<u32> {
    match u {
        0 => Ok(1),
        1 => Ok(2),
        2 => Ok(4),
        3 => Ok(5),
        0x10 => Ok(10),
        0x11 => Ok(20),
        0x12 => Ok(40),
        0x13 => Ok(50),
        _ => Err(UNSUPPORTED),
    }
}
fn time(ms: u32) -> Res<u32> {
    if ms > 600000 {
        return Err(Error::TooBig);
    }
    Ok(((u64::from(ms) * u64::from(RATE) + 500) / 1000) as u32)
}
fn advance(r: &mut Reader<'_>, handy: bool, start: u32, unit: u32) -> Res<u32> {
    ticks(r, handy)?.checked_mul(unit).and_then(|n| start.checked_add(n)).ok_or(Error::TooBig)
}

#[derive(Clone, Copy)]
struct Voice {
    output: Option<u8>,
    rhythm: bool,
    velocity: u8,
    program: u8,
    shift: i16,
}

impl Voice {
    const NEW: Self = Self { output: None, rhythm: false, velocity: 64, program: 0, shift: 0 };
    fn assign(&mut self, used: &mut u16) -> Res<u8> {
        if let Some(ch) = self.output {
            return Ok(ch);
        }
        let ch = (0..16).find(|&i| self.rhythm == (i == 9) && *used & (1 << i) == 0).ok_or(UNSUPPORTED)?;
        self.output = Some(ch);
        *used |= 1 << ch;
        Ok(ch)
    }
    fn bank(&mut self, rhythm: bool) -> Res<()> {
        if self.output.is_some() && rhythm != self.rhythm {
            return Err(UNSUPPORTED);
        }
        self.rhythm = rhythm;
        Ok(())
    }
    fn program(&mut self, score: &mut Score, used: &mut u16, at: u32, val: u8, handy: bool) -> Res<()> {
        self.program = val;
        if self.rhythm && handy {
            return Ok(());
        }
        if self.rhythm && val != 0 {
            return Err(UNSUPPORTED);
        }
        score.push(at, 0xc0 | self.assign(used)?, val, 0)
    }
}

fn mobile(
    r: &mut Reader<'_>,
    voices: &mut [Voice; 16],
    score: &mut Score,
    used: &mut u16,
    ms: u32,
    gate: u32,
) -> Res<bool> {
    let at = time(ms)?;
    let status = r.byte()?;
    let v = &mut voices[usize::from(status & 15)];
    match status {
        0x80..=0x9f => {
            let key = r.seven()?;
            if status >= 0x90 {
                v.velocity = r.seven()?;
            }
            let end = time(advance(r, false, ms, gate)?)?;
            if end > at && v.velocity != 0 {
                score.note(at, end, v.assign(used)?, key, v.velocity)?;
            }
        }
        0xb0..=0xbf => {
            let cc = r.seven()?;
            let val = r.seven()?;
            match (cc, val) {
                (0, 0) | (32, 0) => (),
                (0, 124) => v.bank(false)?,
                (0, 125) => v.bank(true)?,
                (1 | 6 | 7 | 10 | 11 | 38 | 64 | 100 | 101 | 120 | 121 | 123, _) => {
                    score.push(at, 0xb0 | v.assign(used)?, cc, val)?;
                }
                _ => return Err(UNSUPPORTED),
            }
        }
        0xc0..=0xcf => v.program(score, used, at, r.seven()?, false)?,
        0xe0..=0xef => score.push(at, 0xe0 | v.assign(used)?, r.seven()?, r.seven()?)?,
        0xff => match r.byte()? {
            0x00 => (),
            0x2f if r.byte()? == 0 => return Ok(true),
            _ => return Err(UNSUPPORTED),
        },
        _ => return Err(UNSUPPORTED),
    }
    Ok(false)
}

fn handy(
    r: &mut Reader<'_>,
    voices: &mut [Voice; 16],
    score: &mut Score,
    used: &mut u16,
    ms: u32,
    gate: u32,
) -> Res<bool> {
    let at = time(ms)?;
    let b = r.byte()?;
    if b == 255 {
        return match r.byte()? {
            0 => Ok(false),
            0x2f if r.byte()? == 0 => Ok(true),
            _ => Err(UNSUPPORTED),
        };
    }
    if b != 0 {
        let v = &mut voices[usize::from(b >> 6)];
        let end = time(advance(r, true, ms, gate)?)?;
        if end > at {
            let note = if v.rhythm {
                if !(35..=81).contains(&v.program) {
                    return Err(UNSUPPORTED);
                }
                v.program
            } else {
                let key = i16::from(36 + (b >> 4 & 3) * 12 + (b & 15)) + v.shift;
                if !(0..=127).contains(&key) {
                    return Err(BAD);
                }
                key as u8
            };
            score.note(at, end, v.assign(used)?, note, 127)?;
        }
        return Ok(false);
    }
    let sub = r.byte()?;
    if sub == 0 {
        return if r.byte()? == 0 { Ok(true) } else { Err(BAD) };
    }
    let v = &mut voices[usize::from(sub >> 6)];
    let val = sub & 15;
    let (control, data) = match (sub >> 4) & 3 {
        0 if (1..=14).contains(&val) => (11, if val == 1 { 0 } else { val * 8 + 15 }),
        1 if (1..=14).contains(&val) => (4, val * 8),
        2 if (1..=14).contains(&val) => {
            (1, [0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 96, 112, 127][usize::from(val - 1)])
        }
        3 => match (val, r.byte()?) {
            (0, x @ 0..=127) => {
                v.program(score, used, at, x, true)?;
                return Ok(false);
            }
            (1, x @ (0 | 128)) => {
                v.bank(x == 128)?;
                return Ok(false);
            }
            (2, x @ (0..=4 | 0x81..=0x84)) => {
                v.shift = i16::from(x & 127) * if x > 127 { -12 } else { 12 };
                return Ok(false);
            }
            (3, x @ 0..=127) => (1, x),
            (4 | 7 | 10 | 11, x @ 0..=127) => (val, x),
            _ => return Err(UNSUPPORTED),
        },
        _ => return Err(BAD),
    };
    let ch = v.assign(used)?;
    if control == 4 {
        score.push(at, 0xe0 | ch, 0, data)?;
    } else {
        score.push(at, 0xb0 | ch, control, data)?;
    }
    Ok(false)
}

fn track(score: &mut Score, data: &[u8], used: &mut u16) -> Res<()> {
    let mut r = Reader(data);
    let kind = r.byte()?;
    if kind > 2 || r.byte()? != 0 {
        return Err(UNSUPPORTED);
    }
    let duration = base(r.byte()?)?;
    let gate = base(r.byte()?)?;
    let hps = kind == 0;
    let statuses = r.bytes(if hps { 2 } else { 16 })?;
    let mut voices = [Voice::NEW; 16];
    for (i, v) in voices.iter_mut().take(if hps { 4 } else { 16 }).enumerate() {
        let status = if hps { statuses[i / 2] >> (4 * (1 - i % 2)) } else { statuses[i] };
        v.rhythm = status & 3 == 3 || !hps && i == 9 && status & 3 == 0;
    }
    let mut seq = None;
    while !r.0.is_empty() {
        let (id, contents) = r.chunk()?;
        match id {
            b"Mtsq" if seq.is_none() => seq = Some(contents),
            b"MspI" => (), // Seek/phrase directory. Only continuous streams are accepted.
            b"Mtsu" if contents.is_empty() => (),
            b"Mtsu"
                if !hps
                    && matches!(contents, b"\xf0\x05\x7e\x7f\x09\x01\xf7" | b"\xf0\x06\x43\x79\x06\x7f\x7f\xf7") =>
            {
                ()
            }
            b"Mtsu" if hps && contents == b"\xff\xf0\x05\x7e\x7f\x09\x01\xf7" => (),
            _ => return Err(UNSUPPORTED),
        }
    }
    let data = seq.ok_or(BAD)?;
    let plain;
    let mut stream = if kind == 1 {
        plain = inflate(data)?;
        Reader(&plain)
    } else {
        Reader(data)
    };
    let mut ms = 0;
    while !stream.0.is_empty() {
        ms = advance(&mut stream, hps, ms, duration)?;
        let ended = if hps {
            handy(&mut stream, &mut voices, score, used, ms, gate)?
        } else {
            mobile(&mut stream, &mut voices, score, used, ms, gate)?
        };
        if ended {
            if !stream.0.is_empty() {
                return Err(BAD);
            }
            score.end = score.end.max(time(ms)?);
            return Ok(());
        }
    }
    Err(Error::Short)
}

fn field(song: &mut Score, tag: &[u8], data: &[u8], enc: Charset) -> Res<()> {
    match tag {
        b"ST" => song.title = label(data, enc)?,
        b"AN" => song.artist = label(data, enc)?,
        b"AR" if song.artist.is_empty() => song.artist = label(data, enc)?,
        _ => (),
    }
    Ok(())
}

pub(super) fn read(score: &mut Score, raw: &[u8], data: &[u8]) -> Res<()> {
    let n = data.len().checked_sub(2).ok_or(Error::Short)?;
    if crc(&raw[..raw.len() - 2]) != u16::from_be_bytes([data[n], data[n + 1]]) {
        return Err(BAD);
    }
    let mut file = Reader(&data[..n]);
    let (mut tracks, mut used, mut chunks) = (0u16, 0u16, 0);
    let mut charset = Charset::Cp932;
    while !file.0.is_empty() {
        chunks += 1;
        if chunks > 64 {
            return Err(Error::TooBig);
        }
        let (id, payload) = file.chunk()?;
        match id {
            [b'M', b'T', b'R', index @ 0..=15] => {
                let bit = 1 << *index;
                if tracks & bit != 0 {
                    return Err(BAD);
                }
                tracks |= bit;
                track(score, payload, &mut used)?;
            }
            b"CNTI" if payload.len() >= 5 => {
                charset = match payload[2] {
                    0 | 1 => Charset::Cp932,
                    _ => Charset::Cp1252,
                };
                for item in payload[5..].split(|&x| x == b',') {
                    if item.len() >= 3 && item[2] == b':' {
                        field(score, &item[..2], &item[3..], charset)?;
                    }
                }
            }
            b"OPDA" => {
                let mut opt = Reader(payload);
                while !opt.0.is_empty() {
                    let (tag, values) = opt.chunk()?;
                    if !tag.starts_with(b"Dch") {
                        continue;
                    }
                    let mut fields = Reader(values);
                    while !fields.0.is_empty() {
                        let id = fields.bytes(2)?;
                        let bytes = fields.short()?;
                        field(score, id, fields.bytes(usize::from(bytes))?, charset)?;
                    }
                }
            }
            [b'G', b'T', b'R', _] => (), // Graphics tracks have no audio side effect.
            _ => return Err(UNSUPPORTED),
        }
    }
    if tracks == 0 {
        return Err(BAD);
    }
    Ok(())
}
