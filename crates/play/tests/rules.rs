// SPDX-License-Identifier: MIT
//! The rules of listening, one test for each. `Desk` is the console: it gives its facts to the player and lets time go by.
use ft_play::Act::*;
use ft_play::{Act, Ask, Fact, Id, Names, Notice, Origin, Player, Queue, Repeat, Sleep};

#[test]
fn wired_remote_works_with_the_lid_closed_and_without_shoulder_keys() {
    use ft_play::HeadsetKey::*;
    let mut d = Desk::headphones();
    d.p.set_lid_keys(false);
    d.fact(Fact::Lid(true));
    d.p.headset(d.now, PlayPause, &mut Vec::new());
    assert!(!d.p.playing());
    d.p.headset(d.now, Next, &mut Vec::new());
    assert_eq!(d.p.place(), Some((2, 0)));
    assert!(!d.p.playing());
    d.p.headset(d.now, PlayPause, &mut Vec::new());
    assert!(d.p.playing());
    d.fact(Fact::Began(2));
    d.at(80_000);
    d.p.headset(d.now, Previous, &mut Vec::new());
    assert_eq!(d.p.place(), Some((1, 0)));
    d.fact(Fact::Plug(false));
    d.p.headset(d.now, PlayPause, &mut Vec::new());
    assert!(!d.p.playing());
}
#[test]
fn remote_cannot_revive_an_interrupted_song_or_override_the_timer() {
    use ft_play::HeadsetKey::*;
    let mut d = Desk::speakers();
    d.fact(Fact::Plug(true));
    d.p.headset(d.now + 500, Next, &mut Vec::new());
    assert_eq!(d.p.queue.now(), Some(1));
    d.wait(1_000);
    d.ask(Ask::Sleep(Some(Sleep::Minutes(1))));
    d.p.headset(d.now + 60_000, PlayPause, &mut Vec::new());
    assert!(!d.p.playing());
    for fact in [Fact::Away, Fact::Asleep] {
        let mut d = Desk::headphones();
        d.fact(fact);
        d.p.headset(d.now, Next, &mut Vec::new());
        assert_eq!(d.p.queue.now(), Some(1));
        d.p.headset(d.now, PlayPause, &mut Vec::new());
        assert!(!d.p.playing());
    }
}

struct Desk {
    p: Player,
    now: u64,
}
impl Desk {
    /// The songs 1, 2, 3 in a list, nothing started
    fn new() -> Desk {
        Desk { p: Player::new(Queue::new(1)), now: 5_000 }
    }
    /// Song 1 of 1, 2, 3 is heard over the speakers, a minute into it, everything saved.
    fn speakers() -> Desk {
        let mut d = Desk::new();
        d.ask(start(&[1, 2, 3], 0));
        d.fact(Fact::Began(1));
        d.at(60_000);
        d.wait(31_000);
        d
    }
    /// The same through headphones
    fn headphones() -> Desk {
        let mut d = Desk::speakers();
        d.fact(Fact::Plug(true));
        assert_eq!(d.wait(1_000), [MaySleep(false)]);
        d
    }
    fn ask(&mut self, a: Ask) -> Vec<Act> {
        self.now += 10;
        let mut out = Vec::new();
        self.p.ask(self.now, a, &mut out);
        out
    }
    fn fact(&mut self, f: Fact) -> Vec<Act> {
        self.now += 10;
        let mut out = Vec::new();
        self.p.fact(self.now, f, &mut out);
        out
    }
    fn at(&mut self, ms: u32) -> Vec<Act> {
        self.fact(Fact::At { ms, len_ms: 200_000 })
    }
    /// Time goes by. The player says itself when it wants to be asked again.
    fn wait(&mut self, ms: u64) -> Vec<Act> {
        let (end, mut out) = (self.now + ms, Vec::new());
        while self.now < end {
            let due = self.p.due(self.now).map_or(end, |d| self.now + d as u64);
            self.now = due.clamp(self.now + 1, end);
            self.p.fact(self.now, Fact::Tick, &mut out);
        }
        out
    }
}
fn start(songs: &[Id], at: usize) -> Ask {
    Ask::Start { songs: songs.to_vec(), at, from: Origin::Songs }
}
fn play(id: Id) -> Act {
    Play { id, from_ms: 0, run: true }
}
fn load(id: Id) -> Act {
    Play { id, from_ms: 0, run: false }
}
const PLUG_OUT: Act = Tell(Notice::PlugOut);

// ---- the lid and the headphones

