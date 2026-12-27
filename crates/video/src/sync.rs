// SPDX-License-Identifier: MIT
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Wait,
    Show,
    Skip,
    DecodeOnly,
    End,
}
#[derive(Default)]
pub struct Sync {
    now: i64,
    wall: i64,
    paused: bool,
    ended: bool,
    epoch: u32,
}
impl Sync {
    pub fn now(&self) -> i64 {
        self.now
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn pause(&mut self, paused: bool, wall: i64) {
        self.paused = paused;
        self.wall = wall
    }
    pub fn seek(&mut self, to: i64, wall: i64) -> u32 {
        self.epoch = self.epoch.wrapping_add(1);
        self.now = to.max(0);
        self.wall = wall;
        self.ended = false;
        self.epoch
    }
    /// Supply the absolute audible position, including the first sample's PTS.
    /// For a silent film or after audio EOF use the monotonic timer alone.
    pub fn tick(&mut self, epoch: u32, wall: i64, audible: Option<i64>) {
        if epoch != self.epoch {
            return;
        }
        if !self.paused && !self.ended {
            self.now = audible.unwrap_or_else(|| self.now.saturating_add(wall.saturating_sub(self.wall))).max(self.now)
        }
        self.wall = wall;
    }
    pub fn finish(&mut self) {
        self.ended = true
    }
    pub fn due(&self, pts: i64, span: i64, reference: bool) -> Due {
        if self.ended {
            return Due::End;
        }
        if self.paused {
            return Due::Wait;
        }
        let delta = self.now.saturating_sub(pts);
        let half = span.max(2) / 2;
        if delta < -half {
            Due::Wait
        } else if delta >= half {
            if reference {
                Due::DecodeOnly
            } else {
                Due::Skip
            }
        } else {
            Due::Show
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock() {
        for (n, d) in [(24000i64, 1001i64), (24, 1), (30000, 1001), (30, 1), (50, 1), (60, 1)] {
            let mut s = Sync::default();
            let mut frame = 0;
            let mut last = 0;
            for i in 0..=430776 {
                let t = i * 100_000_000 / 5983;
                s.tick(0, t, Some(t / 125 * 125));
                if (100..699).contains(&i) {
                    continue;
                }
                loop {
                    let p = frame * 1_000_000 * d / n;
                    match s.due(p, 1_000_000 * d / n, frame % 4 == 0) {
                        Due::Wait => break,
                        Due::Show => last = p,
                        Due::Skip => assert_ne!(frame % 4, 0),
                        Due::DecodeOnly => assert_eq!(frame % 4, 0),
                        Due::End => panic!(),
                    }
                    frame += 1
                }
            }
            assert!((last - 7_200_000_000).abs() <= 500_000 * d / n + 125);
        }
    }
    #[test]
    fn resume() {
        let mut s = Sync::default();
        for i in 0..60 {
            let e = s.seek(2, i);
            s.pause(true, i);
            s.tick(e, 99, None);
            assert_eq!(s.now(), 2);
            s.pause(false, 100);
            s.tick(e - 1, 101, Some(999));
            s.tick(e, 110, None);
            assert_eq!(s.now(), 12);
            s.finish();
            assert_eq!(s.due(12, 1, false), Due::End)
        }
    }
}
