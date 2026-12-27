// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/globe.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const STICKER_SHADE: Sprite = Sprite { tex: Tex(0x2000), x: 0, y: 56, w: 10, h: 10, scale: 1 };
pub const FLAKE: Sprite = Sprite { tex: Tex(0x2001), x: 0, y: 0, w: 16, h: 16, scale: 1 };
pub const AIR: Sprite = Sprite { tex: Tex(0x2001), x: 0, y: 20, w: 16, h: 16, scale: 1 };
pub const BEHIND: Sprite = Sprite { tex: Tex(0x2002), x: 0, y: 0, w: 126, h: 126, scale: 1 };
pub const BEHIND_LOW: Sprite = Sprite { tex: Tex(0x2002), x: 0, y: 130, w: 126, h: 126, scale: 1 };
pub const SHADE: Sprite = Sprite { tex: Tex(0x2000), x: 0, y: 0, w: 55, h: 52, scale: 1 };
pub const ATLAS: Tex = Tex(0x2003);
pub const CLEAR: Tex = Tex(0x2004);
pub const FOOT: Tex = Tex(0x2005);
pub const KEY: Tex = Tex(0x2006);
pub const TOWN: Tex = Tex(0x2007);
pub const MAN: Tex = Tex(0x2008);
pub const LAMPS: Tex = Tex(0x2009);
pub const GLASS: Tex = Tex(0x200A);
pub const STICKER: Tex = Tex(0x200B);
