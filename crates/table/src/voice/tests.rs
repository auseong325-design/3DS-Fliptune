// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::{Hands, TODAY};
use ft_base::Mem;
use ft_drawer::voice::Wav;

fn hands() -> Hands<Deck> {
    let mut h = Hands::new(Deck::default());
    h.demo.breath = Some(8000);
    h.demo.status.date = TODAY;
    h
}
#[test]
fn pause_drain_and_resume() {
    let (card, mut h) = (Mem::new(), hands());
    h.wait(&card, 800);
    h.demo.state = Playing::Yes;
    h.press(&card, Keys::A);
    assert!(h.page.rec());
    assert_eq!(h.demo.state, Playing::Paused);
    let at = h.demo.ms;
    h.may = (true, false);
    h.wait(&card, 5000);
    assert_eq!(at, h.demo.ms);
    assert!(h.page.live.peak > 0);
    h.may = (true, true);
    h.press(&card, Keys::A);
    assert_eq!(h.demo.state, Playing::Yes);
    h.wait(&card, 3000);
    assert_eq!(h.page.error, None);
    let n = h.page.note().unwrap();
    let bytes = ft_base::Files::read(&card, &n.path(), 300000).unwrap();
    let wav = Wav::read(&bytes).unwrap();
    assert!(wav.frames > EAR_RATE as usize * 5);
    assert_eq!(wav.frames, h.page.cut.last);
    h.press(&card, Keys::X);
    h.wait(&card, 400);
    assert!(h.wishes.iter().any(|i| matches!(i, Intent::Say(Some(_)))));
}
#[test]
fn short_take_and_rest() {
    let (card, mut h) = (Mem::new(), hands());
    h.demo.state = Playing::Paused;
    h.press(&card, Keys::A);
    h.press(&card, Keys::B);
    h.wait(&card, 2600);
    assert_eq!(h.page.error, Some(Error::Short));
    assert_eq!(h.page.notes.len(), 0);
    let start = h.pictures;
    h.wait(&card, 10240);
    assert_eq!(h.pictures, start);
}
use ft_base::{Files, Mortal, Rng};
use ft_view::words::{ENGLISH, KOREAN};
use work::{Bench, Go};

