// SPDX-License-Identifier: GPL-3.0-only
//! DSD: one bit at 2.8 or 5.6 MHz, to PCM at 88.2 kHz. The rate changer of the engine, which has to run anyway, makes the last
//! steep cut; to do it here for 44.1 kHz would cost more than its longer way from 88.2 kHz.
//!
//! The first filter goes down to 176.4 kHz with a table for every eight bits. It is symmetric, so its second half reads the
//! same tables with the bits turned round, and they fit into the cache of an old console: 6 KB, 12 KB for 5.6 MHz.
use alloc::{boxed::Box, vec, vec::Vec};
use ft_base::{Error, Res};
use ft_engine::Decoder;
use ft_media::{Codec, Stream, DSD_DELAY};

const OUT: u32 = 88_200;
/// Bytes of a channel that go through at once
const CHUNK: usize = 256;
/// Eight bits of silence: as many ones as zeros. All zeros would be the lowest voltage there is.
const QUIET: u8 = 0x69;
/// What the second filter keeps of the frames before
const KEPT: usize = 21;

// Made by codec/dsd.py, first halves
// BY16: 96 taps, 0 to 20 kHz within -85 dB, folding bands below -100 dB, sum of sizes 1.270
const BY16: [i32; 48] = [
    47089, 125141, 198755, 267511, 327269, 377841, 415399, 440145, 448729, 441890, 416918, 375234, 314926, 238231,
    144181, 35961, -322425, -870475, -1403213, -1912971, -2375124, -2781989, -3109242, -3349921, -3480807, -3496394,
    -3375358, -3114370, -2694778, -2116125, -1363177, -439018, 1185473, 3436833, 5813699, 8298822, 10841963, 13423495,
    15991308, 18524823, 20971622, 23311613, 25493634, 27499519, 29280917, 30823003, 32081760, 33047086,
];
// BY32: 192 taps, 0 to 20 kHz within -85 dB, folding bands below -100 dB, sum of sizes 1.269
const BY32: [i32; 96] = [
    13767, 33509, 52799, 71967, 90385, 108388, 125352, 141618, 156570, 170558, 182974, 194178, 203577, 211545, 217501,
    221835, 223986, 224360, 222417, 218581, 212338, 204132, 193475, 180833, 165750, 148714, 129301, 108026, 84500,
    59264, 31966, 3177, -93355, -230385, -366458, -502696, -635989, -767449, -893945, -1016586, -1132233, -1242006,
    -1342772, -1435669, -1517586, -1589689, -1648901, -1696427, -1729241, -1748594, -1751524, -1739340, -1709156,
    -1662350, -1596125, -1511936, -1407090, -1283128, -1137474, -971764, -783551, -574574, -342530, -89268, 324854,
    868286, 1429382, 2010134, 2604577, 3214612, 3834154, 4465030, 5101062, 5744024, 6387669, 7033739, 7675946, 8316020,
    8947658, 9572596, 10184546, 10785269, 11368519, 11936103, 12481843, 13007611, 13507325, 13982940, 14428497,
    14846055, 15229806, 15581927, 15896787, 16176704, 16416248, 16617894,
];
// HALF: 23 taps, 0 to 20 kHz within -107 dB, folding bands below -107 dB, sum of sizes 1.356
const HALF: [i32; 6] = [-1003649, 8435142, -37836791, 122284165, -343440992, 1325301838];
type Table = [i32; 256];

pub fn decoder(s: &Stream) -> Res<Box<dyn Decoder>> {
    let channels = usize::from(s.channels);
    let by = match s.rate {
        352_800 => 1,
        705_600 => 2,
        _ => return Err(Error::Unsupported("DSD rate")),
    };
    if !(1..=6).contains(&channels) {
        return Err(Error::Unsupported("DSD channels"));
    }
    let taps = if by == 1 { &BY16[..] } else { &BY32[..] };
    let mut tables: Vec<Table> = Vec::new();
    tables.try_reserve_exact(taps.len() / 8).map_err(|_| Error::NoMemory)?;
    tables.extend(taps.chunks_exact(8).map(table));
    let mut d = Dsd {
        by,
        kept: 2 * (tables.len() - by),
        tables,
        planar: s.codec != Codec::DsdMsbf,
        turned: s.codec == Codec::DsdLsbfPlanar,
        weights: weights(channels),
        bits: vec![[[QUIET; ROOM]; 2]; channels],
        fill: 0,
        mid: [[0; MID]; 2],
        owed: 0,
    };
    d.flush();
    Ok(Box::new(d))
}
const ROOM: usize = 20 + CHUNK + 8;
const MID: usize = KEPT + (CHUNK + 8) / 2;

