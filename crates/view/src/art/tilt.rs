// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/tilt.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x2E00), x: 0, y: 0, w: 46, h: 51, scale: 1 };
pub const SHADE_PEN: Sprite = Sprite { tex: Tex(0x2E01), x: 0, y: 0, w: 22, h: 96, scale: 1 };
pub const ATLAS: Tex = Tex(0x2E02);
pub const RIBBED: Tex = Tex(0x2E03);
pub const HOUSE: Tex = Tex(0x2E04);
pub const DISC: Tex = Tex(0x2E05);
pub const SLEEVE: Tex = Tex(0x2E06);
pub const CARD: Tex = Tex(0x2E07);
pub const RIBS: Tex = Tex(0x2E08);
pub const RIBS_FAR: Tex = Tex(0x2E09);
pub const PEN: Tex = Tex(0x2E0A);
