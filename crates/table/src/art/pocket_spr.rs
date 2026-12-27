// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/pocket_spr.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const POCKET: Sprite = Sprite { tex: Tex(0x5400), x: 0, y: 0, w: 120, h: 131, scale: 1 };
