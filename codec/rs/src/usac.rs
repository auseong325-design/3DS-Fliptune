// SPDX-License-Identifier: GPL-3.0-only
//! Preserve predictor, speech, limiter and eSBR state across seeks in the
//! *same* open MP4. No pointer-containing snapshot can outlive this decoder.
use super::*;
use alloc::vec::Vec;
use core::ffi::{c_int, c_void};
use ft_base::room::zeros;

unsafe extern "C" {
    fn ft_xaac_init(
        space: *mut c_void,
        bytes: usize,
        asc: *const u8,
        size: usize,
        rate: u32,
        channels: u32,
        frames: u32,
    ) -> c_int;
    fn ft_xaac_frame(space: *mut c_void, packet: *const u8, size: usize, out: *mut i32, capacity: usize) -> c_int;
    fn ft_xaac_save(space: *const c_void, bytes: usize, dest: *mut c_void, capacity: usize) -> usize;
    fn ft_xaac_restore(space: *mut c_void, bytes: usize, src: *const c_void, len: usize) -> c_int;
}

const SPACE: usize = 10 << 20;
const SLOTS: usize = 6;
const SLOT: usize = 512 << 10;
const BAD: Error = Error::Bad("USAC access unit");

// A seek still reads the prefix. Include access-unit boundaries so a
// reopened card with different audio cannot silently use stale predictions.
#[derive(Clone, Copy, Default)]
struct Position {
    unit: u64,
    tag: u64,
}
impl Position {
    fn advance(&mut self, packet: &[u8]) {
        let mut tag = self.tag ^ (packet.len() as u64).wrapping_mul(0x100000001b3);
        for &v in packet {
            tag = (tag ^ u64::from(v)).wrapping_mul(0x100000001b3);
        }
        self.tag = tag;
        self.unit += 1;
    }
}

#[derive(Default)]
struct Slot {
    data: Vec<u64>,
    used: usize,
    point: Position,
}
struct Usac {
    memory: Vec<u64>,
    asc: Vec<u8>,
    rate: u32,
    channels: u32,
    frames: u32,
    ready: bool,
    dirty: bool,
    history: [Slot; SLOTS],
    stride: u64,
    live: Position,
    input: Position,
}

pub(super) fn open(s: &Stream) -> Res<Box<dyn Decoder>> {
    if !(5..=2048).contains(&s.extra.len())
        || !(1..=2).contains(&s.channels)
        || !(8000..=48000).contains(&s.rate)
        || !matches!(s.packet_frames, 768 | 1024 | 2048 | 4096)
    {
        return Err(Error::Unsupported("USAC configuration"));
    }
    // Use the upper heap for the actual arena. A 10 MiB small-block probe
    // would inflate the C heap before allocating the same space again.
    let memory = zeros(SPACE / 8)?;
    ft_base::room::ask(0)?;
    let mut d = Usac {
        memory,
        asc: ft_base::room::copy(&s.extra)?,
        rate: s.rate,
        channels: s.channels.into(),
        frames: s.packet_frames,
        ready: false,
        dirty: false,
        history: Default::default(),
        stride: 0,
        live: Position::default(),
        input: Position::default(),
    };
    d.flush();
    if !d.ready {
        return Err(Error::Bad("USAC configuration"));
    }
    // Never allocate while producing samples. Degrade to fewer or no slots
    // if the music library, previous track or large cover needs the space.
    let units = s.length().saturating_add(u64::from(s.start)).div_ceil(u64::from(d.frames));
    let min_gap = (u64::from(s.rate) * 12).div_ceil(u64::from(d.frames));
    let want = (units / min_gap).saturating_sub(1).min(SLOTS as u64);
    let mut count = 0u64;
    for h in d.history.iter_mut().take(want as usize) {
        let Ok(buf) = zeros(SLOT / 8) else { break };
        h.data = buf;
        count += 1;
    }
    if count > 0 {
        d.stride = units.div_ceil(count + 1).max(min_gap);
    }
    Ok(Box::new(d))
}
impl Usac {
    fn reset(&mut self) {
        self.input = Position::default();
        self.live = Position::default();
        if self.ready && !self.dirty {
            return;
        }
        if self.dirty {
            self.memory.fill(0);
        }
        // All persistent pointers remain inside the same non-growing allocation.
        self.ready = native::serial(|| unsafe {
            ft_xaac_init(
                self.memory.as_mut_ptr().cast(),
                SPACE,
                self.asc.as_ptr(),
                self.asc.len(),
                self.rate,
                self.channels,
                self.frames,
            ) == 1
        });
        self.dirty = false;
    }
    fn remember(&mut self) {
        if self.stride == 0 || !self.live.unit.is_multiple_of(self.stride) {
            return;
        }
        let index = self.live.unit / self.stride - 1;
        if index >= SLOTS as u64 {
            return;
        }
        let slot = &mut self.history[index as usize];
        if slot.data.is_empty() || slot.used != 0 {
            return;
        }
        // Only the current decoder owns these bytes. No native decoding is in
        // progress and the two storage areas do not overlap.
        let used = unsafe { ft_xaac_save(self.memory.as_ptr().cast(), SPACE, slot.data.as_mut_ptr().cast(), SLOT) };
        if (1..=SLOT).contains(&used) {
            slot.used = used;
            slot.point = self.live;
        }
    }
}
impl Decoder for Usac {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn flush(&mut self) {
        for h in &mut self.history {
            h.used = 0;
        }
        self.reset();
    }
    fn restart(&mut self, target: u64) {
        let unit = target / u64::from(self.frames);
        let saved = self.history.iter().rev().find(|h| h.used > 0 && h.point.unit <= unit);
        self.input = Position::default();
        if self.ready && self.live.unit <= unit && saved.is_none_or(|h| h.point.unit <= self.live.unit) {
            return;
        }
        if let Some(h) = saved {
            // A saved state contains local pointers. Never accept bytes from
            // a file or a different arena, even for an identical track.
            let good =
                unsafe { ft_xaac_restore(self.memory.as_mut_ptr().cast(), SPACE, h.data.as_ptr().cast(), h.used) };
            if good == 1 {
                self.live = h.point;
                self.ready = true;
                self.dirty = true;
                return;
            }
            self.dirty = true;
        }
        self.reset();
    }
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        if !self.ready {
            return Err(BAD);
        }
        if packet.is_empty() || packet.len() > 8192 || out.len() < self.frames as usize {
            return Err(Error::Short);
        }
        self.input.advance(packet);
        // The demuxer always starts USAC history at access unit zero. Any
        // packet skipped here ends at or before the requested sample.
        if self.input.unit <= self.live.unit {
            if self.input.unit == self.live.unit && self.live.tag != self.input.tag {
                self.ready = false;
                return Err(Error::Bad("USAC stream changed"));
            }
            return Ok(0);
        }
        self.dirty = true;
        let frames = native::serial(|| unsafe {
            ft_xaac_frame(
                self.memory.as_mut_ptr().cast(),
                packet.as_ptr(),
                packet.len(),
                out.as_mut_ptr().cast(),
                out.len(),
            )
        });
        if frames != self.frames as i32 {
            self.ready = false;
            return Err(BAD);
        }
        self.live = self.input;
        self.remember();
        Ok(frames as usize)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use alloc::{format, sync::Arc, vec};
    use std::{env, fs, path::PathBuf};

