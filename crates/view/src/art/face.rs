// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/face.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const NAME: Sprite = Sprite { tex: Tex(0x600), x: 0, y: 0, w: 150, h: 34, scale: 1 };
pub const THREE_FIRST: Sprite = Sprite { tex: Tex(0x600), x: 0, y: 38, w: 132, h: 26, scale: 1 };
pub const THREE_LAST: Sprite = Sprite { tex: Tex(0x600), x: 154, y: 0, w: 88, h: 52, scale: 1 };
pub const SKIN: Tex = Tex(0x601);
pub const ROOM: Tex = Tex(0x602);
pub const GOLD: Tex = Tex(0x603);
pub const LINE: Tex = Tex(0x604);
pub const INK: Tex = Tex(0x605);
pub const DOTS: Tex = Tex(0x606);
pub const RESOLVE: Tex = Tex(0x607);
pub const LACQUER: Tex = Tex(0x608);
pub const VELVET: Tex = Tex(0x609);
pub const CARD: Tex = Tex(0x60A);
pub const BRASS: Tex = Tex(0x60B);
pub const STEEL: Tex = Tex(0x60C);
pub const DRUM: Tex = Tex(0x60D);
pub const KEY: Tex = Tex(0x60E);
