// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/mix.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const CASE: Sprite = Sprite { tex: Tex(0x4901), x: 0, y: 0, w: 272, h: 176, scale: 1 };
pub const CASE_BAND1: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 120, w: 272, h: 18, scale: 1 };
pub const CASE_BAND2: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 142, w: 272, h: 18, scale: 1 };
pub const CASE_BAND3: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 164, w: 272, h: 18, scale: 1 };
pub const CD_CASE: Sprite = Sprite { tex: Tex(0x4900), x: 296, y: 0, w: 214, h: 190, scale: 1 };
pub const CD_BAND1: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 194, w: 214, h: 18, scale: 1 };
pub const CD_BAND2: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 216, w: 214, h: 18, scale: 1 };
pub const CD_BAND3: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 238, w: 214, h: 18, scale: 1 };
pub const CD: Sprite = Sprite { tex: Tex(0x4901), x: 276, y: 0, w: 206, h: 208, scale: 1 };
pub const BACK0: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 0, w: 292, h: 26, scale: 1 };
pub const BACK1: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 30, w: 292, h: 26, scale: 1 };
pub const BACK2: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 60, w: 292, h: 26, scale: 1 };
pub const BACK3: Sprite = Sprite { tex: Tex(0x4900), x: 0, y: 90, w: 292, h: 26, scale: 1 };
pub const LABELS: Tex = Tex(0x4902);
pub const BAND1: Tex = Tex(0x4903);
pub const BAND2: Tex = Tex(0x4904);
pub const BAND3: Tex = Tex(0x4905);
pub const LETTER_B: Tex = Tex(0x4906);
