// SPDX-License-Identifier: GPL-3.0-only
//! DSD: one bit at 2.8 to 22.6 MHz, to PCM at 88.2 kHz. The rate changer of the engine, which has to run anyway, makes the last
//! steep cut; to do it here for 44.1 kHz would cost more than its longer way from 88.2 kHz.
//!
//! At 176.4 kHz each input byte contributes to exactly six successive samples. Compute those contributions once,
//! keep the five pending sums and consume full frames directly from the packet. Two symmetries reduce the tables.
//! Mirrored positions reverse both the bits and the six contributions. Complementing all bits negates every sum.
//! This leaves 3, 6, 12 or 24 KiB of tables shared between channels, independent of packet layout.
#[cfg(test)]
use alloc::vec;
use alloc::{boxed::Box, vec::Vec};
use ft_base::{Error, Res};
use ft_engine::Decoder;
use ft_media::{Codec, Stream, DSD_DELAY};

const OUT: u32 = 88_200;
/// Output frames that go through at once
const FRAMES: usize = 64;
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
// BY64: 384 taps, 0 to 20 kHz within -85 dB, folding bands below -100 dB, sum of sizes 1.269
const BY64: [i32; 192] = [
    4437, 9386, 14263, 19177, 24001, 28844, 33577, 38311, 42916, 47504, 51946, 56352, 60594, 64783, 68790, 72728,
    76467, 80119, 83556, 86892, 89996, 92983, 95725, 98335, 100685, 102890, 104822, 106596, 108086, 109405, 110429,
    111273, 111811, 112159, 112193, 112029, 111543, 110852, 109834, 108605, 107044, 105268, 103158, 100830, 98165,
    95282, 92063, 88625, 84854, 80867, 76549, 72020, 67166, 62107, 56730, 51155, 45273, 39202, 32835, 26293, 19467,
    12479, 5225, -2176, -29754, -63915, -97916, -132223, -166248, -200457, -234259, -268121, -301451, -334717, -367324,
    -399740, -431370, -462684, -493086, -523044, -551962, -580312, -607495, -633984, -659183, -683562, -706526,
    -728549, -749034, -768457, -786222, -802806, -817615, -831125, -842747, -852956, -861166, -867852, -872431,
    -875380, -876118, -875124, -871819, -866684, -859142, -849678, -837717, -823745, -807193, -788546, -767241,
    -743764, -717556, -689105, -657857, -624303, -587892, -549116, -507432, -463334, -416282, -366773, -314273,
    -259281, -201271, -140741, -77171, -11064, 96426, 229665, 365045, 503431, 643718, 786772, 931480, 1078705, 1227330,
    1378218, 1530245, 1684273, 1839174, 1995808, 2153044, 2311742, 2470766, 2630976, 2791232, 2952395, 3113322,
    3274874, 3435906, 3597280, 3757848, 3918472, 4078004, 4237308, 4395233, 4552644, 4708392, 4863341, 5016344,
    5168266, 5317961, 5466294, 5612121, 5756311, 5897721, 6037220, 6173669, 6307939, 6438896, 6567410, 6692352,
    6814595, 6933015, 7048484, 7159887, 7268097, 7372004, 7472484, 7568433, 7660731, 7748280, 7831962, 7910687,
    7985340, 8054840, 8120073, 8179968, 8235413, 8285347, 8330661,
];
// BY128: 768 taps, 0 to 20 kHz within -85 dB, folding bands below -100 dB, sum of sizes 1.269
const BY128: [i32; 384] = [
    1607, 2845, 4067, 5303, 6523, 7754, 8968, 10193, 11399, 12615, 13811, 15016, 16199, 17390, 18559, 19734, 20885,
    22043, 23175, 24311, 25422, 26535, 27622, 28711, 29771, 30833, 31865, 32898, 33900, 34901, 35870, 36837, 37772,
    38704, 39602, 40496, 41356, 42210, 43029, 43841, 44618, 45387, 46119, 46843, 47528, 48205, 48842, 49470, 50058,
    50635, 51171, 51696, 52179, 52650, 53079, 53494, 53867, 54225, 54540, 54841, 55097, 55338, 55534, 55714, 55849,
    55967, 56040, 56095, 56103, 56095, 56039, 55965, 55844, 55704, 55517, 55311, 55056, 54783, 54461, 54119, 53729,
    53319, 52861, 52382, 51855, 51307, 50710, 50094, 49428, 48741, 48006, 47250, 46446, 45621, 44747, 43853, 42910,
    41948, 40936, 39905, 38826, 37727, 36580, 35415, 34201, 32969, 31690, 30392, 29048, 27686, 26278, 24853, 23382,
    21895, 20363, 18815, 17223, 15616, 13966, 12302, 10596, 8876, 7115, 5341, 3527, 1702, -162, -2037, -10652, -19174,
    -27649, -36205, -44706, -53279, -61791, -70368, -78874, -87439, -95925, -104462, -112913, -121407, -129806,
    -138241, -146574, -154934, -163184, -171454, -179606, -187770, -195808, -203849, -211757, -219661, -227424,
    -235174, -242774, -250355, -257778, -265174, -272404, -279598, -286619, -293597, -300393, -307138, -313694,
    -320190, -326490, -332723, -338752, -344705, -350447, -356106, -361545, -366894, -372016, -377040, -381830,
    -386514, -390956, -395285, -399365, -403324, -407027, -410602, -413914, -417091, -419997, -422761, -425247,
    -427585, -429637, -431535, -433140, -434584, -435729, -436705, -437376, -437872, -438057, -438060, -437746,
    -437243, -436417, -435397, -434047, -432498, -430613, -428522, -426090, -423446, -420456, -417249, -413691,
    -409910, -405772, -401406, -396679, -391720, -386393, -380830, -374895, -368719, -362167, -355368, -348191,
    -340762, -332950, -324884, -316430, -307718, -298616, -289251, -279492, -269468, -259047, -248358, -237269,
    -225908, -214145, -202108, -189666, -176948, -163823, -150419, -136607, -122514, -108012, -93226, -78030, -62550,
    -46658, -30480, -13890, 2987, 31837, 64807, 97995, 131638, 165484, 199771, 234245, 269146, 304218, 339702, 375343,
    411380, 447558, 484116, 520799, 557848, 595005, 632511, 670110, 708041, 746049, 784373, 822757, 861440, 900166,
    939176, 978211, 1017512, 1056822, 1096381, 1135932, 1175715, 1215472, 1255444, 1295372, 1335499, 1375563, 1415809,
    1455975, 1496305, 1536538, 1576916, 1617179, 1657571, 1697830, 1738199, 1778417, 1818728, 1858871, 1899089,
    1939120, 1979208, 2019092, 2059015, 2098716, 2138438, 2177920, 2217406, 2256633, 2295847, 2334785, 2373690,
    2412303, 2450865, 2489117, 2527301, 2565157, 2602927, 2640351, 2677673, 2714632, 2751470, 2787928, 2824248,
    2860171, 2895939, 2931292, 2966474, 3001224, 3035785, 3069899, 3103806, 3137250, 3170470, 3203211, 3235712,
    3267716, 3299466, 3330702, 3361668, 3392104, 3422254, 3451860, 3481163, 3509907, 3538333, 3566184, 3593703,
    3620632, 3647213, 3673190, 3698805, 3723802, 3748422, 3772410, 3796007, 3818959, 3841505, 3863393, 3884863,
    3905661, 3926027, 3945709, 3964947, 3983488, 4001572, 4018947, 4035854, 4052040, 4067746, 4082720, 4097202,
    4110942, 4124178, 4136663, 4148633, 4159840, 4170524,
];
// HALF: 23 taps, 0 to 20 kHz within -107 dB, folding bands below -107 dB, sum of sizes 1.356
const HALF: [i32; 6] = [-1003649, 8435142, -37836791, 122284165, -343440992, 1325301838];

