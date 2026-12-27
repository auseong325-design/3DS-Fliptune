// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/sounds.py`.

pub const TURN0: u16 = 0x4F00;
pub const TURN1: u16 = 0x4F01;
pub const TURN2: u16 = 0x4F02;
pub const TURN3: u16 = 0x4F03;
pub const TURN4: u16 = 0x4F04;
pub const TURN5: u16 = 0x4F05;
pub const PULL0: u16 = 0x4F06;
pub const PULL1: u16 = 0x4F07;
pub const PULL2: u16 = 0x4F08;
pub const PULL3: u16 = 0x4F09;
pub const OPEN0: u16 = 0x4F0A;
pub const OPEN1: u16 = 0x4F0B;
pub const SHUT0: u16 = 0x4F0C;
pub const SHUT1: u16 = 0x4F0D;

pub const TURN: [u16; 6] = [TURN0, TURN1, TURN2, TURN3, TURN4, TURN5];
pub const PULL: [u16; 4] = [PULL0, PULL1, PULL2, PULL3];
pub const OPEN: [u16; 2] = [OPEN0, OPEN1];
pub const SHUT: [u16; 2] = [SHUT0, SHUT1];
