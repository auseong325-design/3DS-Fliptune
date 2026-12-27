// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/pack.py`: what is in `assets/voice.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Nine, Sprite, Tex};

pub const CASE: Sprite = Sprite { tex: Tex(0x4B00), x: 0, y: 120, w: 230, h: 176, scale: 1 };
pub const HUB: Sprite = Sprite { tex: Tex(0x4B00), x: 155, y: 484, w: 24, h: 24, scale: 1 };
pub const GLASS: Sprite = Sprite { tex: Tex(0x4B00), x: 0, y: 382, w: 118, h: 50, scale: 1 };
pub const SWITCH: Sprite = Sprite { tex: Tex(0x4B00), x: 158, y: 300, w: 26, h: 20, scale: 1 };
pub const REC: Sprite = Sprite { tex: Tex(0x4B01), x: 82, y: 90, w: 45, h: 38, scale: 1 };
pub const REC_DOWN: Sprite = Sprite { tex: Tex(0x4B01), x: 131, y: 90, w: 45, h: 38, scale: 1 };
pub const PLAY: Sprite = Sprite { tex: Tex(0x4B01), x: 180, y: 90, w: 44, h: 38, scale: 1 };
pub const PLAY_DOWN: Sprite = Sprite { tex: Tex(0x4B02), x: 0, y: 0, w: 44, h: 38, scale: 1 };
pub const STOP: Sprite = Sprite { tex: Tex(0x4B01), x: 216, y: 0, w: 37, h: 38, scale: 1 };
pub const STOP_DOWN: Sprite = Sprite { tex: Tex(0x4B01), x: 216, y: 42, w: 37, h: 38, scale: 1 };
pub const REW: Sprite = Sprite { tex: Tex(0x4B02), x: 48, y: 0, w: 34, h: 38, scale: 1 };
pub const REW_DOWN: Sprite = Sprite { tex: Tex(0x4B02), x: 86, y: 0, w: 34, h: 38, scale: 1 };
pub const FWD: Sprite = Sprite { tex: Tex(0x4B02), x: 0, y: 42, w: 34, h: 38, scale: 1 };
pub const FWD_DOWN: Sprite = Sprite { tex: Tex(0x4B02), x: 0, y: 84, w: 34, h: 38, scale: 1 };
pub const TAPE: Sprite = Sprite { tex: Tex(0x4B01), x: 30, y: 0, w: 90, h: 62, scale: 1 };
pub const CLIP0: Sprite = Sprite { tex: Tex(0x4B02), x: 38, y: 42, w: 26, h: 31, scale: 1 };
pub const CLIP1: Sprite = Sprite { tex: Tex(0x4B02), x: 38, y: 77, w: 26, h: 31, scale: 1 };
pub const STAND: Sprite = Sprite { tex: Tex(0x4B00), x: 122, y: 382, w: 114, h: 98, scale: 1 };
pub const MIC: Sprite = Sprite { tex: Tex(0x4B01), x: 124, y: 0, w: 88, h: 86, scale: 1 };
pub const AIR: Sprite = Sprite { tex: Tex(0x4B00), x: 240, y: 402, w: 12, h: 12, scale: 1 };
pub const SPINE: Sprite = Sprite { tex: Tex(0x4B00), x: 94, y: 436, w: 17, h: 76, scale: 1 };
pub const RACK: Sprite = Sprite { tex: Tex(0x4B00), x: 0, y: 0, w: 250, h: 116, scale: 1 };
pub const SONG: Sprite = Sprite { tex: Tex(0x4B00), x: 240, y: 382, w: 13, h: 16, scale: 1 };
pub const BED: Sprite = Sprite { tex: Tex(0x4B00), x: 234, y: 120, w: 20, h: 103, scale: 1 };
pub const ROLLER: Sprite = Sprite { tex: Tex(0x4B01), x: 0, y: 0, w: 26, h: 108, scale: 1 };
pub const PEN: Sprite = Sprite { tex: Tex(0x4B00), x: 115, y: 484, w: 36, h: 24, scale: 1 };
pub const VU: Sprite = Sprite { tex: Tex(0x4B00), x: 0, y: 300, w: 154, h: 78, scale: 1 };
pub const POINTER: Sprite = Sprite { tex: Tex(0x4B00), x: 240, y: 227, w: 4, h: 94, scale: 1 };
pub const BOX: Sprite = Sprite { tex: Tex(0x4B00), x: 0, y: 436, w: 90, h: 68, scale: 1 };
pub const SELECTOR: Sprite = Sprite { tex: Tex(0x4B00), x: 158, y: 325, w: 88, h: 53, scale: 1 };
pub const WALLET: Nine = Nine { sprite: Sprite { tex: Tex(0x4B01), x: 30, y: 66, w: 48, h: 48, scale: 1 }, edge: [12, 12, 12, 12], repeat: true };
pub const HINGE: Sprite = Sprite { tex: Tex(0x4B01), x: 228, y: 84, w: 18, h: 36, scale: 1 };
