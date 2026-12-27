// SPDX-License-Identifier: MIT
//! Written by `tools/sounds.py`.

pub const TEETH0: u16 = 0x2500;
pub const TEETH1: u16 = 0x2501;
pub const TEETH2: u16 = 0x2502;
pub const TEETH3: u16 = 0x2503;
pub const TEETH4: u16 = 0x2504;
pub const TEETH5: u16 = 0x2505;
pub const TEETH6: u16 = 0x2506;
pub const TEETH7: u16 = 0x2507;
pub const TEETH8: u16 = 0x2508;
pub const DAMP0: u16 = 0x2509;
pub const DAMP1: u16 = 0x250A;
pub const DAMP2: u16 = 0x250B;
pub const DAMP3: u16 = 0x250C;
pub const DAMP4: u16 = 0x250D;
pub const CLACK0: u16 = 0x250E;
pub const CLACK1: u16 = 0x250F;
pub const CLACK2: u16 = 0x2510;
pub const CLACK3: u16 = 0x2511;
pub const CLACK4: u16 = 0x2512;
pub const WIND0: u16 = 0x2513;
pub const WIND1: u16 = 0x2514;
pub const WIND2: u16 = 0x2515;
pub const WIND3: u16 = 0x2516;
pub const WIND4: u16 = 0x2517;
pub const SHUT0: u16 = 0x2518;
pub const SHUT1: u16 = 0x2519;
pub const SHUT2: u16 = 0x251A;
pub const SHUT3: u16 = 0x251B;
pub const SHUT4: u16 = 0x251C;
pub const OPEN0: u16 = 0x251D;
pub const OPEN1: u16 = 0x251E;
pub const OPEN2: u16 = 0x251F;
pub const OPEN3: u16 = 0x2520;
pub const OPEN4: u16 = 0x2521;
pub const SLIP0: u16 = 0x2522;
pub const SLIP1: u16 = 0x2523;
pub const SLIP2: u16 = 0x2524;
pub const SLIP3: u16 = 0x2525;
pub const SLIP4: u16 = 0x2526;
pub const SHEET0: u16 = 0x2527;
pub const SHEET1: u16 = 0x2528;
pub const SHEET2: u16 = 0x2529;
pub const PENCIL0: u16 = 0x252A;
pub const PENCIL1: u16 = 0x252B;
pub const PENCIL2: u16 = 0x252C;
pub const PENCIL3: u16 = 0x252D;
pub const PENCIL4: u16 = 0x252E;
pub const RUB0: u16 = 0x252F;
pub const RUB1: u16 = 0x2530;
pub const RUB2: u16 = 0x2531;

pub const TEETH: [u16; 9] = [TEETH0, TEETH1, TEETH2, TEETH3, TEETH4, TEETH5, TEETH6, TEETH7, TEETH8];
pub const DAMP: [u16; 5] = [DAMP0, DAMP1, DAMP2, DAMP3, DAMP4];
pub const CLACK: [u16; 5] = [CLACK0, CLACK1, CLACK2, CLACK3, CLACK4];
pub const WIND: [u16; 5] = [WIND0, WIND1, WIND2, WIND3, WIND4];
pub const SHUT: [u16; 5] = [SHUT0, SHUT1, SHUT2, SHUT3, SHUT4];
pub const OPEN: [u16; 5] = [OPEN0, OPEN1, OPEN2, OPEN3, OPEN4];
pub const SLIP: [u16; 5] = [SLIP0, SLIP1, SLIP2, SLIP3, SLIP4];
pub const SHEET: [u16; 3] = [SHEET0, SHEET1, SHEET2];
pub const PENCIL: [u16; 5] = [PENCIL0, PENCIL1, PENCIL2, PENCIL3, PENCIL4];
pub const RUB: [u16; 3] = [RUB0, RUB1, RUB2];
/// How much higher than its recording each tooth of the comb is; two share one of `TEETH`.
pub const TUNED: [f32; 18] = [
    0.99820, 1.12246, 1.00180, 1.05851, 1.00090, 1.12044, 1.00000, 1.12448, 0.99910, 1.06042, 0.99820, 1.05946,
    1.00180, 1.05851, 1.00090, 1.05756, 1.00000, 1.06137,
];
