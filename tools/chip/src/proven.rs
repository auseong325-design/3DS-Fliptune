// SPDX-License-Identifier: GPL-3.0-only
//! Values of the chip's registers that the diagnosis app has not shown on a console, each with who has: programs that people
//! run on their consoles, and the line of citro3d that makes the value from what they ask for. A value that has no place here
//! is a fault. Before it gets one, find a witness; if there is none, say it in another way that has.

/// Who, and what they have shown: register and value
const WITNESSES: &[(&str, &[(u16, u32)])] = &[
    (
        // SHORT 4, SHORT 4, UNSIGNED_BYTE 4 in one buffer, and SHORT 2
        "corners in short numbers: mGBA src/platform/3ds/ctr-gpu.c:78, Red Viper source/3ds/citro3d.c:203,276, Craftus \
         Reloaded source/rendering/Renderer.c:75",
        &[(0x201, 0xD6E), (0x202, 0x2FF8_0000), (0x204, 0x210), (0x205, 0x3010_0000)],
    ),
    (
        "programs with three inputs: 3ds-examples textured_cube and everything on citro2d; with four outputs (place, colour, \
         places on two pictures): Diddy-Kong-Racing-3DS port/3ds/shader.v.pica, on old and New consoles",
        &[
            (0x242, 2),
            (0x2B9, 0xA000_0002),
            (0x2BB, 0x210),
            (0x2BD, 0xF),
            (0x4F, 4),
            (0x24A, 3),
            (0x251, 3),
            (0x25E, 3),
            (0x25E, 0x303),
            (0x6F, 0x303),
            (0x54, 0x1F1F_1F1F),
            (0x55, 0x1F1F_1F1F),
        ],
    ),
    (
        "nothing on a picture: 3ds-examples simple_tri (the colour of the corners alone)",
        &[(0xC0, 0), (0xC2, 0)],
    ),
    (
        "a buffer without depth (citro3d framebuffer.c:62 says 0 for both): Red Viper source/3ds/citro3d.c:139,144",
        &[(0x114, 0), (0x115, 0)],
    ),
    ("one and nothing: sm64-port/sm64_3ds src/pc/gfx/gfx_citro3d.c:514", &[(0x101, 0x0101_0000)]),
    ("light upon light: Diddy-Kong-Racing-3DS port/3ds/gfx_c3d.c:7905", &[(0x101, 0x0116_0000)]),
    // the colour below as the first factor: undertale-3ds platform/3ds/source/ctr_renderer.c:16299; the others are the two lines
    // above and the probe
    ("factors one by one, all of them seen", &[(0x101, 0x0104_0000), (0x101, 0x0171_0000)]),
    ("cut out of the screen: sm64-port/sm64_3ds src/pc/gfx/gfx_citro3d.c:502", &[(0x65, 3)]),
    (
        // table FR with the way to the eye, beside D0 (citro3d lightenv.c takes layer 3 for the two), into the alpha of the first colour
        "light that grows at the edge: Octave C3dUtils.cpp:231; the same table in Skate Station (halcy, shown 2019), EffectSun2.c:234",
        &[(0x1C3, 0x8800_0434), (0x1C4, 0xFFF6_FFFF), (0x1D0, 0x0222_0220), (0x1D1, 0x2400)],
    ),
    // it has run on a New 3DS; whether one of its things was seen from both sides there, it does not say. A switch of one lamp
    // (3dbrew, GPUREG_LIGHTi_CONFIG, bit 1), nothing waits for it
    (
        "lamps for both sides: 3ds-godot-4 platform/3ds/rendering/rasterizer_scene_citro3d.cpp:737",
        &[(0x149, 3), (0x159, 3)],
    ),
    (
        "kinds of pictures: rgb8 and rgba4 Red Viper citro3d.c:108,118, rgba5551 rsc-c gfx/sprites.t3s, la8 Themezer \
         gfx/icons.t3s, l8 RetroArch gfx/drivers/ctr_gfx.c:671, a8 CPyMO cpymo_backend_masktrans.c:42, a4 the letters of the \
         console itself (3ds-examples system-font), etc1a4 InPost3DS gfx/*.t3s, la4 Craftus Reloaded source/rendering/Clouds.c:35, l4 sms-3ds \
         platform/3ds/pica/pica_draw.c:2119 (from the memory of the system, as ours; from the chip's own it broke down)",
        &[(0x8E, 1), (0x8E, 2), (0x8E, 3), (0x8E, 4), (0x8E, 5), (0x8E, 7), (0x8E, 8), (0x8E, 9), (0x8E, 10), (0x8E, 11), (0x8E, 13)],
    ),
];
/// How the six stages put colours together. They are the same thing six times (3dbrew, GPU/Internal Registers), so what one of
/// them was seen to do counts for all: `replace`, `modulate`, `add`, `interpolate`, `multiply and add`, each with textures, the
/// colours of the light, a constant and the stage before (probe/csrc/gpu.c; interpolate: sm64_3ds gfx_citro3d.c:198; the rest
/// of the sources: Octave C3dUtils.cpp). `list.rs` looks whether what a stage takes is there.
fn stage(reg: u16, value: u32) -> bool {
    let known = |f: u32| matches!(f, 0 | 1 | 2 | 4 | 8);
    match reg {
        0xC0..=0xDF | 0xF0..=0xFF => match reg & 7 {
            0 | 1 => true,
            2 => known(value & 0xFFFF) && known(value >> 16),
            _ => value == 0,
        },
        _ => false,
    }
}
/// How a picture is read, field by field: smooth or not, ETC1, smooth between the smaller copies (the diagnosis app), and in each
/// direction stopping at the edge or going on (Red Viper source/3ds/citro3d.c:347).
fn way(value: u32) -> bool {
    let edge = |at: u32| matches!(value >> at & 7, 0 | 2);
    value & !0x0100_7726 == 0 && matches!(value & 6, 0 | 6) && edge(8) && edge(12)
}

pub fn seen(reg: u16, value: u32) -> bool {
    // the second unit reads the same kinds; the one thing that stops it stands in `list.rs`
    let reg = if reg == 0x96 { 0x8E } else { reg };
    stage(reg, value)
        || (matches!(reg, 0x83 | 0x93) && way(value))
        || WITNESSES.iter().any(|w| w.1.contains(&(reg, value)))
}
