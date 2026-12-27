// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/flip.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const HALF: Sprite = Sprite { tex: Tex(0x4800), x: 0, y: 0, w: 22, h: 16, scale: 1 };
pub const LIGHT: Sprite = Sprite { tex: Tex(0x4800), x: 26, y: 0, w: 22, h: 16, scale: 1 };
pub const EDGES: Tex = Tex(0x4801);
pub const CLOTH: Tex = Tex(0x4802);