#[test]
fn through_headphones_the_sound_goes_on_under_the_lid() {
    let mut d = Desk::headphones();
    // sleeping was forbidden before the lid closed, see `headphones`
    assert_eq!(d.fact(Fact::Lid(true)), [Lights(false)]);
    d.at(61_000);
    assert!(d.p.playing());
    assert_eq!(d.fact(Fact::Began(2)), [Follow(Some(3)), Save]);
    assert_eq!(d.fact(Fact::Lid(false)), [Lights(true)]);
    assert!(d.p.playing());
}
#[test]
fn over_the_speakers_it_pauses_when_the_lid_closes() {
    let mut d = Desk::speakers();
    d.at(61_000);
    assert_eq!(d.fact(Fact::Lid(true)), [Pause, Save, Lights(false)]);
    assert_eq!(d.fact(Fact::Asleep), []);
    // nothing starts by itself afterwards
    assert_eq!(d.fact(Fact::Awake), []);
    assert_eq!(d.fact(Fact::Lid(false)), [Lights(true)]);
    assert_eq!(d.fact(Fact::Plug(true)), []);
    assert_eq!(d.wait(60_000), []);
    assert_eq!(d.ask(Ask::Toggle), [Resume, MaySleep(false)]);
}
#[test]
fn paused_music_stays_paused_and_the_console_may_sleep() {
    let mut d = Desk::headphones();
    d.at(61_000);
    assert_eq!(d.ask(Ask::Toggle), [Pause, Save, MaySleep(true)]);
    assert_eq!(d.fact(Fact::Lid(true)), [Lights(false)]);
    assert_eq!(d.fact(Fact::Lid(false)), [Lights(true)]);
    assert!(!d.p.playing());
}
#[test]
fn headphones_out_under_the_lid_cuts_at_once() {
    let mut d = Desk::headphones();
    d.fact(Fact::Lid(true));
    d.at(61_000);
    assert_eq!(d.fact(Fact::Plug(false)), [Cut, Save, MaySleep(true), PLUG_OUT]);
    // in again, and the lid opens: silence
    assert_eq!(d.fact(Fact::Plug(true)), []);
    assert_eq!(d.wait(5_000), []);
    assert_eq!(d.fact(Fact::Lid(false)), [Lights(true)]);
}
#[test]
fn a_deliberate_switch_to_speakers_never_restarts_the_song() {
    let mut d = Desk::headphones();
    let (place, stops) = (d.p.place(), d.p.stops());
    d.p.set_pause_on_unplug(false);
    assert_eq!(d.fact(Fact::Plug(false)), [MaySleep(true)]);
    assert_eq!((d.p.place(), d.p.stops()), (place, stops));
    assert!(d.p.playing());
    assert_eq!(d.fact(Fact::Plug(true)), []);
    assert_eq!(d.wait(1_000), [MaySleep(false)]);
    d.p.set_pause_on_unplug(true);
    assert_eq!(d.fact(Fact::Plug(false)), [Cut, MaySleep(true), PLUG_OUT]);
    assert_eq!(d.p.stops(), stops + 1);
    d.p.set_pause_on_unplug(false);
    assert_eq!(d.fact(Fact::Plug(true)), []);
    assert_eq!(d.wait(1_100), []);
    assert_eq!(d.fact(Fact::Plug(false)), []);
    assert!(!d.p.playing());
}
#[test]
fn the_speaker_option_does_not_override_the_lid_or_home() {
    let mut d = Desk::headphones();
    d.p.set_pause_on_unplug(false);
    d.fact(Fact::Lid(true));
    assert!(d.p.pause_on_unplug());
    assert_eq!(d.fact(Fact::Plug(false)), [Cut, MaySleep(true), PLUG_OUT]);
    d.fact(Fact::Lid(false));
    assert!(!d.p.playing() && !d.p.pause_on_unplug());
    for pause in [false, true] {
        let mut d = Desk::headphones();
        d.p.set_pause_on_unplug(pause);
        d.fact(Fact::Away);
        d.fact(Fact::Plug(false));
        d.fact(Fact::Plug(true));
        d.wait(2_000);
        assert_eq!(d.fact(Fact::Back), []);
        assert!(!d.p.playing());
    }
}
#[test]
fn headphones_out_with_the_lid_open_cuts_as_well() {
    let mut d = Desk::headphones();
    d.at(61_000);
    assert_eq!(d.fact(Fact::Plug(false)), [Cut, Save, MaySleep(true), PLUG_OUT]);
    // the next pause is a soft one again
    d.ask(Ask::Toggle);
    assert_eq!(d.ask(Ask::Toggle), [Pause]);
    // the music of the speakers does not care for a plug that never was quite in
    d.ask(Ask::Toggle);
    for closed in [true, false, true, false] {
        assert_eq!(d.fact(Fact::Plug(closed)), []);
    }
    assert!(d.p.playing());
}
#[test]
fn a_plug_counts_as_in_after_a_second_without_a_break() {
    let mut d = Desk::speakers();
    for _ in 0..5 {
        d.fact(Fact::Plug(true));
        assert_eq!(d.wait(980), []);
        d.fact(Fact::Plug(false));
    }
    d.fact(Fact::Plug(true));
    assert_eq!(d.wait(990), []);
    // saying it again does not start the second again
    assert_eq!(d.fact(Fact::Plug(true)), [MaySleep(false)]);
}
#[test]
fn a_plug_only_half_in_is_none_when_the_lid_closes() {
    let mut d = Desk::speakers();
    d.fact(Fact::Plug(true));
    assert_eq!(d.fact(Fact::Lid(true)), [Pause, Lights(false)]);
    assert_eq!(d.wait(2_000), []);
}
#[test]
fn under_the_lid_only_l_and_r_and_only_if_the_owner_wants_it() {
    let mut d = Desk::headphones();
    d.fact(Fact::Lid(true));
    assert_eq!(d.ask(Ask::Next), []);
    d.p.set_lid_keys(true);
    assert_eq!(d.ask(Ask::Next), [play(2), Follow(Some(3)), Save]);
    assert_eq!(d.ask(Ask::Prev), [play(1), Follow(Some(2)), Save]);
    for a in [Ask::Toggle, Ask::Resume, Ask::Go(2), Ask::Seek(9_000), Ask::SeekBy(5_000), Ask::Ab, start(&[7], 0)] {
        assert_eq!(d.ask(a), []);
    }
    // while paused they do nothing
    d.ask(Ask::Pause);
    assert_eq!(d.ask(Ask::Next), []);
    assert_eq!(d.p.place(), Some((1, 0)));
}
#[test]
fn a_console_that_sleeps_all_the_same_is_silent() {
    let mut d = Desk::headphones();
    d.at(61_000);
    assert_eq!(d.fact(Fact::Asleep), [Pause, Save, MaySleep(true)]);
    assert_eq!(d.ask(Ask::Toggle), []);
    assert_eq!(d.fact(Fact::Awake), []);
    assert_eq!(d.wait(3_000), []);
}

