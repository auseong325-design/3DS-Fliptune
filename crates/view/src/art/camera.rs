// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/camera.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const DIAL_A: Sprite = Sprite { tex: Tex(0x2500), x: 0, y: 0, w: 300, h: 24, scale: 1 };
pub const DIAL_B: Sprite = Sprite { tex: Tex(0x2500), x: 0, y: 28, w: 300, h: 24, scale: 1 };
pub const GLOW: Sprite = Sprite { tex: Tex(0x2501), x: 0, y: 0, w: 64, h: 64, scale: 1 };
pub const TUNNEL: Sprite = Sprite { tex: Tex(0x2501), x: 0, y: 68, w: 64, h: 64, scale: 1 };
pub const SHADE: Sprite = Sprite { tex: Tex(0x2502), x: 0, y: 0, w: 75, h: 29, scale: 1 };
pub const SHADE_PHOTO: Sprite = Sprite { tex: Tex(0x2502), x: 79, y: 0, w: 28, h: 23, scale: 1 };
pub const ATLAS: Tex = Tex(0x2503);
pub const BACK_ATLAS: Tex = Tex(0x2504);
pub const PLAIN: Tex = Tex(0x2505);
pub const CASE: Tex = Tex(0x2506);
pub const WRAP: Tex = Tex(0x2507);
pub const BACK: Tex = Tex(0x2508);
pub const WHEEL: Tex = Tex(0x2509);
pub const BUTTON: Tex = Tex(0x250A);
pub const KEY: Tex = Tex(0x250B);
pub const FLASH: Tex = Tex(0x250C);
pub const FLASH_LIT: Tex = Tex(0x250D);
pub const GLASS: Tex = Tex(0x250E);
pub const GLASS_OPEN: Tex = Tex(0x250F);
pub const LAMP: Tex = Tex(0x2510);
pub const LAMP_LIT: Tex = Tex(0x2511);
pub const CORD: Tex = Tex(0x2512);
pub const CARTON: Tex = Tex(0x2513);
pub const PHOTO: Tex = Tex(0x2514);
pub const PICTURE: Tex = Tex(0x2515);
