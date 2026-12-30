// SPDX-License-Identifier: MIT
//! The route is the integral of the speed, evaluated at the music clock.
//! It is reversible, independent of frame rate and unaffected by page turns.
use super::ease;
use ft_draw::{List, Rect, Rgba};

fn distance(t: f32) -> f32 {
    let u = ((t - 75.2) / 8.8).clamp(0., 1.);
    37. * (t.min(75.2) + 8.8 * (u - u * u * u + 0.5 * u * u * u * u))
}

struct Street<'a> {
    l: &'a mut List,
    x: f32,
    y: f32,
    glow: f32,
    dusk: f32,
    closing: f32,
}
impl Street<'_> {
    fn rect(&mut self, rgb: u32, x: i32, y: i32, w: i32, h: i32) {
        self.paint(Rgba::hex(rgb), x, y, w, h);
    }
    fn paint(&mut self, c: Rgba, x: i32, y: i32, w: i32, h: i32) {
        self.l.rect(Rect::new(self.x + x as f32, self.y + y as f32, w as f32, h as f32), c, 0.);
    }
    fn tree(&mut self, x: i32, h: i32) {
        let y = 35 - h;
        self.rect(0x48333a, x, y, 2, h + 3);
        let leaves = Rgba::hex(0x63834b).mix(Rgba::hex(0x24494a), self.dusk);
        let shade = Rgba::hex(0x275349).mix(Rgba::hex(0x102b37), self.dusk);
        for (a, b) in [(x - 4, y), (x + 4, y), (x, y - 4)] {
            self.paint(shade, a - 5, b - 2, 11, 6);
            self.paint(shade, a - 3, b - 4, 7, 10);
            self.paint(leaves, a - 5, b - 4, 9, 6);
            self.paint(leaves, a - 3, b - 6, 5, 9);
        }
    }
    fn shop(&mut self, x: i32, n: i32, final_stop: bool) {
        let w = if final_stop { 51 } else { 23 + (n * 7 + 3).rem_euclid(11) };
        let roof = if final_stop { 13 } else { 14 + (n * 5 + 2).rem_euclid(10) };
        let kind = (n * 5).rem_euclid(7) as usize;
        let day = [0xdfad74, 0xaa7551, 0x5c9290, 0xd17a52, 0x8a9996, 0xb8543b, 0xecbf8a][kind];
        let late = [0x855d4f, 0x644137, 0x355161, 0x88473d, 0x48546a, 0x633339, 0x81634c][kind];
        let face = if final_stop { Rgba::hex(0xc37544) } else { Rgba::hex(day).mix(Rgba::hex(late), self.dusk) };
        let wall = Rgba::hex(0x603e33).mix(Rgba::hex(0x251e32), self.dusk);
        let trim =
            if final_stop { Rgba::hex(0xfaf0b8) } else { Rgba::hex(0xf4d59b).mix(Rgba::hex(0xbf8d65), self.dusk) };
        self.paint(wall, x, roof, w, 38 - roof);
        self.paint(face, x + 1, roof, w - 3, 37 - roof);
        if n % 3 == 0 {
            self.paint(wall, x + w - 7, roof - 4, 4, 4);
        }
        self.paint(wall, x - 1, roof - 1, w + 2, 2);
        self.paint(trim, x + 1, roof + 1, w - 3, 1);
        let glass = if final_stop {
            // The top and lower shops turn their lights out together.
            Rgba::hex(0xffe698).mix(Rgba::hex(0x735353), self.closing)
        } else {
            Rgba::hex(0x91ac9b).mix(Rgba::hex(0xffbb6a), self.glow * if kind < 2 { 0.1 } else { 1. })
        };
        if final_stop {
            self.rect(0x17353a, x + 5, 15, 41, 7);
            for dx in [21, 28] {
                self.rect(0xffd077, x + dx, 16, 1, 4);
                self.rect(0xffd077, x + dx - 2, 19, 3, 2);
            }
            self.rect(0xffd077, x + 21, 16, 8, 1);
            for dx in [9, 34] {
                self.rect(0xd38b4d, x + dx, 18, 7, 1);
            }
        } else if roof <= 15 {
            for dx in (3..w - 5).step_by(7) {
                self.paint(wall, x + dx, roof + 3, 5, 5);
                self.paint(glass, x + dx, roof + 3, 4, 4);
                self.paint(trim, x + dx - 1, roof + 8, 6, 1);
            }
        }
        self.paint(wall, x + 2, 27, w - 5, 11);
        self.paint(glass, x + 3, 28, w - 7, 7);
        for dx in (6..w - 6).step_by(7) {
            self.paint(wall, x + dx, 28, 1, 7);
            self.paint(wall, x + dx + 3, 33, 3, 2);
        }
        self.paint(wall, x + 5, 27, 8, 11);
        self.paint(glass, x + 6, 28, 6, 8);
        self.paint(wall, x + 9, 28, 1, 8);
        self.paint(wall, x + 6, 31, 6, 1);
        let tone = Rgba::hex(if final_stop {
            0xbd3927
        } else if n % 2 == 0 {
            0x286066
        } else {
            0x914a38
        });
        for dx in (0..w).step_by(4) {
            self.paint(if dx % 8 == 0 { trim } else { tone }, x + dx, 24, 4.min(w - dx), 4);
        }
        self.paint(wall, x, 23, w, 1);
        if final_stop {
            self.rect(0x252730, x - 8, 24, 2, 15);
            self.rect(0xffe6a6, x - 11, 21, 8, 6);
            self.rect(0xbe402d, x - 10, 22, 6, 3);
            self.rect(0xffe8a2, x - 9, 23, 4, 1);
            self.tree(x + w + 9, 13);
        }
    }
    fn bus(&mut self, x: i32, y: i32, travel: i32, at_stop: bool) {
        self.rect(0x171c28, x - 1, 44, 36, 2);
        for k in 0..5 {
            self.paint(Rgba::hex(0xffe590).fade(self.glow * 0.33), x + 35 + k, y + 10 + k, 5 + k * 3, 1);
        }
        self.rect(0x69222b, x, y + 2, 35, 12);
        self.rect(0xc23d2b, x + 1, y, 32, 14);
        self.rect(0xef5335, x, y + 2, 34, 10);
        self.rect(0xffe5ae, x + 1, y, 31, 2);
        self.rect(0xfff0b4, x, y + 9, 34, 2);
        self.rect(0x47292b, x + 1, y + 2, 33, 7);
        for j in 0..5 {
            self.paint(Rgba::hex(0xacd0c6).mix(Rgba::hex(0xffcd72), self.glow), x + 2 + 6 * j, y + 3, 5, 5);
            if j == 1 || j == 3 {
                self.rect(0x463544, x + 4 + 6 * j, y + 5, 2, 2);
                self.rect(0x463544, x + 3 + 6 * j, y + 7, 3, 1);
            }
        }
        self.rect(0x9cdbd8, x + 32, y + 4, 2, 4);
        self.rect(0x372b31, x + 20, y + 2, 5, 12);
        self.rect(0xffdd97, x + 21, y + 3, 3, 8);
        self.rect(0x4c302e, x + 22, y + 3, 1, 9);
        self.rect(0xffefac, x + 33, y + 10, 2, 2);
        self.rect(if at_stop { 0xffaf51 } else { 0xa5232c }, x, y + 10, 2, 2);
        for tire in [x + 4, x + 26] {
            self.rect(0x171d26, tire, y + 12, 5, 5);
            self.rect(0x171d26, tire - 1, y + 13, 7, 3);
            self.rect(0xaa9c8a, tire + 1, y + 13, 3, 3);
            let phase = ((travel / 3) as usize) % 4;
            self.rect(0x39383c, tire + [2, 3, 2, 1][phase], y + [13, 14, 15, 14][phase], 1, 1);
        }
    }
}

