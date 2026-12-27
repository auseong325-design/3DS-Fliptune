// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/packed.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const RGBA8: Sprite = Sprite { tex: Tex(0x100), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const RGB8: Sprite = Sprite { tex: Tex(0x101), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const RGBA5551: Sprite = Sprite { tex: Tex(0x102), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const RGB565: Sprite = Sprite { tex: Tex(0x103), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const RGBA4: Sprite = Sprite { tex: Tex(0x104), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const LA8: Sprite = Sprite { tex: Tex(0x105), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const L8: Sprite = Sprite { tex: Tex(0x106), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const A8: Sprite = Sprite { tex: Tex(0x107), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const LA4: Sprite = Sprite { tex: Tex(0x108), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const L4: Sprite = Sprite { tex: Tex(0x109), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const A4: Sprite = Sprite { tex: Tex(0x10A), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const ETC1: Sprite = Sprite { tex: Tex(0x10B), x: 0, y: 0, w: 38, h: 22, scale: 1 };
pub const ETC1A4: Sprite = Sprite { tex: Tex(0x10C), x: 0, y: 0, w: 38, h: 22, scale: 1 };
