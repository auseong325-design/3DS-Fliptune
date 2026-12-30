//! Lid, headphone and sleep events mapped to the expected playback state.
use super::*;
use ft_view::model::{Note, Playing};
use ft_view::{Setting, Shelf};

/// A song plays through the headphones, or through the speakers.
fn playing(phones: bool) -> Bench {
    let mut b = Bench::ready(music(1, 5, 60_000));
    if phones {
        b.happens(Happened::Plug(true));
        b.run(1_100);
    }
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(3_000);
    assert_eq!((b.loud, b.w.may_sleep), (true, !phones), "sleep has to be blocked before the lid closes");
    b
}
fn note(b: &mut Bench) -> Option<Note> {
    b.shown().note()
}

#[test]
fn only_the_original_2ds_has_one_lamp_during_the_saver() {
    for (new, flat, lid, together) in
        [(false, true, false, true), (true, true, true, false), (false, false, true, false), (true, false, true, false)]
    {
        let mut b = Bench::with(music(1, 2, 60_000), Console { new, flat, lid, ..Console::default() });
        b.until("view", |b| b.view().is_some());
        b.whole();
        for (lights, lower) in [(true, false), (false, false), (true, true)] {
            let view = b.view().unwrap();
            (view.lights, view.lower) = (lights, lower);
            b.fake.wakes[MAIN].store(true, Relaxed);
            b.run(100);
            assert_eq!((b.w.lights, b.w.lower), (lights, lights && (lower || together)), "new {new}, flat {flat}");
        }
    }
}

