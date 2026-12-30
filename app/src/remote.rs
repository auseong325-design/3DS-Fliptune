// SPDX-License-Identifier: GPL-3.0-only
//! The contact of a one-button TRRS remote, sampled by the main thread.
//! No audio data crosses this boundary. Idle, denied and unplugged states
//! leave both system services closed.
use ft_shell::{HeadsetKey, Ui};

extern "C" {
    fn ear_button() -> i32;
    fn ear_buttons_stop();
}

const INITIAL_UP: u64 = 110;
const MIN_HOLD: u64 = 22;
const LONG_HOLD: u64 = 1000;
const BETWEEN: u64 = 405;
const MAX_GAP: u64 = 180;
const POLL: u64 = 12;

#[derive(Default)]
struct Clicks {
    last: Option<u64>,
    released: Option<u64>,
    pressed: Option<u64>,
    armed: bool,
    n: u8,
}
impl Clicks {
    fn poll(&mut self, now: u64, down: bool) -> Option<HeadsetKey> {
        if self.last.is_some_and(|t| now < t || now - t > MAX_GAP) {
            *self = Self::default();
        }
        self.last = Some(now);
        if !self.armed {
            if down {
                self.released = None;
            } else if now - *self.released.get_or_insert(now) >= INITIAL_UP {
                self.armed = true;
            }
            return None;
        }
        if down {
            let start = *self.pressed.get_or_insert(now);
            if now - start >= LONG_HOLD {
                *self = Self::default();
            }
            return None;
        }
        if let Some(since) = self.pressed.take() {
            if now - since >= LONG_HOLD {
                *self = Self::default();
                return None;
            }
            if now - since >= MIN_HOLD {
                self.released = Some(now);
                self.n = self.n.saturating_add(1);
            }
        }
        if self.n == 0 || now - self.released? < BETWEEN {
            return None;
        }
        match core::mem::take(&mut self.n) {
            1 => Some(HeadsetKey::PlayPause),
            2 => Some(HeadsetKey::Next),
            3 => Some(HeadsetKey::Previous),
            _ => None,
        }
    }
}

type Target = (u32, bool, u32);
#[derive(Default)]
pub struct Remote {
    clicks: Clicks,
    target: Option<Target>,
    next: u64,
    opened: bool,
    warned: bool,
    // A pause from the remote is resumable with the lid down. Then the
    // normal sleep rule takes over to avoid an all-night microphone bias.
    resume_until: u64,
}
impl Remote {
    pub fn listening(&self) -> bool {
        self.opened
    }
    pub fn close(&mut self) {
        if self.opened {
            // SAFETY: the microphone and this service both belong to Main.
            unsafe { ear_buttons_stop() };
        }
        *self = Self::default();
    }
    pub fn waiting(&self, now: u64) -> bool {
        self.opened && now < self.resume_until
    }
    fn pause_window(&mut self, now: u64, lid: bool, before: Target, after: Option<Target>, key: HeadsetKey) {
        // A timer, a different song or a pause with the console open cannot keep it awake.
        if lid && key == HeadsetKey::PlayPause && before.1 && after == Some((before.0, false, before.2)) {
            self.resume_until = now.saturating_add(60_000);
        }
    }
    pub fn poll(&mut self, now: u64, enabled: bool, lid: bool, ui: &mut Ui) -> bool {
        if !lid {
            self.resume_until = 0;
        }
        let Some(target) = enabled.then(|| ui.headset_target()).flatten() else {
            self.close();
            return false;
        };
        if lid && !target.1 && !self.waiting(now) {
            self.close();
            return false;
        }
        if self.target != Some(target) {
            self.clicks = Clicks::default();
            self.target = Some(target);
            if target.1 {
                self.resume_until = 0;
            }
        }
        if now < self.next {
            return false;
        }
        self.next = now + POLL;
        // SAFETY: the C bridge is non-reentrant, called only on Main. A
        // recorder pre-empts it, it cannot take over a recording in progress.
        let level = unsafe { ear_button() };
        if level < 0 {
            self.opened = false;
            self.clicks = Clicks::default();
            self.resume_until = 0;
            self.next = now + if level == -1 { 500 } else { 15_000 };
            if level != -1 && !self.warned {
                self.warned = true;
                ui.headset_unavailable();
                return true;
            }
            return false;
        }
        self.opened = true;
        let Some(key) = self.clicks.poll(now, level == 1) else { return false };
        // Do not dispatch the last release of a plug already on its way out.
        if !crate::sys::headset() {
            self.close();
            return false;
        }
        ui.headset_button(key);
        let after = ui.headset_target();
        self.pause_window(now, lid, target, after, key);
        // A decoded gesture has already ended with a stable release. Remember its
        // own play-state change so an immediate second gesture is not disarmed.
        // Changes from the screen, automatic stops and track changes still re-arm.
        if after.is_some_and(|next| next.0 == target.0 && next.2 == target.2) {
            self.target = after;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(c: &mut Clicks, from: u64, count: u64, down: bool) -> Vec<HeadsetKey> {
        (0..count).filter_map(|i| c.poll(from + i * 15, down)).collect()
    }
    #[test]
    fn one_two_three_clicks_and_extra_clicks() {
        for (n, expected) in
            [(1, Some(HeadsetKey::PlayPause)), (2, Some(HeadsetKey::Next)), (3, Some(HeadsetKey::Previous)), (4, None)]
        {
            let mut c = Clicks::default();
            assert!(sample(&mut c, 0, 10, false).is_empty());
            for k in 0..n {
                assert!(sample(&mut c, 150 + k * 240, 5, true).is_empty());
                assert!(sample(&mut c, 225 + k * 240, 11, false).is_empty());
            }
            assert_eq!(sample(&mut c, 150 + n * 240, 100, false), expected.into_iter().collect::<Vec<_>>());
        }
    }
    #[test]
    fn boot_with_button_held_noise_stuck_and_suspended() {
        let mut c = Clicks::default();
        for (at, n, down) in [
            (0, 50, true),
            (750, 50, false),
            (1500, 1, true),
            (1515, 50, false),
            (2265, 100, true),
            (3765, 50, false),
            (4515, 5, true),
            (4590, 6, false),
            (6000, 60, false),
        ] {
            assert!(sample(&mut c, at, n, down).is_empty());
        }
    }
    #[test]
    fn only_a_remote_pause_with_the_lid_closed_can_delay_sleep() {
        let mut r = Remote { opened: true, ..Default::default() };
        let before = (7, true, 2);
        let pause = Some((7, false, 2));
        for (lid, after) in [(false, pause), (true, None), (true, Some((7, false, 3))), (true, Some((8, false, 2)))] {
            r.pause_window(100, lid, before, after, HeadsetKey::PlayPause);
            assert!(!r.waiting(100));
        }
        r.pause_window(100, true, before, pause, HeadsetKey::PlayPause);
        assert!(r.waiting(60_099));
        assert!(!r.waiting(60_100));
    }
}
