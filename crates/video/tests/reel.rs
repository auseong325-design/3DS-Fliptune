// SPDX-License-Identifier: MIT
//! A made-up film, a made-up decoder and made-up time: pictures come at the right moment, whatever happens.
use ft_base::Step;
use ft_video::{
    can::Plan,
    reel::{Link, Reel, State},
    Sound,
};
use std::sync::{atomic::Ordering::Relaxed, Arc, Mutex};

mod made;
use made::*;
struct Hall {
    link: Arc<Link>,
    reel: Reel<Bytes, Made>,
    seen: Arc<Mutex<Seen>>,
    /// Until when the thread of the reel is busy, and the present time, microseconds
    busy: i64,
    now: i64,
}
impl Hall {
    fn new(film: Vec<u8>, cost: i64) -> Hall {
        Hall::with(film, Seen { cost, ..Seen::default() })
    }
    /// With a video chip it is a New console.
    fn with(film: Vec<u8>, seen: Seen) -> Hall {
        let (link, new) = (Arc::new(Link::default()), seen.chip > 0);
        let seen = Arc::new(Mutex::new(seen));
        let lamp = Made { seen: seen.clone(), ..Made::default() };
        let reel = Reel::open(link.clone(), Bytes(film), "a.avi", lamp, new, 700 * 100, false).unwrap();
        Hall { link, reel, seen, busy: 0, now: 0 }
    }
    /// One picture of the screen, 16.7 ms
    fn frame(&mut self) {
        self.now += 16_715;
        while self.busy < self.now {
            let before = self.seen.lock().unwrap().work;
            let step = self.reel.step();
            self.busy += self.seen.lock().unwrap().work - before + 20;
            if let Step::Wait(ms) = step {
                self.busy += ms as i64 * 1000;
            }
        }
    }
    fn start(&mut self, at: u32) -> i64 {
        assert!(self.link.go(at, false, 0));
        self.link.still.store(true, Relaxed);
        for _ in 0..200 {
            self.frame();
            if self.link.ready() {
                let slot = self.link.take().unwrap();
                self.link.still.store(false, Relaxed);
                return self.seen.lock().unwrap().slots[slot];
            }
        }
        panic!("no picture")
    }
    /// Lets it run. Every picture that was seen: when, and which one
    fn run(&mut self, from: u32, ms: u32) -> Vec<(i64, i64)> {
        let start = self.now;
        let mut all = Vec::new();
        while self.now < start + ms as i64 * 1000 {
            self.frame();
            let at = from as i64 * 1000 + self.now - start;
            if self.link.at((at / 1000) as u32) == Some(0) {
                if let Some(slot) = self.link.take() {
                    all.push((at, self.seen.lock().unwrap().slots[slot]));
                }
            }
        }
        all
    }
}
#[test]
fn a_reset_repetition_or_giant_stamp_cannot_hold_the_queue() {
    // IVF stores a time with each picture. The lamp tells us which raw frame the scheduler presented.
    let mut bytes = b"DKIF\0\0\x20\0VP80\x40\0\x30\0".to_vec();
    let times = [0, 1, 2, 2, 1, 0, u32::MAX, u32::MAX - 1, 8, 9, 10, 11];
    bytes.extend(words(&[25, 1, times.len() as u32, 0]));
    for t in times {
        bytes.extend(words(&[8, t, 0, 0, 0]));
    }
    let mut h = Hall::new(bytes, 1_000);
    for _ in 0..2 {
        assert_eq!(h.start(0), 0);
        let shown = h.run(0, 600);
        assert_eq!(shown.len(), times.len() - 1, "{shown:?}");
        for (i, (at, raw)) in shown.iter().enumerate() {
            assert_eq!(*raw, times[i + 1] as i64 * 40_000);
            assert!(at.abs_diff((i as i64 + 1) * 40_000) < 20_000, "{shown:?}");
        }
        assert_eq!(h.link.told().unwrap().0, State::Over);
    }
}
#[test]
fn every_picture_at_its_time() {
    let mut h = Hall::new(avi(20, 320), 20_000);
    assert_eq!(h.start(0), 0);
    let all = h.run(0, 10_000);
    assert!((248..=250).contains(&all.len()), "{}", all.len());
    assert!(all.iter().all(|(at, pts)| (0..=22_000).contains(&(at - pts + 2_000))), "{all:?}");
    assert_eq!(h.link.told().unwrap().0, State::Runs);
}
#[test]
fn any_place_and_back_again() {
    let mut h = Hall::new(avi(20, 320), 5_000);
    for ms in [0, 7_000, 7_480, 960, 19_960, 40] {
        assert_eq!(h.start(ms), ms as i64 * 1000);
        let all = h.run(ms, 400);
        assert!(ms > 19_000 || all.len() > 7, "{ms}: {all:?}");
    }
    // somebody looks for a place: whole pictures, soon
    assert!(h.link.go(7_800, true, 0));
    let sent = h.seen.lock().unwrap().sent;
    (0..3).for_each(|_| h.frame());
    h.link.still.store(true, Relaxed);
    assert!(h.link.due());
    let slot = h.link.take().unwrap();
    assert_eq!(h.seen.lock().unwrap().slots[slot], 7_000_000);
    (0..60).for_each(|_| h.frame());
    assert!(h.seen.lock().unwrap().sent - sent < 6, "one is enough");
}
#[test]
fn a_decoder_that_is_too_slow() {
    // 25 pictures need 1.5 s: some are left out, but the film stays with its sound and never stands still for long
    let mut h = Hall::new(avi(20, 320), 60_000);
    h.start(0);
    let all = h.run(0, 18_000);
    assert!(all.len() > 60 && h.link.lost.load(Relaxed) > 50);
    let gap = all.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap();
    let late = all.iter().map(|(at, pts)| at - pts).max().unwrap();
    assert!(gap < 1_100_000 && late < 1_800_000, "{gap} {late}");
}
#[test]
fn right_to_the_end_there_is_a_last_picture() {
    let mut h = Hall::new(avi(1, 320), 5_000);
    for ms in [999, 0, 980, 981, 1_000] {
        assert_eq!(h.start(ms), if ms == 0 { 0 } else { 960_000 });
    }
}
#[test]
fn a_jump_into_a_longer_soundtrack_keeps_the_last_picture() {
    let mut film = avi(3, 320);
    // Keep all the sound but take the last second out of the picture stream and its index.
    let pictures: Vec<_> = film.windows(4).enumerate().filter(|(_, b)| *b == b"00dc").map(|(i, _)| i).collect();
    for part in pictures.as_chunks::<{ (3 * FPS) as usize }>().0 {
        for &at in &part[(2 * FPS) as usize..] {
            film[at..at + 4].copy_from_slice(b"JUNK");
        }
    }
    let mut h = Hall::new(film, 5_000);
    for ms in [2_999, 0, 2_500, 500, 2_999] {
        let picture = h.start(ms);
        assert!(picture.abs_diff((ms.min(1960) as i64) * 1_000) <= 20_000);
    }
}
#[test]
fn the_end_and_once_more() {
    let mut h = Hall::new(avi(2, 320), 5_000);
    for _ in 0..3 {
        h.start(1_500);
        let all = h.run(1_500, 700);
        assert_eq!(all.last().unwrap().1, 1_960_000);
        assert_eq!(h.link.told().unwrap().0, State::Over);
    }
}
#[test]
fn what_cannot_be_shown() {
    let link = || Arc::new(Link::default());
    let open = |l: &Arc<Link>, film: Vec<u8>, lamp, force| {
        Reel::open(l.clone(), Bytes(film), "a.avi", lamp, false, 1 << 16, force).is_some()
    };
    let l = link();
    assert!(!open(&l, avi(2, 2560), Made::default(), false));
    let (state, about) = l.told().unwrap();
    assert_eq!((state, about.unwrap().limit.width), (State::Heavy, 400));
    assert!(!open(&link(), avi(2, 2560), Made::default(), true));
    assert!(l.told().unwrap().1.unwrap().limit.too_large);
    let slow = || sized(2, (1280, 720));
    assert!(!open(&link(), slow(), Made::default(), false));
    assert!(open(&link(), slow(), Made::default(), true));
    let l = link();
    assert!(!open(&l, vec![7; 90], Made::default(), false));
    assert!(matches!(l.told().unwrap().0, State::Failed(_)));
    let l = link();
    let no_room = Made { seen: Arc::new(Mutex::new(Seen { fails: true, ..Seen::default() })), ..Made::default() };
    assert!(!open(&l, avi(2, 320), no_room, false));
    assert_eq!(l.told().unwrap().0, State::Failed(ft_base::Error::NoMemory));
}
#[test]
fn a_false_length_does_not_wrap_the_sound_clock() {
    let mut film = avi(1, 320);
    let p = film.windows(4).position(|b| b == b"vids").unwrap();
    film[p + 20..p + 28].copy_from_slice(&words(&[u32::MAX, 1]));
    film[p + 32..p + 36].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut stream = Sound::open(Box::new(Bytes(film)), "a.avi", 0).unwrap();
    assert_eq!(stream.stream().guess, u64::MAX / 1_000_000);
    assert!(stream.next(&mut [0; 4096]).unwrap().is_some());
}
#[test]
fn its_sound_alone() {
    let mut s = Sound::open(Box::new(Bytes(avi(4, 320))), "a.avi", 0).unwrap();
    assert_eq!((s.stream().rate, s.stream().guess), (RATE, 4 * RATE as u64));
    assert!(Sound::open(Box::new(Bytes(avi(1, 320))), "a.avi", 1).is_err());
    let mut buf = vec![0; 65_536];
    let first = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]) as i64;
    for to in [0, 4_000, 31_999, 12_345, 40_000] {
        let at = s.seek(to).unwrap();
        assert!(at <= to && to < 32_000 || to >= 32_000, "{at} {to}");
        let mut end = 0;
        while let Some(p) = s.next(&mut buf).unwrap() {
            assert!((0..=16).contains(&(first(&buf) - p.at as i64)), "{} {}", first(&buf), p.at);
            assert!(end > 0 || p.at + 1_000 > to, "not from the last whole picture on");
            end = first(&buf) + p.len as i64 / 2;
        }
        assert!(to >= 32_000 || end == 32_000);
    }
}
/// A copy that was broken off: what is there is a film, and it ends where the file ends.
#[test]
fn half_a_file() {
    let whole = avi(20, 320);
    for cut in [whole.len() / 2, whole.len() / 2 + 333, whole.len() / 3 + 7] {
        let mut h = Hall::new(whole[..cut].to_vec(), 5_000);
        h.start(1_000);
        let all = h.run(1_000, 12_000);
        assert_eq!(h.link.told().unwrap().0, State::Over);
        let (last, share) = (all.last().unwrap().1 as f64, cut as f64 / whole.len() as f64);
        assert!((last / 20e6 - share).abs() < 0.02, "{last} {share}");
        let mut s = Sound::open(Box::new(Bytes(whole[..cut].to_vec())), "a.avi", 0).unwrap();
        s.seek(8_000).unwrap();
        let mut buf = vec![0; 65_536];
        let n = std::iter::from_fn(|| s.next(&mut buf).unwrap()).count();
        assert!(n > 100, "{n}");
    }
}