    // Use the two 120s pulse/noise streams from tools/codecs/usac_vectors.py --long.
    // The script compares the reference PCM to the upstream decoder beforehand.
    #[test]
    fn exact_warm_seeks_and_changed_source() {
        let Some(dir) = env::var_os("FT_USAC_LONG") else { return };
        let path = PathBuf::from(dir);
        for label in ["long-rap", "long-linear"] {
            let bytes = fs::read(path.join(format!("{label}.m4a"))).unwrap();
            let pcm = fs::read(path.join(format!("{label}-0.s32"))).unwrap();
            let mut file = ft_media::open(Box::new(Arc::new(bytes)), "generated.m4a").unwrap();
            let t = file.stream().clone();
            let each = u64::from(t.packet_frames);
            let mut decoder = open(&t).unwrap();
            let mut packet = vec![0; t.packet_bytes as usize];
            let mut frame = vec![[0; 2]; each as usize];
            let total = pcm.len() as u64 / 8;
            let mut bypassed = 0;
            for (i, target) in
                [0, total * 5 / 6 + 37, total / 3, total - 159, total / 5, 119, 0, total / 2].into_iter().enumerate()
            {
                assert_eq!(file.seek(target).unwrap(), 0);
                decoder.restart(target);
                let mut end = 0;
                let mut skipped = 0;
                while let Some(p) = file.next(&mut packet).unwrap() {
                    let n = decoder.decode(&packet[..p.len], &mut frame).unwrap();
                    if n == 0 {
                        assert!(p.warm_up && p.at + each <= target);
                        skipped += 1;
                    } else {
                        assert_eq!(n as u64, each);
                        let at = p.at as usize * 8;
                        for (v, expected) in frame[..n].iter().flatten().zip(pcm[at..at + n * 8].chunks_exact(4)) {
                            assert_eq!(
                                *v,
                                i32::from_le_bytes(expected.try_into().unwrap()),
                                "{label} seek {i} at {}",
                                p.at
                            );
                        }
                    }
                    end = p.at + each;
                    // Interrupt a backward jump before completing its preroll,
                    // then seek to the final access unit on the same decoder.
                    if i == 2 && p.at >= each * 4 {
                        break;
                    }
                    if i == 6 && p.at > total / 4 {
                        break;
                    }
                }
                if i != 2 && i != 6 {
                    assert_eq!(end, total);
                }
                if i == 1 {
                    assert!(skipped * each > total / 2);
                }
                bypassed += skipped;
            }
            std::println!("{label} skipped {bypassed} cached access units");
            assert!(bypassed * each > total * 2);
            file.seek(total - 1).unwrap();
            decoder.restart(total - 1);
            let mut bad = false;
            while let Some(p) = file.next(&mut packet).unwrap() {
                if p.at == 0 {
                    packet[p.len - 1] ^= 1;
                }
                match decoder.decode(&packet[..p.len], &mut frame) {
                    Err(Error::Bad("USAC stream changed")) => {
                        bad = true;
                        break;
                    }
                    Ok(0) => (),
                    _ => panic!("a changed prefix was used for prediction"),
                }
            }
            assert!(bad);
            decoder.flush();
            file.seek(0).unwrap();
            let p = file.next(&mut packet).unwrap().unwrap();
            assert_eq!(decoder.decode(&packet[..p.len], &mut frame).unwrap() as u64, each);
        }
    }
}