fn record_to(card: &dyn Files, format: Format, n: usize) -> Res<Note> {
    let mut out = vec![];
    let mut w = Writing::start(&mut out, TODAY, format, Song::default(), None);
    let Intent::Work(job) = out.pop().unwrap() else { unreachable!() };
    let samples = (0..n).map(|i| (i % 20000) as i16 - 10000).collect::<Vec<_>>();
    w.push(&samples)?;
    assert!(w.finish());
    let bench = Bench::new(card, (true, true), TODAY, 10000, false);
    for _ in 0..100 {
        if job.step(&bench) == Go::Over {
            return w.take().unwrap();
        }
    }
    panic!("unfinished")
}
#[test]
fn two_takes_in_the_same_minute_cannot_truncate_each_other() {
    let card = Mem::new();
    let mut out = vec![];
    let mut start = |value| {
        let mut w = Writing::start(&mut out, TODAY, Format::Pcm, Song::default(), None);
        w.push(&vec![value; 20000]).unwrap();
        assert!(w.finish());
        w
    };
    let mut a = start(1);
    let mut b = start(2);
    let bench = Bench::new(&card, (true, true), TODAY, 10000, false);
    for _ in 0..100 {
        out.retain(|i| matches!(i,Intent::Work(job) if job.step(&bench) != Go::Over));
        if out.is_empty() {
            break;
        }
    }
    let (a, b) = (a.take().unwrap().unwrap(), b.take().unwrap().unwrap());
    assert_ne!(a.path(), b.path());
    for (note, value) in [(a, 1), (b, 2)] {
        let data = card.read(&note.path(), 50000).unwrap();
        assert_eq!(data.len(), 40512);
        assert!(data[512..].chunks_exact(2).all(|p| p == [value, 0]));
    }
}
#[test]
fn cuts_across_writes_leave_a_readable_prefix() {
    let n = 33001;
    for (format, bytes) in [(Format::Pcm, 66002), (Format::Ima, 16896)] {
        let full = Mem::new();
        let note = record_to(&full, format, n).unwrap();
        let path = note.path();
        let expected = full.read(&path, 100000).unwrap();
        assert_eq!(expected.len(), 512 + bytes);
        assert_eq!(Wav::read(&expected).unwrap().frames, n);
        // Before, during and after each sector-sized header, audio burst, close and metadata transaction.
        for cut in (0..bytes + 2400).step_by(509).chain([
            0,
            3,
            5,
            517,
            518,
            8709,
            16901,
            bytes + 517,
            bytes + 568,
            bytes + 1027,
            bytes + 1028,
            bytes + 1029,
        ]) {
            let card = Mortal::new(Mem::new(), cut);
            let _ = record_to(&card, format, n);
            let card = &card.card;
            let Ok(length) = card.size(&path) else { continue };
            if length <= 768 {
                continue;
            }
            write::repair(card, &note).unwrap();
            let b = card.read(&path, 100000).unwrap();
            let w = Wav::read(&b).unwrap();
            assert_eq!(w.format, format);
            assert_eq!(&b[512..], &expected[512..b.len()]);
            assert!(w.frames > 0);
            assert!(
                w.frames.abs_diff(
                    (b.len() - 512) * if format == Format::Ima { 505 } else { 1 }
                        / if format == Format::Ima { 256 } else { 2 }
                ) <= 505
            );
        }
    }
}
#[test]
fn effects_agree_across_any_chunk_boundary() {
    let card = Mem::new();
    for format in [Format::Pcm, Format::Ima] {
        let n = record_to(&card, format, 24481).unwrap();
        let mut r = tape::Reader::open(&card, &n).unwrap();
        for fx in EFFECTS {
            let cut = Cut { first: 177, last: 23322, fx };
            let mut render = |step| {
                let mut reel = tape::Reel::new(cut, 32767);
                let mut v = vec![];
                while reel.done < cut.frames() {
                    reel.pull(&mut r, &mut v, step).unwrap()
                }
                v
            };
            let v = render(505);
            assert_eq!(v, render(2020));
            if fx == Effect::Back && format == Format::Pcm {
                assert_eq!(v[0], -6679)
            }
        }
    }
}
#[test]
fn hands_leave_in_mid_take() {
    let (card, mut h) = (Mem::new(), hands());
    h.tap(&card, (40., 167.));
    h.wait(&card, 950);
    let mut out = vec![];
    h.page.hand_in(&mut out);
    h.page.leave(&mut out);
    assert_eq!(out.iter().filter(|i| **i == Intent::Ear(false)).count(), 1);
    h.wait(&card, 1400);
    assert_eq!(h.page.notes.len(), 1);
    assert!(!h.page.unsaved());
    let cut = h.page.cut;
    for j in 0..42 {
        h.frame(&card, Some((22. + (j % 4) as f32, 17.)), Keys(0));
    }
    h.wait(&card, 120);
    assert_eq!(h.page.cut, cut);
    let mut rng = Rng::new(29);
    for _ in 0..10000 {
        let p = (rng.range(0., 320.), rng.range(0., 206.));
        h.frame(&card, Some(p), Keys(0));
        h.frame(&card, None, Keys(0));
        h.frame(&card, None, Keys(0));
        assert!(!h.page.back);
        assert!(h.page.cut.first <= h.page.cut.last);
        assert!(h.page.cut.last <= h.page.fresh().last);
    }
}
#[test]
fn exchange() {
    let Some(dir) = std::env::var_os("FT_VOICE_EXCHANGE") else { return };
    let dir = std::path::Path::new(&dir);
    for (format, file) in [(Format::Ima, "ima.wav"), (Format::Pcm, "pcm.wav")] {
        let card = Mem::new();
        let dsi = Note::new(Place::Dsi, "2026-12/1225-2114.wav").unwrap();
        let bytes = std::fs::read(dir.join(format!("dsi-{file}"))).unwrap();
        card.put(&dsi.path(), bytes.clone());
        let mut reader = tape::Reader::open(&card, &dsi).unwrap();
        assert_eq!(reader.layout.frames, 505 * 40);
        let mut buf = [0; 7];
        reader.get(505 * 39, &mut buf).unwrap();
        assert_eq!(buf[0], 39);
        let n = record_to(&card, format, 33001).unwrap();
        assert_eq!(card.read(&dsi.path(), 70000).unwrap(), bytes);
        std::fs::write(dir.join(format!("ctr-{file}")), card.read(&n.path(), 100000).unwrap()).unwrap();
    }
}
#[test]
fn a_full_card_does_not_stop_the_song() {
    let (card, mut h) = (Mem::new(), hands());
    h.wait(&card, 512);
    h.page.free = Some(0);
    h.demo.state = Playing::Yes;
    h.press(&card, Keys::A);
    assert_eq!(h.page.error, Some(Error::Full));
    assert_eq!(h.demo.state, Playing::Yes);
    assert!(!h.page.rec());
}
#[test]
fn packed_shelf_and_undo() {
    let (card, mut h) = (Mem::new(), hands());
    let n = record_to(&card, Format::Ima, 60000).unwrap();
    let wav = card.read(&n.path(), 100000).unwrap();
    for i in 1..2000 {
        card.put(&format!("/3ds/Fliptune/Drawer/2026-11/t{i}.wav"), vec![0]);
    }
    h.wait(&card, 1600);
    assert_eq!(h.page.notes.len(), 2000);
    assert_eq!(h.page.cut.last, 60000);
    std::println!(
        "Deck {} B, 2000 notes {} B excluding strings",
        core::mem::size_of::<Deck>(),
        core::mem::size_of_val(h.page.notes.as_slice())
    );
    let old = h.page.cut;
    for _ in 0..11 {
        h.tap(&card, (35., 63.));
        h.tap(&card, (101., 63.));
    }
    assert_eq!(h.page.undo.len(), 22);
    let mut out = vec![];
    let m = Moment { model: &h.demo, dt: 0.016, time: 0., tilt: (0., 0.), depth: 0. };
    while !h.page.undo.is_empty() {
        h.page.picked(&m, Menu::More, 2, &mut out);
    }
    assert_eq!(h.page.cut, old);
    h.page.stop_play(&mut out);
    for _ in 0..60 {
        h.press(&card, Keys::UP);
        assert!(h.page.shelf);
        h.press(&card, Keys::A);
        assert!(!h.page.shelf);
    }
    h.press(&card, Keys::UP);
    for x in (48..=226).rev().step_by(6) {
        h.frame(&card, Some((x as f32, 80.)), Keys(0));
    }
    h.wait(&card, 120);
    assert_eq!(h.page.index, 6);
    assert_eq!(card.read(&n.path(), 100000).unwrap(), wav);
}
#[test]
fn a_torn_counter_is_ignored_on_the_first_open() {
    for format in [Format::Pcm, Format::Ima] {
        let card = Mem::new();
        let note = record_to(&card, format, 505 * 40).unwrap();
        let mut bytes = card.read(&note.path(), 100000).unwrap();
        bytes[472..478].copy_from_slice(write::SIGN);
        for i in 0..4 {
            let mut b = bytes.clone();
            b[508 + i..512].fill(0);
            if format == Format::Ima {
                b[48 + i..52].fill(0);
            }
            card.put(&note.path(), b);
            assert_eq!(tape::Reader::open(&card, &note).unwrap().layout.frames, 505 * 40);
            write::repair(&card, &note).unwrap();
            assert_eq!(Wav::read(&card.read(&note.path(), 100000).unwrap()).unwrap().frames, 505 * 40);
        }
    }
}
#[test]
fn bin_round_trip_is_a_rename_even_if_the_card_is_almost_full() {
    for cut in (0..1024).step_by(7) {
        let plain = Mem::new();
        let mut note = Note::new(Place::Ctr, "2026-12/1225-2114.wav").unwrap();
        note.from = "voice:첫눈 | 서랍".into();
        note.pin = Pin::Song;
        note.at = Some(45321);
        plain.put(&note.path(), vec![7; 16384]);
        store::index_voice(&plain, &note).unwrap();
        let card = Mortal::new(plain, cut);
        let _ = store::trash(&card, &note, TODAY);
        let home = store::list(&card.card, "2026-12").unwrap();
        let bin = store::list(&card.card, "Trash").unwrap();
        assert_eq!(home.len() + bin.len(), 1);
        let back = if bin.is_empty() { home[0].clone() } else { store::restore(&card.card, &bin[0]).unwrap() };
        assert_eq!(note.from, back.from);
        assert_eq!(note.at, back.at);
        assert_eq!(card.card.read(&back.path(), 16384).unwrap(), vec![7; 16384]);
        if cut > 960 {
            assert_eq!(bin.len(), 1);
        }
    }
}
#[test]
fn a_minute_of_input_never_grows_the_pending_audio() {
    let mut out = vec![];
    let mut writing = Writing::start(&mut out, TODAY, Format::Ima, Song::default(), None);
    let Intent::Work(job) = out.pop().unwrap() else { unreachable!() };
    let card = Mem::new();
    let bench = Bench::new(&card, (true, true), TODAY, 10000, false);
    for j in 0..500 {
        writing.push(&[0; 2020]).unwrap();
        for _ in 0..14 {
            if job.step(&bench) != Go::On {
                break;
            }
        }
        if j >= 8 {
            let names = card.paths();
            let path = names.iter().find(|p| p.ends_with(".wav")).unwrap();
            let stored = (card.size(path).unwrap() as usize - 512) / 256 * 505;
            assert!((j + 1) * 2020 - stored < EAR_RATE as usize * 3);
        }
    }
    assert!(writing.finish());
    for _ in 0..30 {
        if job.step(&bench) == Go::Over {
            break;
        }
    }
    let n = writing.take().unwrap().unwrap();
    assert_eq!(tape::Reader::open(&card, &n).unwrap().layout.frames, 500 * 2020);
}
/// No backing allocation for the 118 MB file. Each fictitious sample is its absolute index.
#[test]
fn skim_and_reverse_the_last_second_of_an_hour() {
    use ft_base::{Entry, Source};
    const HOUR: usize = 3600 * EAR_RATE as usize;
    struct Hour;
    impl Source for Hour {
        fn len(&self) -> u64 {
            (512 + 2 * HOUR) as u64
        }
        fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
            assert!(buf.len() <= 8192);
            let n = buf.len().min(self.len().saturating_sub(at) as usize);
            let first = if at == 0 {
                buf[..512].copy_from_slice(&ft_drawer::voice::header(EAR_RATE, Format::Pcm, HOUR)?);
                512
            } else {
                0
            };
            for (i, x) in buf[first..n].as_chunks_mut::<2>().0.iter_mut().enumerate() {
                x.copy_from_slice(&(((at as usize + first - 512) / 2 + i) as i16).to_le_bytes());
            }
            Ok(n)
        }
    }
    impl Files for Hour {
        fn open(&self, _: &str) -> Res<Box<dyn Source>> {
            Ok(Box::new(Hour))
        }
        fn size(&self, _: &str) -> Res<u64> {
            Ok(self.len())
        }
        fn list(&self, _: &str, _: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
            Ok(())
        }
        fn write(&self, _: &str, _: &[u8]) -> Res<()> {
            Err(Error::Full)
        }
        fn write_at(&self, _: &str, _: u64, _: &[u8]) -> Res<()> {
            Err(Error::Full)
        }
        fn remove(&self, _: &str) -> Res<()> {
            Err(Error::Missing)
        }
        fn rename(&self, _: &str, _: &str) -> Res<()> {
            Err(Error::Missing)
        }
        fn make_dir(&self, _: &str) -> Res<()> {
            Err(Error::Full)
        }
    }
    let note = Note::new(Place::Ctr, "2026-12/1225-2114.wav").unwrap();
    let mut out = vec![];
    let asked = tape::inspect(note.clone(), &mut out);
    let Intent::Work(job) = out.pop().unwrap() else { unreachable!() };
    let b = Bench::new(&Hour, (true, true), TODAY, 10000, false);
    for _ in 0..323 {
        if job.step(&b) == Go::Over {
            break;
        }
    }
    let file = asked.take().unwrap().unwrap();
    assert_eq!(file.strip.frames, HOUR);
    assert_eq!(file.strip.levels.len(), 320);
    let mut src = tape::Reader::open(&Hour, &note).unwrap();
    let mut reel = tape::Reel::new(Cut { first: HOUR - EAR_RATE as usize, last: HOUR, fx: Effect::Back }, 32767);
    let mut block = Vec::new();
    while reel.done < EAR_RATE as usize {
        let index = HOUR - 1 - reel.done;
        block.clear();
        reel.pull(&mut src, &mut block, 2020).unwrap();
        assert_eq!(block[0], index as i16);
    }
    assert_eq!(record_to(&Hour, Format::Ima, 15500).unwrap_err(), Error::Full);
}
#[test]
fn a_second_take_and_a_label_with_buttons_only() {
    let (card, mut h) = (Mem::new(), hands());
    let a = record_to(&card, Format::Ima, 15500).unwrap();
    let b = record_to(&card, Format::Ima, 15500).unwrap();
    assert_ne!(name(&a), name(&b));
    h.wait(&card, 900);
    h.press(&card, Keys::Y);
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::DOWN); // no undo yet
    h.press(&card, Keys::A);
    h.press(&card, Keys::A);
    assert!(h.page.typing.is_some());
    h.press(&card, Keys::A);
    h.press(&card, Keys::RIGHT);
    h.press(&card, Keys::A);
    let label = String::from(h.page.typing.as_ref().unwrap().editor.text());
    assert!(!label.is_empty());
    h.press(&card, Keys::X);
    h.wait(&card, 800);
    assert_eq!(name(h.page.note().unwrap()), label);
}

