// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/floppy.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x2800), x: 57, y: 0, w: 61, h: 63, scale: 1 };
pub const SHADE_DRIVE: Sprite = Sprite { tex: Tex(0x2800), x: 0, y: 0, w: 53, h: 71, scale: 1 };
pub const ATLAS: Tex = Tex(0x2801);
pub const DRIVE_ATLAS: Tex = Tex(0x2802);
pub const SHELL: Tex = Tex(0x2803);
pub const FILM: Tex = Tex(0x2804);
pub const HUB: Tex = Tex(0x2805);
pub const SHUTTER: Tex = Tex(0x2806);
pub const SLIDER: Tex = Tex(0x2807);
pub const DRIVE: Tex = Tex(0x2808);
pub const FLAP: Tex = Tex(0x2809);
pub const KNOB: Tex = Tex(0x280A);
pub const LAMP_OFF: Tex = Tex(0x280B);
pub const LAMP_ON: Tex = Tex(0x280C);
