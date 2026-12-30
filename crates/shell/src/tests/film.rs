// SPDX-License-Identifier: MIT
//! Films: the sound comes from the engine, the pictures keep up with it, and the song goes on where it was.
use super::*;
use crate::cinema::Projector;
use ft_video::reel::{Link, Reel};
use ft_view::model::{Film, Pair, Reeling, Screen};
#[path = "../../../video/tests/made/mod.rs"]
pub(super) mod made;
use made::*;

type Projection = (Arc<Link>, Reel<Bytes, Made>, Arc<Mutex<Seen>>);

/// The thread and the chip in one: works when the main thread looks.
pub struct Hall {
    fake: Arc<Fake>,
    film: Option<Projection>,
    /// Milliseconds of the picture that is seen
    pub front: i64,
}
impl Hall {
    pub fn new(fake: Arc<Fake>) -> Hall {
        Hall { fake, film: None, front: -1 }
    }
}
impl Projector for Hall {
    fn free(&mut self) -> bool {
        self.fake.film_busy.try_update(Relaxed, Relaxed, |n| n.checked_sub(1)).is_err()
    }
    fn open(&mut self, path: &str, force: bool) -> Option<Arc<Link>> {
        if self.fake.film_refuse.load(Relaxed) {
            return None;
        }
        let (link, seen) = (Arc::new(Link::default()), Arc::new(Mutex::new(Seen::default())));
        let bytes = self.fake.mem.read(path, 1 << 24).unwrap_or_default();
        let lamp = Made { seen: seen.clone(), ..Made::default() };
        let reel = Reel::open(link.clone(), Bytes(bytes), path, lamp, false, 70_000, force);
        self.film = reel.map(|r| (link.clone(), r, seen));
        Some(link)
    }
    fn close(&mut self, _: bool) {
        self.film = None;
    }
    fn tex(&self) -> (u16, u16) {
        (512, 256)
    }
    fn uploads(&mut self, _: &mut Vec<Upload>) {
        if self.fake.film_stuck.load(Relaxed) {
            return;
        }
        let Some((link, reel, seen)) = &mut self.film else { return };
        for _ in 0..40 {
            reel.step();
        }
        if link.due() {
            if let Some(slot) = link.take() {
                self.front = seen.lock().unwrap().slots[slot] / 1000;
                self.fake.film.store(self.front as u32, Relaxed);
            }
        }
    }
}
fn bench() -> Bench {
    let m = music(1, 3, 60_000);
    m.put("/Films/One.avi", avi(30, 320));
    m.put("/Films/Broken.avi", avi(30, 320)[..500].to_vec());
    m.put("/Films/Large.avi", avi(4, 1920));
    Bench::ready(m)
}
fn open(b: &mut Bench, name: &str, from_ms: u32) {
    let path = format!("/Films/{name}.avi");
    b.wish(Intent::Film(Film::Open { path, from_ms, sound: 0, words: 0, force: false }));
    b.until("the film", |b| screen(b).state != Reeling::Opening);
}
fn screen(b: &Bench) -> Screen {
    b.shown().film().unwrap().clone()
}
fn film(b: &mut Bench, f: Film) {
    b.wish(Intent::Film(f));
}
fn apart(b: &Bench) -> i64 {
    screen(b).ms as i64 - b.fake.film.load(Relaxed) as i64
}

