// SPDX-License-Identifier: GPL-3.0-only
//! What things take on the console. Measured ones are from the diagnostic app on both consoles (docs/ARCHITECTURE.md,
//! chapter 2), the others are counted or guessed on the slow side and marked so. All for one ARM11 at 268 MHz.
use crate::sim::{Ns, MS, SEC, US};
use ft_media::{Codec, Stream};

pub const HZ: u64 = 268_111_856;
pub const fn cycles(n: u64) -> Ns {
    n * 1000 / (HZ / 1_000_000)
}

/// The memory card
#[derive(Clone, Copy, Debug)]
pub struct Slow {
    /// Bytes in a second, measured
    pub read: u64,
    /// Going to another place of the card, or to the next folder of a path
    pub jump: (Ns, Ns),
    /// Bytes in a second, measured
    pub write: (u64, u64),
    /// The longest a write was seen to stand still, and how rarely that happens at all (guessed: more often than seen)
    pub stall: Ns,
    pub stall_one_in: u32,
    /// Work of the processor for one call (guessed)
    pub call: Ns,
}
#[derive(Clone, Copy, Debug)]
pub struct Costs {
    pub name: &'static str,
    pub new: bool,
    pub card: Slow,
    /// Core of Voice, Feeder, Main, Cook, Worker
    pub cores: [usize; 5],
    /// 256ths of its ordinary time that work takes on each core, at the ordinary clock and the fast one
    pub pace: [[u32; 3]; 2],
    /// Ordinary memory for the player: what `sys.c` leaves beside that of the chips, without the stacks
    pub memory: usize,
}
const CARD: Slow = Slow {
    read: 5 << 20,
    jump: (2 * MS, 6 * MS),
    write: (121 << 10, 450 << 10),
    stall: 2_700 * MS,
    stall_one_in: 60,
    call: 120 * US,
};
pub const OLD: Costs = Costs {
    name: "old 3DS",
    new: false,
    card: CARD,
    cores: [0; 5],
    pace: [[256; 3]; 2],
    // what the installed one had in the emulator; every megabyte of program takes one away
    memory: 35_000 << 10,
};
pub const NEW: Costs = Costs {
    name: "New 3DS",
    new: true,
    card: Slow { stall: 4_800 * MS, ..CARD },
    cores: [0, 0, 0, 2, 2],
    // the fast clock was measured at 3.3 times the ordinary one
    pace: [[256; 3], [78; 3]],
    memory: 91_700 << 10,
};

/// How heavy a file is within its format: the strength of Monkey's Audio (1000 to 5000), else the rate it is stored at
pub fn grade(s: &Stream) -> u32 {
    match (s.codec, s.extra.get(2..4)) {
        (Codec::Ape, Some(b)) => u16::from_le_bytes([b[0], b[1]]) as u32,
        _ => s.rate,
    }
}
/// Decoding, for one frame of decoded sound. `long`: AAC with SBR, which has packets of twice the length.
pub fn decode(codec: Codec, grade: u32, long: bool) -> Ns {
    match codec {
        // measured: 9.0 times as fast as the music at 44.1 kHz
        Codec::Mp3 => SEC * 10 / 90 / 44_100,
        // measured: 2.8
        Codec::Aac if long => SEC * 10 / 28 / 44_100,
        // guessed from the HE-AAC, whose core has half the rate
        Codec::Aac => 3_700,
        // measured: 7.9 at 96 kHz
        Codec::Flac => SEC * 10 / 79 / 96_000,
        // measured: 4.7
        Codec::Opus => SEC * 10 / 47 / 48_000,
        Codec::Pcm => 150,
        // guessed
        Codec::Alac => 1_600,
        Codec::Vorbis => 4_200,
        // counted with codec/cost.py
        Codec::Ape if grade > 3000 => share(131, 44_100),
        Codec::Ape if grade > 2000 => share(77, 44_100),
        Codec::Ape => share(67, 44_100),
        Codec::WmaLossless => share(58, 44_100),
        Codec::WavPack => share(33, 44_100),
        Codec::Tak => share(25, 44_100),
        Codec::Tta => share(21, 44_100),
        // the slowest way to pack one, LZMA
        Codec::Disc => share(12, 44_100),
        Codec::WmaPro => share(12, 44_100),
        Codec::Ac3 | Codec::Eac3 | Codec::Wma1 | Codec::Wma2 => share(10, 44_100),
        Codec::Mpc7 | Codec::Mpc8 => share(9, 44_100),
        Codec::WmaVoice | Codec::AmrWb => share(18, 16_000),
        Codec::Speex => share(13, 32_000),
        Codec::AmrNb => share(5, 8_000),
        // eight bits are one of its steps: 5.6 MHz is 705,600
        Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf if grade > 400_000 => share(75, 88_200),
        Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf => share(45, 88_200),
        // what the app itself thinks of them
        _ => share(ft_media::work(Some(codec), 44_100, 2, 0).saturating_sub(7) as u64, 44_100),
    }
}
/// One frame of a sound that takes so many hundredths of the ordinary clock
const fn share(hundredths: u64, rate: u64) -> Ns {
    SEC / 100 * hundredths / rate
}
/// Making a decoder (guessed: tables and memory)
pub const MAKE: Ns = 4 * MS;
/// Changing the rate, for one frame that comes out: cycles from the table at the top of ft_dsp::resample
pub fn resample(from: u32) -> Ns {
    cycles(match from {
        0..=40_000 => 560,
        40_001..=44_100 => 380,
        44_101..=48_000 => 320,
        48_001..=96_000 => 690,
        _ => 1_600,
    })
}
/// The sound output: a piece of 160 frames is 4.889 ms
pub const PIECE: usize = 160;
/// Waking up, equalizer, volume, 16 bits (counted: 340 cycles for a frame, 40 us for the call)
pub const FILL: Ns = 40 * US + cycles(340 * PIECE as u64);
/// Opening the output, measured 97 to 105 ms
pub const OPEN: Ns = 105 * MS;

/// One step of the reader without the card: one packet (counted with tools/count for MP3, FLAC and Ogg: 8 us, one in ten 10;
/// opening a file and finding a place in it up to 8 ms)
pub const FEED: Ns = 12 * US;
/// One step of the cook besides decoding and changing the rate (guessed)
pub const COOK: Ns = 60 * US;
/// One step of the worker (guessed), and what it has to do for each byte
pub const WORK: Ns = 200 * US;
/// Guessed: a JPEG gives up about 2 MB in a second, beside it or inside of a song, where only pictures are read in large
/// pieces and not at its `ends`; tags, lists and state are looked at letter by letter; what lies inside the app is only
/// copied.
pub fn work(path: &str, bytes: usize, ends: bool) -> Ns {
    let ext = ft_base::files::ext(path);
    match &ext[..] {
        "jpg" | "jpeg" | "png" => 500,
        _ if !ends && bytes >= 4096 && ft_media::playable(&ext) => 500,
        "ftf" | "ftg" | "fts" => 20,
        _ => 100,
    }
}
/// A frame of the screens: input and rules; what a drawn one takes besides its lists (begin, flush, hand over); then for each
/// corner, making it and copying it (guessed); for each order the words for the picture chip, at most a hundred in
/// `app/csrc/gfx.c` (counted, on the slow side), and copying them for the other eye
pub const FRAME: Ns = 500 * US;
pub const DRAWN: Ns = 300 * US;
pub const CORNER: Ns = cycles(70);
pub const ORDER: Ns = 12 * US;
pub const OTHER_EYE: Ns = 4 * US;