// ---- HOME

#[test]
fn back_from_home_it_goes_on() {
    let mut d = Desk::headphones();
    d.at(61_000);
    assert_eq!(d.fact(Fact::Away), [Pause, Save, MaySleep(true)]);
    assert_eq!(d.fact(Fact::Away), []);
    assert_eq!(d.fact(Fact::Back), [Resume, MaySleep(false)]);
    let mut d = Desk::speakers();
    assert_eq!(d.fact(Fact::Away), [Pause]);
    assert_eq!(d.fact(Fact::Back), [Resume]);
}
#[test]
fn back_from_home_it_stays_paused() {
    // it was paused before
    let mut d = Desk::speakers();
    d.ask(Ask::Pause);
    d.fact(Fact::Away);
    assert_eq!(d.fact(Fact::Back), []);
    // the headphones went out, or in, or out and in again
    for (mut d, plugs) in
        [(Desk::headphones(), vec![false]), (Desk::speakers(), vec![true]), (Desk::headphones(), vec![false, true])]
    {
        d.fact(Fact::Away);
        plugs.iter().for_each(|&p| _ = d.fact(Fact::Plug(p)));
        assert_eq!(d.fact(Fact::Back), []);
        assert_eq!(d.wait(5_000), []);
    }
    // the console was shut meanwhile
    for shut in [Fact::Lid(true), Fact::Asleep] {
        let mut d = Desk::speakers();
        d.fact(Fact::Away);
        d.fact(shut);
        d.fact(Fact::Awake);
        d.fact(Fact::Lid(false));
        assert_eq!(d.fact(Fact::Back), []);
    }
}

// ---- the order of the songs

