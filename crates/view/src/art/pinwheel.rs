// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/pinwheel.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const STIR0: Sprite = Sprite { tex: Tex(0x2700), x: 0, y: 0, w: 128, h: 128, scale: 1 };
pub const BLUR0: Sprite = Sprite { tex: Tex(0x2700), x: 0, y: 396, w: 64, h: 64, scale: 1 };
pub const STIR1: Sprite = Sprite { tex: Tex(0x2700), x: 0, y: 132, w: 128, h: 128, scale: 1 };
pub const BLUR1: Sprite = Sprite { tex: Tex(0x2702), x: 0, y: 0, w: 64, h: 64, scale: 1 };
pub const STIR2: Sprite = Sprite { tex: Tex(0x2700), x: 0, y: 264, w: 128, h: 128, scale: 1 };
pub const BLUR2: Sprite = Sprite { tex: Tex(0x2702), x: 0, y: 68, w: 64, h: 64, scale: 1 };
pub const STIR3: Sprite = Sprite { tex: Tex(0x2701), x: 0, y: 0, w: 128, h: 128, scale: 1 };
pub const BLUR3: Sprite = Sprite { tex: Tex(0x2702), x: 0, y: 136, w: 64, h: 64, scale: 1 };
pub const SHADE: Sprite = Sprite { tex: Tex(0x2703), x: 41, y: 0, w: 62, h: 62, scale: 1 };
pub const SHADE_ROUND: Sprite = Sprite { tex: Tex(0x2703), x: 41, y: 66, w: 62, h: 62, scale: 1 };
pub const SHADE_STICK: Sprite = Sprite { tex: Tex(0x2703), x: 0, y: 0, w: 22, h: 70, scale: 1 };
pub const SHADE_STRAW: Sprite = Sprite { tex: Tex(0x2703), x: 26, y: 0, w: 11, h: 70, scale: 1 };
pub const MIC: Sprite = Sprite { tex: Tex(0x2703), x: 107, y: 0, w: 12, h: 14, scale: 1 };
pub const MIC_OFF: Sprite = Sprite { tex: Tex(0x2703), x: 107, y: 18, w: 12, h: 14, scale: 1 };
pub const PAPER0: Tex = Tex(0x2704);
pub const PAPER1: Tex = Tex(0x2705);
pub const PAPER2: Tex = Tex(0x2706);
pub const PAPER3: Tex = Tex(0x2707);
pub const ATLAS: Tex = Tex(0x2708);
pub const STICK: Tex = Tex(0x2709);
pub const STRAW: Tex = Tex(0x270A);
pub const PIN: Tex = Tex(0x270B);
pub const BEAD: Tex = Tex(0x270C);
pub const WHEEL: Tex = Tex(0x270D);