/// From the current 176.4 kHz sample through the next five, with 1.0 = 1 << 29.
type Contributions = [i32; 6];
const ROWS: usize = 128;
const MAX_FRAME: usize = 32; // Four bytes per 88.2 kHz frame at DSD64, up to 32 at DSD512.

const REV: [u8; 256] = {
    let mut r = [0; 256];
    let mut i = 0;
    while i < 256 {
        r[i] = (i as u8).reverse_bits();
        i += 1;
    }
    r
};

fn prepare(by: usize, lsb_first: bool) -> Res<Vec<Contributions>> {
    let h = first_half(by);
    let step = 2 * by; // Raw bytes per 176.4 kHz sample.
    let mut tables = Vec::new();
    tables.try_reserve_exact(by * ROWS).map_err(|_| Error::NoMemory)?;
    for k in 0..by {
        // In the first three windows, byte k belongs to the reflected half of the FIR.
        let at = [step - 1 - k, 2 * step - 1 - k, 3 * step - 1 - k, 2 * step + k, step + k, k].map(|i| i * 8);
        let base = tables.len();
        tables.push(at.map(|i| -h[i..i + 8].iter().sum::<i32>()));
        // Start with all bits clear. Setting one bit replaces -h with +h for each output.
        // Only the seven low bits are needed. The complement supplies the other 128 cases.
        for bit in 0..7 {
            let delta: Contributions = core::array::from_fn(|p| {
                let tap = if lsb_first ^ (p < 3) { bit } else { 7 - bit };
                h[at[p] + tap] * 2
            });
            for index in base..base + (1 << bit) {
                let row = tables[index];
                tables.push(core::array::from_fn(|p| row[p] + delta[p]));
            }
        }
    }
    Ok(tables)
}