#[test]
fn the_engine_always_knows_what_follows() {
    let mut d = Desk::new();
    assert_eq!(d.ask(start(&[1, 2, 3], 0)), [play(1), Follow(Some(2)), Save]);
    assert_eq!(d.fact(Fact::Began(1)), []);
    assert_eq!(d.ask(Ask::Push(9)), [Follow(Some(9)), Tell(Notice::Pushed(9))]);
    assert_eq!(d.ask(Ask::Push(8)), [Tell(Notice::Pushed(8))]);
    assert_eq!(d.ask(Ask::Push(8)), []);
    assert_eq!(d.ask(Ask::Unpush(9)), [Follow(Some(8)), Tell(Notice::Unpushed(9))]);
    assert_eq!(d.ask(Ask::Unpush(9)), []);
    assert_eq!(d.fact(Fact::Began(8)), [Follow(Some(2)), Save]);
    assert_eq!(d.ask(Ask::Repeat(Repeat::One)), [Follow(Some(8))]);
    // the same song again: the engine has used up what it was told, but there is nothing new to write down
    assert_eq!(d.fact(Fact::Began(8)), [Follow(Some(8))]);
    assert_eq!(d.ask(Ask::Repeat(Repeat::Off)), [Follow(Some(2))]);
    assert_eq!(d.ask(Ask::Clear), [Follow(None)]);
    assert_eq!(d.ask(Ask::Append(vec![4, 5])), [Follow(Some(4))]);
    assert_eq!(d.ask(Ask::Shift(2, 1)), [Follow(Some(5))]);
    assert_eq!(d.ask(Ask::Remove(1)), [Follow(Some(4))]);
}
#[test]
fn after_the_last_song_it_stops_at_the_beginning() {
    let mut d = Desk::headphones();
    d.ask(Ask::Go(2));
    d.fact(Fact::Began(3));
    assert_eq!(d.fact(Fact::Finished(3)), [load(1), Follow(Some(2)), Save, MaySleep(true)]);
    assert_eq!(d.ask(Ask::Toggle), [Resume, MaySleep(false)]);
    // the same when a finger skips the last one
    d.ask(Ask::Go(2));
    assert_eq!(d.ask(Ask::Next), [load(1), Follow(Some(2)), Save, MaySleep(true)]);
}
#[test]
fn with_repeat_all_it_starts_again() {
    let mut d = Desk::speakers();
    d.ask(Ask::Repeat(Repeat::All));
    assert_eq!(d.ask(Ask::Go(2)), [play(3), Follow(Some(1)), Save]);
    d.fact(Fact::Began(3));
    assert_eq!(d.fact(Fact::Began(1)), [Follow(Some(2)), Save]);
}
#[test]
fn previous() {
    let mut d = Desk::speakers();
    d.ask(Ask::Go(2));
    d.fact(Fact::Began(3));
    d.at(3_000);
    assert_eq!(d.ask(Ask::Prev), [Seek(0)]);
    // the song that was heard before, not the row above
    assert_eq!(d.ask(Ask::Prev), [play(1), Follow(Some(2)), Save]);
    // nothing before that
    d.fact(Fact::Began(1));
    d.at(2_000);
    assert_eq!(d.ask(Ask::Prev), [Seek(0)]);
    assert_eq!(d.ask(Ask::Prev), []);
}
#[test]
fn a_paused_player_stays_paused_when_songs_are_changed() {
    let mut d = Desk::speakers();
    d.ask(Ask::Pause);
    assert_eq!(d.ask(Ask::Next), [load(2), Follow(Some(3)), Save]);
    assert_eq!(d.ask(Ask::Prev), [load(1), Follow(Some(2)), Save]);
    // a row that was touched is meant to be heard
    assert_eq!(d.ask(Ask::Go(1)), [play(2), Follow(Some(3)), Save]);
    d.ask(Ask::Pause);
    assert_eq!(d.ask(Ask::Go(1)), [Resume]);
}
#[test]
fn taking_out_the_present_song() {
    let mut d = Desk::speakers();
    assert_eq!(d.ask(Ask::Remove(0)), [play(2), Follow(Some(3)), Save]);
    d.ask(Ask::Next);
    // it was the last one
    assert_eq!(d.ask(Ask::Remove(1)), [load(2), Follow(None), Save]);
    assert_eq!(d.ask(Ask::Remove(0)), [Stop, Save]);
    assert_eq!((d.ask(Ask::Toggle), d.p.playing(), d.p.place()), (vec![], false, None));
    // the first song in an empty queue waits for somebody who wants to hear it
    assert_eq!(d.ask(Ask::Push(9)), [Save, Tell(Notice::Pushed(9))]);
    assert_eq!(d.ask(Ask::Toggle), [play(9), Follow(None)]);
}
#[test]
fn a_wish_that_comes_too_late_for_the_engine() {
    // 2 has begun already when 9 is pushed: 9 is what was wanted
    let mut d = Desk::speakers();
    d.ask(Ask::Push(9));
    assert_eq!(d.fact(Fact::Began(2)), [play(9), Follow(Some(2)), Save]);
    // the engine was at the end already when the list became longer
    let mut d = Desk::speakers();
    d.ask(Ask::Clear);
    d.ask(Ask::Append(vec![4]));
    assert_eq!(d.fact(Fact::Finished(1)), [play(4), Follow(None), Save]);
    // events about what was there before a jump
    let mut d = Desk::speakers();
    d.ask(Ask::Go(2));
    assert_eq!(d.fact(Fact::Began(2)), []);
    d.at(150_000);
    assert_eq!(d.p.place(), Some((3, 0)));
}

// ---- songs that cannot be played