/// The films that this console makes itself: a picture for each eye, both of the same moment, or the left one alone.
#[test]
fn a_stream_for_each_eye() {
    let mut h = Hall::new(two(20, Some(30)), 5_000);
    h.link.deep.store(true, Relaxed);
    let below = |h: &Hall, pts: i64| {
        let s = h.seen.lock().unwrap();
        s.slots.iter().position(|&p| p == pts).map(|i| s.below[i])
    };
    assert_eq!(h.start(1_000), 1_000_000);
    assert!(h.link.both.load(Relaxed) && below(&h, 1_000_000) == Some(1_000_000));
    // one is missing for the right eye: for a moment the film is flat, and nothing else happens
    let (mut flat, mut seen) = (0, 0);
    let start = h.now;
    while h.now < start + 5_000_000 {
        h.frame();
        if h.link.at((1_000 + (h.now - start) / 1000) as u32) == Some(0) {
            if let Some(slot) = h.link.take() {
                let s = h.seen.lock().unwrap();
                let both = h.link.both.load(Relaxed);
                assert!(!both || s.slots[slot] == s.below[slot]);
                (seen, flat) = (seen + 1, flat + !both as u32);
            }
        }
    }
    assert!((98..=101).contains(&seen) && flat == 1, "{seen} {flat}");
    // without depth only one of them is worked out
    h.link.deep.store(false, Relaxed);
    let before = h.seen.lock().unwrap().sent;
    assert_eq!(h.start(9_000), 9_000_000);
    assert!(!h.link.both.load(Relaxed));
    h.run(9_000, 5_000);
    assert!((95..=110).contains(&(h.seen.lock().unwrap().sent - before)));
    // to the end, with depth switched on meanwhile
    h.link.deep.store(true, Relaxed);
    h.run(14_000, 7_000);
    assert_eq!(h.link.told().unwrap().0, State::Over);
    assert!(h.link.both.load(Relaxed));
}
#[test]
fn both_eyes_are_too_much() {
    // two pictures take 80 ms of the 50 that there are
    let mut h = Hall::new(two(20, None), 37_000);
    h.link.deep.store(true, Relaxed);
    h.start(0);
    let all = h.run(0, 18_000);
    let gap = all.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap();
    let late = all.iter().map(|(at, pts)| at - pts).max().unwrap();
    assert!(all.len() > 120 && gap < 400_000 && late < 300_000, "{} {gap} {late}", all.len());
}
/// It goes on with the decoder: at once, at the right place, and with the next whole picture.
#[test]
#[cfg_attr(not(ft_all_codecs), ignore = "requires the software H.264 decoder (FT_CODECS=all)")]
fn the_chip_fails_in_the_middle() {
    for fails_at in [1, 2, 60, 130] {
        let mut h = Hall::with(h264(12, (640, 480)), Seen { chip: fails_at, cost: 10_000, ..Seen::default() });
        assert_eq!(h.start(2_000), 2_000_000);
        let all = h.run(2_000, 9_500);
        assert_eq!(h.seen.lock().unwrap().plans, [Plan::Mvd, Plan::Skip]);
        assert_eq!(h.link.trouble.get().unwrap().take().as_deref(), Some("gone"));
        let gap = all.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap();
        let off = all.iter().map(|(at, pts)| (at - pts).abs()).max().unwrap();
        assert!(all.len() > 200 && gap < 1_050_000 && off < 60_000, "{fails_at}: {} {gap} {off}", all.len());
        // another place with the decoder
        assert_eq!(h.start(1_000), 1_000_000);
    }
}
#[test]
#[cfg_attr(not(ft_all_codecs), ignore = "requires the software H.264 decoder (FT_CODECS=all)")]
fn too_heavy_without_the_chip() {
    let mut h = Hall::with(h264(8, (854, 480)), Seen { chip: 50, ..Seen::default() });
    h.start(0);
    let (_, about) = h.link.told().unwrap();
    assert_eq!(about.unwrap().limit.plan, Plan::Mvd);
    h.run(0, 4_000);
    let (state, about) = h.link.told().unwrap();
    let limit = about.unwrap().limit;
    assert_eq!((state, limit.plan, limit.width), (State::Heavy, Plan::Refuse, 640));
    assert!(h.link.go(1_000, false, 0));
    h.frame();
    assert_eq!(h.link.told().unwrap().0, State::Heavy);
}

