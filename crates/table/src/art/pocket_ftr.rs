// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/pocket_ftr.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const POCKET: Sprite = Sprite { tex: Tex(0x5600), x: 0, y: 0, w: 110, h: 100, scale: 1 };
