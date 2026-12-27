// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/photos.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const POCKET: Sprite = Sprite { tex: Tex(0x4F00), x: 0, y: 0, w: 92, h: 56, scale: 1 };
pub const INSIDE: Sprite = Sprite { tex: Tex(0x4F00), x: 0, y: 60, w: 92, h: 34, scale: 1 };
pub const POCKET_LARGE: Sprite = Sprite { tex: Tex(0x4F01), x: 0, y: 0, w: 252, h: 146, scale: 1 };
pub const INSIDE_LARGE: Sprite = Sprite { tex: Tex(0x4F01), x: 0, y: 150, w: 252, h: 66, scale: 1 };
pub const REVERSE: Tex = Tex(0x4F02);