#[test]
fn the_last_whole_block_is_sealed_before_space_runs_out() {
    let reserved = 16384 + 512;
    assert_eq!(write::capacity(u64::MAX, false), write::LIMIT);
    assert_eq!(write::capacity(u64::MAX, true), write::LIMIT);
    for (pcm, need, expected) in [(false, 17 * 256, 17 * 505), (true, 16364, 8182)] {
        let (card, mut h) = (Mem::new(), hands());
        h.wait(&card, 512);
        h.page.pcm = pcm;
        h.page.free = Some(reserved + need - 1);
        h.press(&card, Keys::A);
        assert_eq!(h.page.error, Some(Error::Full));
        assert!(!h.page.rec());
        h.page.free = Some(reserved + need);
        h.press(&card, Keys::A);
        assert!(h.page.rec());
        h.wait(&card, 2100);
        assert!(!h.page.rec());
        assert!(!h.page.developing);
        assert_eq!(h.page.cut.last, expected);
        assert_eq!(card.size(&h.page.note().unwrap().path()), Ok(512 + need));
    }
}

#[test]
fn a_changed_song_is_not_toggled_while_recording_or_after_home() {
    for home in [false, true] {
        let (card, mut h) = (Mem::new(), hands());
        h.demo.state = Playing::Yes;
        h.press(&card, Keys::A);
        h.wait(&card, 950);
        h.demo.at = (h.demo.at + 1) % h.demo.queue.len();
        if home {
            h.page.hand_in(&mut vec![]);
        } else {
            h.demo.state = Playing::Yes;
        }
        h.wait(&card, 1200);
        assert_eq!(h.demo.state, if home { Playing::Paused } else { Playing::Yes });
        assert!(!h.page.rec());
    }
}

