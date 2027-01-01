// SPDX-License-Identifier: GPL-3.0-only
//! MPEG-H LC speaker output. One bounded arena for the whole playback.
//! Native code writes the arena during initialization and owns no Rust data.
use super::*;
use alloc::vec::Vec;
use core::ffi::{c_int, c_void};
use core::mem::MaybeUninit;

unsafe extern "C" {
    fn ft_mpegh_init(space: *mut c_void, bytes: usize, cfg: *const u8, n: usize, rate: u32, channels: u32) -> c_int;
    fn ft_mpegh_frame(space: *mut c_void, data: *const u8, n: usize, dst: *mut i32, capacity: usize) -> c_int;
}

const SPACE: usize = 12 << 20;
const FRAME: usize = 1024;
const BAD: Error = Error::Bad("MPEG-H frame");

struct Mpegh {
    arena: Vec<MaybeUninit<u64>>,
    cfg: Vec<u8>,
    rate: u32,
    channels: u32,
    max: usize,
    ready: bool,
    used: bool,
}

pub(super) fn open(s: &Stream) -> Res<Box<dyn Decoder>> {
    let max = match s.channels {
        1 => 768,
        2 => 1536,
        6 => 1664,
        _ => return Err(Error::Unsupported("MPEG-H channels")),
    };
    if s.codec != Codec::Mpegh
        || !(6..=64).contains(&s.extra.len())
        || !matches!(s.rate, 44100 | 48000)
        || s.packet_frames != FRAME as u32
        || s.packet_bytes == 0
        || s.packet_bytes > max
        || s.start != if s.rate == 48000 { 496 } else { 256 }
    {
        return Err(Error::Unsupported("MPEG-H configuration"));
    }
    let mut arena = Vec::new();
    // Native setup zeroes every active region before use. Do not first
    // touch twelve MiB on the audio thread and then clear it a second time.
    arena.try_reserve_exact(SPACE / 8).map_err(|_| Error::NoMemory)?;
    // A single large allocation uses the upper heap on 3DS. Asking for
    // twelve MiB in small pieces would first expand the opposite heap.
    // Probe only the remaining small-object headroom after reserving it.
    ft_base::room::ask(0)?;
    let mut dec = Mpegh {
        arena,
        cfg: ft_base::room::copy(&s.extra)?,
        rate: s.rate,
        channels: s.channels.into(),
        max: s.packet_bytes as usize,
        ready: false,
        used: false,
    };
    dec.flush();
    if !dec.ready {
        return Err(Error::Bad("MPEG-H configuration"));
    }
    Ok(Box::new(dec))
}

impl Decoder for Mpegh {
    fn rate(&self) -> u32 {
        self.rate
    }

    fn flush(&mut self) {
        if self.ready && !self.used {
            return;
        }
        // The arena's capacity never changes. Only the native caller can
        // read the initialized storage. Persistent pointers stay inside it.
        self.ready = native::serial(|| unsafe {
            ft_mpegh_init(
                self.arena.as_mut_ptr().cast(),
                SPACE,
                self.cfg.as_ptr(),
                self.cfg.len(),
                self.rate,
                self.channels,
            ) == 1
        });
        self.used = false;
    }

    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        if !self.ready {
            return Err(BAD);
        }
        if out.len() < FRAME {
            return Err(Error::Short);
        }
        if !(2..=self.max).contains(&packet.len()) || (!self.used && packet[0] & 0x80 == 0) {
            return Err(BAD);
        }
        self.used = true;
        // Borrowed input and output do not outlive this call. One access
        // unit always advances the untrimmed clock by exactly 1024 samples.
        let n = native::serial(|| unsafe {
            ft_mpegh_frame(
                self.arena.as_mut_ptr().cast(),
                packet.as_ptr(),
                packet.len(),
                out.as_mut_ptr().cast(),
                out.len(),
            )
        });
        if n != FRAME as i32 {
            self.ready = false;
            return if n == -2 { Err(Error::Unsupported("MPEG-H time-domain audio")) } else { Err(BAD) };
        }
        Ok(FRAME)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use alloc::{sync::Arc, vec};
    use ft_base::Source;

    fn source(bytes: Vec<u8>) -> Box<dyn Source> {
        Box::new(Arc::new(bytes))
    }

    #[test]
    fn packet_and_workspace_checks() {
        let s = Stream {
            codec: Codec::Mpegh,
            rate: 48000,
            channels: 2,
            bits: 0,
            extra: vec![11, 25, 0, 128, 2, 18, 1, 128, 0],
            start: 496,
            frames: None,
            guess: 0,
            packet_frames: 1024,
            packet_bytes: 1536,
            pcm: None,
            whole: None,
        };
        let mut out = [[0; 2]; FRAME];
        let mut dec = open(&s).unwrap();
        assert!(dec.decode(&[0, 0], &mut out).is_err());
        assert!(matches!(dec.decode(&[0x80, 0], &mut out[..FRAME - 1]), Err(Error::Short)));
        assert!(dec.decode(&[0; 1537], &mut out).is_err());
        assert!(dec.decode(&[0x80, 0], &mut out).is_err());
        drop(dec);
        for i in [0, 1, 2, 3, 4, 5] {
            let mut bad = s.clone();
            bad.extra[i] = 255;
            assert!(open(&bad).is_err(), "field {i}");
        }
    }

