// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/qr.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const TILL: Sprite = Sprite { tex: Tex(0x4E00), x: 0, y: 0, w: 248, h: 194, scale: 1 };
pub const HEAD: Sprite = Sprite { tex: Tex(0x4E00), x: 0, y: 238, w: 248, h: 10, scale: 1 };
pub const EDGE: Sprite = Sprite { tex: Tex(0x4E00), x: 0, y: 252, w: 248, h: 4, scale: 1 };
pub const FOOT: Sprite = Sprite { tex: Tex(0x4E00), x: 0, y: 198, w: 248, h: 36, scale: 1 };
