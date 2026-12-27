// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/booth.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Nine, Sprite, Tex};

pub const CASE: Nine = Nine { sprite: Sprite { tex: Tex(0x4D01), x: 0, y: 155, w: 78, h: 80, scale: 1 }, edge: [23, 22, 25, 32], repeat: true };
pub const BEZEL: Nine = Nine { sprite: Sprite { tex: Tex(0x4D02), x: 0, y: 0, w: 78, h: 80, scale: 1 }, edge: [23, 22, 25, 32], repeat: true };
pub const LEFT: Sprite = Sprite { tex: Tex(0x4D00), x: 0, y: 0, w: 55, h: 225, scale: 1 };
pub const RIGHT: Sprite = Sprite { tex: Tex(0x4D00), x: 59, y: 0, w: 55, h: 225, scale: 1 };
pub const VALANCE: Sprite = Sprite { tex: Tex(0x4D00), x: 68, y: 229, w: 42, h: 27, scale: 1 };
pub const COLLAR: Sprite = Sprite { tex: Tex(0x4D01), x: 0, y: 49, w: 102, h: 102, scale: 1 };
pub const CAP: Sprite = Sprite { tex: Tex(0x4D00), x: 166, y: 100, w: 80, h: 80, scale: 1 };
pub const DARK: Sprite = Sprite { tex: Tex(0x4D01), x: 82, y: 155, w: 39, h: 39, scale: 1 };
pub const LIT: Sprite = Sprite { tex: Tex(0x4D01), x: 82, y: 198, w: 39, h: 39, scale: 1 };
pub const RACK: Sprite = Sprite { tex: Tex(0x4D01), x: 0, y: 0, w: 115, h: 45, scale: 1 };
pub const METER: Sprite = Sprite { tex: Tex(0x4D00), x: 178, y: 184, w: 46, h: 33, scale: 1 };
pub const HEART: Sprite = Sprite { tex: Tex(0x4D00), x: 228, y: 184, w: 27, h: 31, scale: 1 };
pub const STARS: Sprite = Sprite { tex: Tex(0x4D00), x: 0, y: 229, w: 64, h: 25, scale: 1 };
pub const SCREW: Sprite = Sprite { tex: Tex(0x4D00), x: 228, y: 219, w: 18, h: 18, scale: 1 };
pub const CLOTH: Sprite = Sprite { tex: Tex(0x4D00), x: 118, y: 0, w: 44, h: 212, scale: 1 };
pub const SLOT: Nine = Nine { sprite: Sprite { tex: Tex(0x4D00), x: 118, y: 216, w: 56, h: 32, scale: 1 }, edge: [12, 14, 12, 14], repeat: true };
pub const SCISSORS: Sprite = Sprite { tex: Tex(0x4D00), x: 166, y: 0, w: 54, h: 96, scale: 1 };
