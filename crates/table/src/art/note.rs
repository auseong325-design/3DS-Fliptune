// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/note.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const LOOP: Sprite = Sprite { tex: Tex(0x4300), x: 232, y: 0, w: 16, h: 28, scale: 1 };
pub const PIN: Sprite = Sprite { tex: Tex(0x4300), x: 212, y: 0, w: 16, h: 42, scale: 1 };
pub const CLAMP: Sprite = Sprite { tex: Tex(0x4300), x: 0, y: 0, w: 132, h: 34, scale: 1 };
pub const STAMP: Sprite = Sprite { tex: Tex(0x4300), x: 136, y: 0, w: 72, h: 56, scale: 1 };