struct Dsd {
    /// 1 for 2.8 MHz, 2 for 5.6
    by: usize,
    tables: Vec<Table>,
    /// Bytes of the past in front of `bits`
    kept: usize,
    planar: bool,
    /// The oldest bit is the lowest one
    turned: bool,
    /// How much of each channel goes to the left and to the right, 1.0 = 1 << 30
    weights: Vec<[i32; 2]>,
    /// For each channel the past and what has come, once as it is and once with the bits of each byte turned round
    bits: Vec<[[u8; ROOM]; 2]>,
    /// Bytes that have come and do not make a frame yet
    fill: usize,
    /// 176.4 kHz, left and right, 1.0 = 1 << 29
    mid: [[i32; MID]; 2],
    /// Frames still to come when there is no more input
    owed: u32,
}
impl Decoder for Dsd {
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        let channels = self.bits.len();
        let n = packet.len() / channels;
        if n * channels != packet.len() || (self.fill + n) / self.frame() > out.len() {
            return Err(Error::Short);
        }
        let (mut at, mut made) = (0, 0);
        while at < n {
            let take = (n - at).min(CHUNK);
            for (c, [ahead, back]) in self.bits.iter_mut().enumerate() {
                let to = self.kept + self.fill;
                let (first, step) = if self.planar { (c * n + at, 1) } else { (at * channels + c, channels) };
                let (a, b) = if self.turned { (back, ahead) } else { (ahead, back) };
                let (a, b) = (&mut a[to..to + take], &mut b[to..to + take]);
                if self.planar {
                    a.copy_from_slice(&packet[first..first + take]);
                } else {
                    a.iter_mut().zip(packet[first..].iter().step_by(step)).for_each(|(a, x)| *a = *x);
                }
                turn(a, b);
            }
            self.fill += take;
            at += take;
            made += self.run(&mut out[made..]);
        }
        self.owed = DSD_DELAY;
        Ok(made)
    }
    fn end(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
        // What is left of the last bytes fills one frame with silence.
        let n = core::mem::take(&mut self.owed) as usize;
        let bytes = (n * self.frame()).min(CHUNK);
        for [ahead, back] in &mut self.bits {
            ahead[self.kept + self.fill..][..bytes].fill(QUIET);
            back[self.kept + self.fill..][..bytes].fill(QUIET.reverse_bits());
        }
        self.fill += bytes;
        Ok(if n > 0 { self.run(out) } else { 0 })
    }
    fn rate(&self) -> u32 {
        OUT
    }
    fn flush(&mut self) {
        for [ahead, back] in &mut self.bits {
            ahead.fill(QUIET);
            back.fill(QUIET.reverse_bits());
        }
        for x in &mut self.mid {
            x.fill(0);
        }
        self.fill = 0;
        self.owed = 0;
    }
}
impl Dsd {
    /// Bytes of one channel in a frame of the output
    fn frame(&self) -> usize {
        4 * self.by
    }
    /// All whole frames of what has come
    fn run(&mut self, out: &mut [[i32; 2]]) -> usize {
        let frames = (self.fill / self.frame()).min(out.len());
        let new = 2 * frames;
        let stereo = self.weights.len() == 2;
        for m in &mut self.mid {
            m[KEPT..KEPT + new].fill(0);
        }
        for (c, [ahead, back]) in self.bits.iter_mut().enumerate() {
            let y = &mut [0; MID][..new];
            match self.by {
                1 => first::<6, 12>(&self.tables, ahead, back, y),
                _ => first::<12, 24>(&self.tables, ahead, back, y),
            }
            if stereo {
                self.mid[c][KEPT..KEPT + new].copy_from_slice(y);
            } else {
                for (m, w) in self.mid.iter_mut().zip(self.weights[c]) {
                    for (m, y) in m[KEPT..].iter_mut().zip(&*y) {
                        *m += ((*y as i64 * w as i64) >> 30) as i32;
                    }
                }
            }
            let used = new * 2 * self.by;
            let left = self.kept + self.fill - used;
            ahead.copy_within(used..used + left, 0);
            back.copy_within(used..used + left, 0);
        }
        self.fill -= frames * self.frame();
        for (c, m) in self.mid.iter_mut().enumerate() {
            for (i, out) in out[..frames].iter_mut().enumerate() {
                let x: &[i32; KEPT + 2] = m[2 * i..][..KEPT + 2].try_into().unwrap_or(&[0; KEPT + 2]);
                let mut y = x[11] >> 1;
                for (k, h) in HALF.iter().enumerate() {
                    y += (((x[2 * k] + x[22 - 2 * k]) as i64 * *h as i64) >> 32) as i32;
                }
                out[c] = y.clamp(-1 << 29, (1 << 29) - 1) << 2;
            }
            m.copy_within(new..new + KEPT, 0);
        }
        frames
    }
}
/// To 176.4 kHz. The lengths are fixed so that no index has to be looked at: this runs 350,000 times a second.
fn first<const TABLES: usize, const WINDOW: usize>(tables: &[Table], ahead: &[u8], back: &[u8], out: &mut [i32]) {
    let Some(tables) = tables.first_chunk::<TABLES>() else { return };
    let step = TABLES / 3;
    let windows = ahead.windows(WINDOW).step_by(step).zip(back.windows(WINDOW).step_by(step));
    for (out, (a, b)) in out.iter_mut().zip(windows) {
        let (Some(a), Some(b)) = (a.first_chunk::<WINDOW>(), b.first_chunk::<WINDOW>()) else { return };
        let mut y = 0i32;
        for (k, t) in tables.iter().enumerate() {
            y = y.wrapping_add(t[a[k] as usize]).wrapping_add(t[b[WINDOW - 1 - k] as usize]);
        }
        *out = y;
    }
}
/// The bits of each byte the other way round, four bytes at once: this processor has no instruction for it.
fn turn(from: &[u8], to: &mut [u8]) {
    let (from, end) = from.as_chunks::<4>();
    let (to, last) = to.as_chunks_mut::<4>();
    for (x, y) in from.iter().zip(to) {
        let x = u32::from_ne_bytes(*x);
        let x = x >> 4 & 0x0f0f_0f0f | (x & 0x0f0f_0f0f) << 4;
        let x = x >> 2 & 0x3333_3333 | (x & 0x3333_3333) << 2;
        *y = (x >> 1 & 0x5555_5555 | (x & 0x5555_5555) << 1).to_ne_bytes();
    }
    for (x, y) in end.iter().zip(last) {
        *y = x.reverse_bits();
    }
}
/// The sum of eight taps for every byte, a one counts as +1 and a zero as -1. The highest bit is the oldest.
fn table(taps: &[i32]) -> Table {
    core::array::from_fn(|b| taps.iter().enumerate().map(|(k, h)| if b >> (7 - k) & 1 == 1 { *h } else { -h }).sum())
}
/// The middle and what is behind the listener goes to both sides at -3 dB, the bass channel nowhere, as in dec.c. The order is
/// that of the two file formats: left, right, middle, bass, left and right behind; without a bass if there are five.
fn weights(channels: usize) -> Vec<[i32; 2]> {
    let one = 1i64 << 30;
    let k = 759_250_125i64;
    let (l, r, mid, bass, bl, br) = ([one, 0], [0, one], [k, k], [0, 0], [k, 0], [0, k]);
    let all: &[[i64; 2]] = match channels {
        1 => &[[one, one]],
        2 => &[l, r],
        3 => &[l, r, mid],
        4 => &[l, r, bl, br],
        5 => &[l, r, mid, bl, br],
        _ => &[l, r, mid, bass, bl, br],
    };
    let sum = all.iter().map(|w| w[0]).sum::<i64>();
    all.iter().map(|w| w.map(|x| (x * one / sum) as i32)).collect()
}
#[cfg(test)]
mod tests;