fn lookup(row: &[Contributions; ROWS], x: u8) -> Contributions {
    if x < 128 {
        row[x as usize]
    } else {
        row[(!x) as usize].map(|n| -n)
    }
}
/// Pending contributions from an infinite run of quiet bytes before the first real input.
fn initial(tables: &[Contributions], quiet: u8) -> [i32; 5] {
    let mut values = [0; 5];
    for row in tables.as_chunks::<ROWS>().0 {
        let x = lookup(row, quiet);
        let y = lookup(row, quiet.reverse_bits());
        let mut sum = 0;
        for i in (1..6).rev() {
            sum += x[i] + y[5 - i];
            values[i - 1] += sum;
        }
    }
    values
}

fn first_half(by: usize) -> &'static [i32] {
    match by {
        1 => &BY16,
        2 => &BY32,
        4 => &BY64,
        _ => &BY128,
    }
}

pub fn decoder(s: &Stream) -> Res<Box<dyn Decoder>> {
    let channels = usize::from(s.channels);
    let by = match s.rate {
        352_800 => 1,
        705_600 => 2,
        1_411_200 if channels <= 2 => 4,
        2_822_400 if channels <= 2 => 8,
        _ => return Err(Error::Unsupported("DSD rate")),
    };
    if !(1..=6).contains(&channels) {
        return Err(Error::Unsupported("DSD channels"));
    }
    let lsb_first = s.codec == Codec::DsdLsbfPlanar;
    let quiet = if lsb_first { QUIET.reverse_bits() } else { QUIET };
    let tables = prepare(by, lsb_first)?;
    let carry = initial(&tables, quiet);
    let mut state = Vec::new();
    state.try_reserve_exact(channels).map_err(|_| Error::NoMemory)?;
    state.resize(channels, Channel { tail: [quiet; MAX_FRAME], history: carry, mix: [0; 2] });
    if channels > 2 {
        set_weights(&mut state);
    }
    let mut mid = Vec::new();
    mid.try_reserve_exact(channels.min(3)).map_err(|_| Error::NoMemory)?;
    mid.resize(channels.min(3), [0; MID]);
    let d = Dsd { by, tables, carry, quiet, planar: s.codec != Codec::DsdMsbf, channels: state, fill: 0, mid, owed: 0 };
    Ok(Box::new(d))
}
const MID: usize = KEPT + 2 * FRAMES;
#[derive(Clone)]
struct Channel {
    /// Raw bytes retained only when a packet ends between 88.2 kHz frame boundaries.
    tail: [u8; MAX_FRAME],
    history: [i32; 5],
    /// Applied to surround inputs at 176.4 kHz, before the half-band filter.
    mix: [i32; 2],
}
struct Dsd {
    by: usize,
    tables: Vec<Contributions>,
    /// First-stage state after a seek, for the bit order of this stream.
    carry: [i32; 5],
    quiet: u8,
    planar: bool,
    channels: Vec<Channel>,
    fill: usize,
    /// Left and right histories, plus a shared scratch block if there are more channels.
    mid: Vec<[i32; MID]>,
    owed: u32,
}
impl Decoder for Dsd {
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        let channels = self.channels.len();
        let n = packet.len() / channels;
        let frame = self.by * 4;
        let frames = (self.fill + n) / frame;
        if n * channels != packet.len() || frames > out.len() {
            return Err(Error::Short);
        }
        let (plane, stride) = if self.planar { (n, 1) } else { (1, channels) };
        let (mut at, mut made) = (0, 0);
        if self.fill != 0 {
            at = n.min(frame - self.fill);
            if at != 0 {
                self.save_tail(packet, plane, stride, at);
            }
            if self.fill == frame {
                self.run(&[], 0, 1, &mut out[..1]);
                self.fill = 0;
                made = 1;
            }
        }
        while made < frames {
            let take = (frames - made).min(FRAMES);
            self.run(&packet[at * stride..], plane, stride, &mut out[made..made + take]);
            at += take * frame;
            made += take;
        }
        if at < n {
            self.save_tail(&packet[at * stride..], plane, stride, n - at);
        }
        self.owed = DSD_DELAY;
        Ok(made)
    }

    fn end(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
        let n = (self.owed as usize).min(out.len());
        if n == 0 {
            return Ok(0);
        }
        let first = usize::from(self.fill != 0);
        if first > 0 {
            for channel in &mut self.channels {
                channel.tail[self.fill..].fill(self.quiet);
            }
            self.run(&[], 0, 1, &mut out[..1]);
            self.fill = 0;
        }
        if first < n {
            let quiet = [self.quiet; DSD_DELAY as usize * MAX_FRAME];
            self.run(&quiet, 0, 1, &mut out[first..n]);
        }
        self.owed -= n as u32;
        Ok(n)
    }
    fn rate(&self) -> u32 {
        OUT
    }
    fn flush(&mut self) {
        for channel in &mut self.channels {
            channel.history = self.carry;
        }
        for x in &mut self.mid {
            x.fill(0);
        }
        self.fill = 0;
        self.owed = 0;
    }
}
impl Dsd {
    fn save_tail(&mut self, packet: &[u8], plane: usize, stride: usize, take: usize) {
        for (c, channel) in self.channels.iter_mut().enumerate() {
            let src = &packet[c * plane..];
            let dst = &mut channel.tail[self.fill..self.fill + take];
            for (d, s) in dst.iter_mut().zip(src.iter().step_by(stride)) {
                *d = *s;
            }
        }
        self.fill += take;
    }

