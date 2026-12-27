// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/chart.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const NO1: Sprite = Sprite { tex: Tex(0x4A01), x: 0, y: 0, w: 42, h: 54, scale: 1 };
pub const NO2: Sprite = Sprite { tex: Tex(0x4A01), x: 46, y: 0, w: 42, h: 54, scale: 1 };
pub const NO3: Sprite = Sprite { tex: Tex(0x4A01), x: 92, y: 0, w: 42, h: 54, scale: 1 };
pub const NO4: Sprite = Sprite { tex: Tex(0x4A01), x: 138, y: 0, w: 42, h: 54, scale: 1 };
pub const NO5: Sprite = Sprite { tex: Tex(0x4A01), x: 184, y: 0, w: 42, h: 54, scale: 1 };
pub const LINE: Sprite = Sprite { tex: Tex(0x4A00), x: 0, y: 0, w: 150, h: 16, scale: 1 };
pub const STAR: Sprite = Sprite { tex: Tex(0x4A02), x: 0, y: 0, w: 92, h: 92, scale: 1 };
