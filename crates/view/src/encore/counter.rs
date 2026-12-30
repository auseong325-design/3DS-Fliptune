// SPDX-License-Identifier: MIT
//! The shop at closing time. Every depth, including the portraits and the window,
//! is shared by both eyes. Only the glass, two lamps and final fade use alpha.
use super::Pose;
use crate::art::encore as art;
use ft_draw::{Blend, Camera, List, Look, Mat, Rect, Rgba, Sprite};

fn about(y: f32, z: f32, radians: f32) -> Mat {
    Mat::moved(0., y, z) * Mat::turn_x(radians) * Mat::moved(0., -y, -z)
}

fn camera(yaw: f32) -> Mat {
    Mat::moved(0., -1.80, -62.) * Mat::turn_x(0.590 + 0.05 * yaw.abs()) * Mat::turn_y(-yaw) * Mat::moved(0., -4., 0.)
}

pub(super) fn draw(l: &mut List, p: Pose, ms: u32, yaw: f32, still: bool) {
    l.clear(Rgba::hex(0x181723));
    let view = camera(yaw);
    l.camera(Camera { view, fov: 0.33861, near: 32., far: 107., glass: 61., eyes: 2.45 });
    let identity = Mat::moved(0., 0., 0.);
    let ambient = Look { around: [1.; 3], key_rgb: [0.; 3], fill_rgb: [0.; 3], shine: 0., ..Look::PAINTED };
    let night = p.night.clamp(0., 1.);
    let white = Rgba::WHITE;
    let lamp = white.mix(Rgba::hex(0x423d53), night);
    let floor = white.mix(Rgba::hex(0x493e58), night);
    let fixtures = Look {
        around: [0.40, 0.36, 0.39],
        key: [-0.10, 0.81, 0.57],
        key_rgb: [0.68, 0.58, 0.46],
        fill: [0.8, 0.2, 0.48],
        fill_rgb: [0.16, 0.16, 0.21],
        shine: 0.26,
        power: 30.,
        ..Look::PAINTED
    };
    l.look(&ambient);
    l.mesh(art::SKY_PANEL, 0, art::SKY, &identity, white);
    l.mesh(art::TOWN, 0, art::WHITE, &identity, Rgba::hex(0xd9d9e8));
    l.mesh(art::COUNTER, 0, art::WOOD, &identity, floor);
    l.look(&fixtures);
    for mesh in [art::SHELVES, art::SLEEVES, art::TRIM] {
        l.mesh(mesh, 0, art::WHITE, &identity, lamp);
    }
    l.mesh(art::SHADE, 0, art::WHITE, &identity, Rgba::hex(0xcad9ec).mix(Rgba::hex(0x3d3750), night));
    l.look(&ambient);
    for (mesh, tex) in [(art::PURPLE_PANEL, art::PURPLE), (art::GREEN_PANEL, art::GREEN)] {
        l.mesh(mesh, 0, tex, &identity, white.mix(Rgba::hex(0x594e6b), night));
    }
    l.mesh(art::PRINT_PANEL, 0, art::PRINT, &identity, white.mix(Rgba::hex(0x847693), night));
    l.mesh(art::BULB, 0, art::WHITE, &identity, lamp);
    let toy = Look {
        around: [0.36, 0.33, 0.40],
        key_rgb: [0.57, 0.49, 0.45],
        fill_rgb: [0.16, 0.13, 0.14],
        room: art::REFLECTION,
        mirror: 0.16,
        shine: 0.28,
        ..fixtures
    };
    l.look(&toy);
    let side = Rgba::hex(0xe2c9c2).mix(Rgba::hex(0x776783), night);
    for (mesh, tex) in [
        (art::GLOBE_0, art::GLOBE),
        (art::GLOBE_5, art::GLOBE),
        (art::CAMERA_0, art::CAMERA),
        (art::CAMERA_BACK, art::BACK),
        (art::CASSETTE_0, art::CASSETTE),
        (art::CAPSULE_0, art::CAPSULE),
        (art::FLOPPY_0, art::FLOPPY),
        (art::KEYS_0, art::KEYS),
        (art::KEYS_7, art::WHITE),
    ] {
        l.mesh(mesh, 0, tex, &identity, side);
    }
    let base = Mat::moved(0.82, 0.008, 0.26) * Mat::turn_y(0.471239) * Mat::scale(0.982, 0.982, 0.982);
    let lid = base * about(2.764, -3.45, -1.919862 * p.open);
    let tint = white.mix(Rgba::hex(0xb29ab5), night);
    let wood = Look {
        around: [0.56, 0.51, 0.49],
        key_rgb: [0.84, 0.79, 0.67],
        fill_rgb: [0.27, 0.31, 0.39],
        key: [-0.36, 0.58, 0.73],
        room: art::REFLECTION,
        mirror: 0.55,
        shine: 0.6,
        ..fixtures
    };
    l.look(&wood);
    for (mesh, at) in [(art::CASE, &base), (art::LID, &lid), (art::SCORE, &lid)] {
        l.mesh(mesh, 0, art::SKIN, at, tint);
    }
    let t = if still { 0. } else { (ms as f32 / 1000. - 1.25).max(0.) };
    let last = (t - 84.5).clamp(0., 1.4);
    let spin = 0.66 * (t.min(84.5) + last * (1. - last / 2.8));
    let drum = base * about(2.36, -1., -spin);
    let key = base * about(1.45, 0.6, spin * 0.49);
    let hasp = lid * about(3.086, 3.623, -p.catch);
    l.look(&Look { shine: 1.12, mirror: 0.70, facing: 0.41, power: 32., ..wood });
    for (mesh, at) in [(art::STEEL, &base), (art::BRASS, &base), (art::DRUM, &drum), (art::KEY, &key)] {
        l.mesh(mesh, 0, art::SKIN, at, tint);
    }
    l.mesh(art::HINGE, 0, art::WHITE, &lid, tint);
    l.mesh(art::CATCH, 0, art::WHITE, &hasp, tint);
    l.look(&Look { mirror: 0.66, facing: 0.09, power: 62., shine: 0.84, ..toy });
    l.mesh(art::GLOBE_8, 1, art::WHITE, &identity, side);
    l.mesh(art::CAPSULE_9, 1, art::WHITE, &identity, side);
    if night < 0.999 {
        let glow = Sprite { tex: art::HALO, x: 0, y: 0, w: 64, h: 64, scale: 1 };
        l.blend(Blend::Add);
        for sign in [-1., 1.] {
            let [x, y, z] = view.point([sign * 13.9, 9.72, -8.1]);
            let (u, v) = (200. - 702. * x / z, 120. + 702. * y / z);
            l.stretch(
                &glow,
                Rect::new(u - 57., v - 39., 114., 92.),
                Rgba::hex(0xffb960).fade(0.37 * (1. - night)),
                -0.65,
            );
        }
        l.blend(Blend::Alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_draw::{asset::CORNER, Cmd, Group, Tex};

    fn room() -> Group {
        Group::parse(include_bytes!("../../../../assets/encore.ftg").to_vec()).unwrap()
    }

    fn point(v: &[u8]) -> [f32; 3] {
        core::array::from_fn(|i| f32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap()))
    }

    #[test]
    fn only_one_surface_at_the_back_edge_of_the_counter() {
        let group = room();
        let solid = |mesh: Tex| group.solid(mesh.split().unwrap().1 as usize).unwrap();
        let back = solid(art::COUNTER).corners.chunks_exact(CORNER).map(|v| point(v)[2]).fold(f32::MAX, f32::min);
        let shelf = solid(art::SHELVES);
        let mut edge = f32::MIN;
        for face in shelf.numbers[0].chunks_exact(6) {
            let p = [0, 2, 4].map(|i| {
                let n = u16::from_le_bytes([face[i], face[i + 1]]) as usize;
                point(&shelf.corners[n * CORNER..])
            });
            if p.iter().all(|v| v[1] == 0.) {
                for v in p {
                    edge = edge.max(v[2]);
                }
            }
        }
        assert_eq!(edge, back);
    }

    #[test]
    fn print_and_surround_stay_on_the_wall_at_every_angle() {
        let group = room();
        let sign = group.solid(art::PRINT_PANEL.split().unwrap().1 as usize).unwrap();
        for step in -14..=14 {
            let yaw = step as f32 * 0.01;
            let mut list = List::default();
            draw(&mut list, Pose::default(), 0, yaw, false);
            for part in [art::SHELVES, art::TRIM, art::PRINT_PANEL] {
                let mount = list.cmds.iter().find_map(|cmd| match cmd {
                    Cmd::Mesh { mesh, at, .. } if *mesh == part => Some(list.mats[*at as usize]),
                    _ => None,
                });
                assert_eq!(mount, Some(Mat::moved(0., 0., 0.)));
            }
            for corner in sign.corners.chunks_exact(CORNER) {
                let [x, y, z] = camera(yaw).point(point(corner));
                let (u, v) = (200. - 702. * x / z, 120. + 702. * y / z);
                assert!((70.0..330.).contains(&u) && (0.0..60.).contains(&v), "at {yaw}: {u}, {v}");
            }
        }
    }
}
