use super::*;
use ft_view::model::{Clock, Playing, Say, Voice, Wake};
use ft_view::Shelf;

/// The highest value within so many milliseconds
fn peak(b: &mut Bench, ms: u64) -> i16 {
    let mut most = 0;
    for _ in 0..ms / 5 {
        b.run(5);
        most = most.max(b.peak);
    }
    most
}
fn hum(ms: usize, alone: bool) -> Option<Say> {
    let samples = (0..ms * 16).map(|i| if i / 40 % 2 == 0 { 300 } else { -300 }).collect();
    Some(Say { voice: Arc::new(Voice { rate: 16_000, samples }), from_ms: 0, speed: 1.0, alone })
}
fn playing() -> Bench {
    let mut b = Bench::ready(music(1, 3, 60_000));
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(2_000);
    b
}
fn plugged() -> Bench {
    let mut b = playing();
    b.happens(Happened::Plug(true));
    b.run(2_000);
    b
}
fn timer(ms: u32, song: bool) -> Intent {
    Intent::Wake(Clock::Timer, Some(Wake { at: ms, song, days: 0 }))
}

#[test]
fn a_voice_over_the_song_and_one_alone() {
    let mut b = playing();
    let full = peak(&mut b, 200);
    b.wish(Intent::Say(hum(1_000, false)));
    b.run(400);
    let ms = b.shown().now().ms;
    let under = peak(&mut b, 200);
    assert!(under < full / 3 + 400 && under > full / 5, "{full} {under}");
    assert!(b.shown().now().ms > ms && b.shown().said().is_some_and(|at| (450..700).contains(&at)));
    b.run(1_000);
    assert_eq!(b.shown().said(), None);
    assert!(peak(&mut b, 200) > full / 10 * 9);

    b.wish(Intent::Say(hum(1_000, true)));
    b.run(300);
    let ms = b.shown().now().ms;
    assert!((250..=350).contains(&peak(&mut b, 200)));
    assert_eq!((b.shown().now().ms, b.shown().playing), (ms, Playing::Paused));
    b.run(2_000);
    let (now, loud) = (b.shown().now().ms, peak(&mut b, 300));
    assert!(now > ms && b.p.ui.playing() && loud > full / 10 * 9, "{ms} {now} {full} {loud}");

    // somebody wants the song before the voice is over; then the voice is moved, and silenced
    b.wish(Intent::Say(hum(20_000, true)));
    b.run(200);
    b.wish(Intent::Next);
    b.run(2_000);
    assert!(b.shown().said().is_none() && b.shown().playing == Playing::Yes);
    b.wish(Intent::Say(hum(20_000, true)));
    b.wish(Intent::Say(hum(20_000, true).map(|s| Say { from_ms: 9_000, speed: -2.0, ..s })));
    b.run(500);
    assert!(b.shown().said().is_some_and(|at| (7_800..8_300).contains(&at)), "{:?}", b.shown().said());
    b.wish(Intent::Say(None));
    b.run(1_000);
    assert!(b.shown().said().is_none() && b.shown().playing == Playing::Yes);
}
/// What happens to the console while a voice is heard: it stops, and the song is where the rules want it.
#[test]
fn a_voice_does_not_outlive_its_page() {
    for (what, back, plays) in [
        (Happened::Away, Happened::Back, true),
        (Happened::Lid(true), Happened::Lid(false), true),
        (Happened::Plug(false), Happened::Plug(true), false),
    ] {
        let mut b = plugged();
        b.wish(Intent::Say(hum(30_000, true)));
        b.run(500);
        b.happens(what);
        b.run(500);
        assert_eq!(b.shown().said(), None, "{what:?}");
        b.happens(back);
        b.run(3_000);
        assert_eq!((b.p.ui.playing(), b.shown().playing == Playing::Yes), (plays, plays), "{what:?}");
    }
}
#[test]
fn the_timer_rings_and_the_song_comes_back() {
    let mut b = playing();
    b.wish(timer(5_000, false));
    b.run(3_000);
    assert!(b.shown().wake(Clock::Timer).is_some_and(|w| (1_000..3_100).contains(&w.at)) && !b.w.may_sleep);
    b.until("the bell", |b| b.shown().ringing() == Some(Clock::Timer));
    assert_eq!(b.shown().wake(Clock::Timer), None);
    b.run(1_500);
    let ms = b.shown().now().ms;
    assert!(peak(&mut b, 10_000) > 3_000);
    assert_eq!(b.shown().now().ms, ms, "the song waits");
    // the button silences the bell and does nothing else
    b.press(Keys::A);
    assert_eq!((b.shown().ringing(), b.view().unwrap().pressed), (None, 0));
    b.run(1_000);
    assert!(b.shown().now().ms > ms && b.shown().playing == Playing::Yes);
    // nobody comes
    b.wish(timer(100, false));
    b.run(58_000);
    assert!(b.shown().ringing().is_some());
    b.run(4_000);
    assert!(b.shown().ringing().is_none() && b.p.ui.playing() && b.w.may_sleep);
}
#[test]
fn it_rings_with_the_lid_closed_and_after_a_restart() {
    let mut b = Bench::ready(music(1, 3, 60_000));
    b.wish(timer(20_000, true));
    let at = Some(Wake { at: 7 * 60 + 30, song: false, days: 0 });
    b.wish(Intent::Wake(Clock::Alarm, at));
    let mem = b.leave();
    let mut b = Bench::ready(mem);
    assert_eq!(b.shown().wake(Clock::Alarm), at);
    b.happens(Happened::Lid(true));
    b.run(1_000);
    assert!(!b.w.may_sleep);
    b.until("the bell", |b| b.shown().ringing().is_some());
    assert!(peak(&mut b, 2_000) > 3_000, "no song may begin with the lid closed, so it is the bell");
    b.happens(Happened::Lid(false));
    b.run(500);
    assert!(b.shown().ringing().is_none() && !b.loud);
}
#[test]
fn a_song_wakes_out_of_silence() {
    let mut b = playing();
    b.wish(Intent::Toggle);
    b.wish(timer(1_000, true));
    b.run(2_000);
    assert!(b.shown().ringing().is_some() && b.p.ui.playing());
    b.run(4_000);
    assert!(b.loud && b.shown().said().is_none());
    b.press(Keys::B);
    b.run(200);
    assert!(!b.p.ui.playing() && !b.loud);
}
/// Whoever wants to be woken is woken, whatever has become of the song.
#[test]
fn a_song_that_cannot_wake_gives_way_to_the_bell() {
    type Trouble = fn(&mut Bench);
    let gone: Trouble = |b| b.fake.gone.store(true, Relaxed);
    let bad: Trouble = |b| *b.fake.bad.lock().unwrap() = ("Song", u32::MAX);
    let pulled: Trouble = |b| b.happens(Happened::Plug(false));
    let shut: Trouble = |b| b.happens(Happened::Lid(true));
    let nothing: Trouble = |_| {};
    // when it goes wrong: before the song begins, while it is heard
    for (n, (before, after)) in
        [(gone, nothing), (bad, nothing), (nothing, pulled), (nothing, shut), (nothing, nothing)]
            .into_iter()
            .enumerate()
    {
        let mut b = Bench::ready(music(1, 2, 5_000));
        b.happens(Happened::Plug(true));
        b.run(1_500);
        b.wish(Intent::Play(Shelf::Songs, 0));
        b.run(500);
        b.wish(Intent::Toggle);
        // another song than the one in hand
        b.wish(Intent::Next);
        b.run(100);
        before(&mut b);
        b.wish(timer(1_000, true));
        b.until("ringing", |b| b.shown().ringing().is_some());
        b.run(2_000);
        after(&mut b);
        // the last song ends after five seconds, and nothing comes behind it
        b.run(8_000);
        assert!(b.shown().ringing().is_some() && peak(&mut b, 3_000) > 3_000, "{n}: nobody hears anything");
        assert!(b.shown().said().is_some(), "{n}: it is not the bell");
        b.press(Keys::A);
        b.run(2_000);
        assert!(b.shown().ringing().is_none() && !b.loud && !b.p.ui.playing(), "{n}");
    }
}
/// Woken by a song that has only begun to grow: it goes, and is not loud first.
#[test]
fn a_song_that_woke_goes_as_softly_as_it_came() {
    let mut b = playing();
    let full = peak(&mut b, 100);
    b.wish(Intent::Toggle);
    b.wish(timer(1_000, true));
    b.until("ringing", |b| b.shown().ringing().is_some());
    b.until("the song", |b| b.peak > full / 4);
    let now = peak(&mut b, 20);
    b.keys = Keys::A;
    let most = peak(&mut b, 200);
    assert!(most < now + full / 8, "{now}, and then {most} of {full}");
    b.keys = Keys(0);
    b.run(500);
    // the next time it is as loud as ever
    b.wish(Intent::Toggle);
    b.run(1_000);
    assert!(peak(&mut b, 100) > full / 10 * 9);
    b.wish(Intent::Toggle);

    // nobody comes: it does not break off after its minute
    b.wish(timer(1_000, true));
    b.until("ringing", |b| b.shown().ringing().is_some());
    b.run(50_000);
    let mut last = Vec::new();
    while b.shown().ringing().is_some() {
        b.run(5);
        last.push(b.peak);
    }
    let loud = last[..last.len() - 20].iter().rev().take(20).max().unwrap();
    assert!(*loud < full / 8 && !b.p.ui.playing(), "{loud} of {full}");
}
/// Nobody has heard the alarm: it comes again, but not the whole morning.
#[test]
fn an_alarm_that_nobody_hears() {
    let mut b = Bench::ready(music(1, 3, 60_000));
    let d = b.shown().status().date;
    let at = (d.hour as u32 * 60 + d.min as u32 + 1) % 1440;
    b.wish(Intent::Wake(Clock::Alarm, Some(Wake { at, song: false, days: 0 })));
    b.until("the bell", |b| b.shown().ringing() == Some(Clock::Alarm));
    b.run(110_000);
    assert!(b.shown().ringing().is_some());
    b.run(12_000);
    let next = b.shown().wake(Clock::Alarm).unwrap().at;
    assert!(b.shown().ringing().is_none() && (6..=8).contains(&((next + 1440 - at) % 1440)), "{at} {next}");
    // the last time
    b.p.ui.naps = 3;
    b.run(290_000);
    b.until("the bell", |b| b.shown().ringing() == Some(Clock::Alarm));
    b.run(125_000);
    assert_eq!((b.shown().ringing(), b.shown().wake(Clock::Alarm), b.p.ui.naps), (None, None, 0));
}
/// A song that has woken somebody does not come back from the HOME menu, one that waited for the bell does.
#[test]
fn home_while_it_rings() {
    for (song, plays) in [(true, false), (false, true)] {
        let mut b = playing();
        if song {
            b.wish(Intent::Toggle);
        }
        b.wish(timer(1_000, song));
        b.until("ringing", |b| b.shown().ringing().is_some());
        b.run(3_000);
        b.happens(Happened::Away);
        b.run(300);
        assert!(b.shown().ringing().is_none() && !b.loud);
        b.happens(Happened::Back);
        b.run(3_000);
        assert_eq!((b.p.ui.playing(), b.loud), (plays, plays), "{song}");
    }
}
/// The thread of the voice comes before the main thread: a song that goes on for a moment is heard at once.
#[test]
fn a_song_that_waits_is_not_heard_on_the_way_out() {
    for what in [Happened::Away, Happened::Asleep, Happened::Closing, Happened::Lid(true), Happened::Plug(false)] {
        for rings in [false, true] {
            // the bell goes on when the lid is closed or the headphones come out
            if rings && matches!(what, Happened::Lid(_) | Happened::Plug(_)) {
                continue;
            }
            let mut b = playing();
            if what == Happened::Plug(false) {
                b = plugged();
            }
            if rings {
                b.wish(timer(100, false));
                b.run(1_500);
            } else {
                // quiet enough to be told from the song
                b.wish(Intent::Say(hum(30_000, true)));
                b.run(500);
            }
            assert!(b.shown().playing == Playing::Paused);
            let other = Bench::on(Mem::new()).p.voice;
            *b.fake.eager.lock().unwrap() = Some((std::mem::replace(&mut b.p.voice, other), 0));
            b.p.ui.happened(what);
            let (voice, most) = b.fake.eager.lock().unwrap().take().unwrap();
            b.p.voice = voice;
            let bell = if rings { 9_000 } else { 400 };
            assert!(most < bell, "{what:?}: the song for a moment, {most}");
        }
    }
}
/// A finger that was there before, a pen that bounces, and somebody who does something else in the moment it begins do not mean
/// the bell; the next touch does, even with a pad that is worn out and never rests.
#[test]
fn what_silences_the_bell() {
    let ring = |keys: Keys| {
        let mut b = Bench::ready(music(1, 3, 60_000));
        b.wish(timer(1_000, false));
        b.keys = keys;
        b.until("ringing", |b| b.shown().ringing().is_some());
        b
    };
    let mut b = ring(Keys(0));
    b.run(150);
    b.press(Keys::A);
    assert!(b.shown().ringing().is_some() && b.view().unwrap().pressed > 0, "nobody has heard it yet");
    b.run(600);
    let before = b.view().unwrap().pressed;
    b.press(Keys::A);
    assert!(b.shown().ringing().is_none() && b.view().unwrap().pressed == before);

    let mut b = ring(Keys::L);
    b.run(1_000);
    assert!(b.shown().ringing().is_some(), "it was down before");
    for _ in 0..5 {
        b.keys = Keys(0);
        b.run(20);
        b.keys = Keys::L;
        b.run(100);
    }
    assert!(b.shown().ringing().is_some(), "it only bounces");
    b.keys = Keys::L | Keys::B;
    b.run(50);
    assert!(b.shown().ringing().is_none());
    b.keys = Keys(0);
    b.run(200);
    for k in [Keys::L, Keys::B] {
        let before = b.view().unwrap().pressed;
        b.press(k);
        assert!(b.view().unwrap().pressed > before, "it hears again");
        b.run(1_000);
    }
}
