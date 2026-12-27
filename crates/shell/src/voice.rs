// SPDX-License-Identifier: GPL-3.0-only
//! What is heard beside the song: the sounds of the pages (`Intent::Say`), and the timer and the alarm.
use crate::bell::bell;
use crate::ui::Ui;
use alloc::sync::Arc;
use ft_base::Rng;
use ft_engine::Speech;
use ft_play::Ask;
use ft_view::model::{Clock, Playing, Say, Voice};
use ft_view::{Input, Keys};

/// Milliseconds: the timer goes on so long if nobody comes, and the alarm twice as long.
const LONG: u64 = 60_000;
/// Whoever sleeps through the alarm is called again so many times.
const NAPS: u8 = 3;
/// A song comes out of nothing: quickly for what is in the oven, slowly for somebody who sleeps.
const RISE: [u32; 2] = [3_000, 30_000];
/// The song goes within a second, and then it waits.
const GO: u32 = 900;
/// A song that wakes and is not heard for so long gives way to the bell.
const PATIENCE: u64 = 4_000;
/// It leaves as softly as it came if nobody comes.
const LEAVE: u32 = 3_000;
/// Whoever touches something in the first moment has not heard the bell yet.
const HEARD: u64 = 250;
/// What is touched again within one or two of these was never let go.
const BOUNCE: u64 = 100;
/// Loudness of the song under a voice, and the way there and back
const UNDER: (f32, u32) = (0.25, 200);

