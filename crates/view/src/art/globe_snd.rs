// SPDX-License-Identifier: MIT
//! Written by `tools/sounds.py`.

pub const SLOSH0: u16 = 0x1F00;
pub const SLOSH1: u16 = 0x1F01;
pub const SLOSH2: u16 = 0x1F02;
pub const SLOSH3: u16 = 0x1F03;
pub const SLOSH4: u16 = 0x1F04;
pub const TAP0: u16 = 0x1F05;
pub const TAP1: u16 = 0x1F06;
pub const TAP2: u16 = 0x1F07;
pub const TAP3: u16 = 0x1F08;
pub const TAP4: u16 = 0x1F09;
pub const WIND0: u16 = 0x1F0A;
pub const WIND1: u16 = 0x1F0B;
pub const WIND2: u16 = 0x1F0C;
pub const WIND3: u16 = 0x1F0D;
pub const WIND4: u16 = 0x1F0E;
pub const DOWN0: u16 = 0x1F0F;
pub const DOWN1: u16 = 0x1F10;
pub const DOWN2: u16 = 0x1F11;
pub const DOWN3: u16 = 0x1F12;
pub const DOWN4: u16 = 0x1F13;
pub const COMB0: u16 = 0x1F14;
pub const COMB1: u16 = 0x1F15;
pub const COMB2: u16 = 0x1F16;
pub const COMB3: u16 = 0x1F17;
pub const COMB4: u16 = 0x1F18;
pub const COMB5: u16 = 0x1F19;
pub const COMB6: u16 = 0x1F1A;
pub const COMB7: u16 = 0x1F1B;
pub const COMB8: u16 = 0x1F1C;
pub const COMB9: u16 = 0x1F1D;
pub const COMB10: u16 = 0x1F1E;
pub const COMB11: u16 = 0x1F1F;
pub const COMB12: u16 = 0x1F20;
pub const COMB13: u16 = 0x1F21;
pub const COMB14: u16 = 0x1F22;

pub const SLOSH: [u16; 5] = [SLOSH0, SLOSH1, SLOSH2, SLOSH3, SLOSH4];
pub const TAP: [u16; 5] = [TAP0, TAP1, TAP2, TAP3, TAP4];
pub const WIND: [u16; 5] = [WIND0, WIND1, WIND2, WIND3, WIND4];
pub const DOWN: [u16; 5] = [DOWN0, DOWN1, DOWN2, DOWN3, DOWN4];
pub const COMB: [u16; 15] =
    [COMB0, COMB1, COMB2, COMB3, COMB4, COMB5, COMB6, COMB7, COMB8, COMB9, COMB10, COMB11, COMB12, COMB13, COMB14];
/// The tone of each tooth of `COMB`, half steps from c''
pub const TONES: [i8; 15] = [-12, -7, -5, -1, 0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17];