#[test]
fn the_song_waits_for_a_film() {
    let mut b = bench();
    assert_eq!(b.shown().films(), 3);
    b.wish(Intent::Play(ft_view::Shelf::Songs, 1));
    b.run(5_000);
    let (title, at) = (b.title(), b.shown().now().ms);
    open(&mut b, "One", 4_000);
    b.until("the first picture", |b| screen(b).seen);
    b.run(500);
    assert!(b.loud && b.shown().now().ms >= at + 450, "only the picture stands still");
    assert_eq!(b.fake.film.load(Relaxed), 4_000);
    film(&mut b, Film::Run(true));
    b.run(3_000);
    let s = screen(&b);
    assert!(b.loud && s.state == Reeling::Runs && s.size == (320, 240), "{s:?}");
    assert!((6_500..7_100).contains(&s.ms), "{}", s.ms);
    assert!(apart(&b).abs() < 100, "{}", apart(&b));
    assert!(!b.w.may_sleep);
    // the keys of the song go ten seconds
    b.wish(Intent::Next);
    b.run(1_000);
    assert!((17_000..18_500).contains(&screen(&b).ms), "{}", screen(&b).ms);
    assert!(apart(&b).abs() < 100, "{}", apart(&b));
    film(&mut b, Film::Close);
    b.run(1_000);
    let now = b.shown().now();
    assert!(b.loud && now.title == title && now.ms > at && now.ms < at + 2_000, "{} {}", at, now.ms);
}
#[test]
fn the_last_sound_finishes_then_the_song_goes_on_once() {
    let mut b = bench();
    // The picture track ends a second before the sound. Its shorter duration is all that the header promises.
    let mut clip = avi(3, 320);
    let begin = clip.windows(4).position(|b| b == b"vids").unwrap() + 32;
    clip[begin..begin + 4].copy_from_slice(&(2 * FPS).to_le_bytes());
    let pictures: Vec<_> = clip.windows(4).enumerate().filter(|(_, b)| *b == b"00dc").map(|(i, _)| i).collect();
    for &at in &pictures[(2 * FPS) as usize..(3 * FPS) as usize] {
        clip[at..at + 4].copy_from_slice(b"JUNK");
    }
    b.fake.mem.put("/Films/Short.avi", clip);
    b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
    b.run(2_000);
    let song = b.title();
    open(&mut b, "Short", 0);
    assert_eq!(screen(&b).len_ms, 2_000);
    film(&mut b, Film::Run(true));
    b.run(2_500);
    assert!(b.loud && screen(&b).state == Reeling::Runs && b.p.ui.engine_now().id == crate::cinema::TAG);
    b.run(1_000);
    assert!(b.loud && screen(&b).state == Reeling::Over && b.title() == song);
    let now = b.p.ui.engine_now();
    let tag = now.id;
    let now = now.ms;
    assert!((2_100..2_900).contains(&now), "{now}");
    film(&mut b, Film::Close);
    b.run(500);
    let after = b.p.ui.engine_now();
    assert_eq!(after.id, tag);
    assert!(b.loud && after.ms > now + 400, "{now} to {}, loud {}", after.ms, b.loud);
}
#[test]
fn a_film_ends_and_begins_again() {
    let mut b = bench();
    open(&mut b, "One", 27_000);
    film(&mut b, Film::Run(true));
    b.until("the end", |b| screen(b).state == Reeling::Over);
    b.run(500);
    assert!(!b.loud);
    b.wish(Intent::Toggle);
    b.run(2_000);
    let s = screen(&b);
    assert!(b.loud && s.state == Reeling::Runs && (1_000..2_100).contains(&s.ms), "{s:?}");
    film(&mut b, Film::Close);
    b.run(500);
    assert!(!b.loud && b.shown().film().is_none(), "no song played before");
}
#[test]
fn jump_between_the_last_frame_and_the_middle() {
    let mut b = bench();
    open(&mut b, "One", 29_995);
    b.until("the last picture", |b| screen(b).seen);
    assert_eq!(screen(&b).ms, 29_995);
    for to in [500, 29_995, 12_340, 27_119, 8_901, 29_999, 700, 15_000, 335, 29_981] {
        film(&mut b, Film::Seek(to));
        b.run(300);
        assert_eq!(screen(&b).ms, to);
        assert!(apart(&b).abs() <= 40, "{to} {}", apart(&b));
    }
    film(&mut b, Film::Run(true));
    b.until("over", |b| screen(b).state == Reeling::Over);
    for to in [502, 22_110, 1_835, 24_125, 7_901, 20_301, 640, 14_519, 75, 2_600] {
        film(&mut b, Film::Seek(to));
        film(&mut b, Film::Run(true));
        b.run(500);
        let sound = b.p.ui.engine_now();
        assert!(
            b.loud && sound.id == crate::cinema::TAG && (to + 300..to + 540).contains(&sound.ms),
            "{to} {}",
            sound.ms
        );
        assert!(sound.ms.abs_diff(b.fake.film.load(Relaxed)) <= 65, "{to} {}", sound.ms);
    }
}
#[test]
fn looking_for_a_place_is_silent() {
    let mut b = bench();
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.run(1_000);
    for i in 0..20 {
        film(&mut b, Film::Look(i * 1_000));
    }
    b.run(300);
    assert!(!b.loud);
    let near = b.fake.film.load(Relaxed);
    assert!((18_000..=19_100).contains(&near), "{near}");
    film(&mut b, Film::Seek(12_340));
    film(&mut b, Film::Run(true));
    b.run(1_000);
    let ms = screen(&b).ms;
    assert!(b.loud && (12_900..13_400).contains(&ms), "{ms}");
    assert!(apart(&b).abs() < 100, "{}", apart(&b));
}
#[test]
fn what_is_too_large_or_broken_says_so() {
    let mut b = bench();
    b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
    b.run(2_000);
    open(&mut b, "Large", 0);
    assert_eq!(screen(&b).state, Reeling::Heavy);
    assert_eq!(screen(&b).size, (1920, 240));
    assert!(b.loud);
    // its head is whole, but there is not one picture
    open(&mut b, "Broken", 0);
    b.until("it is given back", |b| matches!(screen(b).state, Reeling::Failed(_)));
    assert!(!screen(&b).seen);
    film(&mut b, Film::Run(true));
    b.run(200);
    assert!(b.loud && b.shown().now().ms >= 2_000, "even an empty film leaves the song alone");
    film(&mut b, Film::Close);
    b.run(500);
    assert!(b.loud, "the song goes on");
}
#[test]
fn no_part_of_a_song_is_lost_to_opening_or_rejecting_a_film() {
    let mut b = bench();
    b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
    b.run(2_000);
    for name in ["Large", "Missing", "Broken", "One"] {
        let (start, heard, id) = (b.now(), b.heard, b.p.ui.engine_now().id);
        b.fake.film_busy.store(20, Relaxed);
        open(&mut b, name, 0);
        b.run(500);
        film(&mut b, Film::Close);
        b.run(500);
        assert_eq!(b.p.ui.engine_now().id, id);
        assert_eq!((b.heard - heard) as u64, b.now() - start, "{name}");
    }
}
#[test]
fn the_song_gets_the_card_before_a_preview() {
    let mut b = bench();
    b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
    let card = b.p.worker.card_window();
    assert!(!card().0);
    let path = "/Films/One.avi".into();
    b.p.ui.film_wants(b.now(), Film::Open { path, from_ms: 0, sound: 0, words: 0, force: false });
    b.p.ui.film(b.now());
    assert_eq!(screen(&b).state, Reeling::Opening);
    b.until("the first picture", |b| screen(b).seen);
    assert!(card().0 && b.shown().player.playing());
    b.p.worker.shared.set_safe(b.now() as u32, Some(2_000));
    b.p.ui.film_wants(b.now(), Film::Look(9_000));
    for _ in 0..3 {
        b.p.ui.film(b.now());
    }
    assert_eq!(b.fake.film.load(Relaxed), 0);
    b.until("the next picture", |b| b.fake.film.load(Relaxed) > 0);
}
#[test]
fn a_new_soundtrack_cannot_lend_the_card_in_the_same_frame() {
    let mut b = bench();
    open(&mut b, "One", 0);
    b.until("the first picture", |b| screen(b).seen);
    let card = b.p.worker.card_window();
    for change in [Film::Run(true), Film::Seek(4_000), Film::Sound(0)] {
        b.run(3_000);
        assert_eq!(card(), (true, true));
        b.p.ui.film_wants(b.now(), change);
        assert_eq!(b.p.ui.engine_now().safe_ms, 0);
        assert_eq!(card(), (false, false));
    }
}
#[test]
fn the_first_picture_never_comes() {
    for (busy, run) in [(true, false), (false, false), (false, true)] {
        let mut b = bench();
        b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
        b.run(2_000);
        let (start, heard, id) = (b.now(), b.heard, b.p.ui.engine_now().id);
        b.fake.film_busy.store(if busy { 1_000 } else { 0 }, Relaxed);
        b.fake.film_stuck.store(true, Relaxed);
        film(&mut b, Film::Open { path: "/Films/One.avi".into(), from_ms: 0, sound: 0, words: 0, force: false });
        film(&mut b, Film::Run(run));
        b.run(8_500);
        assert_eq!(screen(&b).state, Reeling::Failed(ft_base::Error::TooHeavy));
        assert_eq!(b.p.ui.engine_now().id, id);
        assert_eq!((b.heard - heard) as u64, b.now() - start);
        b.fake.film_busy.store(0, Relaxed);
        b.fake.film_stuck.store(false, Relaxed);
        open(&mut b, "One", 0);
        b.until("a later try works", |b| screen(b).seen);
    }
}
#[test]
fn an_open_console_can_continue_the_film_on_speakers() {
    let mut b = bench();
    b.happens(Happened::Plug(true));
    b.wish(Intent::Set(ft_view::Setting::PauseOnUnplug, 0));
    b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
    b.run(2_000);
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.run(1_000);
    let at = screen(&b).ms;
    b.happens(Happened::Plug(false));
    b.run(500);
    assert!(b.loud && screen(&b).state == Reeling::Runs && screen(&b).ms > at);
    film(&mut b, Film::Close);
    b.run(1_000);
    assert!(b.loud && b.p.ui.playing());
}
#[test]
fn taking_out_the_plug_cancels_the_waiting_song() {
    let mut b = bench();
    b.happens(Happened::Plug(true));
    b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
    b.run(2_000);
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.run(1_000);
    assert!(b.loud && b.p.ui.engine_now().id == crate::cinema::TAG);
    b.happens(Happened::Plug(false));
    assert!(!b.loud);
    film(&mut b, Film::Close);
    b.run(1_000);
    assert!(!b.loud && !b.shown().player.playing(), "the song must not come out of the speakers");
}
#[test]
fn the_console_is_closed_or_goes_away() {
    let mut b = bench();
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.run(2_000);
    b.happens(Happened::Lid(true));
    b.run(1_000);
    b.happens(Happened::Lid(false));
    let ms = screen(&b).ms;
    assert!(screen(&b).state == Reeling::Still && !b.loud && (1_500..2_100).contains(&ms), "{ms}");
    film(&mut b, Film::Run(true));
    b.run(1_000);
    b.happens(Happened::Away);
    b.run(1_000);
    b.happens(Happened::Back);
    b.until("its picture", |b| screen(b).seen);
    assert_eq!(screen(&b).state, Reeling::Still);
    film(&mut b, Film::Run(true));
    b.run(1_000);
    let ms = screen(&b).ms;
    assert!(b.loud && (3_000..4_200).contains(&ms), "{ms}");
    b.leave();
}
/// Anything at any time: it neither falls over nor stays silent for ever.
#[test]
fn ten_thousand_fingers() {
    let mut b = bench();
    let mut rng = ft_base::Rng::new(7);
    for _ in 0..10_000 / if cfg!(debug_assertions) { 10 } else { 1 } {
        let ms = rng.below(33_000);
        match rng.below(16) {
            0 | 1 => {
                let path =
                    format!("/Films/{}.avi", ["One", "One", "Broken", "Large", "Missing"][rng.below(5) as usize]);
                film(
                    &mut b,
                    Film::Open { path, from_ms: ms, sound: rng.below(3) as u8, words: 1, force: rng.below(2) == 0 },
                )
            }
            2..=4 => film(&mut b, Film::Run(rng.below(4) > 0)),
            5 | 6 => film(&mut b, Film::Seek(ms)),
            7 => film(&mut b, Film::Look(ms)),
            8 => film(&mut b, Film::Sound(rng.below(3) as u8)),
            9 => film(&mut b, Film::Words(rng.below(3) as u8)),
            10 => film(&mut b, Film::Close),
            11 => b.wish(
                [Intent::Toggle, Intent::Next, Intent::Prev, Intent::SeekBy(-5_000)][rng.below(4) as usize].clone(),
            ),
            12 => b.wish(Intent::Play(ft_view::Shelf::Songs, rng.below(3))),
            13 => {
                b.happens(Happened::Lid(true));
                b.happens(Happened::Lid(false))
            }
            14 => {
                b.happens(Happened::Away);
                b.happens(Happened::Back)
            }
            _ => b.run(rng.below(2_000) as u64),
        }
    }
    film(&mut b, Film::Close);
    open(&mut b, "One", 1_000);
    film(&mut b, Film::Run(true));
    b.run(1_500);
    assert!(b.loud && screen(&b).state == Reeling::Runs);
    film(&mut b, Film::Close);
    b.wish(Intent::Play(ft_view::Shelf::Songs, 0));
    b.run(1_000);
    assert!(b.loud);
}
#[test]
fn told_to_run_before_it_is_open() {
    let mut b = bench();
    let path = String::from("/Films/One.avi");
    b.fake.film_busy.store(20, Relaxed);
    film(&mut b, Film::Open { path, from_ms: 2_000, sound: 0, words: 0, force: false });
    b.run(50);
    assert_eq!(screen(&b).state, Reeling::Opening);
    film(&mut b, Film::Run(true));
    b.run(3_000);
    let s = screen(&b);
    assert!(b.loud && s.state == Reeling::Runs && s.ms > 3_000, "{s:?}");
    // the same when the console comes back from somewhere else: nothing is heard before something is seen
    b.happens(Happened::Away);
    b.run(500);
    let at = screen(&b).ms;
    b.fake.film_busy.store(20, Relaxed);
    b.happens(Happened::Back);
    film(&mut b, Film::Run(true));
    b.run(200);
    let left = b.fake.film_busy.load(Relaxed);
    assert!(!b.loud && !screen(&b).seen && left > 0, "{} {left}", b.loud);
    b.run(2_000);
    let s = screen(&b);
    assert!(b.loud && s.seen && s.state == Reeling::Runs && s.ms > at + 1_000, "{s:?}");
}
#[test]
fn it_waits_for_the_bell() {
    use ft_view::model::{Clock, Wake};
    let mut b = bench();
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.wish(Intent::Wake(Clock::Timer, Some(Wake { at: 2_000, song: false, days: 0 })));
    b.run(6_000);
    let s = screen(&b);
    assert!(b.shown().ringing().is_some() && s.state == Reeling::Still && s.ms < 3_500, "{s:?}");
    b.press(Keys::A);
    b.run(1_500);
    let t = screen(&b);
    assert!(b.shown().ringing().is_none() && b.loud, "{t:?}");
    assert!(t.state == Reeling::Runs && t.ms > s.ms + 1_000 && t.ms < s.ms + 2_000, "{t:?}");
}
#[test]
fn closing_the_lid_while_the_bell_rings_keeps_the_film_paused() {
    use ft_view::model::{Clock, Wake};
    let mut b = bench();
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.wish(Intent::Wake(Clock::Timer, Some(Wake { at: 2_000, song: false, days: 0 })));
    b.run(4_000);
    assert!(b.shown().ringing().is_some() && screen(&b).state == Reeling::Still);
    b.happens(Happened::Lid(true));
    b.run(1_000);
    b.happens(Happened::Lid(false));
    b.run(500);
    assert!(b.shown().ringing().is_none());
    assert_eq!(screen(&b).state, Reeling::Still);
    assert!(!b.loud);
}
#[test]
fn a_song_takes_its_place() {
    let mut b = bench();
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.run(2_000);
    b.wish(Intent::Play(ft_view::Shelf::Songs, 1));
    b.run(2_000);
    let s = screen(&b);
    assert!(b.loud && s.state == Reeling::Still && s.ms < 2_100, "{s:?}");
    film(&mut b, Film::Run(true));
    b.run(1_000);
    let s = screen(&b);
    assert!(b.loud && s.state == Reeling::Runs && (2_500..3_200).contains(&s.ms), "{s:?}");
    assert!(apart(&b).abs() < 100);
}
#[test]
fn it_is_time_to_sleep() {
    let mut b = bench();
    open(&mut b, "One", 0);
    b.wish(Intent::Sleep(Some(1)));
    film(&mut b, Film::Run(true));
    b.run(25_000);
    film(&mut b, Film::Seek(0));
    b.run(25_000);
    film(&mut b, Film::Seek(0));
    b.run(15_000);
    let s = screen(&b);
    assert!(!b.loud && s.state == Reeling::Still, "{s:?}");
    assert!(b.w.may_sleep);
}
#[test]
fn quick_steps_are_all_counted() {
    let mut b = bench();
    open(&mut b, "One", 0);
    film(&mut b, Film::Run(true));
    b.run(1_000);
    for wait in [16, 32, 50, 90, 150, 400] {
        film(&mut b, Film::Seek(2_000));
        b.run(1_000);
        let from = screen(&b).ms;
        b.wish(Intent::Next);
        b.run(wait);
        b.wish(Intent::Next);
        b.run(wait);
        b.wish(Intent::Prev);
        b.run(wait);
        let to = screen(&b).ms;
        assert!((from + 10_000..from + 10_001 + 3 * wait as u32).contains(&to), "{wait}: {from} {to}");
    }
}