    /// A channel starts at c*plane and advances by stride. Empty input selects the partial frame in tail.
    fn run(&mut self, packet: &[u8], plane: usize, stride: usize, out: &mut [[i32; 2]]) {
        let frames = out.len();
        let new = frames * 2;
        let channels = self.channels.len();
        let (mid, scratch) = self.mid.split_at_mut(channels.min(2));
        if channels > 2 {
            for m in &mut *mid {
                m[KEPT..KEPT + new].fill(0);
            }
        }
        for (c, channel) in self.channels.iter_mut().enumerate() {
            let bits = if packet.is_empty() { &channel.tail[..] } else { &packet[c * plane..] };
            let y = if channels <= 2 { &mut mid[c][KEPT..KEPT + new] } else { &mut scratch[0][..new] };
            first(&self.tables, bits, &mut channel.history, y, stride);
            if channels > 2 {
                for (m, w) in mid.iter_mut().zip(channel.mix) {
                    for (m, y) in m[KEPT..].iter_mut().zip(&scratch[0][..new]) {
                        *m += ((*y as i64 * w as i64) >> 30) as i32;
                    }
                }
            }
        }
        for (c, m) in self.mid.iter_mut().take(2).enumerate() {
            for (out, x) in out[..frames].iter_mut().zip(m.array_windows::<{ KEPT + 2 }>().step_by(2)) {
                let mut y = x[11] >> 1;
                for (k, h) in HALF.iter().enumerate() {
                    y += (((x[2 * k] + x[22 - 2 * k]) as i64 * *h as i64) >> 32) as i32;
                }
                out[c] = y.clamp(-1 << 29, (1 << 29) - 1) << 2;
            }
            m.copy_within(new..new + KEPT, 0);
        }
        if channels == 1 {
            for out in &mut out[..frames] {
                out[1] = out[0];
            }
        }
    }
}
#[cfg(not(all(target_arch = "arm", target_feature = "v6", not(target_feature = "thumb-mode"))))]
fn first(tables: &[Contributions], bits: &[u8], hist: &mut [i32; 5], out: &mut [i32], stride: usize) {
    let rows = tables.as_chunks::<ROWS>().0;
    let [mut a, mut b, mut c, mut d, mut e] = *hist;
    for (i, z) in out.iter_mut().enumerate() {
        let chunk = &bits[i * rows.len() * 2 * stride..];
        let mut f = 0i32;
        for (k, row) in rows.iter().enumerate() {
            let l = chunk[k * stride];
            let r = chunk[(rows.len() * 2 - 1 - k) * stride];
            let x = lookup(row, l);
            let y = lookup(row, REV[r as usize]);
            a += x[0] + y[5];
            b += x[1] + y[4];
            c += x[2] + y[3];
            d += x[3] + y[2];
            e += x[4] + y[1];
            f += x[5] + y[0];
        }
        *z = a;
        a = b;
        b = c;
        c = d;
        d = e;
        e = f;
    }
    *hist = [a, b, c, d, e];
}
#[cfg(all(target_arch = "arm", target_feature = "v6", not(target_feature = "thumb-mode")))]
fn first(tables: &[Contributions], bits: &[u8], hist: &mut [i32; 5], out: &mut [i32], stride: usize) {
    let side = tables.len() / ROWS;
    if out.is_empty() {
        return;
    }
    assert!(
        (1..=8).contains(&side)
            && (1..=6).contains(&stride)
            && out.len() <= 2 * FRAMES
            && (out.len() * side * 2 - 1) * stride < bits.len()
    );
    // DSF, mono DFF and stereo DFF can advance both cursors by an immediate offset.
    // Other interleaves share the same code with a register stride.
    let apply = match stride {
        1 => convolve::<1>,
        2 => convolve::<2>,
        _ => convolve::<0>,
    };
    let dst = out.as_mut_ptr();
    // SAFETY: Both byte cursors stay in the asserted strided range on every load. Each of the
    // side tables has ROWS aligned entries, indexed by a byte folded into 0..128. The two
    // mutable slices are exclusive, word-aligned and exactly cover all stores.
    unsafe {
        apply(
            tables.as_ptr(),
            bits.as_ptr(),
            dst,
            hist.as_mut_ptr(),
            dst.add(out.len()),
            side * stride,
            REV.as_ptr(),
            stride,
        );
    }
}

