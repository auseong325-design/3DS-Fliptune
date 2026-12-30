// SPDX-License-Identifier: GPL-3.0-only
//! Listening time belongs to the player, not to a song or its play count.
use crate::{state::Settings, ui::Ui};
use alloc::format;
use ft_engine::Track;
use ft_play::Ask;
use ft_view::model::{Credits, Note, Record};

pub const GOAL: u32 = 10 * 60 * 60 * 1000;
pub const FILES: [&str; 6] = ["A.mp3", "B.mp3", "C.mp3", "D.mp3", "E.mp3", "F.mp3"];

pub struct Encore {
    pub menu: Credits,
    pub sounds_ready: bool,
    pub tag: u32,
    clock: u32,
    random: Option<ft_base::Rng>,
    resume: Option<u32>,
    fading: bool,
}
impl Encore {
    pub fn new(settings: &Settings) -> Self {
        // This is the only point where the lock is sampled. Saving and reopening the tab cannot lift it.
        Self {
            menu: Credits { unlocked: settings.music_ms == GOAL, ..Credits::default() },
            sounds_ready: false,
            tag: 0x8000_0000,
            clock: 0,
            random: None,
            resume: None,
            fading: false,
        }
    }
    fn choose(&mut self, choice: Option<u8>, time: u32) -> Option<u8> {
        if let Some(n) = choice {
            return (self.menu.unlocked && (n as usize) < FILES.len()).then_some(n);
        }
        // Independent of the shuffle queue. All four have equal-sized intervals.
        Some(self.random.get_or_insert_with(|| ft_base::Rng::new(time)).below(4) as u8)
    }
    /// Return true at minute boundaries and at the exact ten-hour threshold.
    pub fn count(&mut self, settings: &mut Settings, now: u32, film: bool) -> bool {
        let last = core::mem::replace(&mut self.clock, now);
        if film || settings.music_ms >= GOAL {
            return false;
        }
        let old = settings.music_ms;
        settings.music_ms = old.saturating_add(now.saturating_sub(last)).min(GOAL);
        old / 60_000 != settings.music_ms / 60_000
    }
    pub fn active(&self) -> bool {
        self.menu.playing.is_some()
    }
    pub fn forget(&mut self) -> Option<u32> {
        self.menu = Credits { unlocked: self.menu.unlocked, ..Credits::default() };
        self.resume.take()
    }
    pub fn reset_fade(&mut self) -> bool {
        core::mem::take(&mut self.fading)
    }
}