    #[test]
    fn native_arena_and_output_limits() {
        let cfg = [11, 25, 0, 128, 2, 18, 1, 128, 0];
        let mut arena = Vec::<MaybeUninit<u64>>::with_capacity(SPACE / 8 + 1);
        let p = arena.as_mut_ptr().cast::<c_void>();
        let mut out = vec![[17_i32; 2]; FRAME];
        let src = [0x80u8, 0];
        native::serial(|| unsafe {
            let init = |p, n, ch| ft_mpegh_init(p, n, cfg.as_ptr(), cfg.len(), 48000, ch);
            assert_eq!(init(p, SPACE - 8, 2), 0);
            assert_eq!(init(p.cast::<u8>().add(1).cast(), SPACE, 2), 0);
            assert_eq!(init(p, SPACE, 6), 0);
            assert_eq!(init(p, SPACE, 2), 1);
            let dst = out.as_mut_ptr().cast();
            assert_eq!(ft_mpegh_frame(p, src.as_ptr(), src.len(), dst, FRAME - 1), 0);
            assert_eq!(ft_mpegh_frame(p, core::ptr::null(), 2, dst, FRAME), 0);
            assert_eq!(ft_mpegh_frame(p, src.as_ptr(), 1, dst, FRAME), 0);
            assert_eq!(ft_mpegh_frame(p, src.as_ptr(), src.len(), core::ptr::null_mut(), FRAME), 0);
        });
        assert!(out.iter().all(|&p| p == [17, 17]));
    }

    #[test]
    fn separate_history_and_late_core_change() {
        let Some(dir) = std::env::var_os("FT_MHAS_FIXTURES") else {
            return;
        };
        let data = std::fs::read(std::path::PathBuf::from(dir).join("six.mhas")).unwrap();
        let mut song = ft_media::open(source(data), "six.mhas").unwrap();
        let s = song.stream().clone();
        let (mut a, mut b) = (open(&s).unwrap(), open(&s).unwrap());
        let mut packet = vec![0; s.packet_bytes as usize];
        let mut x = vec![[0; 2]; FRAME];
        let mut y = x.clone();
        for _ in 0..8 {
            let p = song.next(&mut packet).unwrap().unwrap();
            assert_eq!(a.decode(&packet[..p.len], &mut x).unwrap(), FRAME);
            assert_eq!(b.decode(&packet[..p.len], &mut y).unwrap(), FRAME);
            assert_eq!(x, y);
        }
        let p = song.next(&mut packet).unwrap().unwrap();
        packet[0] |= 0x40;
        assert_eq!(a.decode(&packet[..p.len], &mut x), Err(Error::Unsupported("MPEG-H time-domain audio")));
        packet[0] &= !0x40;
        assert_eq!(a.decode(&packet[..p.len], &mut x), Err(BAD));
        assert_eq!(b.decode(&packet[..p.len], &mut y).unwrap(), FRAME);
        a.flush();
        song.seek(0).unwrap();
        let p = song.next(&mut packet).unwrap().unwrap();
        assert_eq!(a.decode(&packet[..p.len], &mut x).unwrap(), FRAME);
    }

    // Optional. tools/codecs/mhas_vectors.py creates one original synthetic
    // bitstream and an upstream 24-bit reference for each case.
    #[test]
    fn reference_pcm_and_seeks() {
        let Some(dir) = std::env::var_os("FT_MHAS_FIXTURES") else {
            return;
        };
        let path = std::path::PathBuf::from(dir);
        for name in ["pulse", "two", "wide", "six", "cd", "longone", "longtwo", "longsix", "longcd"] {
            let data = std::fs::read(path.join(alloc::format!("{name}.mhas"))).unwrap();
            let wav = std::fs::read(path.join(alloc::format!("{name}.ref24.wav"))).unwrap();
            let at = wav.windows(4).position(|x| x == b"data").unwrap() + 8;
            let pcm = &wav[at..];
            let mut song = ft_media::open(source(data), "test.mhas").unwrap();
            let s = song.stream().clone();
            let mut d = open(&s).unwrap();
            assert_eq!(d.rate(), s.rate);
            while song.study().unwrap().more {}
            let frames = song.stream().frames.unwrap();
            assert_eq!(frames * 6, pcm.len() as u64, "{name}");
            let mut packet = vec![0; s.packet_bytes as usize];
            let mut out = vec![[0; 2]; FRAME];
            for target in [0, frames * 2 / 3 + 31, frames * 9 / 10 + 13, frames / 10, 0] {
                let origin = target + s.start as u64;
                let first = song.seek(origin).unwrap();
                assert!(first <= origin);
                d.flush();
                let mut offset = target;
                while let Some(p) = song.next(&mut packet).unwrap() {
                    let n = d.decode(&packet[..p.len], &mut out).unwrap();
                    assert_eq!(n, FRAME);
                    assert_eq!(p.warm_up, p.at + n as u64 <= origin);
                    let skipped = origin.saturating_sub(p.at).min(n as u64) as usize;
                    if skipped == n {
                        continue;
                    }
                    assert_eq!(p.at + skipped as u64, offset + s.start as u64);
                    for sample in &out[skipped..n] {
                        for ch in 0..2 {
                            let i = offset as usize * 6 + ch * 3;
                            let expected = i32::from_le_bytes([0, pcm[i], pcm[i + 1], pcm[i + 2]]);
                            assert_eq!(sample[ch], expected, "{name} {target} at {offset} ch{ch}");
                        }
                        offset += 1;
                    }
                }
                assert_eq!(offset, frames, "{name} seek to {target}");
            }
        }
    }
}
