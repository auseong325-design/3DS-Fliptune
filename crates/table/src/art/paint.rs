// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/paint.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const PENCIL: Sprite = Sprite { tex: Tex(0x4600), x: 0, y: 80, w: 26, h: 56, scale: 1 };
pub const PEN: Sprite = Sprite { tex: Tex(0x4600), x: 28, y: 0, w: 26, h: 56, scale: 1 };
pub const PEN_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 0, y: 140, w: 26, h: 56, scale: 1 };
pub const BRUSH: Sprite = Sprite { tex: Tex(0x4600), x: 0, y: 200, w: 26, h: 56, scale: 1 };
pub const BRUSH_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 30, y: 60, w: 26, h: 56, scale: 1 };
pub const MARKER: Sprite = Sprite { tex: Tex(0x4600), x: 58, y: 0, w: 26, h: 56, scale: 1 };
pub const MARKER_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 30, y: 120, w: 26, h: 56, scale: 1 };
pub const LIGHT: Sprite = Sprite { tex: Tex(0x4600), x: 30, y: 180, w: 26, h: 56, scale: 1 };
pub const LIGHT_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 60, y: 60, w: 26, h: 56, scale: 1 };
pub const CRAYON: Sprite = Sprite { tex: Tex(0x4600), x: 88, y: 0, w: 26, h: 56, scale: 1 };
pub const CRAYON_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 60, y: 120, w: 26, h: 56, scale: 1 };
pub const PASTEL: Sprite = Sprite { tex: Tex(0x4600), x: 60, y: 180, w: 26, h: 56, scale: 1 };
pub const PASTEL_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 118, y: 0, w: 26, h: 56, scale: 1 };
pub const CHALK: Sprite = Sprite { tex: Tex(0x4600), x: 148, y: 0, w: 26, h: 56, scale: 1 };
pub const CHALK_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 178, y: 0, w: 26, h: 56, scale: 1 };
pub const SPRAY: Sprite = Sprite { tex: Tex(0x4600), x: 208, y: 0, w: 26, h: 56, scale: 1 };
pub const SPRAY_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 90, y: 60, w: 26, h: 56, scale: 1 };
pub const GEL: Sprite = Sprite { tex: Tex(0x4600), x: 90, y: 120, w: 26, h: 56, scale: 1 };
pub const GEL_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 90, y: 180, w: 26, h: 56, scale: 1 };
pub const RAINBOW: Sprite = Sprite { tex: Tex(0x4600), x: 120, y: 60, w: 26, h: 56, scale: 1 };
pub const ERASER: Sprite = Sprite { tex: Tex(0x4600), x: 150, y: 60, w: 26, h: 56, scale: 1 };
pub const BUCKET: Sprite = Sprite { tex: Tex(0x4600), x: 180, y: 60, w: 26, h: 56, scale: 1 };
pub const BUCKET_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 210, y: 60, w: 26, h: 56, scale: 1 };
pub const RULER: Sprite = Sprite { tex: Tex(0x4600), x: 120, y: 120, w: 26, h: 56, scale: 1 };
pub const STAMP: Sprite = Sprite { tex: Tex(0x4600), x: 120, y: 180, w: 26, h: 56, scale: 1 };
pub const WORDS: Sprite = Sprite { tex: Tex(0x4600), x: 150, y: 120, w: 26, h: 56, scale: 1 };
pub const WORDS_A: Sprite = Sprite { tex: Tex(0x4600), x: 150, y: 180, w: 26, h: 56, scale: 1 };
pub const SCISSORS: Sprite = Sprite { tex: Tex(0x4600), x: 180, y: 120, w: 26, h: 56, scale: 1 };
pub const DISH: Sprite = Sprite { tex: Tex(0x4601), x: 0, y: 40, w: 32, h: 32, scale: 1 };
pub const DISH_DYE: Sprite = Sprite { tex: Tex(0x4601), x: 0, y: 76, w: 32, h: 32, scale: 1 };
pub const UNDO: Sprite = Sprite { tex: Tex(0x4602), x: 0, y: 0, w: 32, h: 28, scale: 1 };
pub const LENS: Sprite = Sprite { tex: Tex(0x4603), x: 0, y: 0, w: 34, h: 40, scale: 1 };
pub const NOTE: Sprite = Sprite { tex: Tex(0x4601), x: 0, y: 0, w: 30, h: 36, scale: 1 };
pub const FAT: Sprite = Sprite { tex: Tex(0x4600), x: 0, y: 0, w: 24, h: 76, scale: 1 };
pub const PANS: Sprite = Sprite { tex: Tex(0x4604), x: 0, y: 0, w: 296, h: 38, scale: 1 };
pub const PAN_DYE: Sprite = Sprite { tex: Tex(0x4600), x: 210, y: 120, w: 28, h: 26, scale: 1 };
pub const SPOT: Sprite = Sprite { tex: Tex(0x4605), x: 0, y: 0, w: 64, h: 64, scale: 1 };
pub const BOX: Sprite = Sprite { tex: Tex(0x4606), x: 0, y: 0, w: 304, h: 62, scale: 1 };
pub const BOARD: Tex = Tex(0x4607);
pub const WOOD: Tex = Tex(0x4608);
