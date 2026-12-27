// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/reader.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Nine, Sprite, Tex};

pub const CLOTH24: Sprite = Sprite { tex: Tex(0x5000), x: 40, y: 158, w: 24, h: 154, scale: 1 };
pub const CLOTH30: Sprite = Sprite { tex: Tex(0x5000), x: 0, y: 316, w: 30, h: 154, scale: 1 };
pub const CLOTH36: Sprite = Sprite { tex: Tex(0x5000), x: 0, y: 158, w: 36, h: 154, scale: 1 };
pub const CLOTH44: Sprite = Sprite { tex: Tex(0x5000), x: 0, y: 0, w: 44, h: 154, scale: 1 };
pub const PAPER18: Sprite = Sprite { tex: Tex(0x5002), x: 0, y: 0, w: 18, h: 144, scale: 1 };
pub const PAPER24: Sprite = Sprite { tex: Tex(0x5001), x: 0, y: 0, w: 24, h: 144, scale: 1 };
pub const PAPER30: Sprite = Sprite { tex: Tex(0x5000), x: 34, y: 316, w: 30, h: 144, scale: 1 };
pub const COMIC: Sprite = Sprite { tex: Tex(0x5000), x: 48, y: 0, w: 16, h: 150, scale: 1 };
pub const BOARDS: Sprite = Sprite { tex: Tex(0x5003), x: 0, y: 0, w: 152, h: 212, scale: 1 };
pub const GILT: Sprite = Sprite { tex: Tex(0x5004), x: 0, y: 0, w: 144, h: 184, scale: 1 };
pub const PAGES: Sprite = Sprite { tex: Tex(0x5006), x: 0, y: 0, w: 152, h: 22, scale: 1 };
pub const RIBBON: Nine = Nine { sprite: Sprite { tex: Tex(0x5005), x: 0, y: 0, w: 7, h: 40, scale: 1 }, edge: [3, 2, 3, 8], repeat: false };
pub const EAR: Sprite = Sprite { tex: Tex(0x5000), x: 34, y: 464, w: 26, h: 26, scale: 1 };
pub const CRATE: Tex = Tex(0x5007);
pub const EDGES: Tex = Tex(0x5008);
