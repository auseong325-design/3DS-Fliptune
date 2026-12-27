// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/capsule.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x2400), x: 0, y: 0, w: 79, h: 64, scale: 1 };
pub const ROUND: Sprite = Sprite { tex: Tex(0x2400), x: 83, y: 0, w: 38, h: 38, scale: 1 };
pub const SQUARE: Sprite = Sprite { tex: Tex(0x2400), x: 83, y: 42, w: 30, h: 35, scale: 1 };
pub const ATLAS: Tex = Tex(0x2401);
pub const CLEAR: Tex = Tex(0x2402);
pub const MILKY: Tex = Tex(0x2403);
pub const SMOKE: Tex = Tex(0x2404);
pub const BODY: Tex = Tex(0x2405);
pub const BELOW: Tex = Tex(0x2406);
pub const LID: Tex = Tex(0x2407);
pub const ROTOR: Tex = Tex(0x2408);
pub const COVER: Tex = Tex(0x2409);
pub const CRANK: Tex = Tex(0x240A);
pub const COIN: Tex = Tex(0x240B);
pub const PILE: Tex = Tex(0x240C);
pub const PRINT_EN: Tex = Tex(0x240D);
pub const FLAP: Tex = Tex(0x240E);
pub const BALL0: Tex = Tex(0x240F);
pub const BALL1: Tex = Tex(0x2410);
pub const BALL2: Tex = Tex(0x2411);
pub const BALL3: Tex = Tex(0x2412);
pub const BALL4: Tex = Tex(0x2413);
pub const BALL5: Tex = Tex(0x2414);
pub const FARCUP: Tex = Tex(0x2415);
pub const FARTOP: Tex = Tex(0x2416);
pub const CUP: Tex = Tex(0x2417);
pub const BAND: Tex = Tex(0x2418);
pub const SLIP_UP: Tex = Tex(0x2419);
pub const SLIP_LOW: Tex = Tex(0x241A);
pub const PIC_UP: Tex = Tex(0x241B);
pub const PIC_LOW: Tex = Tex(0x241C);
pub const BLANK_UP: Tex = Tex(0x241D);
pub const BLANK_LOW: Tex = Tex(0x241E);
pub const LEAVES: Tex = Tex(0x241F);
pub const RING: Tex = Tex(0x2420);
pub const CAR: Tex = Tex(0x2421);
pub const STONE: Tex = Tex(0x2422);
pub const FARSTONE: Tex = Tex(0x2423);
pub const TOP: Tex = Tex(0x2424);
pub const GLASS: Tex = Tex(0x2425);
pub const LEAF: Tex = Tex(0x2426);
pub const DOME: Tex = Tex(0x2427);
pub const MARBLE: Tex = Tex(0x2428);
