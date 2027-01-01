// SPDX-License-Identifier: MIT
//! Nokia Smart Messaging, binary Basic Song. No SMS envelope or text document.
use super::*;
const TEMPO: [u16; 32] = [
    25, 28, 31, 35, 40, 45, 50, 56, 63, 70, 80, 90, 100, 112, 125, 140, 160, 180, 200, 225, 250, 285, 320, 355, 400,
    450, 500, 565, 635, 715, 800, 900,
];

#[derive(Clone, Copy)]
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn take(&mut self, width: usize) -> Res<u8> {
        let mut out = 0u8;
        for _ in 0..width {
            let v = *self.bytes.get(self.at / 8).ok_or(Error::Short)?;
            out = (out << 1) | ((v >> (7 - self.at % 8)) & 1);
            self.at += 1;
        }
        Ok(out)
    }
}
fn pattern(mut input: Bits<'_>, count: u8, octave: &mut u8, s: &mut Score) -> Res<usize> {
    for _ in 0..count {
        match input.take(3)? {
            1 => {
                let key = input.take(4)?;
                let duration = input.take(3)?;
                let change = input.take(2)?;
                if key > 12 || duration > 5 {
                    return Err(BAD);
                }
                let pitch = (key != 0).then_some((*octave as i16 + 1) * 12 + key as i16 - 1);
                s.push(pitch, duration, change)?;
            }
            2 => *octave = 4 + input.take(2)?,
            3 => {
                s.style = input.take(2)?;
                if s.style == 3 {
                    return Err(BAD);
                }
            }
            4 => s.bpm = TEMPO[input.take(5)? as usize],
            5 => s.volume = input.take(4)?,
            _ => return Err(Error::Unsupported("OTT instruction")),
        }
    }
    Ok(input.at)
}
pub(super) fn read(bytes: &[u8], s: &mut Score) -> Res<()> {
    let mut bits = Bits { bytes, at: 0 };
    if bits.take(8)? != 2 || bits.take(8)? != 0x4a || bits.take(7)? != 0x1d || bits.take(3)? != 1 {
        return Err(Error::Unsupported("Nokia basic song"));
    }
    let size = bits.take(4)?;
    s.title.try_reserve(size as usize * 2).map_err(|_| Error::NoMemory)?;
    for _ in 0..size {
        let ch = char::from(bits.take(8)?);
        if !ch.is_control() {
            s.title.push(ch);
        }
    }
    let sequence = bits.take(8)?;
    let mut defs = [None; 4];
    let mut oct = 5;
    let mut budget = 65536usize;
    s.bpm = 63;
    for _ in 0..sequence {
        if bits.take(3)? != 0 {
            return Err(BAD);
        }
        let id = bits.take(2)? as usize;
        let loops = bits.take(4)?;
        if loops == 15 {
            return Err(Error::Unsupported("OTT infinite loop"));
        }
        let n = bits.take(8)?;
        if n != 0 {
            defs[id] = Some((bits, n));
        }
        let (body, count) = defs[id].ok_or(BAD)?;
        budget = budget.checked_sub(count as usize * (1 + loops as usize)).ok_or(Error::TooBig)?;
        for _ in 0..=loops {
            let end = pattern(body, count, &mut oct, s)?;
            if n != 0 {
                bits.at = end;
            }
        }
    }
    let pad = (8 - bits.at % 8) % 8;
    if bits.take(pad)? != 0 || bits.take(8)? != 0 || bits.at != bytes.len() * 8 {
        return Err(BAD);
    }
    Ok(())
}
