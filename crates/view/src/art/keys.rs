// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/keys.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x2300), x: 0, y: 0, w: 59, h: 37, scale: 1 };
pub const RING_SHADE: Sprite = Sprite { tex: Tex(0x2300), x: 0, y: 60, w: 26, h: 26, scale: 1 };
pub const KEY_SHADE: Sprite = Sprite { tex: Tex(0x2300), x: 0, y: 41, w: 53, h: 15, scale: 1 };
pub const ATLAS: Tex = Tex(0x2301);
pub const SIGNS: Tex = Tex(0x2302);
pub const CASE: Tex = Tex(0x2303);
pub const PLATE: Tex = Tex(0x2304);
pub const SWITCH: Tex = Tex(0x2305);
pub const CAP_Y: Tex = Tex(0x2306);
pub const CAP_X: Tex = Tex(0x2307);
pub const CAP_B: Tex = Tex(0x2308);
pub const CAP_A: Tex = Tex(0x2309);
pub const KNOB: Tex = Tex(0x230A);
pub const STEM: Tex = Tex(0x230B);
pub const CUP: Tex = Tex(0x230C);
pub const LID: Tex = Tex(0x230D);
pub const PINS: Tex = Tex(0x230E);
pub const RING: Tex = Tex(0x230F);
pub const KEY: Tex = Tex(0x2310);
pub const SIGN_Y: Tex = Tex(0x2311);
pub const SIGN_X: Tex = Tex(0x2312);
pub const SIGN_B: Tex = Tex(0x2313);
pub const SIGN_A: Tex = Tex(0x2314);