#[test]
fn closed_with_headphones() {
    let mut b = playing(true);
    let frames = b.view().unwrap().frames;
    b.happens(Happened::Lid(true));
    let heard = b.heard;
    b.run(20_000);
    assert!(b.heard - heard >= 19_990);
    assert!(!b.w.may_sleep && !b.w.lights && !b.w.draw.top && !b.w.draw.bottom && b.w.sensors == 0);
    assert_eq!(b.view().unwrap().frames, frames, "nobody sees anything");
    b.happens(Happened::Lid(false));
    b.run(100);
    assert!(b.loud && b.w.lights && b.view().unwrap().frames > frames);
    assert_eq!(note(&mut b), None);
}
#[test]
fn closed_without_headphones() {
    let mut b = playing(false);
    for time in 0..4 {
        let ms = b.p.ui.engine_now().ms;
        b.happens(Happened::Lid(true));
        assert!(!b.loud && !b.shown().player.playing());
        b.run(500);
        assert!(b.w.may_sleep);
        b.happens(Happened::Asleep);
        b.happens(Happened::Awake);
        b.happens(Happened::Lid(false));
        b.run(1_000);
        assert!(!b.loud, "never by itself");
        let now = b.shown().now().ms;
        assert!((ms..ms + 100).contains(&now), "the place is kept: {ms} {now}");
        assert_eq!(note(&mut b), (time < 2).then_some(Note::Lid), "said twice");
        b.wish(Intent::Toggle);
        b.run(2_000);
        assert!(b.loud);
    }
}
#[test]
fn closed_while_paused() {
    let mut b = playing(true);
    b.wish(Intent::Toggle);
    b.run(500);
    assert!(b.w.may_sleep);
    b.happens(Happened::Lid(true));
    b.run(500);
    b.happens(Happened::Lid(false));
    b.run(1_000);
    assert_eq!((b.loud, note(&mut b)), (false, None));
}
#[test]
fn the_plug_comes_out() {
    for closed in [true, false] {
        let mut b = playing(true);
        if closed {
            b.happens(Happened::Lid(true));
            b.run(1_000);
        }
        b.happens(Happened::Plug(false));
        assert!(!b.loud, "at once");
        b.run(200);
        assert!(b.w.may_sleep);
        // in again, open again: silence
        b.happens(Happened::Plug(true));
        b.run(2_000);
        b.happens(Happened::Lid(false));
        b.run(2_000);
        assert!(!b.loud);
        assert_eq!(note(&mut b), Some(Note::PlugOut));
        b.wish(Intent::Toggle);
        b.run(500);
        assert!(b.loud);
    }
}
#[test]
fn the_unplug_option_applies_to_the_output_and_to_the_queue() {
    let mut b = playing(true);
    assert!(b.w.pause_on_unplug);
    b.wish(Intent::Set(Setting::PauseOnUnplug, 0));
    assert!(!b.w.pause_on_unplug);
    let ms = b.shown().now().ms;
    b.happens(Happened::Plug(false));
    b.run(1_000);
    assert!(!b.shown().status().plug && b.w.may_sleep && b.loud);
    assert!(b.shown().now().ms >= ms + 900);
    assert_eq!(note(&mut b), None);
    b.happens(Happened::Plug(true));
    b.run(1_100);
    assert!(b.loud && !b.w.may_sleep);
    b.happens(Happened::Lid(true));
    assert!(b.w.pause_on_unplug);
    b.happens(Happened::Plug(false));
    assert!(!b.loud && !b.p.ui.playing());
    b.happens(Happened::Asleep);
    b.happens(Happened::Awake);
    b.happens(Happened::Lid(false));
    b.happens(Happened::Plug(true));
    b.run(1_100);
    assert!(!b.loud && !b.w.pause_on_unplug);
    assert_eq!(note(&mut b), Some(Note::PlugOut));
    b.wish(Intent::Toggle);
    b.wish(Intent::Set(Setting::PauseOnUnplug, 1));
    b.run(500);
    assert!(b.loud && b.w.pause_on_unplug);
    b.happens(Happened::Plug(false));
    assert!(!b.loud);
}
#[test]
fn headset_controls_are_independent_and_survive_a_restart() {
    let mut b = playing(true);
    assert!(!b.w.headset_remote && b.w.pause_on_unplug);
    b.wish(Intent::Set(Setting::HeadsetRemote, 1));
    assert!(b.w.headset_remote && b.w.pause_on_unplug);
    assert_eq!(note(&mut b), Some(Note::RemoteMic));
    b.wish(Intent::Set(Setting::HeadsetRemote, 1));
    assert_eq!(note(&mut b), None);
    b.wish(Intent::Set(Setting::PauseOnUnplug, 0));
    let mut b = Bench::ready(b.leave());
    assert!(b.w.headset_remote && !b.w.pause_on_unplug);
    assert_eq!(note(&mut b), None);
    b.happens(Happened::Plug(true));
    b.run(1_100);
    b.wish(Intent::Toggle);
    b.run(1_000);
    b.happens(Happened::Plug(false));
    assert!(b.loud && b.p.ui.playing());
    b.wish(Intent::Set(Setting::HeadsetRemote, 0));
    assert!(!b.w.headset_remote && !b.w.pause_on_unplug);
    b.wish(Intent::Toggle);
    b.happens(Happened::Plug(true));
    b.run(1_100);
    b.happens(Happened::Plug(false));
    b.run(500);
    assert!(!b.loud && !b.p.ui.playing());
}
#[test]
fn a_plug_that_is_not_all_the_way_in() {
    let mut b = playing(false);
    for _ in 0..5 {
        b.happens(Happened::Plug(true));
        b.run(100);
        b.happens(Happened::Plug(false));
        b.run(100);
    }
    assert!(b.loud, "it was never in, so it cannot come out");
}
#[test]
fn the_music_ends_while_closed() {
    // the end of the queue
    let mut b = playing(true);
    b.wish(Intent::Play(Shelf::Songs, 4));
    b.wish(Intent::Seek(50_000));
    b.happens(Happened::Lid(true));
    b.run(5_000);
    assert!(b.loud && !b.w.may_sleep);
    b.run(6_000);
    assert!(!b.loud && b.w.may_sleep);
    // the timer
    let mut b = playing(true);
    b.wish(Intent::Sleep(Some(1)));
    b.happens(Happened::Lid(true));
    b.run(30_000);
    assert!(b.loud && !b.w.may_sleep);
    assert!(b.w.rest <= 31_000, "somebody has to wake it for that");
    b.run(30_000);
    assert!(!b.loud && b.w.may_sleep);
}
#[test]
fn buttons_on_the_edge() {
    let mut b = playing(true);
    b.wish(Intent::Next);
    b.wish(Intent::Set(Setting::LidKeys, 0));
    assert_eq!(b.title(), "Song 0-2");
    b.happens(Happened::Lid(true));
    b.press(Keys::R);
    assert_eq!(b.title(), "Song 0-2", "locked");
    b.happens(Happened::Lid(false));
    b.wish(Intent::Set(Setting::LidKeys, 1));
    b.happens(Happened::Lid(true));
    b.press(Keys::R);
    assert_eq!(b.title(), "Song 0-3");
    b.press(Keys::A | Keys::DOWN);
    b.press(Keys::L);
    assert_eq!(b.title(), "Song 0-2");
    b.run(1_000);
    assert!(b.loud);
    // held down when the lid closes: that was meant for the screens
    b.happens(Happened::Lid(false));
    b.keys = Keys::R;
    b.run(100);
    b.happens(Happened::Lid(true));
    b.run(200);
    assert_eq!(b.title(), "Song 0-2");
}
#[test]
fn the_pocket_lock_also_covers_the_shoulders_under_the_lid() {
    let mut b = playing(true);
    b.wish(Intent::Set(Setting::LidKeys, 1));
    b.view().unwrap().locked = true;
    b.happens(Happened::Lid(true));
    for key in [Keys::R, Keys::ZR, Keys::L, Keys::ZL] {
        b.press(key);
        assert_eq!(b.title(), "Song 0-1");
    }
    assert!(b.loud && !b.w.lights);
    b.happens(Happened::Plug(false));
    assert!(!b.loud);
}
#[test]
fn home_and_back() {
    let mut b = playing(true);
    b.happens(Happened::Away);
    assert!(!b.loud);
    b.run(3_000);
    b.happens(Happened::Back);
    b.run(1_000);
    assert_eq!(b.view().unwrap().agains, 1);
    assert_eq!((b.loud, b.shown().now().state), (true, Playing::Yes), "it goes on where it was");
}
/// Writes a file, or asks again after a second as long as there is none.
struct Paper(Option<Vec<u8>>, Arc<AtomicU32>);
impl ft_view::work::Job for Paper {
    fn step(&mut self, b: &ft_view::work::Bench) -> ft_view::work::Go {
        use ft_view::work::Go;
        self.1.fetch_add(1, Relaxed);
        let Some(card) = b.writing() else { return Go::Wait(100) };
        match &self.0 {
            Some(data) => {
                card.write("/3ds/note.txt", data).unwrap();
                Go::Over
            }
            None => Go::Wait(1_000),
        }
    }
}
#[test]
fn what_pages_owe_is_written_before_it_sleeps() {
    let mut b = Bench::ready(music(1, 2, 60_000));
    assert!(b.w.may_sleep);
    let steps = Arc::new(AtomicU32::new(0));
    let paper = |p: Option<Vec<u8>>| Intent::Work(ft_view::work::Work::new(Paper(p, steps.clone())));
    b.view().unwrap().owes = vec![paper(Some(vec![7; 99]))];
    b.run(100);
    assert!(!b.w.may_sleep, "sleep has to be blocked before the lid closes");
    b.happens(Happened::Lid(true));
    b.run(500);
    assert_eq!(b.fake.mem.read("/3ds/note.txt", 100).unwrap(), [7; 99]);
    assert!(b.w.may_sleep);
    // one that never comes to an end is asked for no more than it wants, and does not keep the console awake for long
    b.happens(Happened::Lid(false));
    b.view().unwrap().owes = vec![paper(None)];
    b.run(100);
    b.happens(Happened::Lid(true));
    steps.store(0, Relaxed);
    b.run(4_000);
    assert!(!b.w.may_sleep);
    assert!((3..=6).contains(&steps.load(Relaxed)), "{steps:?}");
    b.run(1_500);
    assert!(b.w.may_sleep);
}
/// A page that has asked for something rests until it is there: the end of the job brings a frame, not the next finger.
#[test]
fn a_page_hears_when_its_job_is_done() {
    let mut b = Bench::ready(music(1, 2, 60_000));
    b.view().unwrap().rest = 60_000;
    b.run(3_000);
    let work = Intent::Work(ft_view::work::Work::new(Paper(Some(vec![7; 9]), Default::default())));
    b.view().unwrap().wishes = vec![work];
    // something else brings the frame with which it is given away
    let before = b.view().unwrap().frames;
    b.happens(Happened::Plug(true));
    b.run(500);
    assert!(b.fake.mem.read("/3ds/note.txt", 100).is_ok());
    let after = b.view().unwrap().frames;
    assert!(after >= before + 2, "nobody told the page: {before}, {after}");
}

