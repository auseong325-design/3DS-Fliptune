// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/pc.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const LAPTOP: Sprite = Sprite { tex: Tex(0x5202), x: 0, y: 0, w: 280, h: 236, scale: 1 };
pub const LEAF: Sprite = Sprite { tex: Tex(0x5200), x: 92, y: 0, w: 28, h: 32, scale: 1 };
pub const ROUTER: Sprite = Sprite { tex: Tex(0x5200), x: 0, y: 0, w: 88, h: 64, scale: 1 };
pub const LAMP: Sprite = Sprite { tex: Tex(0x5200), x: 92, y: 52, w: 10, h: 10, scale: 1 };
pub const LAMP_AT: (f32, f32) = (26., 46.);
pub const PARCEL: Sprite = Sprite { tex: Tex(0x5201), x: 0, y: 0, w: 116, h: 134, scale: 1 };
pub const LAMP_LARGE: Sprite = Sprite { tex: Tex(0x5200), x: 92, y: 36, w: 11, h: 12, scale: 1 };
pub const LAMP_LARGE_AT: (f32, f32) = (36., 62.);