#[test]
fn a_broken_song_is_skipped() {
    let skipped = |id| Tell(Notice::Skipped(id));
    // the engine finds out when it is there and goes on by itself
    let mut d = Desk::speakers();
    assert_eq!(d.fact(Fact::Failed(1)), [skipped(1)]);
    assert_eq!(d.fact(Fact::Began(2)), [Follow(Some(3)), Save]);
    // or ahead of time
    let mut d = Desk::speakers();
    assert_eq!(d.fact(Fact::Failed(2)), [Follow(Some(3)), skipped(2)]);
    assert_eq!(d.fact(Fact::Began(3)), [Follow(None), Save]);
    // two of them, and the engine has nothing left to go on with
    let mut d = Desk::speakers();
    d.fact(Fact::Failed(1));
    assert_eq!(d.fact(Fact::Failed(2)), [play(3), Follow(None), Save, skipped(2)]);
    // back into the part that can be heard
    let mut d = Desk::speakers();
    d.fact(Fact::Failed(1));
    let back = Play { id: 1, from_ms: 30_000, run: true };
    assert_eq!(d.ask(Ask::Seek(30_000)), [back, Follow(Some(2))]);
    // the last one: the same as the end of the list
    let mut d = Desk::speakers();
    d.ask(Ask::Go(2));
    assert_eq!(d.fact(Fact::Failed(3)), [load(1), Follow(Some(2)), Save, skipped(3)]);
    // repeat-one would only play the broken one again
    let mut d = Desk::speakers();
    d.ask(Ask::Repeat(Repeat::One));
    assert_eq!(d.fact(Fact::Failed(1)), [play(2), Follow(Some(2)), Save, skipped(1)]);
    // a paused engine goes nowhere by itself
    let mut d = Desk::speakers();
    d.ask(Ask::Pause);
    d.ask(Ask::Next);
    assert_eq!(d.fact(Fact::Failed(2)), [load(3), Follow(None), Save, skipped(2)]);
}
#[test]
fn five_broken_songs_in_a_row_stop_the_music() {
    let mut d = Desk::new();
    d.ask(start(&[1, 2, 3, 4, 5, 6, 7], 0));
    for id in 1..5 {
        assert_eq!(d.fact(Fact::Failed(id)).last(), Some(&Tell(Notice::Skipped(id))));
        d.fact(Fact::Began(id + 1));
        // heard for a moment only
        d.at(1_500);
    }
    assert_eq!(d.fact(Fact::Failed(5)), [Stop, Save, Tell(Notice::Skipped(5)), Tell(Notice::GaveUp)]);
    assert!(!d.p.playing());
    assert_eq!(d.wait(60_000), []);
    // the owner may try again, with the next one or another
    assert_eq!(d.ask(Ask::Prev), [Save]);
    assert_eq!(d.ask(Ask::Next), [Save]);
    assert_eq!(d.ask(Ask::Toggle), [play(6), Follow(Some(7))]);
    // nor does the engine get a sixth to try when it found the fifth by itself
    d.ask(start(&[1, 2, 3, 4, 5, 6, 7], 0));
    (1..5).for_each(|id| _ = (d.fact(Fact::Began(id)), d.fact(Fact::Failed(id))));
    assert_eq!(d.fact(Fact::Failed(5)), [Stop, Save, Tell(Notice::Skipped(5)), Tell(Notice::GaveUp)]);
    // an engine that was stopped has nothing more to say
    assert_eq!((d.fact(Fact::Failed(6)), d.fact(Fact::Finished(6))), (vec![], vec![]));
    // found out ahead of time: the present song may still be heard to its end
    let mut d = Desk::new();
    d.ask(start(&[1, 2, 3, 4, 5, 6, 7], 0));
    d.fact(Fact::Began(1));
    d.at(60_000);
    for id in 2..6 {
        assert_eq!(d.fact(Fact::Failed(id)), [Follow(Some(id + 1)), Tell(Notice::Skipped(id))]);
        d.at(60_000 + id);
    }
    assert_eq!(d.fact(Fact::Failed(6)), [Follow(None), Tell(Notice::Skipped(6))]);
    // whatever the owner does now, it is a reason to try again
    assert_eq!(d.ask(Ask::Append(vec![8])), [Follow(Some(7))]);
    d.ask(start(&[1, 2, 3, 4, 5, 6, 7], 0));
    d.fact(Fact::Began(1));
    (2..7).for_each(|id| _ = d.fact(Fact::Failed(id)));
    assert_eq!(d.fact(Fact::Finished(1)), [Stop, Save, Tell(Notice::GaveUp)]);
    // one that plays in between, and the counting starts again
    let mut d = Desk::new();
    d.ask(start(&(1..20).collect::<Vec<_>>(), 0));
    for id in 1..19 {
        d.fact(Fact::Began(id));
        d.at(if id % 5 == 0 { 2_000 } else { 100 });
        d.fact(Fact::Failed(id));
        assert!(d.p.playing());
    }
    // a song may be so short that it is over before it proves anything
    let mut d = Desk::new();
    d.ask(start(&(1..20).collect::<Vec<_>>(), 0));
    for id in (1..19).step_by(2) {
        d.fact(Fact::Failed(id));
        d.fact(Fact::Began(id + 1));
        d.at(900);
        d.fact(Fact::Began(id + 2));
        assert!(d.p.playing());
    }
}
#[test]
fn a_list_with_nothing_that_plays_stops_after_one_round() {
    let mut d = Desk::new();
    d.ask(Ask::Repeat(Repeat::All));
    assert_eq!(d.ask(start(&[1], 0)), [play(1), Follow(Some(1)), Save]);
    assert_eq!(d.fact(Fact::Failed(1)), [Stop, Save, Tell(Notice::Skipped(1)), Tell(Notice::GaveUp)]);
}

// ---- the sleep timer