/// The timer or the alarm, at this moment
pub(crate) struct Ring {
    since: u64,
    /// It is a song that wakes, and it was heard at this time.
    song: Option<u64>,
    /// It goes already, because nobody comes.
    going: bool,
    /// The bell, as soon as it is needed
    bell: Option<Arc<Voice>>,
    chance: Rng,
}
impl Ui {
    pub(crate) fn say(&mut self, s: Option<Say>) {
        let Some(s) = s else { return self.hush() };
        if self.ring.is_some() {
            return; // the bell is more important
        }
        if s.alone != self.waits {
            self.wait(s.alone);
        }
        // a song that waits comes back over the same slope
        let (music, fade_ms) = if s.alone { (0.0, UNDER.1) } else { UNDER };
        let rate = s.voice.rate;
        self.control.say(Some(Speech {
            samples: s.voice,
            rate,
            from_ms: s.from_ms,
            speed: s.speed,
            gain: 1.0,
            music,
            fade_ms,
        }));
    }
    /// Nothing is said any more, and the song that waited goes on.
    pub(crate) fn hush(&mut self) {
        self.control.say(None);
        self.wait(false);
    }
    /// The same, but whoever calls this has to let the song go on, if the answer is yes and it is still wanted.
    pub(crate) fn leave_off(&mut self) -> bool {
        self.control.say(None);
        core::mem::take(&mut self.waits)
    }
    /// The song waits for another sound, or goes on if it is still wanted. The rules do not hear of it: for them it plays.
    fn wait(&mut self, on: bool) {
        if core::mem::replace(&mut self.waits, on) == on {
            return;
        }
        if self.shown.player.playing() {
            if on {
                self.control.pause()
            } else {
                self.control.resume()
            }
        } else {
            self.film_waits(on);
        }
    }
    /// Once for every frame, also with the lid closed. Returns how long it may take until the next one, and the hands: whoever
    /// silences the bell with a button does not want anything else with it.
    pub(crate) fn voices(&mut self, now: u64, i: &Input) -> (u32, Input) {
        self.shown.clocks.look(now, &self.os.date());
        let was = self.shown.said;
        self.shown.said = self.control.said();
        if was.is_some() && self.shown.said.is_none() {
            if self.ring.is_none() {
                self.wait(false);
            }
            self.shown.changed();
        }
        if self.ring.is_none() {
            if let Some((which, song)) = self.shown.clocks.rings() {
                self.begin(now, which, song);
            }
        }
        let heard = self.ring.as_ref().is_some_and(|r| now - r.since >= HEARD);
        if self.hands.look(now, i.touched(), heard) {
            if self.shown.ringing == Some(Clock::Alarm) && i.keys.has(Keys::Y) {
                self.nap(now);
            }
            self.naps = 0;
            self.silence();
        }
        self.go_on(now);
        if self.loud_at.is_some_and(|at| now >= at) {
            self.loud_at = None;
            self.control.fade(1.0, 0);
        }
        let hands = i.without(self.hands.deaf);
        let rest = match self.shown.clocks.left() {
            _ if self.loud_at.is_some() => 30,
            _ if self.ring.is_some() || self.shown.said.is_some() => 30,
            left => left.unwrap_or(u32::MAX),
        };
        (rest, hands)
    }
    /// The alarm that rings comes again a little later.
    fn nap(&mut self, now: u64) {
        let song = self.ring.as_ref().is_some_and(|r| r.song.is_some());
        self.shown.clocks.nap(song);
        self.save_at = Some(now);
    }
    fn begin(&mut self, now: u64, which: Clock, song: bool) {
        self.hush();
        // A film or recording can have a song on hold. Borrowing it here would replace
        // the film's sound or play into the microphone. Use the bell in those cases.
        let song = song
            && !self.shown.player.playing()
            && self.shown.cinema.screen().is_none()
            && !self.shown.ear.borrow().wanted;
        self.shown.ringing = Some(which);
        self.ring = Some(Ring {
            since: now,
            song: song.then_some(now),
            going: false,
            bell: None,
            chance: Rng::new(now as u32),
        });
        if song {
            self.loud_at = None;
            self.control.rise(RISE[(which == Clock::Alarm) as usize]);
            self.ask(now, Ask::Resume);
        }
        self.save_at = Some(now);
        self.shown.changed();
        if let Some(view) = self.view.as_mut().filter(|_| !self.lid) {
            view.again();
        }
    }
    fn go_on(&mut self, now: u64) {
        let which = self.shown.ringing.unwrap_or(Clock::Timer);
        let Some(ring) = &mut self.ring else { return };
        let long = now - ring.since;
        let most = if which == Clock::Alarm { 2 * LONG } else { LONG };
        if long >= most {
            if which == Clock::Alarm {
                let again = self.naps < NAPS;
                self.naps = if again { self.naps + 1 } else { 0 };
                if again {
                    self.nap(now);
                }
            }
            return self.silence();
        }
        if let (Some(heard), None) = (&mut ring.song, &ring.bell) {
            if self.shown.playing == Playing::Yes {
                *heard = now;
            }
            // whatever is wrong with the song: no card, no headphones and a closed lid, nothing behind the last one
            if self.shown.player.playing() && now - *heard < PATIENCE {
                if long >= most - LEAVE as u64 && !core::mem::replace(&mut ring.going, true) {
                    self.control.fade(0.0, LEAVE);
                }
                return;
            }
        }
        let voice = ring.bell.get_or_insert_with(|| Arc::new(bell(which, now as u32)));
        if self.control.said().is_none() {
            let speech = Speech {
                samples: voice.clone(),
                rate: voice.rate,
                from_ms: 0,
                speed: ring.chance.range(0.993, 1.007),
                gain: ring.chance.range(0.8, 1.0),
                music: 0.0,
                fade_ms: GO,
            };
            self.control.say(Some(speech));
        }
        if long >= GO as u64 && !self.waits {
            self.wait(true);
        }
    }
    /// The bell stops, and the song comes back; a song that has woken somebody stops.
    pub(crate) fn silence(&mut self) {
        if self.end_ring() {
            self.hush();
        }
    }
    /// False: it did not ring. A song that waits for the bell still waits.
    pub(crate) fn end_ring(&mut self) -> bool {
        let Some(ring) = self.ring.take() else { return false };
        self.shown.ringing = None;
        self.shown.changed();
        if ring.song.is_some() {
            let now = self.now();
            self.ask(now, Ask::Pause);
            // not before it is silent
            self.loud_at = Some(now + 100);
        }
        true
    }
}
/// What is touched while it rings. Only what nobody has touched just before is meant for the bell.
#[derive(Default)]
pub(crate) struct Hands {
    /// Touched in this piece of time, and in the one before
    lately: [u32; 2],
    since: u64,
    last: u32,
    /// These have silenced the bell and mean nothing else.
    pub deaf: u32,
    /// A wound toy can keep asking for sounds after unplug or sleep.
    pub quiet: bool,
}
impl Hands {
    /// A release can arrive several frames after a stop while the glass checks for bounce.
    pub fn releasing_after_stop(&self) -> bool {
        self.quiet && self.lately != [0; 2]
    }
    /// True: the bell has to stop.
    fn look(&mut self, now: u64, touched: u32, rings: bool) -> bool {
        let gone = now - self.since;
        if gone >= BOUNCE {
            // nobody looks for minutes when nothing happens: it has been as it was the last time
            let before = if gone < 2 * BOUNCE { self.lately[0] } else { self.last };
            (self.lately, self.since) = ([0, before], now);
        }
        let old = self.lately[0] | self.lately[1];
        let new = touched & !old;
        self.deaf &= old;
        // the rest of the hand comes down a moment later
        if rings && new != 0 || self.deaf != 0 {
            self.deaf |= new;
        }
        self.lately[0] |= touched;
        if touched & !self.last & !self.deaf != 0 {
            self.quiet = false;
        }
        self.last = touched;
        rings && new != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hands_and_the_bell() {
        const PAD: u32 = 1 << 30;
        let mut h = Hands::default();
        // a pad that never rests; then a flat hand on the console, one button after the other
        for t in (0..2_000).step_by(16) {
            assert!(!h.look(t, PAD, t > 500) && h.deaf == 0);
        }
        assert!(h.look(2_000, PAD | 1, true) && h.deaf == 1);
        assert!(!h.look(2_016, PAD | 7, false) && h.deaf == 7);
        // a pen or a button that bounces
        h.look(2_100, PAD, false);
        h.look(2_116, PAD | 2, false);
        assert!(h.deaf & 2 != 0);
        // and then nobody looks for a long time
        h.look(2_132, PAD, false);
        h.look(9_000, PAD | 2, false);
        assert_eq!(h.deaf, 0);
    }
}
