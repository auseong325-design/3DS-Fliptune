// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/musicbox.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const PIN: Sprite = Sprite { tex: Tex(0x2600), x: 0, y: 0, w: 16, h: 16, scale: 1 };
pub const DOT: Sprite = Sprite { tex: Tex(0x2600), x: 0, y: 20, w: 8, h: 8, scale: 1 };
pub const SHADE: Sprite = Sprite { tex: Tex(0x2601), x: 0, y: 0, w: 64, h: 41, scale: 1 };
pub const ARM_SHADE: Sprite = Sprite { tex: Tex(0x2601), x: 0, y: 45, w: 44, h: 18, scale: 1 };
pub const KEY_SHADE: Sprite = Sprite { tex: Tex(0x2601), x: 0, y: 67, w: 36, h: 16, scale: 1 };
pub const ATLAS: Tex = Tex(0x2602);
pub const CASE: Tex = Tex(0x2603);
pub const WORKS: Tex = Tex(0x2604);
pub const TRIM: Tex = Tex(0x2605);
pub const ROLL: Tex = Tex(0x2606);
pub const FAN: Tex = Tex(0x2607);
pub const LID: Tex = Tex(0x2608);
pub const KEY: Tex = Tex(0x2609);
pub const CRANK: Tex = Tex(0x260A);
pub const GRIP: Tex = Tex(0x260B);
pub const CARD: Tex = Tex(0x260C);
pub const TOOTH: Tex = Tex(0x260D);
pub const BOARD: Tex = Tex(0x260E);
