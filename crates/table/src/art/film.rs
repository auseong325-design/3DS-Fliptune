// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/film.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const TAPE: Sprite = Sprite { tex: Tex(0x5100), x: 0, y: 0, w: 336, h: 186, scale: 1 };
pub const GLASS: Sprite = Sprite { tex: Tex(0x5102), x: 0, y: 0, w: 252, h: 72, scale: 1 };
pub const PACK: Sprite = Sprite { tex: Tex(0x5100), x: 340, y: 0, w: 160, h: 160, scale: 1 };
pub const HUB: Sprite = Sprite { tex: Tex(0x5103), x: 84, y: 0, w: 40, h: 40, scale: 1 };
pub const RECORDER: Sprite = Sprite { tex: Tex(0x5104), x: 0, y: 0, w: 400, h: 92, scale: 1 };
pub const REMOTE: Sprite = Sprite { tex: Tex(0x5101), x: 0, y: 0, w: 308, h: 134, scale: 1 };
pub const EYE: Sprite = Sprite { tex: Tex(0x5103), x: 108, y: 44, w: 16, h: 12, scale: 1 };
pub const EYE_ON: Sprite = Sprite { tex: Tex(0x5103), x: 0, y: 46, w: 16, h: 12, scale: 1 };
pub const HUB_SMALL: Sprite = Sprite { tex: Tex(0x5103), x: 84, y: 44, w: 20, h: 20, scale: 1 };
pub const LABEL0: Sprite = Sprite { tex: Tex(0x5107), x: 0, y: 0, w: 292, h: 58, scale: 1 };
pub const LABEL1: Sprite = Sprite { tex: Tex(0x5107), x: 296, y: 0, w: 292, h: 58, scale: 1 };
pub const LABEL2: Sprite = Sprite { tex: Tex(0x5107), x: 592, y: 0, w: 292, h: 58, scale: 1 };
pub const LABEL3: Sprite = Sprite { tex: Tex(0x5108), x: 0, y: 0, w: 292, h: 58, scale: 1 };
pub const SPINE0: Sprite = Sprite { tex: Tex(0x5105), x: 0, y: 0, w: 296, h: 32, scale: 1 };
pub const SPINE1: Sprite = Sprite { tex: Tex(0x5105), x: 300, y: 0, w: 296, h: 32, scale: 1 };
pub const SPINE2: Sprite = Sprite { tex: Tex(0x5105), x: 600, y: 0, w: 296, h: 32, scale: 1 };
pub const SPINE3: Sprite = Sprite { tex: Tex(0x5106), x: 0, y: 0, w: 296, h: 32, scale: 1 };
pub const PLAY: Sprite = Sprite { tex: Tex(0x5102), x: 0, y: 76, w: 96, h: 48, scale: 1 };
pub const PLAY_DOWN: Sprite = Sprite { tex: Tex(0x5102), x: 100, y: 76, w: 96, h: 48, scale: 1 };
pub const SIDE: Sprite = Sprite { tex: Tex(0x5103), x: 0, y: 0, w: 80, h: 42, scale: 1 };
pub const SIDE_DOWN: Sprite = Sprite { tex: Tex(0x5104), x: 404, y: 0, w: 80, h: 42, scale: 1 };
pub const SMALL: Sprite = Sprite { tex: Tex(0x5102), x: 200, y: 76, w: 44, h: 24, scale: 1 };
pub const SMALL_DOWN: Sprite = Sprite { tex: Tex(0x5102), x: 200, y: 104, w: 44, h: 24, scale: 1 };
pub const SHELF: Sprite = Sprite { tex: Tex(0x5109), x: 0, y: 0, w: 320, h: 240, scale: 1 };
