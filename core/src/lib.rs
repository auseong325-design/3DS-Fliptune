// SPDX-License-Identifier: MIT
//! The parts of 3DS Fliptune that need no console, so that they can be tested on a PC.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
pub mod listen;
pub mod resample;
pub mod stats;
pub mod tone;
pub mod verdict;

pub const TAU: f64 = core::f64::consts::TAU;
/// What the DSP plays at: 16,756,991 / 512.
pub const NDSP_RATE: f64 = 16_756_991.0 / 512.0;
/// The CSND timer that gives the DSi its usual rate as well: 67,027,964 / 1,408.
pub const CSND_TIMER: u32 = 1408;
pub const CSND_RATE: f64 = 67_027_964.0 / CSND_TIMER as f64;
/// The microphone's own clock for "32,730 Hz".
pub const MIC_RATE: f64 = 16_756_991.0 / 512.0;