pub(super) fn draw(l: &mut List, x: f32, y: f32, ms: u32, closing: f32) {
    let t = ms as f32 * 0.001;
    let d = distance(t);
    let arrival = ease(t, 75.2, 84.);
    let dark = ease(t, 40., 76.);
    let glow = ease(t, 22., 59.);
    let sky = |a, b, c| Rgba::hex(a).mix(Rgba::hex(b), ease(t, 0., 41.)).mix(Rgba::hex(c), ease(t, 41., 77.));
    let area = Rect::new(x, y, 162., 50.);
    l.clip(Some(area));
    l.shade(Rect::new(x, y, 162., 38.), sky(0x67a7ba, 0xb86266, 0x11243d), sky(0xffdaa1, 0xffac59, 0x455274), 0.);
    let dusk = ease(t, 11., 63.);
    let mut s = Street { l, x, y, glow, dusk, closing };
    if dark > 0. {
        for k in 0..19 {
            s.paint(
                Rgba::hex(0xffebb9).fade(dark * 0.9),
                (17 * k * k + 11 * k + 4) % 162,
                (5 * k * k + 7 * k + 6) % 17,
                1,
                1,
            );
        }
    }
    let u = 127 - (23. * dusk) as i32;
    let v = 7 + (31. * ease(t, 4., 64.)) as i32;
    for (r, h) in [(5, 2), (4, 3), (3, 4), (1, 5)] {
        s.rect(0xffe796, u - r, v - h, 2 * r + 1, 2 * h + 1);
    }
    if t > 49. {
        let moon = Rgba::hex(0xffeaca).fade(ease(t, 49., 68.));
        let (u, v) = (137 - (8. * dark) as i32, 24 - (17. * dark) as i32);
        s.paint(moon, u - 2, v - 3, 5, 7);
        s.paint(moon, u - 3, v - 2, 7, 5);
    }
    for k in 0..4 {
        let xx = (k * 57 + 34 - (d * 0.058) as i32).rem_euclid(219) - 28;
        let yy = (k * 7 + 2) % 14;
        let cloud = Rgba::hex(0xffebbb).fade(0.55 - 0.43 * dark);
        s.paint(cloud, xx, yy, 19, 1);
        s.paint(cloud, xx + 4, yy - 1, 7, 1);
    }
    let far = (d * 0.26) as i32;
    for k in 0..16 {
        let n = k + far / 12;
        let xx = k * 12 - far % 12;
        let yy = 13 + (n * 47 + n * n) % 13;
        s.paint(sky(0x89989b, 0xa26368, 0x313951), xx, yy, 12, 38 - yy);
        for j in 0..3 {
            s.paint(Rgba::hex(0xf4c473).fade(glow * 0.85), xx + j * 3 + 1, yy + 3 + ((n + j) % 4) * 3, 2, 2);
        }
    }
    let travel = libm::roundf(d) as i32;
    let stop = 92 + libm::roundf(distance(84.) - d) as i32;
    s.paint(Rgba::hex(0x536e5c).mix(Rgba::hex(0x203643), dusk), 0, 31, 162, 8);
    for k in -1..=5 {
        let n = k + travel / 39;
        let xx = k * 39 - travel % 39 + 3;
        if xx > stop - 48 || xx >= 162 || xx < -40 {
            continue;
        }
        let region = (n + 5) / 7 % 5;
        if region == 0 || region == 3 || n % 5 == 3 {
            s.paint(Rgba::hex(0x8f9560).mix(Rgba::hex(0x384454), dusk), xx, 33, 39, 5);
            s.tree(xx + 7, if n % 2 == 0 { 9 } else { 12 });
            if region != 3 {
                s.tree(xx + 25, 7);
            }
            s.rect(0x482f2f, xx, 35, 39, 1);
            for i in 0..8 {
                s.rect(0x482f2f, xx + i * 5, 34, 1, 4);
            }
        } else {
            s.shop(xx, n, false);
        }
    }
    if stop < 215 {
        s.tree(stop - 35, 13);
        s.tree(stop - 21, 8);
        s.shop(stop, 1, true);
    }
    s.paint(Rgba::hex(0xe3bf86).mix(Rgba::hex(0x807071), dusk), 0, 38, 162, 2);
    s.paint(Rgba::hex(0x52505a).mix(Rgba::hex(0x1c2437), dusk), 0, 40, 162, 10);
    s.rect(0x212234, 0, 40, 162, 1);
    for k in 0..8 {
        s.rect(0xe8c689, k * 24 - travel % 24, 47, 11, 1);
    }
    for n in 0..=2 {
        let x = 35 + n * 103 - travel % 103;
        if x >= stop - 55 || !(-8..162).contains(&x) {
            continue;
        }
        s.rect(0x242333, x, 14, 1, 25);
        s.rect(0x242333, x - 1, 13, 7, 1);
        s.rect(0x40313b, x + 4, 14, 4, 2);
        s.paint(Rgba::hex(0xc1b29e).mix(Rgba::hex(0xffdb78), glow), x + 4, 16, 4, 1);
    }
    let bx =
        libm::roundf(7. + 26. * ease(t, 0., 5.) + 16. * arrival + 2.4 * libm::sinf(t * 0.38) * (1. - arrival)) as i32;
    let by = 28 + i32::from(arrival < 1. && libm::sinf(d * 0.163) > 0.927);
    s.bus(bx, by, travel, arrival > 0.1);
    s.l.clip(None);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bus_slows_then_parks_independently_of_pages() {
        assert_eq!(distance(50.) - distance(40.), 370.);
        assert!((distance(84.) - 2945.2).abs() < 0.01);
        assert_eq!(distance(84.), distance(90.901));
        let mut last = 0.;
        for t in 0..=9100 {
            let next = distance(t as f32 / 100.);
            assert!(next + 0.001 >= last);
            last = next;
        }
    }
}
