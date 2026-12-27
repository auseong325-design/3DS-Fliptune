// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/cd.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x2900), x: 0, y: 0, w: 64, h: 57, scale: 1 };
pub const SHADE_STUB: Sprite = Sprite { tex: Tex(0x2900), x: 0, y: 61, w: 26, h: 54, scale: 1 };
pub const ATLAS: Tex = Tex(0x2901);
pub const PANE: Tex = Tex(0x2902);
pub const SPECTRUM: Tex = Tex(0x2903);
pub const SOFTLY: Tex = Tex(0x2904);
pub const BASE: Tex = Tex(0x2905);
pub const HUB: Tex = Tex(0x2906);
pub const BOOK: Tex = Tex(0x2907);
pub const COVER: Tex = Tex(0x2908);
pub const BLANK: Tex = Tex(0x2909);
pub const DISC: Tex = Tex(0x290A);
pub const FAST: Tex = Tex(0x290B);
pub const PRICE: Tex = Tex(0x290C);
pub const STUB: Tex = Tex(0x290D);
pub const LID: Tex = Tex(0x290E);
pub const LID_IN: Tex = Tex(0x290F);
pub const MIDDLE: Tex = Tex(0x2910);
pub const SOFT: Tex = Tex(0x2911);