const FADE: Act = Fade(0.0, 20_000);
#[test]
fn the_sleep_timer_fades_out_and_lets_the_console_sleep() {
    let mut d = Desk::headphones();
    assert_eq!(d.ask(Ask::Sleep(Some(Sleep::Minutes(15)))), [Tell(Notice::SleepSet(15))]);
    assert_eq!(d.p.sleep_left(d.now), Some(900_000));
    assert_eq!(d.wait(879_990), []);
    assert_eq!(d.wait(10), [FADE]);
    d.at(150_000);
    assert_eq!(d.wait(19_970), []);
    d.at(170_000);
    assert_eq!(d.wait(10), [Pause, Save, MaySleep(true)]);
    // loud again, but only when the pause cannot be heard any more
    assert_eq!(d.p.due(d.now), Some(500));
    assert_eq!(d.wait(5_000), [Fade(1.0, 0)]);
    assert_eq!((d.p.sleep_left(d.now), d.ask(Ask::Toggle)), (None, vec![Resume, MaySleep(false)]));
}
#[test]
fn the_next_start_after_the_timer_is_loud() {
    let mut d = Desk::speakers();
    d.ask(Ask::Sleep(Some(Sleep::Minutes(1))));
    assert_eq!(d.wait(60_000), [FADE, Pause]);
    assert_eq!(d.ask(Ask::Toggle), [Fade(1.0, 0), Resume]);
}
#[test]
fn a_pause_in_the_last_seconds_does_not_disturb_the_fade() {
    let mut d = Desk::speakers();
    d.ask(Ask::Sleep(Some(Sleep::Minutes(1))));
    d.wait(49_990);
    assert_eq!(d.ask(Ask::Toggle), [Pause]);
    // what is left of the loudness goes down in what is left of the time
    assert_eq!(d.p.due(d.now), Some(10_000));
    assert_eq!(d.wait(4_990), []);
    assert_eq!(d.ask(Ask::Toggle), [Fade(0.0, 5_000), Resume]);
    assert_eq!(d.wait(5_000), [Pause]);
    // nobody listens: it runs out without a word
    let mut d = Desk::speakers();
    d.ask(Ask::Sleep(Some(Sleep::Minutes(1))));
    d.ask(Ask::Pause);
    assert_eq!((d.wait(120_000), d.p.sleep_left(d.now)), (vec![], None));
    assert_eq!(d.ask(Ask::Toggle), [Resume]);
}
#[test]
fn the_sleep_timer_can_be_taken_back() {
    let mut d = Desk::speakers();
    d.ask(Ask::Sleep(Some(Sleep::Minutes(1))));
    assert_eq!(d.wait(50_000), [FADE]);
    assert_eq!(d.ask(Ask::Sleep(None)), [Fade(1.0, 500), Tell(Notice::SleepOff)]);
    assert_eq!(d.ask(Ask::Sleep(None)), []);
    assert_eq!(d.wait(100_000), []);
    // a new time counts from now
    d.ask(Ask::Sleep(Some(Sleep::Minutes(1))));
    d.wait(30_000);
    d.ask(Ask::Sleep(Some(Sleep::Minutes(2))));
    assert_eq!(d.wait(99_000), []);
}
#[test]
fn the_sleep_timer_does_not_count_while_the_console_sleeps() {
    let mut d = Desk::speakers();
    d.ask(Ask::Sleep(Some(Sleep::Minutes(1))));
    d.ask(Ask::Pause);
    d.fact(Fact::Lid(true));
    d.fact(Fact::Asleep);
    d.now += 3_600_000;
    d.fact(Fact::Asleep);
    d.fact(Fact::Awake);
    d.fact(Fact::Lid(false));
    d.ask(Ask::Toggle);
    assert!(d.p.sleep_left(d.now).unwrap() > 59_000);
    // but it does count while the music is paused
    d.ask(Ask::Pause);
    d.wait(30_000);
    assert!(d.p.sleep_left(d.now).unwrap() < 30_000);
    // and behind the HOME menu, where nobody may tick; it must not start again then
    d.ask(Ask::Toggle);
    d.fact(Fact::Away);
    d.now += 60_000;
    assert_eq!(d.fact(Fact::Back), []);
}
#[test]
fn sleep_at_the_end_of_the_song() {
    let mut d = Desk::headphones();
    d.at(150_000);
    assert_eq!(d.ask(Ask::Sleep(Some(Sleep::EndOfSong))), [Follow(None), Tell(Notice::SleepSet(0))]);
    assert_eq!(d.p.sleep_left(d.now), Some(50_000));
    // the next song is ready, and silent
    assert_eq!(d.fact(Fact::Finished(1)), [load(2), Follow(Some(3)), Save, MaySleep(true)]);
    assert_eq!(d.ask(Ask::Toggle), [Resume, MaySleep(false)]);
    // too late, the next one has begun already
    d.fact(Fact::Began(2));
    d.ask(Ask::Sleep(Some(Sleep::EndOfSong)));
    assert_eq!(d.fact(Fact::Began(3)), [load(3), Follow(None), Save, MaySleep(true)]);
    // the end of the file is missing
    let mut d = Desk::speakers();
    d.ask(Ask::Sleep(Some(Sleep::EndOfSong)));
    assert_eq!(d.fact(Fact::Failed(1)), [load(2), Follow(Some(3)), Save, Tell(Notice::Skipped(1))]);
}
#[test]
fn a_piece_that_is_repeated_has_no_end_to_sleep_at() {
    let mut d = Desk::speakers();
    d.ask(Ask::Ab);
    d.at(70_000);
    d.ask(Ask::Ab);
    let song = Ask::Sleep(Some(Sleep::EndOfSong));
    assert_eq!(d.ask(song.clone()), [Ab(None), Follow(None), Tell(Notice::SleepSet(0)), Tell(Notice::AbOff)]);
    d.ask(Ask::Ab);
    d.at(80_000);
    let piece = Ab(Some((60_000, 80_000)));
    assert_eq!(d.ask(Ask::Ab), [Follow(Some(2)), piece, Tell(Notice::B(80_000)), Tell(Notice::SleepOff)]);
    // minutes go by in a piece as well
    assert_eq!(d.ask(Ask::Sleep(Some(Sleep::Minutes(1)))), [Tell(Notice::SleepSet(1))]);
    assert_eq!(d.wait(60_000), [Save, FADE, Pause]);
}

// ---- places in the song