/// The films of the console itself: the picture that stands gets the other eye's as soon as the slider goes up.
#[test]
fn a_picture_for_each_eye() {
    let m = music(1, 3, 60_000);
    m.put("/Films/Own.avi", two(30, None));
    let mut b = Bench::ready(m);
    b.depth = 0.0;
    open(&mut b, "Own", 4_000);
    b.until("the first picture", |b| screen(b).seen);
    b.run(500);
    let s = screen(&b);
    assert_eq!((s.size, s.shape, s.pair, s.other), ((480, 240), (5, 6), Pair::Side, Some(false)));
    b.depth = 1.0;
    b.run(500);
    let s = screen(&b);
    assert_eq!((s.other, s.ms, s.state, b.loud), (Some(true), 4_000, Reeling::Still, false));
    film(&mut b, Film::Run(true));
    b.run(2_000);
    assert_eq!(screen(&b).other, Some(true));
    b.depth = 0.0;
    b.run(1_000);
    assert_eq!((screen(&b).other, screen(&b).state), (Some(false), Reeling::Runs));
}

/// A sleep deadline still applies when a film is waiting for a hand, HOME, or a bell.
#[test]
fn sleep_cancels_both_the_film_and_the_waiting_song() {
    use ft_view::model::{Clock, Wake};
    for stop in ["pause", "seek", "lid", "home", "bell"] {
        let mut b = bench();
        b.wish(Intent::Play(ft_view::Shelf::Songs, 1));
        b.run(1_000);
        b.wish(Intent::Sleep(Some(1)));
        b.fake.now.fetch_add(56_000_000, Relaxed);
        open(&mut b, "One", 0);
        film(&mut b, Film::Run(true));
        b.run(500);
        assert!(b.loud && screen(&b).state == Reeling::Runs);
        match stop {
            "pause" => film(&mut b, Film::Run(false)),
            "seek" => film(&mut b, Film::Look(10_000)),
            "lid" => b.happens(Happened::Lid(true)),
            "home" => b.happens(Happened::Away),
            _ => b.wish(Intent::Wake(Clock::Timer, Some(Wake { at: 100, song: false, days: 0 }))),
        }
        b.run(5_000);
        match stop {
            "lid" => b.happens(Happened::Lid(false)),
            "home" => b.happens(Happened::Back),
            "bell" => b.press(Keys::A),
            _ => {}
        }
        b.run(500);
        assert_eq!(screen(&b).state, Reeling::Still, "{stop}");
        film(&mut b, Film::Close);
        b.run(500);
        assert!(!b.loud && !b.p.ui.playing(), "{stop}");
    }
}
