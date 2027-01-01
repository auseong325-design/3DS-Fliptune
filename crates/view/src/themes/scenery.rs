// SPDX-License-Identifier: MIT
//! The two renderers consume the same paths in 400 x 240 LCD coordinates.
//! Each call carries (actor, x, y, w, h, stereo separation, opacity).
//! All cycles divide the playback clock's 240 s wrap. No allocations.

macro_rules! scenery {
    (canyon, $time:expr, $draw:ident, $sin:path) => {{
        let t = $time;
        let tau = core::f32::consts::TAU;
        let glide = (t + 7.0) % 16.0 / 16.0;
        let h = 20.0 + 2.0 * $sin(t * tau / 3.0);
        $draw!(BUTTE, 22.0, 42.0, 101.0, 78.0, 4.0, 1.0);
        $draw!(HAWK, -52.0 + glide * 456.0, 48.0 + 10.0 * $sin(t * tau / 8.0), 48.0, h, 2.5, 1.0);
        $draw!(SAGUARO, -3.0, 124.0, 65.0, 116.0, 1.25, 1.0);
        $draw!(YUCCA, 345.0, 140.0, 62.0, 100.0, 1.25, 1.0);
        $draw!(CARD, 24.0, 106.0, 352.0, 124.0, 0.0, 1.0);
        $draw!(GLEAM, 362.5, 108.5, 11.0, 11.0, 1.0, 0.42 * $sin(t * tau / 5.0).max(0.0));
    }};
    (koi, $time:expr, $draw:ident, $sin:path) => {{
        let t = $time;
        let tau = core::f32::consts::TAU;
        let x = -118.0 + (t + 6.0) % 16.0 * 36.0;
        let y = 33.0 + 5.0 * $sin(t * tau / 8.0);
        let sweep = $sin(t * tau / 2.0);
        let h = 37.0 + 7.0 * sweep;
        // Caudal fin meets the body just below the dorsal line, even at full depth.
        $draw!(GOLD, 420.0 - (t + 6.6) % 20.0 * 26.0, 68.0 + 3.0 * $sin(t * tau / 5.0), 82.0, 36.0, 3.75, 1.0);
        $draw!(TAIL, x - 47.0, y + 24.0 - h * 0.5 + sweep, 53.0, h, 2.5, 1.0);
        $draw!(FISH, x, y, 106.0, 48.0, 2.5, 1.0);
        for (cx, cy, delay) in [(184.0, 66.0, 1.25), (307.0, 72.0, 3.0)] {
            let p = (t + delay) % 4.0 / 4.0;
            let w = 20.0 + 92.0 * p;
            $draw!(RING, cx - w * 0.5, cy - w * 0.25, w, w * 0.5, 1.25, 0.58 * $sin(p * tau * 0.5));
        }
        $draw!(PADS, 311.0 + 2.0 * $sin(t * tau / 6.0), 34.0, 100.0, 64.0, 0.75, 1.0);
        $draw!(BUD, -3.0, 57.0 + 1.5 * $sin(t * tau / 5.0), 70.0, 55.0, 0.75, 1.0);
        $draw!(GLEAM, 94.0, 44.0, 11.0, 11.0, 1.0, 0.4 + 0.4 * sweep);
        $draw!(CARD, 25.0, 104.0, 350.0, 124.0, 0.0, 1.0);
    }};
    (catcher, $time:expr, $draw:ident, $sin:path) => {{
        let p = ($time + 4.5) % 10.0;
        let step = |at: f32, span: f32| {
            let a = ((p - at) / span).clamp(0.0, 1.0);
            a * a * (3.0 - 2.0 * a)
        };
        // A single eased lift drives both the cable and the prize. Open only
        // after the star has settled. Keep the free jaws right of the ticket.
        let lift = step(3.25, 1.45) - step(6.0, 1.35);
        let drop = step(1.0, 1.5) - step(7.9, 1.35);
        let grip = step(2.5, 0.6) - step(7.35, 0.55);
        let travel = step(4.65, 0.65) - step(5.35, 0.65);
        let x = 342.0 - 8.0 * (step(0.0, 0.95) - step(9.05, 0.95)) + 8.0 * travel;
        let y = 55.0 + 63.0 * drop - 60.0 * lift;
        let gap = 7.0 - 6.8 * grip;
        $draw!(CABLE, x - 4.0, 38.0, 8.0, y - 33.0, 2.75, 1.0);
        $draw!(CART, x - 22.0, 25.0, 44.0, 17.0, 2.75, 1.0);
        $draw!(STAR_TOY, 300.0 + 8.0 * travel, 142.0 - 60.0 * lift, 68.0, 68.0, 2.5, 1.0);
        $draw!(LEFT, x - 38.0 - gap, y + 20.0, 38.0, 58.0, 2.0, 1.0);
        $draw!(RIGHT, x + gap, y + 20.0, 38.0, 58.0, 2.0, 1.0);
        $draw!(HEAD, x - 25.0, y, 50.0, 38.0, 1.75, 1.0);
        $draw!(GLASS, 348.0, 40.0, 48.0, 158.0, 0.5, 1.0);
        $draw!(GLEAM, 366.0, 154.0, 13.0, 13.0, 1.0, 0.5 + 0.5 * $sin(p * core::f32::consts::TAU / 2.0));
        $draw!(CARD, 12.0, 107.0, 276.0, 124.0, 0.0, 1.0);
    }};
}
