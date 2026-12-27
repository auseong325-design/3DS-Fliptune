// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/rings.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const BUBBLE: Sprite = Sprite { tex: Tex(0x2A00), x: 0, y: 0, w: 24, h: 24, scale: 1 };
pub const SONG: Sprite = Sprite { tex: Tex(0x2A01), x: 0, y: 109, w: 16, h: 16, scale: 1 };
pub const SONG_OFF: Sprite = Sprite { tex: Tex(0x2A01), x: 20, y: 109, w: 16, h: 16, scale: 1 };
pub const CAST: Sprite = Sprite { tex: Tex(0x2A01), x: 0, y: 81, w: 24, h: 24, scale: 1 };
pub const SHADE: Sprite = Sprite { tex: Tex(0x2A01), x: 0, y: 38, w: 68, h: 39, scale: 1 };
pub const SHADE_SIDE: Sprite = Sprite { tex: Tex(0x2A01), x: 0, y: 0, w: 71, h: 34, scale: 1 };
pub const ATLAS: Tex = Tex(0x2A02);
pub const CLEAR: Tex = Tex(0x2A03);
pub const TANK: Tex = Tex(0x2A04);
pub const CASE: Tex = Tex(0x2A05);
pub const PAD: Tex = Tex(0x2A06);
pub const PAD_IN: Tex = Tex(0x2A07);
pub const RING: Tex = Tex(0x2A08);
pub const RING_FAR: Tex = Tex(0x2A09);
pub const PANE: Tex = Tex(0x2A0A);
