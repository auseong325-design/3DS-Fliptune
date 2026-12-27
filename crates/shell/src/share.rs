// SPDX-License-Identifier: GPL-3.0-only
//! The worker lives on what the others leave. A song that is hard to decode, or a film, may leave nothing, and then no cover, no
//! list and nothing that has to be saved would come before its end. So if it is still at the same step after `REST`, it goes
//! before the decoders for a `TURN`.
//!
//! Not before the main thread: that one may just hold what the worker wants. It has to give way itself, between two pictures, and
//! only if its pictures have left the others less than a `TURN` in every `REST` and `TURN`.

pub struct Share {
    /// Milliseconds: the last change of its rank
    since: u32,
    ahead: bool,
    /// The work of the main thread when it was let in
    begun: u32,
    /// The step it was at when it was looked at last
    step: u32,
    /// The main thread was asked last at this millisecond, and had done so much work then. Milliseconds that it has rested since
    /// because it was told to: they do not count as left.
    asked: u32,
    worked: u32,
    paid: u32,
}
impl Share {
    pub const NEW: Share = Share { since: 0, ahead: false, begun: 0, step: 0, asked: 0, worked: 0, paid: 0 };
    const REST: u32 = 45;
    /// Milliseconds
    pub const TURN: u32 = 5;
    /// The work of the main thread is counted in this part of a millisecond (2^6 ticks) and may go round.
    pub const PART: u32 = 4189;
    /// To be asked every few milliseconds. `step`: odd while the worker is at a step, another number for each one. `worked`: by
    /// the main thread until now, if it is on the same core: what it takes of a turn is added to it. The answer is a change:
    /// before the decoders, or behind them again.
    pub fn look(&mut self, now: u32, step: u32, worked: u32) -> Option<bool> {
        let mut long = now.wrapping_sub(self.since);
        if self.ahead {
            long = long.saturating_sub(worked.wrapping_sub(self.begun) / Self::PART);
        }
        if long < if self.ahead { Self::TURN } else { Self::REST } {
            return None;
        }
        self.since = now;
        if self.ahead {
            (self.ahead, self.step) = (false, step);
            return Some(false);
        }
        if step.is_multiple_of(2) || step != self.step {
            self.step = step;
            return None;
        }
        (self.ahead, self.begun) = (true, worked);
        Some(true)
    }
    /// For the main thread between two pictures, if the worker is on the same core. True: the worker goes before the decoders
    /// from now on, and the main thread rests for a `TURN`.
    pub fn owes(&mut self, now: u32, step: u32, worked: u32) -> bool {
        let all = now.wrapping_sub(self.asked);
        if all < Self::REST + Self::TURN {
            return false;
        }
        let used = worked.wrapping_sub(core::mem::replace(&mut self.worked, worked)) / Self::PART;
        let left = all.saturating_sub(used + core::mem::take(&mut self.paid));
        self.asked = now;
        if left >= Self::TURN || step.is_multiple_of(2) {
            return false;
        }
        (self.since, self.ahead, self.begun, self.paid) = (now, true, worked, Self::TURN);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_worker_that_gets_nothing_is_let_in() {
        let mut s = Share::NEW;
        // at rest, or with a new step at each look, it is left where it is
        assert!((0..2_000).all(|t| s.look(t, 8, 0).is_none()));
        assert!((2_000..4_000).all(|t| s.look(t, 2 * t + 1, 0).is_none()));
        let turns: Vec<_> = (4_000..5_000).filter_map(|t| s.look(t, 9_001, 0).map(|r| (t, r))).collect();
        assert!(turns.iter().zip([true, false].iter().cycle()).all(|(t, ahead)| t.1 == *ahead));
        let ahead: u32 = turns.chunks_exact(2).map(|p| p[1].0 - p[0].0).sum();
        assert_eq!(ahead, 95, "a tenth of the time, as soon as it is seen that it needs it");
    }

    /// Twenty seconds of the first core of an old console, in tenths of a millisecond: the thread of the sound, the main thread
    /// with a picture that takes `picture`, a decoder that takes `decoder` of a hundred if it can get them, and a worker with
    /// steps of `step`. Per cent for the worker, and pictures in a second.
    fn core(picture: u32, decoder: u32, step: u32) -> (u32, u32) {
        const ALL: u32 = 200_000;
        const FRAME: u32 = 167;
        let (mut s, mut pulse, mut left, mut got) = (Share::NEW, 1, step, 0);
        let (mut pictures, mut draws, mut wakes, mut worked, mut seen) = (0, 0, 0, 0, 0);
        let mut owed = 0;
        for t in 0..ALL {
            owed += decoder;
            if t % 49 < 3 {
                if t % 49 == 2 {
                    s.look(t / 10, pulse, worked);
                }
                // whoever is interrupted counts it as his own time, as on the console
                worked += u32::from(draws > 0) * Share::PART / 10;
                continue;
            }
            if draws == 0 && t >= wakes {
                s.look(t / 10, pulse, worked);
                if s.owes(t / 10, pulse, worked) {
                    wakes = t + Share::TURN * 10;
                } else {
                    draws = picture;
                }
            }
            if draws > 0 {
                (draws, worked) = (draws - 1, worked + Share::PART / 10);
                if draws == 0 {
                    pictures += 1;
                    // too late for the next picture: the console begins it at once, after a third of a millisecond
                    wakes = if t / FRAME == seen { (t / FRAME + 1) * FRAME } else { t + 3 };
                    seen = wakes / FRAME;
                }
            } else if s.ahead || owed < 100 {
                (got, left) = (got + 1, left - 1);
                if left == 0 {
                    (pulse, left) = (pulse + 2, step);
                }
            } else {
                owed -= 100;
            }
        }
        (got * 100 / ALL, pictures / 20)
    }
    #[test]
    fn nobody_can_keep_the_worker_out() {
        for step in [50, 200, 1_000] {
            // an ordinary page, a song: nothing changes for the pictures
            assert_eq!(core(30, 20, step).1, 59);
            assert!(core(30, 20, step).0 > 50);
            // a film that takes whatever there is
            let (worker, pictures) = core(30, 100, step);
            assert!(pictures == 59 && worker >= 7, "{worker} % and {pictures} pictures");
            // pictures that are just in time
            for picture in [80, 100, 120, 140] {
                let (worker, pictures) = core(picture, 100, step);
                assert!(pictures == 59 && worker >= 5, "{worker} % and {pictures} pictures of {picture}");
            }
            // pictures that take it all, alone and with that film
            for (picture, decoder) in [(170, 0), (170, 100), (250, 30), (250, 100), (600, 100)] {
                let (worker, pictures) = core(picture, decoder, step);
                assert!(worker >= 6, "{worker} % beside pictures of {picture} and a decoder with {decoder}");
                assert!(pictures * picture >= 8_000, "the pictures lose a tenth at most: {pictures} of {picture}");
            }
        }
    }
}
