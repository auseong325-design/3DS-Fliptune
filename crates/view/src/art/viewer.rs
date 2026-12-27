// SPDX-License-Identifier: MIT
//! Written by `tools/pack.py`: what is in `assets/viewer.ftg`.
#![cfg_attr(rustfmt, rustfmt::skip)]
use ft_draw::{Sprite, Tex};

pub const SHADE: Sprite = Sprite { tex: Tex(0x2C00), x: 0, y: 0, w: 70, h: 58, scale: 1 };
pub const SHADE_DISC: Sprite = Sprite { tex: Tex(0x2C00), x: 74, y: 0, w: 54, h: 53, scale: 1 };
pub const SHADE_RIM: Sprite = Sprite { tex: Tex(0x2C00), x: 74, y: 57, w: 41, h: 20, scale: 1 };
pub const ATLAS: Tex = Tex(0x2C01);
pub const DISC_ATLAS: Tex = Tex(0x2C02);
pub const PANE: Tex = Tex(0x2C03);
pub const THEATRE_ATLAS: Tex = Tex(0x2C04);
pub const BODY: Tex = Tex(0x2C05);
pub const GRIP: Tex = Tex(0x2C06);
pub const SIDE: Tex = Tex(0x2C07);
pub const BACK: Tex = Tex(0x2C08);
pub const LEVER: Tex = Tex(0x2C09);
pub const KNOB: Tex = Tex(0x2C0A);
pub const DISC: Tex = Tex(0x2C0B);
pub const VIEW0: Tex = Tex(0x2C0C);
pub const VIEW1: Tex = Tex(0x2C0D);
pub const VIEW2: Tex = Tex(0x2C0E);
pub const PICTURE: Tex = Tex(0x2C0F);
pub const PICTURE_L: Tex = Tex(0x2C10);
pub const PICTURE_R: Tex = Tex(0x2C11);
pub const BLANK: Tex = Tex(0x2C12);
pub const MILK: Tex = Tex(0x2C13);
pub const TITLE: Tex = Tex(0x2C14);
pub const GLASS: Tex = Tex(0x2C15);
pub const WINDOW: Tex = Tex(0x2C16);
pub const FILM: Tex = Tex(0x2C17);
pub const SKY: Tex = Tex(0x2C18);
pub const LIGHT: Tex = Tex(0x2C19);
pub const HILLS: Tex = Tex(0x2C1A);
pub const MEADOW: Tex = Tex(0x2C1B);
pub const SUN: Tex = Tex(0x2C1C);
pub const CLOUD: Tex = Tex(0x2C1D);
pub const BUS: Tex = Tex(0x2C1E);
pub const TREE: Tex = Tex(0x2C1F);
pub const HOME: Tex = Tex(0x2C20);
pub const ON_BUS: Tex = Tex(0x2C21);
pub const ON_TREE: Tex = Tex(0x2C22);
pub const ON_TREE_B: Tex = Tex(0x2C23);
pub const ON_TREE_C: Tex = Tex(0x2C24);
pub const ON_HOME: Tex = Tex(0x2C25);
pub const BOARD_A: Tex = Tex(0x2C26);
pub const BOARD_B: Tex = Tex(0x2C27);
pub const HOARDING: Tex = Tex(0x2C28);