#[test]
fn picking_the_loaded_tape_keeps_the_cut_and_undo() {
    let (card, mut h) = (Mem::new(), hands());
    record_to(&card, Format::Ima, 41000).unwrap();
    h.wait(&card, 800);
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::RIGHT);
    h.press(&card, Keys::A);
    let cut = h.page.cut;
    assert!(cut.first > 0);
    h.press(&card, Keys::UP);
    h.tap(&card, draw::slot(0, 1).middle());
    assert!(!h.page.shelf);
    assert_eq!(h.page.cut, cut);
    assert_eq!(h.page.undo.len(), 1);
}

#[test]
fn shaky_release_and_copy_progress() {
    let (card, mut h) = (Mem::new(), hands());
    record_to(&card, Format::Ima, 121200).unwrap();
    h.wait(&card, 1100);
    for _ in 0..11 {
        h.frame(&card, Some((217., 155.)), Keys(0));
        h.frame(&card, Some((219., 155.)), Keys(0));
        h.wait(&card, 64);
    }
    assert_eq!(h.page.at, h.page.cut.last);
    let mut out = vec![];
    let m = Moment { model: &h.demo, dt: 0.016, time: 0., tilt: (0., 0.), depth: 0. };
    h.page.picked(&m, Menu::More, 1, &mut out);
    let Intent::Work(job) = out.pop().unwrap() else { unreachable!() };
    let b = Bench::new(&card, (true, true), TODAY, 10000, false);
    for _ in 0..7 {
        assert_ne!(job.step(&b), Go::Over);
    }
    let w = h.page.writing.as_mut().unwrap();
    assert!(w.advanced());
    assert!((1..100).contains(&w.percent));
    assert!(!w.advanced());
    w.cancel_copy();
    assert_eq!(job.step(&b), Go::Over);
    assert_eq!(w.take().unwrap().unwrap_err(), Error::Stopped);
}

