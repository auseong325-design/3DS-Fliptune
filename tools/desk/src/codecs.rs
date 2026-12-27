// SPDX-License-Identifier: GPL-3.0-only
//! The real decoders, made as slow as they are on the console and as hungry for memory.
use crate::cost;
use crate::mem::{count_for, Count};
use crate::sim::Sim;
use ft_base::Res;
use ft_dsp::Rate;
use ft_engine::{Decoder, Decoders};
use ft_media::{Codec, Stream};
use std::sync::Arc;

pub struct Slowed<D> {
    pub inner: D,
    pub sim: Arc<Sim>,
    pub out: Rate,
    pub count: &'static Count,
}
/// Memory of an open decoder on the console: heap of the C libraries, measured (codec/README.md)
fn heap(c: Codec, channels: u8) -> usize {
    match c {
        Codec::Mp3 => 45_056,
        Codec::Aac => 696_320,
        Codec::Opus => 77_824,
        Codec::Vorbis => 622_592,
        Codec::Flac => 36_864 * channels.max(2) as usize,
        Codec::Alac => 126_976,
        Codec::WavPack | Codec::Ape => 548_864,
        Codec::Tta => 647_168,
        Codec::Tak => 200_704,
        Codec::Disc => 65_536,
        Codec::Wma1 | Codec::Wma2 => 282_624,
        Codec::WmaPro => 741_376,
        Codec::WmaLossless => 905_216,
        Codec::Ac3 | Codec::Eac3 => 290_816,
        Codec::Mpc7 | Codec::Mpc8 => 106_496,
        Codec::AmrNb | Codec::AmrWb | Codec::Speex | Codec::WmaVoice => 53_248,
        _ => 0,
    }
}
impl<D: Decoders> Decoders for Slowed<D> {
    fn make(&mut self, s: &Stream) -> Res<Box<dyn Decoder>> {
        self.sim.spend(cost::MAKE);
        let inner = self.inner.make(s)?;
        let heap = heap(s.codec, s.channels);
        self.count.add(heap);
        Ok(Box::new(One {
            inner,
            sim: self.sim.clone(),
            codec: s.codec,
            grade: cost::grade(s),
            out: self.out,
            count: self.count,
            heap,
        }))
    }
}
struct One {
    inner: Box<dyn Decoder>,
    sim: Arc<Sim>,
    codec: Codec,
    grade: u32,
    out: Rate,
    count: &'static Count,
    heap: usize,
}
impl One {
    fn run(&mut self, f: impl FnOnce(&mut dyn Decoder) -> Res<usize>) -> Res<usize> {
        let r = {
            let _desk = count_for(None);
            f(&mut *self.inner)
        };
        // a lost packet has cost something too
        let n = *r.as_ref().unwrap_or(&1152) as u64;
        let mut cost = n * cost::decode(self.codec, self.grade, n == 2048);
        let rate = self.inner.rate();
        if self.out != Rate::hz(rate) {
            // changing the rate comes right behind it, in the same thread
            cost += (n as f64 * self.out.f64() / rate.max(1) as f64) as u64 * cost::resample(rate);
        }
        self.sim.spend(cost);
        r
    }
}
impl Decoder for One {
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        self.run(|d| d.decode(packet, out))
    }
    fn piece(&self) -> Option<u32> {
        self.inner.piece()
    }
    fn more(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
        self.run(|d| d.more(out))
    }
    fn end(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
        self.run(|d| d.end(out))
    }
    fn rate(&self) -> u32 {
        self.inner.rate()
    }
    fn frames(&self) -> Option<u64> {
        self.inner.frames()
    }
    fn flush(&mut self) {
        self.inner.flush();
    }
}
impl Drop for One {
    fn drop(&mut self) {
        self.count.take_off(self.heap);
    }
}