#[test]
fn jumping_inside_a_song() {
    let mut d = Desk::speakers();
    assert_eq!(d.ask(Ask::Seek(100_000)), [Seek(100_000)]);
    // the engine still tells the old place for a moment
    d.at(60_500);
    assert_eq!(d.ask(Ask::SeekBy(5_000)), [Seek(105_000)]);
    // and what is near to the new one counts at once
    d.at(105_016);
    assert_eq!(d.p.place(), Some((1, 105_016)));
    assert_eq!(d.ask(Ask::SeekBy(-200_000)), [Seek(0)]);
    d.at(0);
    // not over the end while the button is held
    assert_eq!(d.ask(Ask::SeekBy(300_000)), [Seek(199_000)]);
    assert_eq!(d.ask(Ask::SeekBy(30_000)), []);
    d.at(199_600);
    assert_eq!(d.ask(Ask::SeekBy(30_000)), []);
    d.at(150_000);
    // never beyond the end; and the engine takes another place than the one it was given: after a while it is right
    assert_eq!(d.ask(Ask::Seek(999_000)), [Seek(200_000)]);
    d.wait(1_500);
    d.at(199_500);
    assert_eq!(d.p.place(), Some((1, 199_500)));
    // so near to the end the engine may have gone on to the next song; only `Play` says what song is meant
    assert_eq!(d.ask(Ask::Prev), [play(1), Follow(Some(2))]);
}
#[test]
fn a_piece_from_a_to_b() {
    let mut d = Desk::speakers();
    assert_eq!((d.ask(Ask::Ab), d.p.ab()), (vec![Tell(Notice::A(60_000))], (Some(60_000), None)));
    // too short
    d.at(60_249);
    assert_eq!(d.ask(Ask::Ab), []);
    d.at(70_000);
    assert_eq!(d.ask(Ask::Ab), [Ab(Some((60_000, 70_000))), Tell(Notice::B(70_000))]);
    assert_eq!(d.ask(Ask::Seek(65_000)), [Seek(65_000)]);
    assert_eq!(d.ask(Ask::Ab), [Ab(None), Tell(Notice::AbOff)]);
    // backwards is all right, too; a jump out of the piece ends it
    d.ask(Ask::Ab);
    d.ask(Ask::Seek(20_000));
    assert_eq!(d.ask(Ask::Ab), [Ab(Some((20_000, 65_000))), Tell(Notice::B(65_000))]);
    assert_eq!(d.ask(Ask::Seek(65_000)), [Ab(None), Seek(65_000), Tell(Notice::AbOff)]);
    // and another song
    d.ask(Ask::Ab);
    d.ask(Ask::Seek(20_000));
    d.ask(Ask::Ab);
    assert_eq!(d.ask(Ask::Next), [play(2), Follow(Some(3)), Save]);
    assert_eq!(d.p.ab(), (None, None));
    // B at the end of the song, where the engine may be in the next one already: it is told what song is meant
    d.fact(Fact::Began(2));
    d.at(190_000);
    d.ask(Ask::Ab);
    d.at(199_800);
    let again = Play { id: 2, from_ms: 190_000, run: true };
    let piece = Ab(Some((190_000, 199_800)));
    assert_eq!(d.ask(Ask::Ab), [again, Follow(Some(3)), piece, Tell(Notice::B(199_800))]);
    // a song that breaks off is over in spite of the piece, and the engine has forgotten it
    d.fact(Fact::Began(2));
    d.fact(Fact::Failed(2));
    assert_eq!(d.fact(Fact::Began(3)), [Follow(None), Save]);
    assert_eq!(d.p.ab(), (None, None));
}

// ---- keeping the place