#[test]
fn an_unknown_model_is_shown_as_an_xl_of_its_kind() {
    for (new, model, shown) in
        [(false, 0, 0), (false, 3, 3), (true, 5, 5), (false, 255, 1), (true, 255, 4), (true, 6, 4)]
    {
        let b = Bench::with(music(1, 2, 60_000), Console { new, model, ..Console::default() });
        assert_eq!(b.shown().status.model, shown, "new {new}, model {model}");
        // A guessed XL must not gain its LCD modes. New 2DS XL can show 800 columns.
        assert_eq!(b.shown().status.wide, model < 6 && model != 3);
    }
}

#[test]
fn a_missing_card_ends_reads_but_keeps_writes_through_home_and_the_lid() {
    use ft_table::work;
    let mut b = Bench::ready(music(1, 2, 60_000));
    b.run(3000);
    b.fake.gone.store(true, Relaxed);
    b.p.ui.send(crate::trade::Order::Check);
    b.run(200);
    let mut out = vec![];
    let read = work::read(&mut out, |c, _| c.size("/3ds/note.txt"));
    let pieces = work::steps(&mut out, |_| Ok(Some(42)));
    let load = work::load(&mut out, "/3ds/note.txt", 100);
    let write = work::write(&mut out, |c, _| c.write("/3ds/note.txt", b"keep"));
    for i in out {
        b.wish(i);
    }
    b.run(1200);
    assert_eq!(read.take(), Some(Err(Error::Stopped)));
    assert_eq!(pieces.take(), Some(Err(Error::Stopped)));
    assert_eq!(load.take(), Some(Err(Error::Stopped)));
    assert_eq!(write.take(), None);
    for event in [Happened::Away, Happened::Back, Happened::Lid(true), Happened::Lid(false)] {
        b.happens(event);
        assert_eq!(write.take(), None);
    }
    b.fake.gone.store(false, Relaxed);
    b.run(4000);
    assert_eq!(write.take(), Some(Ok(())));
    assert_eq!(b.fake.mem.read("/3ds/note.txt", 8).unwrap(), b"keep");
    assert_eq!(b.p.worker.shared.works.load(Relaxed), 0);
}
