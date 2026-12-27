// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/cassette.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Nine, Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x500), x: 0, y: 0, w: 66, h: 48, scale: 1 };
pub const ROD: Sprite = Sprite { tex: Tex(0x500), x: 70, y: 0, w: 32, h: 16, scale: 1 };
pub const NUM60: Sprite = Sprite { tex: Tex(0x500), x: 28, y: 52, w: 24, h: 17, scale: 1 };
pub const NUM90: Sprite = Sprite { tex: Tex(0x500), x: 0, y: 80, w: 24, h: 17, scale: 1 };
pub const NUM120: Sprite = Sprite { tex: Tex(0x500), x: 70, y: 20, w: 31, h: 17, scale: 1 };
pub const NUM180: Sprite = Sprite { tex: Tex(0x500), x: 70, y: 41, w: 31, h: 17, scale: 1 };
pub const DISC: Sprite = Sprite { tex: Tex(0x500), x: 106, y: 0, w: 20, h: 20, scale: 1 };
pub const PAUSE: Sprite = Sprite { tex: Tex(0x500), x: 105, y: 40, w: 8, h: 8, scale: 1 };
pub const PLAY: Sprite = Sprite { tex: Tex(0x500), x: 56, y: 52, w: 8, h: 10, scale: 1 };
pub const ARROW: Sprite = Sprite { tex: Tex(0x500), x: 121, y: 24, w: 7, h: 11, scale: 1 };
pub const ROUND: Nine = Nine { sprite: Sprite { tex: Tex(0x500), x: 105, y: 24, w: 12, h: 12, scale: 1 }, edge: [5, 5, 5, 5], repeat: false };
pub const CARD: Nine = Nine { sprite: Sprite { tex: Tex(0x500), x: 117, y: 40, w: 8, h: 8, scale: 1 }, edge: [3, 3, 3, 3], repeat: false };
pub const SOFT: Nine = Nine { sprite: Sprite { tex: Tex(0x500), x: 0, y: 52, w: 24, h: 24, scale: 1 }, edge: [10, 10, 10, 10], repeat: false };
pub const ATLAS: Tex = Tex(0x501);
pub const PANE: Tex = Tex(0x502);
pub const ROOM: Tex = Tex(0x503);
pub const MAT: Tex = Tex(0x504);
pub const WOOD: Tex = Tex(0x505);
pub const LABEL_B: Tex = Tex(0x506);
pub const SHELL: Tex = Tex(0x507);
pub const INSIDE: Tex = Tex(0x508);
pub const BACK: Tex = Tex(0x509);
pub const BACK_LABEL: Tex = Tex(0x50A);
pub const HUB: Tex = Tex(0x50B);
pub const PACK: Tex = Tex(0x50C);
pub const SCREW: Tex = Tex(0x50D);
pub const STAR: Tex = Tex(0x50E);
pub const PENCIL: Tex = Tex(0x50F);
pub const FELT: Tex = Tex(0x510);
pub const TAB: Tex = Tex(0x511);
pub const GROUND: Tex = Tex(0x512);
pub const BOX: Tex = Tex(0x513);
pub const BITS: Tex = Tex(0x514);
pub const DESK: Tex = Tex(0x515);
pub const GLASS: Tex = Tex(0x516);