impl Ui {
    pub(crate) fn credit(&mut self, now: u64, choice: Option<u8>) {
        if self.lid || self.shown.cinema.has_engine() || self.ring.is_some() || self.waits {
            return;
        }
        let menu = self.shown.encore.menu;
        let current = if menu.random { None } else { menu.playing };
        if menu.playing.is_some() && choice == current {
            self.end_credit(now, true);
            return;
        }
        self.play_record(now, choice, 0, true);
    }
    fn play_record(&mut self, now: u64, choice: Option<u8>, from: u32, opening: bool) {
        let entropy = self.os.micros() as u32 ^ now as u32;
        let Some(n) = self.shown.encore.choose(choice, entropy) else { return };
        if !self.shown.encore.active() {
            self.shown.encore.resume = self.shown.song().filter(|_| self.shown.player.playing());
            self.ask(now, Ask::Pause);
        }
        let e = &mut self.shown.encore;
        e.tag = e.tag.wrapping_add(1);
        e.menu = Credits {
            playing: Some(n),
            random: choice.is_none(),
            unlocked: e.menu.unlocked,
            opening,
            ms: from,
            ..Credits::default()
        };
        let path = format!("*credits/{}", FILES[n as usize]);
        self.dead = true;
        self.control.play(
            Track { id: e.tag, path: path.into(), part: Default::default(), gain: 1.0, measure: false },
            from,
            !opening,
        );
        self.shown.changed();
    }
    pub(crate) fn record(&mut self, now: u64, action: Record) {
        let c = self.shown.encore.menu;
        if c.playing.is_none() || self.lid {
            return;
        }
        match action {
            Record::Begin if c.opening => {
                self.shown.encore.menu.opening = false;
                self.control.resume();
            }
            Record::Leave => return self.end_credit(now, true),
            Record::Fade if !c.finished && !c.opening => {
                self.shown.encore.fading = true;
                self.control.fade(0.0, 430);
            }
            Record::Replay if c.finished => {
                // A new performance draws a new pressing only in random mode.
                self.play_record(now, if c.random { None } else { c.playing }, 0, true);
            }
            Record::Toggle if !c.opening && !c.finished => {
                self.shown.encore.menu.paused = !c.paused;
                if c.paused {
                    self.control.resume()
                } else {
                    self.control.pause()
                }
            }
            Record::Seek(to) if !c.opening && !c.finished => {
                self.control.seek(to.min(90_900));
            }
            _ => return,
        }
        self.shown.changed();
    }
    pub(crate) fn end_credit(&mut self, now: u64, restore: bool) {
        if !self.shown.encore.active() {
            return;
        }
        self.control.stop();
        let resume = self.shown.encore.forget();
        if self.shown.encore.reset_fade() {
            self.control.fade(1.0, 60);
        }
        self.shown.changed();
        if resume.is_some() && resume == self.shown.song() && restore && !self.lid && !self.shown.player.playing() {
            self.ask(now, Ask::Resume);
        }
    }
    pub(crate) fn announce_record(&mut self, now: u64) {
        if self.shown.encore.menu.unlocked
            && !self.shown.settings.announced
            && self.shown.letters
            && self.view.is_some()
        {
            self.shown.say(Note::Encore);
            self.shown.settings.announced = true;
            self.save_at = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unplugging_in_the_room_respects_the_same_setting_as_the_queue() {
        use crate::tests::{music, song, Bench};
        use crate::Happened;
        use ft_view::{Intent, Setting, Shelf};
        for pause in [true, false] {
            let mut b = Bench::ready(music(1, 2, 15_000));
            b.happens(Happened::Plug(true));
            b.wish(Intent::Set(Setting::PauseOnUnplug, i32::from(pause)));
            b.wish(Intent::Play(Shelf::Songs, 1));
            b.run(1_500);
            for name in FILES {
                b.fake.rom.put(&format!("/assets/credits/{name}"), song(5_000));
            }
            b.wish(Intent::Credit(None));
            b.wish(Intent::Record(Record::Begin));
            b.run(500);
            assert!(b.shown().encore.active() && b.loud);
            b.happens(Happened::Plug(false));
            b.run(200);
            assert_eq!((b.shown().encore.active(), b.loud), (!pause, !pause));
            b.happens(Happened::Plug(true));
            b.run(1_100);
            b.wish(Intent::Record(Record::Leave));
            b.run(500);
            assert_eq!((b.p.ui.playing(), b.loud), (!pause, !pause));
        }
    }

    #[test]
    fn music_survives_exit_and_the_reward_stays_out_of_the_queue() {
        use crate::tests::{music, song, Bench};
        use ft_view::{Intent, Shelf};
        let mut b = Bench::ready(music(1, 2, 12_000));
        assert!(!b.shown().encore.menu.unlocked);
        b.p.ui.shown.settings.music_ms = GOAL - 500;
        b.wish(Intent::Play(Shelf::Songs, 0));
        b.until("audible", |b| b.loud);
        b.until("next UI sample after ten hours", |b| b.shown().settings.music_ms == GOAL);
        b.wish(Intent::Credit(Some(4)));
        assert!(!b.shown().encore.active());
        let mut b = Bench::ready(b.leave());
        assert!(b.shown().encore.menu.unlocked);
        b.wish(Intent::Play(Shelf::Songs, 1));
        b.until("music", |b| b.loud);
        let old = b.title();
        // The shell test decoder accepts PCM only. Exercise the real ROM path with a short PCM fixture.
        for name in FILES {
            b.fake.rom.put(&format!("/assets/credits/{name}"), song(1_000));
        }
        b.wish(Intent::Credit(Some(4)));
        b.run(150);
        assert!(b.shown().encore.menu.opening);
        assert!(b.p.ui.shared.card(b.now() as u32).0, "the stage must load before the first note");
        b.view().unwrap().groups = vec![ft_view::art::ENCORE];
        b.view().unwrap().later = 0;
        b.until("stage and latch bank", |b| ft_view::Model::ready(b.shown(), ft_view::art::ENCORE));
        b.wish(Intent::Record(Record::Begin));
        b.run(300);
        assert_eq!(b.shown().encore.menu.playing, Some(4));
        assert!(b.loud);
        assert!(!b.shown().player.playing());
        b.wish(Intent::Credit(Some(5)));
        b.wish(Intent::Record(Record::Begin));
        b.run(250);
        assert_eq!(b.shown().encore.menu.playing, Some(5));
        b.wish(Intent::Record(Record::Toggle));
        b.run(200);
        assert!(b.shown().encore.menu.paused);
        b.wish(Intent::Record(Record::Seek(420)));
        b.run(150);
        b.wish(Intent::Record(Record::Toggle));
        b.run(200);
        assert_eq!(b.shown().encore.menu.playing, Some(5));
        assert!(b.shown().encore.menu.ms >= 420);
        b.run(1_600);
        assert!(b.shown().encore.menu.finished);
        b.wish(Intent::Record(Record::Leave));
        b.run(300);
        assert!(!b.shown().encore.active());
        assert_eq!(b.title(), old);
        assert!(b.shown().player.playing());
        b.wish(Intent::Credit(None));
        b.run(100);
        assert!(b.shown().encore.menu.playing.unwrap() < 4);
        b.wish(Intent::Credit(None));
        assert!(!b.shown().encore.active());
        let b = Bench::ready(b.leave());
        assert!(b.shown().encore.menu.unlocked && b.shown().settings.announced);
    }

    #[test]
    fn a_broken_stage_returns_to_the_previous_song_even_if_reopened() {
        use crate::tests::{music, song, Bench};
        use ft_view::{art, Intent, Shelf};
        let mut b = Bench::ready(music(1, 1, 30_000));
        b.wish(Intent::Play(Shelf::Songs, 0));
        b.until("music", |b| b.loud);
        let title = b.title();
        for name in FILES {
            b.fake.rom.put(&format!("/assets/credits/{name}"), song(1_000));
        }
        b.fake.rom.put("/assets/encore.ftg", vec![1; 2_000]);
        for _ in 0..2 {
            b.wish(Intent::Credit(None));
            b.view().unwrap().groups = vec![art::ENCORE];
            b.view().unwrap().later = 0;
            b.run(1_000);
            assert!(!b.shown().encore.active());
            assert!(b.shown().player.playing());
            assert_eq!(b.title(), title);
        }
        assert_eq!(b.trouble().matches(&format!("group {}", art::ENCORE)).count(), 1);
    }

    #[test]
    fn six_complete_recordings_open_from_rom() {
        use crate::tests::{music, Bench};
        use ft_engine::Opener;
        let b = Bench::ready(music(1, 1, 3_000));
        let mut door = crate::song::Door::new(b.p.ui.os.clone());
        for name in FILES {
            let data = std::fs::read(format!("{}/../../assets/credits/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            b.fake.rom.put(&format!("/assets/credits/{name}"), data);
            let track = Track {
                id: 7,
                path: format!("*credits/{name}").into(),
                part: Default::default(),
                gain: 1.0,
                measure: false,
            };
            let demux = door.open(&track).unwrap();
            assert_eq!(demux.stream().rate, 32_000);
            assert_eq!(demux.stream().channels, 2);
        }
    }

    #[test]
    fn all_tracks_contribute_but_the_gift_waits_for_a_new_session() {
        let mut s = Settings::default();
        s.music_ms = GOAL - 2_000;
        let mut e = Encore::new(&s);
        assert!(!e.count(&mut s, 1_000, false));
        assert!(!e.count(&mut s, 7_000, true));
        assert!(!e.count(&mut s, 7_999, false));
        assert_eq!(s.music_ms, GOAL - 1);
        assert!(!Encore::new(&s).menu.unlocked);
        assert!(e.count(&mut s, 8_000, false));
        assert!(!e.count(&mut s, 11_500, false));
        assert_eq!(s.music_ms, GOAL);
        for i in 0..6 {
            assert_eq!(e.choose(Some(i), 0), None);
        }
        let mut boot = Encore::new(&s);
        for i in 0..6 {
            assert_eq!(boot.choose(Some(i), 0), Some(i));
        }
        assert_eq!(boot.choose(Some(6), 0), None);
        for deck in [&mut e, &mut boot] {
            let mut seen = [0; 4];
            for _ in 0..2048 {
                seen[deck.choose(None, 42).unwrap() as usize] += 1;
            }
            assert!(seen.iter().all(|&n| (400..620).contains(&n)));
        }
    }
}
