// SPDX-License-Identifier: GPL-3.0-only
//! Raw access units in, untrimmed stereo frames out. Cook owns the timeline.
#![no_std]
extern crate alloc;
use alloc::boxed::Box;
use ft_base::{Error, Res};
use ft_engine::{Decoder, Decoders};
use ft_media::{pcm, Codec, Stream};

mod delta;
mod disc;
mod dsd;
#[cfg(ft_extra)]
mod dst;
#[cfg(ft_extra)]
mod extra;
#[cfg(ft_extra)]
mod mpegh;
pub mod render;
#[cfg(ft_extra)]
mod usac;
pub struct Libs;
pub const NATIVE: bool = cfg!(ft_native);
/// Conservative peak of USAC speech, preroll and transform state on ARM11.
pub const LARGE_AUDIO_STACK: bool = cfg!(ft_extra);

impl Decoders for Libs {
    fn make(&mut self, s: &Stream) -> Res<Box<dyn Decoder>> {
        if !s.codec.available() {
            return Err(Error::Unsupported("sound"));
        }
        if matches!(s.codec, Codec::Sdx2 | Codec::Cbd2 | Codec::Snd1) {
            return delta::open(s);
        }
        #[cfg(ft_extra)]
        if s.codec == Codec::Usac {
            return usac::open(s);
        }
        #[cfg(ft_extra)]
        if s.codec == Codec::Mpegh {
            return mpegh::open(s);
        }
        #[cfg(ft_extra)]
        if s.codec == Codec::Lc3 {
            return extra::lc3(s);
        }
        #[cfg(ft_extra)]
        if s.codec == Codec::WavPack && s.extra.as_slice() == b"WVC" {
            return extra::corrected(s);
        }
        #[cfg(ft_extra)]
        if s.codec == Codec::DsdMsbfPlanar && s.extra.starts_with(b"DST1") {
            ft_base::room::ask(320 * 1024)?;
            return dst::decoder(s);
        }
        if s.codec == Codec::Render {
            return render::decoder(s);
        }
        if s.codec == Codec::Pcm {
            let f = s.pcm.ok_or(Error::Bad("PCM format"))?;
            if !(1..=8).contains(&f.channels)
                || f.channels != s.channels
                || s.rate == 0
                || !matches!(f.bytes, 1..=4 | 8)
            {
                return Err(Error::Bad("PCM format"));
            }
            return Ok(Box::new(Plain(f, s.rate)));
        }
        if matches!(s.codec, Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf) {
            #[cfg(ft_native)]
            if s.extra.starts_with(b"wvpk") {
                return native::packed_bits(s);
            }
            return dsd::decoder(s);
        }
        if s.codec == Codec::Disc {
            return disc::decoder(s, self);
        }
        #[cfg(ft_native)]
        return native::open(s);
        #[cfg(not(ft_native))]
        Err(Error::Unsupported("built without decoders"))
    }
}

struct Plain(pcm::Format, u32);
impl Decoder for Plain {
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        let stride = usize::from(self.0.channels) * usize::from(self.0.bytes);
        let n = packet.len() / stride;
        if n == 0 || n * stride != packet.len() || n > out.len() {
            return Err(Error::Short);
        }
        if pcm::read(&self.0, packet, out) != n {
            return Err(Error::Bad("PCM packet"));
        }
        Ok(n)
    }
    fn rate(&self) -> u32 {
        self.1
    }
    fn flush(&mut self) {}
}

#[cfg(ft_native)]
mod native {
    use super::*;
    use alloc::vec::Vec;
    use core::{
        ffi::c_void,
        ptr::NonNull,
        sync::atomic::{AtomicBool, Ordering},
    };
    use ft_base::room;
    extern "C" {
        fn dec_open(codec: i32, rate: i32, channels: i32, extra: *const u8, len: i32, err: *mut i32) -> *mut c_void;
        fn dec_packet(d: *mut c_void, p: *const u8, n: i32, out: *mut i32, cap: i32, rate: *mut i32) -> i32;
        fn dec_more(d: *mut c_void, end: i32, out: *mut i32, cap: i32, rate: *mut i32) -> i32;
        fn dec_flush(d: *mut c_void);
        fn dec_close(d: *mut c_void);
    }

    // FFmpeg's no-threads build lazily initializes shared tables. Cook is the
    // sole caller on console. Serialize independent instances in parallel tests.
    pub(super) fn serial<T>(call: impl FnOnce() -> T) -> T {
        static BUSY: AtomicBool = AtomicBool::new(false);
        while BUSY.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        let result = call();
        BUSY.store(false, Ordering::Release);
        result
    }