#[test]
fn saving() {
    let mut d = Desk::speakers();
    // while it plays: every 30 seconds
    let saves = |d: &mut Desk, s: u32| {
        (0..s)
            .map(|i| {
                d.now += 990;
                d.at(70_000 + i * 1_000).iter().filter(|a| **a == Save).count()
            })
            .sum::<usize>()
    };
    assert_eq!(saves(&mut d, 91), 3);
    // while nothing changes: never
    d.ask(Ask::Pause);
    let (_, ms) = d.p.place().unwrap();
    assert_eq!((d.wait(600_000), d.at(ms), d.wait(60_000)), (vec![], vec![], vec![]));
    // a change in the queue does not wait then, but the next one does
    assert_eq!(d.ask(Ask::Push(9)), [Follow(Some(9)), Save, Tell(Notice::Pushed(9))]);
    assert_eq!(d.ask(Ask::Unpush(9)), [Follow(Some(2)), Tell(Notice::Unpushed(9))]);
    assert_eq!(d.wait(29_000), []);
    assert_eq!(d.wait(1_000), [Save]);
}
/// Who has looked for a place finds it again even when the battery is taken out; who winds through a song does not write
/// at every step.
#[test]
fn a_place_that_was_looked_for_is_kept_soon() {
    let mut d = Desk::speakers();
    assert!(!d.ask(Ask::Seek(93_000)).contains(&Save));
    assert_eq!((d.wait(4_900), d.wait(200)), (vec![], vec![Save]));
    let wound: Vec<Act> = (0..12)
        .flat_map(|_| {
            let mut out = d.ask(Ask::SeekBy(5_000));
            out.extend(d.wait(2_000));
            out
        })
        .collect();
    assert_eq!(wound.iter().filter(|a| **a == Save).count(), 0);
    assert_eq!((d.wait(3_100), d.wait(60_000)), (vec![Save], vec![]));
    // and whoever goes on winding is not made to wait longer than anybody else
    let wound = (0..40).flat_map(|i| {
        let mut out = d.ask(Ask::SeekBy(if i % 2 == 0 { -5_000 } else { 5_000 }));
        out.extend(d.wait(1_000));
        out
    });
    assert_eq!(wound.filter(|a| *a == Save).count(), 2);
}
/// Songs have themselves for a mark.
struct Same;
impl Names for Same {
    fn mark(&self, id: Id) -> u64 {
        id as u64
    }
    fn id(&self, mark: u64) -> Option<Id> {
        (mark != 2).then_some(mark as Id)
    }
}
#[test]
fn the_next_session_goes_on_where_the_last_one_stopped() {
    let mut d = Desk::speakers();
    d.ask(Ask::Repeat(Repeat::All));
    let again = |d: &Desk| Desk { p: Player::restore(&d.p.save(&Same), &Same).unwrap(), now: 0 };
    let mut e = again(&d);
    assert_eq!((e.p.place(), e.p.playing(), e.p.queue.repeat()), (Some((1, 60_000)), false, Repeat::All));
    // nothing is loaded before somebody wants it: the song may be the one that brought the app down
    assert_eq!(e.wait(60_000), []);
    let there = |run| Play { id: 1, from_ms: 60_000, run };
    assert_eq!(e.ask(Ask::Ready), [there(false), Follow(Some(3))]);
    assert_eq!(e.ask(Ask::Toggle), [Resume]);
    assert_eq!(again(&d).ask(Ask::Toggle), [there(true), Follow(Some(3))]);
    // song 2 is gone: the one behind it, from its beginning
    d.ask(Ask::Next);
    d.fact(Fact::Began(2));
    d.at(50_000);
    assert_eq!(again(&d).p.place(), Some((3, 0)));
    assert!(Player::restore(&Default::default(), &Same).is_err());
}
#[test]
fn a_new_library_while_it_plays() {
    let mut d = Desk::speakers();
    let mut out = Vec::new();
    // other numbers alone change nothing for the engine
    d.p.renumber(d.now, &|id| Some(id + 10), &mut out);
    assert_eq!((out.as_slice(), d.p.place()), ([].as_slice(), Some((11, 60_000))));
    assert_eq!(d.fact(Fact::Began(12)), [Follow(Some(13)), Save]);
    // the one that follows is gone
    d.p.renumber(d.now, &|id| (id != 13).then_some(id), &mut out);
    assert_eq!(out, [Follow(None)]);
    // so late that it has begun already
    assert_eq!(d.fact(Fact::Began(Id::MAX)), [load(11), Follow(Some(12)), Save]);
    d.ask(Ask::Next);
    // the present one is gone
    out.clear();
    d.p.renumber(d.now, &|id| (id != 12).then_some(id), &mut out);
    assert_eq!(out, [load(11), Follow(None), Save]);
}
#[test]
fn numbers_for_the_engine() {
    let mut t = ft_play::Tags::default();
    let old = t.play(7);
    let a = t.play(1);
    let (b, c) = (t.follow(2), t.follow(1));
    assert_eq!([old, a, b, c].map(|tag| t.song(tag)), [None, Some(1), Some(2), Some(1)]);
    assert_eq!(t.follow(1), c);
    t.renumber(&|id| (id != 2).then_some(id + 5));
    assert_eq!([a, b, c].map(|tag| t.song(tag)), [Some(6), Some(Id::MAX), Some(6)]);
    t.began(c);
    assert_eq!([a, c].map(|tag| t.song(tag)), [None, Some(6)]);
}

#[test]
fn explicit_picks_replace_play_next_and_play_in_order() {
    let mut d = Desk::speakers();
    d.ask(Ask::Push(11));
    d.ask(Ask::Shuffle(true));
    d.ask(Ask::Repeat(Repeat::One));
    d.ask(Ask::PlayPicked(vec![7, 3, 9]));
    assert!(d.p.playing());
    assert_eq!(d.p.queue.ahead().collect::<Vec<_>>(), [7, 3, 9]);
    assert!(!d.p.queue.shuffle());
    assert_eq!(d.p.queue.repeat(), Repeat::Off);
    d.fact(Fact::Began(7));
    d.ask(Ask::Next);
    assert_eq!(d.p.queue.now(), Some(3));
    d.ask(Ask::Repeat(Repeat::All));
    d.ask(Ask::PlayPicked(vec![9, 7]));
    assert_eq!(d.p.queue.repeat(), Repeat::All);
    assert_eq!(d.p.queue.ahead().collect::<Vec<_>>(), [9, 7]);
}

#[test]
fn invalid_picks_and_a_closed_lid_leave_the_old_round_and_play_next_intact() {
    let mut d = Desk::speakers();
    d.ask(Ask::Shuffle(true));
    d.ask(Ask::Repeat(Repeat::One));
    d.ask(Ask::Push(11));
    let before = d.p.queue.ahead().collect::<Vec<_>>();
    d.ask(Ask::PlayPicked(Vec::new()));
    d.ask(Ask::PlayPicked(vec![7; 20_001]));
    d.fact(Fact::Lid(true));
    d.ask(Ask::PlayPicked(vec![8, 4, 7]));
    assert_eq!(d.p.queue.ahead().collect::<Vec<_>>(), before);
    assert!(d.p.queue.shuffle());
    assert_eq!(d.p.queue.repeat(), Repeat::One);
}