#[test]
fn the_empty_deck_and_left_hand_reach_both_recording_qualities() {
    for left in [true, false] {
        let (card, mut h) = (Mem::new(), hands());
        h.demo.settings[ft_view::Setting::LeftHand as usize] = left as i32;
        h.wait(&card, 300);
        h.press(&card, Keys::Y);
        h.press(&card, Keys::A);
        h.press(&card, Keys::DOWN);
        h.press(&card, Keys::A);
        assert!(h.page.pcm);
        let x = if left { 48. } else { 271. };
        h.tap(&card, (x, 143.));
        assert!(matches!(h.page.sheet, Some((Menu::Quality, _))));
        h.press(&card, Keys::UP);
        h.press(&card, Keys::A);
        assert!(!h.page.pcm);
        h.tap(&card, (x, 64.));
        assert!(h.page.shelf);
        h.press(&card, Keys::B);
        assert!(!h.page.shelf);
        assert_eq!(remaining(32728 * 65 + 512 + 16384, true, 0, &ENGLISH), "1 min left");
        assert_eq!(remaining(32728 * 65 + 512 + 16384, true, EAR_RATE as usize * 10, &KOREAN), "55초 남음");
    }
}

#[test]
fn the_quality_choice_stays_put_when_a_slow_directory_arrives() {
    let (card, mut h) = (Mem::new(), hands());
    record_to(&card, Format::Ima, 15500).unwrap();
    h.may = (false, false);
    h.press(&card, Keys::Y);
    assert!(matches!(h.page.sheet, Some((Menu::Blank, _))));
    h.may = (true, true);
    h.wait(&card, 700);
    assert!(h.page.file.is_some());
    h.press(&card, Keys::A);
    assert!(matches!(h.page.sheet, Some((Menu::Quality, _))));
}

