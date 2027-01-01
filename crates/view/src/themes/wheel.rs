// SPDX-License-Identifier: MIT
//! Wheel Classic. Both models use the same hit zones and menu behaviour.
use crate::art::{wheel as a, wheel_snd as snd, WHEEL as GROUP};
const NIGHT: bool = false;
const NAME: [&str; 2] = ["휠 클래식", "Wheel Classic"];
include!("wheel_face.rs");
