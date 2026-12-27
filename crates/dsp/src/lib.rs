// SPDX-License-Identifier: MIT
//! Arithmetic on sound: changing the rate, equalizer, loudness, the last step to 16 bits, meters.
//! The Rust code is the reference. On the console the innermost loops are ARM11 assembly (`arm/`), compared with the reference
//! on the PC under QEMU. No function here asks for memory after it was made, and none calls the system.
#![cfg_attr(not(test), no_std)]
extern crate alloc;

pub mod bands;
pub mod chain;
pub mod eq;
pub mod guise;
pub mod kernel;
pub mod loud;
pub mod resample;

/// One moment of sound, left and right; full scale is 1.0.
pub type Frame = [f32; 2];

/// A rate as a fraction, because the console's are not whole numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    pub num: u32,
    pub den: u32,
}
impl Rate {
    pub const fn hz(hz: u32) -> Rate {
        Rate { num: hz, den: 1 }
    }
    /// What the DSP plays without its own rate change: 16,756,991 / 512, about 32,728 Hz
    pub const NDSP: Rate = Rate { num: 16_756_991, den: 512 };
    /// The wide output: 67,027,964 / 1,408, about 47,605 Hz
    pub const CSND: Rate = Rate { num: 67_027_964, den: 1_408 };
    pub fn f64(&self) -> f64 {
        self.num as f64 / self.den as f64
    }
    /// Whole milliseconds to frames and back, without overflow for years of sound
    pub fn frames(&self, ms: u64) -> u64 {
        (ms as u128 * self.num as u128 / (self.den as u128 * 1000)) as u64
    }
    pub fn ms(&self, frames: u64) -> u64 {
        (frames as u128 * self.den as u128 * 1000 / self.num as u128) as u64
    }
}
