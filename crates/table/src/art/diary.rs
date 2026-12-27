// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/diary.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const COVER: Sprite = Sprite { tex: Tex(0x4700), x: 0, y: 0, w: 188, h: 218, scale: 1 };
pub const SNAIL: Sprite = Sprite { tex: Tex(0x4701), x: 0, y: 0, w: 26, h: 18, scale: 1 };
pub const FLOWERS: Sprite = Sprite { tex: Tex(0x4701), x: 0, y: 22, w: 26, h: 18, scale: 1 };
