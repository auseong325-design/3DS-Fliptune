// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/sticky.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const LEAF: Sprite = Sprite { tex: Tex(0x4402), x: 0, y: 0, w: 200, h: 152, scale: 1 };
pub const PAD: Sprite = Sprite { tex: Tex(0x4400), x: 0, y: 0, w: 50, h: 37, scale: 1 };
pub const PAD_OPEN: Sprite = Sprite { tex: Tex(0x4401), x: 0, y: 0, w: 50, h: 37, scale: 1 };
pub const SHADE: Sprite = Sprite { tex: Tex(0x4403), x: 0, y: 0, w: 112, h: 88, scale: 1 };