#[test]
#[cfg_attr(ft_all_codecs, ignore = "public build only")]
fn the_chip_stops_without_a_software_fallback() {
    for size in [(320, 240), (854, 480)] {
        let mut h = Hall::with(h264(8, size), Seen { chip: 20, ..Seen::default() });
        h.start(0);
        h.run(0, 3_000);
        assert_eq!(h.seen.lock().unwrap().plans, [Plan::Mvd]);
        assert_eq!(h.link.told().unwrap().0, State::Failed(ft_base::Error::Unsupported("video")));
    }
}

#[test]
#[cfg_attr(ft_all_codecs, ignore = "public build only")]
fn unavailable_decoders_are_never_tried_even_when_forced() {
    for (film, new, plans) in [
        (h264(1, (160, 120)), false, vec![]),
        (h264(1, (160, 120)), true, vec![Plan::Mvd]),
        (mpeg4(b"WMV3"), true, vec![]),
        (mpeg4(b"WVC1"), true, vec![]),
    ] {
        for force in [false, true] {
            let link = Arc::new(Link::default());
            let lamp = Made::default();
            let seen = lamp.seen.clone();
            assert!(Reel::open(link.clone(), Bytes(film.clone()), "film.avi", lamp, new, 70000, force).is_none());
            assert_eq!(seen.lock().unwrap().plans, plans);
            assert_eq!(link.told().unwrap().0, State::Failed(ft_base::Error::Unsupported("video")));
        }
    }
}

#[test]
fn wmv3_without_its_sequence_header_is_an_unreadable_film() {
    for force in [false, true] {
        let link = Arc::new(Link::default());
        let lamp = Made::default();
        let seen = lamp.seen.clone();
        let data = Bytes(mpeg4(b"WMV3"));
        assert!(Reel::open(link.clone(), data, "film.avi", lamp, true, 70000, force).is_none());
        assert!(seen.lock().unwrap().plans.is_empty());
        assert_eq!(link.told().unwrap().0, State::Failed(ft_base::Error::Unsupported("video")));
    }
}