#[cfg(all(target_arch = "arm", target_feature = "v6", not(target_feature = "thumb-mode")))]
// The portable loop above spills these six accumulators on ARM11. Keep them in r4..r9 and
// read each 24-byte entry in two groups of three words. Even the absolute sum of all FIR taps
// fits in i32 for each supported rate. No rounding or saturation occurs in this stage.
// AAPCS32: save r4..r11 and lr plus three working pointers. The 48-byte push leaves the stack
// aligned and puts the four stack arguments at offsets 48, 52, 56 and 60. There are no calls.
#[unsafe(naked)]
unsafe extern "C" fn convolve<const FIXED: usize>(
    rows: *const Contributions,
    bits: *const u8,
    pcm: *mut i32,
    carry: *mut i32,
    stop: *const i32,
    side: usize,
    reverse: *const u8,
    stride: usize,
) {
    core::arch::naked_asm!(
        "push {{r0,r2,r3,r4-r11,lr}}",
        "ldr r11,[sp,#56]",
        "ldr r12,[sp,#52]",
        "add r10,r1,r12,lsl #1",
        "ldr r2,[sp,#60]",
        "sub r10,r10,r2",
        "ldmia r3,{{r4-r8}}",
        // Within a group r1 moves forwards, r10 backwards. They cross after exactly by pairs.
        "2:",
        "mov r9,#0",
        "3:",
        ".if {fixed}",
        "ldrb r12,[r1],#{fixed}",
        ".else",
        "ldr r2,[sp,#60]",
        "ldrb r12,[r1],r2",
        ".endif",
        "cmp r12,#128",
        "bhs 4f",
        "add r12,r12,r12,lsl #1",
        "add r12,r0,r12,lsl #3",
        "ldmia r12!,{{r2,r3,lr}}",
        "add r4,r4,r2",
        "add r5,r5,r3",
        "add r6,r6,lr",
        "ldmia r12,{{r2,r3,lr}}",
        "add r7,r7,r2",
        "add r8,r8,r3",
        "add r9,r9,lr",
        "b 5f",
        "4:",
        "eor r12,r12,#255",
        "add r12,r12,r12,lsl #1",
        "add r12,r0,r12,lsl #3",
        "ldmia r12!,{{r2,r3,lr}}",
        "sub r4,r4,r2",
        "sub r5,r5,r3",
        "sub r6,r6,lr",
        "ldmia r12,{{r2,r3,lr}}",
        "sub r7,r7,r2",
        "sub r8,r8,r3",
        "sub r9,r9,lr",
        "5:",
        // Opposite byte, with both bit order and accumulation order reversed.
        ".if {fixed}",
        "ldrb r12,[r10],#-{fixed}",
        ".else",
        "ldr r2,[sp,#60]",
        "ldrb r12,[r10],-r2",
        ".endif",
        "ldrb r12,[r11,r12]",
        "cmp r12,#128",
        "bhs 6f",
        "add r12,r12,r12,lsl #1",
        "add r12,r0,r12,lsl #3",
        "ldmia r12!,{{r2,r3,lr}}",
        "add r9,r9,r2",
        "add r8,r8,r3",
        "add r7,r7,lr",
        "ldmia r12,{{r2,r3,lr}}",
        "add r6,r6,r2",
        "add r5,r5,r3",
        "add r4,r4,lr",
        "b 7f",
        "6:",
        "eor r12,r12,#255",
        "add r12,r12,r12,lsl #1",
        "add r12,r0,r12,lsl #3",
        "ldmia r12!,{{r2,r3,lr}}",
        "sub r9,r9,r2",
        "sub r8,r8,r3",
        "sub r7,r7,lr",
        "ldmia r12,{{r2,r3,lr}}",
        "sub r6,r6,r2",
        "sub r5,r5,r3",
        "sub r4,r4,lr",
        "7:",
        "cmp r1,r10",
        "add r0,r0,#{row_bytes}",
        "blo 3b",
        "ldr r2,[sp,#4]",
        "ldr r3,[sp,#48]",
        "str r4,[r2],#4",
        "ldr r0,[sp]",
        "str r2,[sp,#4]",
        "cmp r2,r3",
        "ldr r3,[sp,#52]",
        "mov r4,r5",
        "mov r5,r6",
        "mov r6,r7",
        "mov r7,r8",
        "mov r8,r9",
        // Advance from the middle to the outside of the next group, stepping by half-groups.
        "add r1,r1,r3",
        "add r10,r10,r3,lsl #1",
        "add r10,r10,r3",
        "blo 2b",
        "ldr r3,[sp,#8]",
        "stmia r3,{{r4-r8}}",
        "pop {{r0,r2,r3,r4-r11,pc}}",
        fixed = const FIXED,
        row_bytes = const ROWS * core::mem::size_of::<Contributions>(),
    )
}

/// The center and surround channels contribute at -3 dB. The LFE is omitted, as in dec.c.
/// Both formats use front left, front right, center, LFE, rear left and rear right in that order.
fn set_weights(channels: &mut [Channel]) {
    let one = 1i64 << 30;
    let k = 759_250_125i64;
    let (l, r, mid, bass, bl, br) = ([one, 0], [0, one], [k, k], [0, 0], [k, 0], [0, k]);
    let all: &[[i64; 2]] = match channels.len() {
        3 => &[l, r, mid],
        4 => &[l, r, bl, br],
        5 => &[l, r, mid, bl, br],
        _ => &[l, r, mid, bass, bl, br],
    };
    let sum = all.iter().map(|w| w[0]).sum::<i64>();
    for (channel, w) in channels.iter_mut().zip(all) {
        channel.mix = w.map(|x| (x * one / sum) as i32);
    }
}
#[cfg(test)]
mod tests;
