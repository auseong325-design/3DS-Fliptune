// SPDX-License-Identifier: MIT
//! USAC carried by ISO BMFF. The inner clock is authoritative and already
//! includes eSBR. The legacy AAC priming delay must never be added to it.
use super::*;
const BAD: Error = Error::Bad("USAC configuration");
const MODE: Error = Error::Unsupported("USAC configuration");

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn get(&mut self, n: usize) -> Res<u32> {
        let mut v = 0;
        for _ in 0..n {
            v = (v << 1) | ((self.data.get(self.at / 8).ok_or(BAD)? >> (7 - self.at % 8)) & 1) as u32;
            self.at += 1;
        }
        Ok(v)
    }
    fn rate(&mut self, width: usize) -> Res<u32> {
        const CLOCKS: [u32; 28] = [
            96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350, 0, 0, 57600,
            51200, 40000, 38400, 34150, 28800, 25600, 20000, 19200, 17075, 14400, 12800, 9600,
        ];
        let i = self.get(width)? as usize;
        if i + 1 == (1 << width) {
            return self.get(24);
        }
        CLOCKS.get(i).copied().filter(|&n| n > 0).ok_or(BAD)
    }
}
pub(super) fn matches(asc: &[u8]) -> bool {
    matches!(asc,[0xf9,x,..] if x>>5==2)
}
pub(super) struct Config {
    pub rate: u32,
    pub channels: u8,
    pub frame: u32,
}
pub(super) fn read(asc: &[u8]) -> Res<Config> {
    if !ALL_CODECS {
        return Err(MODE);
    }
    if !(5..=2048).contains(&asc.len()) || !matches(asc) {
        return Err(BAD);
    }
    let mut b = Bits { data: asc, at: 11 };
    let outer = b.rate(4)?;
    let layout = b.get(4)?;
    let rate = b.rate(5)?;
    let frame = match b.get(3)? {
        0 => 768,
        1 => 1024,
        2 | 3 => 2048,
        4 => 4096,
        _ => return Err(MODE),
    };
    let channels = b.get(5)?;
    if !(8000..=48000).contains(&rate)
        || outer != rate
        || !(1..=2).contains(&channels)
        || layout != 0 && layout != channels
    {
        return Err(MODE);
    }
    // Reject truncated configurations before passing them to the native decoder.
    let count = b.get(4)? + 1;
    if count > 8 {
        return Err(MODE);
    }
    if b.get(2)? == 3 {
        b.get(4)?;
    }
    Ok(Config { rate, channels: channels as u8, frame })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_and_layout() {
        let h = [0xf9, 0x46, 0x43, 0x62, 0x2c, 0xc0, 0x40, 0x08, 0x18];
        assert_eq!(read(&h).is_ok(), ALL_CODECS);
        if ALL_CODECS {
            let c = read(&h).unwrap();
            assert_eq!((c.rate, c.channels, c.frame), (48000, 2, 2048));
        }
        for n in 0..6 {
            assert!(read(&h[..n]).is_err());
        }
        for (i, v) in [(0, 0xe9), (2, 0x83), (3, 0x66), (3, 0xe2), (2, 0x45)] {
            let mut bad = h;
            bad[i] = v;
            assert!(read(&bad).is_err());
        }
    }
}