#[test]
fn a_wallet_with_one_to_six_tapes_matches_its_touch_areas() {
    let mut deck = Deck { shelf: true, ..Deck::default() };
    for i in 0..12 {
        deck.notes.push(Note::new(Place::Ctr, &format!("2026-12/1225-21{i:02}.wav")).unwrap());
        deck.index = i;
        let n = deck.visible();
        assert_eq!(n, i % 6 + 1);
        for slot in 0..n {
            let r = draw::slot(slot, n);
            assert!(r.y >= 0. && r.y + r.h < 166.);
            assert_eq!(deck.hit(r.middle()), Some(Key::Tape(i / 6 * 6 + slot)));
        }
        assert_eq!(deck.hit((160., 182.)), None);
    }
}

#[test]
fn pulling_the_card_during_an_edit_keeps_the_source() {
    let (card, mut h) = (Mem::new(), hands());
    let note = record_to(&card, Format::Ima, 102000).unwrap();
    let before = card.read(&note.path(), 100000).unwrap();
    h.wait(&card, 1000);
    h.press(&card, Keys::Y);
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::A);
    assert!(h.page.copying);
    let absent = ft_base::Moody { card: &card, fails: |_: &str, _: &str| true };
    h.wait(&absent, 1500);
    assert!(h.page.error.is_some());
    assert!(!h.page.unsaved());
    assert_eq!(before, card.read(&note.path(), 100000).unwrap());
}

#[test]
fn an_interrupted_copy_can_be_retried_with_the_same_cut() {
    for cancel in [true, false] {
        let (card, mut h) = (Mem::new(), hands());
        let n = record_to(&card, Format::Ima, 121200).unwrap();
        h.wait(&card, 2400);
        assert_eq!(h.page.cut.last, 121200);
        h.press(&card, Keys::DOWN);
        h.press(&card, Keys::RIGHT);
        h.press(&card, Keys::A);
        let cut = h.page.cut;
        assert_ne!(cut.first, 0);
        h.may = (true, false);
        for key in [Keys::Y, Keys::DOWN, Keys::A] {
            h.press(&card, key);
        }
        assert!(h.page.copying);
        if cancel {
            h.press(&card, Keys::B);
        }
        h.may = (true, true);
        let full = ft_base::Moody { card: &card, fails: |op: &str, _: &str| op == "write" };
        h.wait(&full, 1800);
        assert!(h.page.error.is_some());
        assert!(!h.page.busy());
        assert_eq!(h.page.note().unwrap().path(), n.path());
        assert_eq!(h.page.cut, cut);
        assert_eq!(h.page.undo.len(), 1);
        for key in [Keys::Y, Keys::DOWN, Keys::A] {
            h.press(&card, key);
        }
        h.wait(&card, 4800);
        assert_eq!(h.page.error, None);
        assert_ne!(h.page.note().unwrap().path(), n.path());
        assert_eq!(h.page.cut.last, cut.frames());
    }
}
