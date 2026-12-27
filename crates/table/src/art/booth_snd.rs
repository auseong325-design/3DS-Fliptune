// SPDX-License-Identifier: GPL-3.0-only
//! Written by `tools/sounds.py`.

pub const RELAY0: u16 = 0x4C00;
pub const RELAY1: u16 = 0x4C01;
pub const RELAY2: u16 = 0x4C02;
pub const RELAY3: u16 = 0x4C03;
pub const FEED0: u16 = 0x4C04;
pub const FEED1: u16 = 0x4C05;
pub const FEED2: u16 = 0x4C06;
pub const FEED3: u16 = 0x4C07;

pub const RELAY: [u16; 4] = [RELAY0, RELAY1, RELAY2, RELAY3];
pub const FEED: [u16; 4] = [FEED0, FEED1, FEED2, FEED3];