    /// The decoder, its rate, and the most frames it gives at once if a packet can have several of them
    struct Packed(NonNull<c_void>, u32, Option<u32>, Codec, bool);
    // A context has one owner and no thread affinity. All native calls are serialized.
    unsafe impl Send for Packed {}
    impl Drop for Packed {
        fn drop(&mut self) {
            // Sole owner, created by dec_open.
            serial(|| unsafe { dec_close(self.0.as_ptr()) });
        }
    }
    /// What FFmpeg takes for itself, for a packet and its sound: a little more than was measured (codec/README.md)
    pub(super) fn memory(s: &Stream) -> usize {
        const K: usize = 1024;
        let packet = s.packet_bytes as usize;
        let samples = s.packet_frames as usize * s.channels as usize;
        match s.codec {
            Codec::Mp3 | Codec::Opus | Codec::Flac | Codec::Alac => 256 * K,
            Codec::AmrNb | Codec::AmrWb | Codec::Speex | Codec::WmaVoice => 64 * K,
            Codec::Mpc7 | Codec::Mpc8 => 96 * K + packet,
            Codec::Ac3 | Codec::Eac3 | Codec::Tak | Codec::Wma1 | Codec::Wma2 => 304 * K + packet,
            Codec::Tta => 64 * K + packet + samples * if s.bits > 16 { 4 } else { 6 },
            Codec::WavPack if s.extra.as_slice() == b"WVC" => 96 * K + packet,
            Codec::Lc3 => 128 * K,
            Codec::Xll => (5 << 20) + 2 * packet + samples * 8,
            // Native WavPack keeps 24-bit PCM and floating point in 32-bit planes.
            Codec::WavPack => 160 * K + packet + samples * if s.bits > 16 { 4 } else { 2 },
            Codec::Ape => 192 * K + 2 * packet,
            Codec::WmaPro => 752 * K,
            Codec::WmaLossless => 928 * K,
            Codec::Dts | Codec::Qdm2 => 320 * K,
            // Main, and those that look back at the sound before
            Codec::Aac if s.channels > 2 || s.extra.first().is_some_and(|b| matches!(b >> 3, 1 | 4 | 19 | 23)) => {
                3000 * K
            }
            Codec::Xma1 | Codec::Xma2 => 6400 * K,
            Codec::Qdmc => 2048 * K,
            Codec::TrueHd | Codec::Mlp => 128 * K + packet,
            Codec::Atrac1 => 192 * K,
            Codec::Cook | Codec::Hca => 384 * K,
            Codec::Atrac3p => 900 * K,
            Codec::Als => 1100 * K + packet + samples * 8,
            // It keeps everything in tables of a size that no file can change.
            Codec::Ralf => 6400 * K,
            Codec::Rka => 1700 * K + packet,
            // its packets, and lists of a length that hangs on them
            Codec::Bonk => 448 * K + 24 * samples + 128 * (s.packet_frames as usize).max(2048),
            Codec::Acm => 512 * K + 10 * samples,
            Codec::Imc | Codec::Iac => 128 * K + packet,
            Codec::Osq | Codec::WavArc | Codec::Shorten => 256 * K + 24 * samples,
            Codec::Adpcm | Codec::Qoa | Codec::Mace3 | Codec::Mace6 => 32 * K + packet + samples * 2,
            c if c as u8 >= Codec::Qcelp as u8 && c != Codec::TwinVq => 64 * K + packet + samples * 4,
            _ => 704 * K,
        }
    }
    pub(super) fn open(s: &Stream) -> Res<Box<dyn Decoder>> {
        let mut ape = [0; 18];
        let repeat = matches!(s.codec, Codec::Opus | Codec::Vorbis | Codec::Hca)
            && s.extra.starts_with(b"ft.loop\0")
            && s.extra.len() >= 16;
        let extra = if s.codec == Codec::Xll {
            &b"fXLL"[..]
        } else if repeat {
            &s.extra[16..]
        } else if s.codec == Codec::Ape {
            if s.extra.len() != 6 || !matches!(s.bits, 8 | 16 | 24) {
                return Err(Error::Unsupported("APE format"));
            }
            ape[4] = s.bits;
            ape[12..].copy_from_slice(&s.extra);
            &ape[..]
        } else {
            &s.extra[..]
        };
        let len = i32::try_from(extra.len()).map_err(|_| Error::TooBig)?;
        room::ask(memory(s))?;
        let mut err = 0;
        // dec_open copies extra and never retains the error pointer.
        let p = serial(|| unsafe {
            dec_open(
                if s.codec == Codec::Xll { Codec::Dts } else { s.codec } as i32,
                s.rate as i32,
                s.channels.into(),
                extra.as_ptr(),
                len,
                &mut err,
            )
        });
        let ptr = NonNull::new(p).ok_or(match err {
            -2 | -12 => Error::NoMemory,
            -4 => Error::Unsupported("codec"),
            _ => Error::Bad("decoder setup"),
        })?;
        let piece = match s.codec {
            Codec::Ape => Some(4608),
            Codec::Mpc8 => Some(1152),
            Codec::WmaPro => Some(8192),
            Codec::WmaLossless => Some(16384),
            Codec::WmaVoice => Some(480),
            c if c as u8 >= Codec::TrueHd as u8 => Some(s.packet_frames),
            _ => None,
        };
        Ok(Box::new(Packed(ptr, s.rate, piece, s.codec, repeat)))
    }
    /// DSD that WavPack has packed
    struct PackedBits {
        packed: Packed,
        /// Room for the bytes of one packet, in fours because the C side asks for numbers
        room: Vec<i32>,
        channels: usize,
        frames: i32,
        bits: Box<dyn Decoder>,
    }
    pub(super) fn packed_bits(s: &Stream) -> Res<Box<dyn Decoder>> {
        let bits = crate::dsd::decoder(s)?;
        let (channels, bytes) = (s.channels as usize, s.packet_frames as usize * s.channels as usize);
        room::ask(192 * 1024 + s.packet_bytes as usize + 2 * bytes)?;
        let version = s.extra.get(4..6).ok_or(Error::Short)?;
        let mut err = 0;
        // As in `open`. The rate is that of the packets, whatever is said here.
        let p = serial(|| unsafe { dec_open(s.codec as i32, 48_000, channels as i32, version.as_ptr(), 2, &mut err) });
        let p = NonNull::new(p).ok_or(if err == -2 { Error::NoMemory } else { Error::Bad("decoder setup") })?;
        let packed = Packed(p, s.rate, None, s.codec, false);
        let mut room = Vec::new();
        room.try_reserve_exact(bytes.div_ceil(4)).map_err(|_| Error::NoMemory)?;
        room.resize(bytes.div_ceil(4), 0);
        Ok(Box::new(PackedBits { packed, room, channels, frames: s.packet_frames as i32, bits }))
    }
    impl Decoder for PackedBits {
        fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
            let n = i32::try_from(packet.len()).map_err(|_| Error::TooBig)?;
            let (d, room, mut rate) = (self.packed.0.as_ptr(), self.room.as_mut_ptr(), 0);
            // For this codec it writes a byte for each channel and frame: `room` holds `frames` of them.
            let got = serial(|| unsafe { dec_packet(d, packet.as_ptr(), n, room, self.frames, &mut rate) });
            if got <= 0 || got > self.frames || rate != self.packed.1 as i32 {
                return Err(Error::Bad("audio packet"));
            }
            // SAFETY: any four bytes are a number, and all of them are filled.
            let bytes = unsafe { core::slice::from_raw_parts(room.cast::<u8>(), 4 * self.room.len()) };
            self.bits.decode(bytes.get(..got as usize * self.channels).ok_or(Error::Short)?, out)
        }
        fn end(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
            self.bits.end(out)
        }
        fn rate(&self) -> u32 {
            self.bits.rate()
        }
        fn flush(&mut self) {
            self.packed.flush();
            self.bits.flush();
        }
    }
    impl Packed {
        /// What a call of dec.c gave: the frames in `out`, and their rate
        fn call(
            &mut self,
            out: &mut [[i32; 2]],
            f: impl FnOnce(*mut c_void, *mut i32, i32, *mut i32) -> i32,
        ) -> Res<usize> {
            let cap = i32::try_from(out.len()).map_err(|_| Error::TooBig)?;
            let mut rate = self.1 as i32;
            // The C cap counts pairs. Arrays are contiguous, pointers borrowed for this call.
            let got = serial(|| f(self.0.as_ptr(), out.as_mut_ptr().cast(), cap, &mut rate));
            if got < 0 || got > cap || rate <= 0 {
                return Err(Error::Bad("audio packet"));
            }
            // The HCA transform in FFmpeg 9.1 has the opposite polarity to the encoder and vgmstream.
            if self.3 == Codec::Hca {
                for v in out[..got as usize].as_flattened_mut() {
                    *v = v.saturating_neg();
                }
            }
            self.1 = rate as u32;
            Ok(got as usize)
        }
    }
    impl Decoder for Packed {
        fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
            let (cut, packet) = if self.4 {
                let (head, data) = packet.split_at_checked(9).ok_or(Error::Short)?;
                if head[8] != 0 {
                    self.flush()
                }
                (Some(head), data)
            } else {
                (None, packet)
            };
            let n = i32::try_from(packet.len()).map_err(|_| Error::TooBig)?;
            let got =
                self.call(out, |d, out, cap, rate| unsafe { dec_packet(d, packet.as_ptr(), n, out, cap, rate) })?;
            let Some(header) = cut else { return Ok(got) };
            let mut h = ft_base::Rd::new(header);
            let skip = h.u16le()? as usize;
            let keep = h.u16le()? as usize;
            let left = h.u32le()? as u64;
            if keep == 0 {
                return Ok(0);
            }
            if skip + keep > got {
                return Err(Error::Short);
            }
            if skip != 0 {
                out.copy_within(skip..skip + keep, 0)
            }
            if left > 0 {
                let span = self.1 as u64 * 8;
                let step = (1u64 << 47).div_ceil(span);
                let mut gain = left.min(span) * step;
                for pair in &mut out[..keep] {
                    for v in pair {
                        *v = ((*v as i64 * (gain >> 16) as i64) >> 31) as i32
                    }
                    gain = gain.saturating_sub(step);
                }
            }
            Ok(keep)
        }
        fn piece(&self) -> Option<u32> {
            self.2
        }
        fn more(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
            self.call(out, |d, out, cap, rate| unsafe { dec_more(d, 0, out, cap, rate) })
        }
        fn end(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
            self.call(out, |d, out, cap, rate| unsafe { dec_more(d, 1, out, cap, rate) })
        }
        fn rate(&self) -> u32 {
            self.1
        }
        fn flush(&mut self) {
            // Exclusive access to a live context.
            serial(|| unsafe { dec_flush(self.0.as_ptr()) });
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use alloc::{sync::Arc, vec, vec::Vec};
    #[test]
    fn registry() {
        for (codec, id) in [
            (Codec::Tta, 9),
            (Codec::WavPack, 10),
            (Codec::Ape, 11),
            (Codec::Mpc7, 12),
            (Codec::Mpc8, 13),
            (Codec::Tak, 14),
            (Codec::Ac3, 15),
            (Codec::Eac3, 16),
            (Codec::Dts, 17),
            (Codec::AmrNb, 18),
            (Codec::AmrWb, 19),
            (Codec::Speex, 20),
            (Codec::Wma1, 24),
            (Codec::Wma2, 25),
            (Codec::WmaPro, 26),
            (Codec::WmaLossless, 27),
            (Codec::WmaVoice, 28),
            (Codec::TrueHd, 29),
            (Codec::Als, 38),
            (Codec::Qdm2, 45),
            (Codec::G722, 53),
            (Codec::Dss, 62),
            (Codec::Nellymoser, 65),
            (Codec::Dfpwm, 74),
            (Codec::Adpcm, 78),
            (Codec::Imc, 82),
            (Codec::Iac, 83),
        ] {
            assert_eq!(codec as u8, id);
        }
    }
    #[test]
    fn access_unit() {
        let data = include_bytes!("../../clips/mp3.fpk");
        let s = Stream {
            codec: Codec::Mp3,
            rate: 44100,
            channels: 2,
            bits: 0,
            extra: vec![],
            start: 0,
            frames: None,
            guess: 0,
            packet_frames: 1152,
            packet_bytes: 1045,
            pcm: None,
            whole: None,
        };
        let decoder = Libs.make(&s);
        if !NATIVE {
            assert!(matches!(decoder, Err(Error::Unsupported("built without decoders"))));
            return;
        }
        let mut d = decoder.unwrap();
        let p = &data[36..36 + u32::from_le_bytes(data[32..36].try_into().unwrap()) as usize];
        let mut out = vec![[0; 2]; 1152];
        assert!(d.decode(&[], &mut out).is_err());
        assert_eq!(d.decode(p, &mut out), Ok(1152));
        assert_eq!(d.rate(), 44100);
        d.flush();
        assert_eq!(d.decode(p, &mut out), Ok(1152));
    }
    /// All that is to be heard of a file, on the left
    fn heard(file: &[u8], name: &str) -> Vec<f64> {
        let mut demux = ft_media::open(Box::new(Arc::new(file.to_vec())), name).unwrap();
        let mut d = Libs.make(demux.stream()).unwrap();
        let mut packet = vec![0; demux.stream().packet_bytes as usize];
        let (mut out, mut all) = (vec![[0; 2]; 65536], Vec::new());
        while let Some(p) = demux.next(&mut packet).unwrap() {
            let n = d.decode(&packet[..p.len], &mut out).unwrap();
            all.extend(&out[..n]);
        }
        loop {
            match d.end(&mut out).unwrap() {
                0 => break,
                n => all.extend(&out[..n]),
            }
        }
        let s = demux.stream();
        let all = all.iter().skip(s.start as usize).map(|f: &[i32; 2]| f[0] as f64 / 2f64.powi(31));
        all.take(s.frames.map_or(usize::MAX, |n| n as usize)).collect()
    }
    #[test]
    #[cfg(ft_native)]
    #[ignore = "needs ~/ctr/clips from tools/clips"]
    fn he_aac_duration_and_rate() {
        let dir = std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("ctr/clips");
        for name in ["he.m4a", "hev2.m4a"] {
            let file = std::fs::read(dir.join(name)).unwrap();
            let mut demux = ft_media::open(Box::new(Arc::new(file)), name).unwrap();
            let mut decoder = Libs.make(demux.stream()).unwrap();
            let rate = if ft_media::EXTENDED_AUDIO { 44100 } else { 22050 };
            let frames = if ft_media::EXTENDED_AUDIO { 132680 } else { 66340 };
            let mut packet = vec![0; 8192];
            let mut out = vec![[0; 2]; 4096];
            let mut n = 0;
            let mut signal = false;
            while let Some(p) = demux.next(&mut packet).unwrap() {
                let got = decoder.decode(&packet[..p.len], &mut out).unwrap();
                assert_eq!(decoder.rate(), rate, "{name}");
                assert_eq!(got, if ft_media::EXTENDED_AUDIO { 2048 } else { 1024 });
                signal |= out[..got].iter().any(|f| f[0] != 0);
                n += got;
            }
            let s = demux.stream();
            assert_eq!((s.rate, s.frames), (rate, Some(frames)), "{name}");
            assert!(signal && n as u64 >= frames + s.start as u64);
        }
    }

    /// A tone of 9000 frames, as loud at both ends as in the middle, out of the encoders that others use (tools/songs/tone.sh).
    /// Theirs begin and end it here, too. FFmpeg by itself cuts off or adds a block of WMA and 481 frames of Musepack.
    #[test]
    fn first_and_last_frame() {
        if !NATIVE {
            return;
        }
        for (file, name, frames) in [
            (&include_bytes!("../../clips/tone-2.wma")[..], "a.wma", 10752),
            (include_bytes!("../../clips/tone-pro.wma"), "pro.wma", 9000),
            (include_bytes!("../../clips/tone.mpc"), "a.mpc", 9000),
        ] {
            if !ft_media::EXTENDED_AUDIO && name == "pro.wma" {
                let result = ft_media::open(Box::new(Arc::new(file.to_vec())), name);
                assert!(matches!(result, Err(Error::Unsupported(_))));
                continue;
            }
            let got = heard(file, name);
            assert_eq!(got.len(), frames, "{name}");
            let step = std::f64::consts::TAU * 440.0 / 44100.0;
            for (part, at) in got[..9000].chunks(500).zip((0..).step_by(500)) {
                let off = |(i, x): (usize, &f64)| (x - (step * (at + i) as f64).cos() * 8000.0 / 32768.0).powi(2);
                let mean = (part.iter().enumerate().map(off).sum::<f64>() / 500.0).sqrt();
                assert!(mean < 0.02, "{name} at {at}: {mean}");
            }
        }
    }
    /// Sixteen seconds of a scale, played with the instruments of the app
    /// Blocks of WavPack with DSD that is only copied, 1022 bytes of each channel in every block
    fn bits_in_wavpack(bits: &[u8], double: u8) -> Vec<u8> {
        let blocks = bits.chunks(2044).enumerate().map(|(i, b)| {
            let sum = b.iter().fold(u32::MAX, |sum, &b| sum.wrapping_mul(3).wrapping_add(b as u32));
            let words = (b.len() as u32 + 2) / 2;
            let numbers = [
                32 - 8 + 4 + 2 * words,
                0x410,
                bits.len() as u32 / 2,
                i as u32 * 1022,
                b.len() as u32 / 2,
                1 << 31 | 12 << 23 | 0x1800,
                sum,
            ];
            let head = numbers.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
            [b"wvpk", &head[..], &[14 | 128, words as u8, (words >> 8) as u8, 0, double, 0], b].concat()
        });
        blocks.collect::<Vec<_>>().concat()
    }
    /// The same bits sound the same in WavPack and without it, also after a jump.
    #[test]
    fn dsd_in_wavpack() {
        if !NATIVE {
            return;
        }
        let mut seed = 1u32;
        let mut noise = || {
            seed = (seed ^ seed >> 15).wrapping_mul(0x2C1B_3C6D).wrapping_add(1);
            0x69u8.rotate_left(seed >> 29) ^ (seed >> 27 & 1) as u8
        };
        let bits: Vec<u8> = (0..60_000).map(|_| noise()).collect();
        for (double, rate) in [(2, 352_800), (3, 705_600)] {
            let file = bits_in_wavpack(&bits, double);
            let mut m = ft_media::open(Box::new(Arc::new(file)), "a.wv").unwrap();
            let s = m.stream().clone();
            assert_eq!((s.codec, s.rate, s.length()), (Codec::DsdMsbf, rate, 30_000));
            let mut plain = Libs.make(&Stream { extra: Vec::new(), ..s.clone() }).unwrap();
            let mut packed = Libs.make(&s).unwrap();
            assert_eq!(packed.rate(), 88_200);
            let (mut a, mut b) = (vec![[0; 2]; 65_536], vec![[0; 2]; 65_536]);
            let (mut whole, mut room) = (Vec::<[i32; 2]>::new(), vec![0; s.packet_bytes as usize]);
            for piece in bits.chunks(2044) {
                let p = m.next(&mut room).unwrap().unwrap();
                let n = packed.decode(&room[..p.len], &mut a).unwrap();
                assert_eq!(plain.decode(piece, &mut b).unwrap(), n);
                assert!(a[..n] == b[..n], "at {}", p.at);
                whole.extend(&a[..n]);
            }
            assert!(m.next(&mut room).unwrap().is_none());
            let (n, k) = (packed.end(&mut a).unwrap(), plain.end(&mut b).unwrap());
            assert!(n > 0 && n == k && a[..n] == b[..n]);

            // back to a place, with enough before it for the filters
            let at = m.seek(20_000).unwrap();
            assert!(at + 4096 <= 20_000 && at % 8 == 0);
            packed.flush();
            let per = rate as usize / 88_200;
            let (mut now, mut same) = (at as usize / per, 0);
            while let Some(p) = m.next(&mut room).unwrap() {
                let n = packed.decode(&room[..p.len], &mut a).unwrap();
                for x in &a[..n] {
                    if now * per >= 20_000 {
                        assert_eq!(*x, whole[now]);
                        same += 1;
                    }
                    now += 1;
                }
            }
            assert!(same > 1000 && now == whole.len());
            // a broken packet is an error, and no sound of its own
            let n = room.len().min(500);
            assert!(packed.decode(&room[..n], &mut a).is_err());
        }
    }
    fn midi() -> Vec<u8> {
        let mut track = vec![0, 0xC0, 0];
        for k in 0..32 {
            track.extend([0, 0x90, 48 + k, 100, 0x83, 0x60, 0x80, 48 + k, 0]);
        }
        track.extend([0, 0xFF, 0x2F, 0]);
        let mut file = b"MThd\0\0\0\x06\0\0\0\x01\x01\xE0MTrk".to_vec();
        file.extend((track.len() as u32).to_be_bytes());
        file.extend(track);
        file
    }
    struct App;
    impl ft_media::render::Beside for App {
        fn open(&self, name: &str) -> Res<Box<dyn ft_base::Source>> {
            let bank = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/midi.bank");
            if name == ft_media::render::BANK {
                return Ok(Box::new(Arc::new(std::fs::read(bank).unwrap())));
            }
            Err(Error::Missing)
        }
    }
    #[test]
    fn computed_music() {
        if !render::AVAILABLE {
            return;
        }
        let open = |beside| ft_media::open_with(Box::new(Arc::new(midi())), "a.mid", beside).unwrap();
        assert!(matches!(Libs.make(open(None).stream()), Err(Error::Missing)), "no instruments");
        let mut demux = open(Some(Arc::new(App)));
        let (mut a, mut b) = (Libs.make(demux.stream()).unwrap(), Libs.make(demux.stream()).unwrap());
        let frames = a.frames().unwrap();
        assert!((16 * 32_728..24 * 32_728).contains(&frames), "{frames}");
        let mut packet = [0; 12];
        let mut all: Vec<[i32; 2]> = vec![];
        while all.len() < frames as usize {
            let p = demux.next(&mut packet).unwrap().unwrap();
            let mut out = [[0; 2]; 1024];
            assert_eq!(a.ready(&packet), Ok(true));
            let n = a.decode(&packet, &mut out).unwrap();
            assert_eq!((p.at, n), (all.len() as u64, (frames - p.at).min(1024) as usize));
            all.extend(&out[..n]);
        }
        demux.next(&mut packet).unwrap();
        assert_eq!(a.decode(&packet, &mut [[0; 2]; 1024]), Ok(0));
        // A jump sounds as if it had been played up to there, but for the echo of the room.
        for at in [400_000, 100_000, 100_001, 3] {
            demux.seek(at).unwrap();
            demux.next(&mut packet).unwrap();
            let mut out = [[0; 2]; 1024];
            while !b.ready(&packet).unwrap() {}
            assert_eq!(b.decode(&packet, &mut out), Ok(1024));
            let far = out.iter().zip(&all[at as usize..]).map(|(x, y)| x[0].abs_diff(y[0])).max().unwrap();
            assert!(far < 1 << 27, "{at}: {far}");
        }
        // torn off in the middle of a note: an error or a song, never more
        for n in 0..midi().len() {
            if let Ok(d) = ft_media::open(Box::new(Arc::new(midi()[..n].to_vec())), "a.mid") {
                let _ = Libs.make(d.stream());
            }
        }
    }
    /// Bytes at their places
    fn at(len: usize, parts: &[(usize, &[u8])]) -> Vec<u8> {
        let mut b = vec![0; len];
        parts.iter().for_each(|&(at, p)| b[at..at + p.len()].copy_from_slice(p));
        b
    }
    /// Ten seconds of a square wave, `more` samples of 44.1 kHz of which are played again
    fn vgm(more: u32) -> Vec<u8> {
        let mut b = at(0x100, &[(0, b"Vgm "), (8, &0x170u32.to_le_bytes()), (0x34, &0xCCu32.to_le_bytes())]);
        b[0x0C..0x10].copy_from_slice(&3_579_545u32.to_le_bytes());
        b.extend([0x50, 0x8E, 0x50, 0x0F, 0x50, 0x90]);
        let mut left = 441_000;
        while left > 0 {
            if left == more {
                let to = b.len() as u32 - 0x1C;
                b[0x1C..0x20].copy_from_slice(&to.to_le_bytes());
                b[0x20..0x24].copy_from_slice(&more.to_le_bytes());
            }
            b.extend([0x61, 0x44, 0xAC]);
            left -= 44_100;
        }
        b.push(0x66);
        let end = b.len() as u32 - 4;
        b[4..8].copy_from_slice(&end.to_le_bytes());
        b[0x18..0x1C].copy_from_slice(&441_000u32.to_le_bytes());
        b
    }
    fn made(b: &[u8], name: &str, beside: Option<Arc<dyn ft_media::render::Beside>>) -> Res<Box<dyn Decoder>> {
        Libs.make(ft_media::open_with(Box::new(Arc::new(b.to_vec())), name, beside)?.stream())
    }
    /// A short MIPS-generated stereo ramp and one miniUSF overlay from tools/usf/fixtures.py.
    /// The companion files only live through open. Cancellation still works after a seek.
    #[test]
    #[cfg(ft_render)]
    fn usf_card_overlay_and_cancellation() {
        use core::sync::atomic::{AtomicBool, Ordering};
        struct Card {
            new: bool,
            mini: Vec<u8>,
            base: Option<Vec<u8>>,
            stop: AtomicBool,
        }
        impl ft_media::render::Beside for Card {
            fn open(&self, name: &str) -> Res<Box<dyn ft_base::Source>> {
                assert!(self.new);
                let bytes = match name {
                    ft_media::render::SELF => &self.mini,
                    "shared.usflib" => self.base.as_ref().ok_or(Error::Missing)?,
                    _ => return Err(Error::Missing),
                };
                Ok(Box::new(Arc::new(bytes.clone())))
            }
            fn new_console(&self) -> bool {
                self.new
            }
            fn cancelled(&self) -> bool {
                self.stop.load(Ordering::Acquire)
            }
        }
        let le = |words: &[u32]| words.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<u8>>();
        let mut mini = le(&[
            0x21465350, 0x00000018, 0x00000000, 0x00000000, 0x00000000, 0x34365253, 0x00000004, 0x00001778, 0x254a0259,
            0x00000000,
        ]);
        mini.extend_from_slice(b"[TAG]_lib=shared.usflib\nlength=6\nfade=0\n");
        let library = le(&[
            0x21465350, 0x00000098, 0x00000000, 0x00000000, 0x00000000, 0x34365253, 0x00000008, 0x00000000, 0x23d8a6c8,
            0x00400000, 0x00000008, 0x00000048, 0x000f4240, 0x80001000, 0x00000064, 0x0000175c, 0x3c08a450, 0x240905f0,
            0xad090010, 0x240a0000, 0x3c0b8000, 0x356b4000, 0x240c0200, 0x254a0185, 0x000a6c00, 0x000d6d03, 0x000d6c00,
            0x000a8440, 0x00108503, 0x320effff, 0x01ae6825, 0xad6d0000, 0x258cffff, 0x1580fff5, 0x256b0004, 0x240f4000,
            0xad0f0000, 0x240f0800, 0xad0f0004, 0x1000ffec, 0x00000000, 0x00000000,
        ]);
        let card = |new, base| Arc::new(Card { new, mini: mini.clone(), base, stop: AtomicBool::new(false) });
        let open = |c: Arc<Card>| made(&mini, "Bravo.miniusf", Some(c));
        assert!(matches!(open(card(false, None)), Err(Error::TooHeavy)));
        assert!(matches!(open(card(true, None)), Err(Error::Missing)));
        let live = card(true, Some(library));
        let mut d = open(live.clone()).unwrap();
        assert_eq!(d.frames(), Some(6 * 32_728));
        let packet = |at: u64| [&at.to_le_bytes()[..], &1024u32.to_le_bytes()].concat();
        let mut first = [[0; 2]; 1024];
        assert_eq!(d.decode(&packet(0), &mut first), Ok(1024));
        assert!(first.iter().any(|f| f[0] != 0 && f[0] != f[1]));
        assert_eq!(d.ready(&packet(4 * 32_728)), Ok(false));
        let mut more = [[0; 2]; 1024];
        assert_eq!(d.decode(&packet(0), &mut more), Ok(1024));
        assert_eq!(more, first);
        live.stop.store(true, Ordering::Release);
        assert!(d.ready(&packet(5 * 32_728)).is_err());
        drop(d);
        assert!(matches!(open(live.clone()), Err(Error::Stopped)));
        live.stop.store(false, Ordering::Release);
        let mut d = open(live).unwrap();
        assert_eq!(d.decode(&packet(0), &mut more), Ok(1024));
        assert_eq!(more, first);
    }
    #[test]
    fn logs_of_sound_chips() {
        if !render::AVAILABLE {
            return;
        }
        // The library and the decoder agree about the length, whatever the header says about the loop.
        for (more, less, factor, seconds) in [
            (0, 0, 0, 10),
            (132_300, 0, 0, 21),
            (132_300, 0, 0x10, 21),
            (132_300, 0, 0x20, 27),
            (132_300, 1, 0x20, 24),
            (132_300, 0xFF, 0, 24),
            (132_300, 5, 1, 18),
        ] {
            let mut b = vgm(more);
            (b[0x7E], b[0x7F]) = (less, factor);
            let ms = ft_media::probe(&mut &b[..], "a.vgm").unwrap().ms;
            let frames = made(&b, "a.vgm", None).unwrap().frames().unwrap();
            assert_eq!((ms, frames.div_ceil(32_728)), (seconds * 1000, seconds as u64), "{less} {factor}");
        }
        // A wrong length in the header does not matter while the mark at the end is there.
        let mut b = vgm(0);
        b[5] += 1;
        assert!(made(&b, "a.vgm", None).is_ok());
        assert!(matches!(made(&b[..b.len() - 1], "a.vgm", None), Err(Error::Bad(_))));
        assert!(matches!(made(&b[..b.len() - 9], "a.vgm", None), Err(Error::Bad(_))));
    }
    /// Sets a saw going at 1000; what is called 50 times in a second, at 1010, raises it.
    const TUNE: [u8; 24] = [
        0xA9, 0x0F, 0x8D, 0x18, 0xD4, 0xA9, 0xF0, 0x8D, 0x06, 0xD4, 0xA9, 0x21, 0x8D, 0x04, 0xD4, 0x60, //
        0xE6, 0x02, 0xA5, 0x02, 0x8D, 0x01, 0xD4, 0x60,
    ];
    /// Somebody jumps far ahead and back to the beginning before the decoder has got there.
    #[test]
    fn a_jump_that_is_given_up() {
        if !render::AVAILABLE {
            return;
        }
        let packet = |at: u64| [&at.to_le_bytes()[..], &1024u32.to_le_bytes()].concat();
        let sid = at(0x94, &[(0, b"PSID\0\x02\0\x7c\x10\0\x10\0\x10\x10\0\x01\0\x01"), (0x7C, &TUNE)]);
        let mut d = made(&sid, "a.sid", None).unwrap();
        let mut first = [[0; 2]; 1024];
        assert_eq!(d.decode(&packet(0), &mut first), Ok(1024));
        assert!(first.iter().any(|f| f[0] != 0));
        let mut d = made(&sid, "a.sid", None).unwrap();
        assert_eq!((d.ready(&packet(4_000_000)), d.reached() > 0), (Ok(false), true));
        let mut again = [[0; 2]; 1024];
        assert_eq!(d.decode(&packet(0), &mut again), Ok(1024));
        assert!(first == again);
    }
    /// A song in a folder where nothing else is, and what it asks for
    struct Alone(Vec<u8>, std::sync::Mutex<Vec<std::string::String>>);
    impl ft_media::render::Beside for Alone {
        fn open(&self, name: &str) -> Res<Box<dyn ft_base::Source>> {
            if name == ft_media::render::SELF {
                return Ok(Box::new(Arc::new(self.0.clone())));
            }
            self.1.lock().unwrap().push(name.into());
            Err(Error::Missing)
        }
    }
    /// Too little makes the console run out of memory in the middle of a song, too much refuses one that there is room for.
    /// The numbers were counted on real files under QEMU (codec/cost.py).
    #[cfg(ft_native)]
    #[test]
    fn the_rare_ones_ask_for_what_they_take() {
        for (codec, packet_frames, packet_bytes, took) in
            [(Codec::Rka, 32_768, 100_000, 1532), (Codec::Bonk, 2048, 4096, 772), (Codec::Acm, 4096, 4096, 544)]
        {
            let s = Stream {
                codec,
                rate: 44_100,
                channels: 2,
                bits: 16,
                frames: None,
                guess: 0,
                packet_frames,
                packet_bytes,
                pcm: None,
                whole: None,
                extra: Vec::new(),
                start: 0,
            };
            let asks = super::native::memory(&s) >> 10;
            assert!((took..took + took / 2).contains(&asks), "{codec:?} asks for {asks} K and takes {took} K");
        }
    }
    #[test]
    fn why_a_song_is_not_played() {
        if !render::AVAILABLE {
            return;
        }
        let why = |b: &[u8], name| made(b, name, None).err().unwrap();
        let unsupported = |b: &[u8], name| assert!(matches!(why(b, name), Error::Unsupported(_)), "{name}");
        let mut silent = vgm(0);
        silent[0x0C..0x10].fill(0);
        unsupported(&silent, "no chip that is known.vgm");
        let mut sid = at(0x90, &[(0, b"PSID\0\x02\0\x7c\x10\0\x10\0\x10\0\0\x01\0\x01"), (0x7C, &[0x60; 20])]);
        assert!(made(&sid, "a.sid", None).is_ok());
        sid[0x77] = 1;
        unsupported(&sid, "data for another player.sid");
        (sid[0], sid[0x77]) = (b'R', 2);
        unsupported(&sid, "basic.sid");
        assert!(matches!(why(b"PSID\0\x02", "a.sid"), Error::Bad(_)));
        let sap = b"SAP\r\nTYPE R\r\nINIT 1000\r\n\xff\xff\0\x20\0\x20\x60";
        unsupported(sap, "a.sap");

        // packed: larger than the memory, or only cut off
        let packed = |b: &[u8], full: u32| {
            let mut gz = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0];
            for (k, part) in b.chunks(0xFFFF).enumerate() {
                gz.push(((k + 1) * 0xFFFF >= b.len()) as u8);
                gz.extend([part.len() as u16, !(part.len() as u16)].iter().flat_map(|n| n.to_le_bytes()));
                gz.extend(part);
            }
            gz.extend(ft_base::crc32(0, b).to_le_bytes());
            gz.extend(full.to_le_bytes());
            gz
        };
        let song = vgm(0);
        assert!(made(&packed(&song, song.len() as u32), "a.vgz", None).is_ok());
        assert!(matches!(why(&packed(&song, 1 << 30), "a.vgz"), Error::Bad(_)));

        // Unsupported hardware is distinct from an unknown PSF version.
        // A PSF header wins even when the original name is misleading.
        for sign in [0x02, 0x11, 0x12, 0x21, 0x41] {
            let bytes = [b"PSF", &[sign][..], &[0; 12]].concat();
            let alone = Arc::new(Alone(bytes.clone(), Default::default()));
            assert_eq!(made(&bytes, "a.psf", Some(alone.clone())).err(), Some(Error::TooHeavy));
            assert!(alone.1.lock().unwrap().is_empty());
        }
        // programs of other consoles, and such that want a library: named by somebody in Japan, in a folder below
        for (name, sign, wants) in [
            ("a.psf", 3, false),
            ("a.psf", 0x7e, false),
            ("a.minipsf", 1, true),
            ("a.minigsf", 0x22, true),
            ("a.mini2sf", 0x24, true),
            ("a.minincsf", 0x25, true),
        ] {
            let song = [b"PSF", &[sign][..], &[0; 12], b"[TAG]_lib=Libs\\\x83\x5c.lib\n"].concat();
            let alone = Arc::new(Alone(song.clone(), Default::default()));
            let why = made(&song, name, Some(alone.clone())).err().unwrap();
            if wants {
                assert_eq!((why, &alone.1.lock().unwrap()[0][..]), (Error::Missing, "Libs/ソ.lib"), "{name}");
            } else {
                assert!(matches!(why, Error::Unsupported(_)), "{name} {why}");
            }
        }
    }
}
