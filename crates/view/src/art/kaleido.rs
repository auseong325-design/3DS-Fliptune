// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/kaleido.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x2D00), x: 0, y: 68, w: 61, h: 54, scale: 1 };
pub const SHADE_ROD: Sprite = Sprite { tex: Tex(0x2D00), x: 0, y: 0, w: 36, h: 64, scale: 1 };
pub const ATLAS: Tex = Tex(0x2D01);
pub const CLEAR: Tex = Tex(0x2D02);
pub const PIECES: Tex = Tex(0x2D03);
pub const OWN: Tex = Tex(0x2D04);
pub const BODY: Tex = Tex(0x2D05);
pub const BEAD: Tex = Tex(0x2D06);
pub const END: Tex = Tex(0x2D07);
pub const RING: Tex = Tex(0x2D08);
pub const PANE: Tex = Tex(0x2D09);
pub const LENS: Tex = Tex(0x2D0A);
