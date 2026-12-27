// SPDX-License-Identifier: MIT
use ft_toys::phys::{
    camera::*, capsule::*, cd::*, floppy::*, globe::*, lie::*, musicbox::*, parts::*, pinwheel::*, rings::*, spring::*,
};
#[test]
fn dsi_10000_steps() {
    let mut trace = include_bytes!("phys.bin").chunks_exact(4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let mut s = Spring::default();
    let mut r = Tank::default();
    let mut c = Cord::default();
    let mut p = Caps::default();
    let mut g = Globe::default();
    let mut a = [4000, 2000, 0];
    let b = [4000, -2000, 0];
    let mut l = Loose::default();
    let mut sw = Sw::default();
    let mut lid = Lid::default();
    let mut cover = Cover::default();
    let mut roll = Roll::default();
    let mut top = Top::default();
    let mut film = Film::default();
    let mut slide = Slide::default();
    let mut w = Wheel::default();
    let mut mb = MbMove::default();
    let mut t = MbTune::default();
    spring_reset(&mut s, 0);
    tank_reset(&mut r, 123);
    cord_reset(&mut c, &a, &b);
    caps_reset(&mut p, 3., 5., 2.);
    globe_reset(&mut g);
    mb_clear(&mut t, 48);
    let dt = 1. / 240.;
    let mut sums = [0u32; 5];
    let mut v = Vec::with_capacity(600);
    for i in 0..10000 {
        let n = i % 500;
        let d = if i / 500 % 2 == 0 { 1 } else { -1 };
        if n == 0 {
            spring_go(&mut s, d, 294912, 1);
        }
        spring_step(&mut s, 0, -490 * 65536);
        tank_step(
            &mut r,
            &[d * 60 * 65536, -980 * 65536, 0],
            0,
            0,
            &[i32::from(n < 45) * 65536, i32::from((60..110).contains(&n)) * 65536],
        );
        caps_step(
            &mut p,
            &[if n < 80 { d * 100 } else { 0 }, -280, 0],
            if n < 100 { 100 } else { 0 },
            &mut CapHit::default(),
        );
        a[2] = if n < 100 { d * n * 6 } else { 0 };
        cord_step(&mut c, &a, &b, &[[4096, 0, 0, 0], [0, 4096, 0, 0], [0, 0, 4096, 0]], &[4000, 2000, 500]);
        globe_step(&mut g, &[0., -1., 0.], &[0.; 3], if n < 30 { 7. } else { 0. }, 0.);
        loose_step(&mut l, &[(d * 60) as f32, -980., 0.], &[1.; 3], 0.3, dt);
        sw_step(&mut sw, 2, if n < 90 { 110. } else { 0. }, dt);
        lid.held = n < 100;
        cover.held = lid.held;
        roll.held = lid.held;
        lid.hand = if d > 0 { 135. } else { 0. };
        cover.hand = lid.hand;
        roll.hand = lid.hand;
        lid_step(&mut lid, dt);
        cover_step(&mut cover, dt);
        roll_step(&mut roll, dt);
        if n == 0 {
            top_push(&mut top, (d * 36) as f32);
        }
        top_step(&mut top, false, 0., dt);
        film_step(&mut film, n < 20, d as f32 * 0.08, dt);
        slide.held = n < 70;
        slide.hand = 1.;
        slide_step(&mut slide, 0., dt);
        wheel_step(&mut w, if n < 120 { 2. } else { 0. }, 0., 0., dt);
        mb_step(&mut mb, &t, (d * 9) as f32, &mut [MbHit::default(); 4], 4, dt);
        let mut slot = 0;
        let mut check = |label: &str, values: &[i32]| {
            let h = values.iter().fold(0u32, |a, x| a.wrapping_mul(16777619) ^ *x as u32);
            sums[slot] = sums[slot].wrapping_mul(16777619) ^ h;
            if i % 10 == 9 {
                assert_eq!(sums[slot], trace.next().unwrap(), "{label} at {i}")
            }
            slot += 1;
        };
        v.clear();
        for j in s.b {
            v.extend([j.x, j.y, j.a, j.vx, j.vy, j.w]);
        }
        v.extend([s.landed as i32, s.hits]);
        check("spring", &v);
        v.clear();
        for j in r.ring {
            for k in 0..3 {
                v.extend([j.p[k], j.v[k], j.n[k], j.w[k]])
            }
        }
        v.extend(r.flow.into_iter().flatten());
        for j in r.ring {
            v.extend([j.peg as i32, j.rest as i32, j.side as i32]);
        }
        for j in r.pump {
            v.extend([j.x, j.v, j.jet]);
        }
        v.extend([r.hits, r.awake as i32]);
        check("rings", &v);
        v.clear();
        for j in 0..20 {
            for k in 0..3 {
                v.extend([p.p[j][k], p.v[j][k], p.w[j][k]])
            }
            v.extend(p.r[j].map(i32::from));
            v.push(p.is[j] as i32);
        }
        check("caps", &v);
        v.clear();
        for j in 0..13 {
            for k in 0..3 {
                v.extend([c.p[j][k], c.q[j][k]]);
            }
        }
        check("cord", &v);
        v.clear();
        for (p, e) in g.p.as_flattened().iter().zip(g.eddy.as_flattened()) {
            v.extend([*p, *e]);
        }
        check("flakes", &v);
        if i % 10 != 9 {
            continue;
        }
        for (index, x) in [
            l.p[0],
            sw.x,
            sw.v,
            lid.a,
            lid.w,
            cover.a,
            cover.w,
            roll.a,
            roll.w,
            top.a,
            top.w,
            film.a,
            slide.x,
            w.a,
            w.w,
            mb.at,
            mb.speed,
            l.p[1],
            l.p[2],
            l.v[0],
            l.v[1],
            l.v[2],
            film.w,
            slide.v,
            top.nut,
            top.nut_at,
            top.lean_at,
            top.x,
            top.y,
            mb.crank,
            mb.crank_w,
            mb.lash,
            mb.spring,
            mb.fan,
            mb.drive,
            g.swirl,
            g.current,
            g.bubble[0],
            g.bubble[1],
            g.bubble[2],
        ]
        .into_iter()
        .enumerate()
        {
            let y = f32::from_bits(trace.next().unwrap());
            assert!((x - y).abs() <= y.abs() * 1e-4, "field {index} at {i} {x} vs {y}");
        }
    }
    assert_eq!(trace.next(), None);
}
