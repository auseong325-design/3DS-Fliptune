//! What the screens show and need: themes, covers, words, sounds.
use super::*;
use ft_draw::Tex;
use ft_text::{tongue, words::Pair};
use ft_view::model::{Cover, Playing};
use ft_view::{art, Setting, Shelf};

fn large_covers(b: &mut Bench) -> usize {
    b.uploads.drain(..).filter(|u| u.tex == Tex::COVER).count()
}
/// All sleeves that the screens want are there, or known not to exist.
pub fn sleeves(b: &Bench, albums: std::ops::Range<u32>) -> bool {
    let of = |a| b.shown().album(a).unwrap().cover;
    albums.into_iter().all(|a| {
        if a % 3 == 0 {
            matches!(of(a), Cover::None { .. })
        } else {
            matches!(of(a), Cover::Here(_))
        }
    })
}

#[test]
fn the_theme_changes_while_covers_load() {
    let mut b = Bench::ready(music(40, 1, 60_000));
    b.wish(Intent::Play(Shelf::Songs, 1));
    b.view().unwrap().covers = (0..40).collect();
    let mut opened = Vec::new();
    for theme in 2..9u16 {
        b.view().unwrap().later = 0;
        b.view().unwrap().groups = vec![0, theme];
        b.wish(Intent::Set(Setting::Theme, theme as i32));
        b.run(40);
        opened.push(b.groups.len());
    }
    let ms = b.until("the last theme", |b| b.shown().ready(8));
    assert!(ms < 1_500, "{ms} ms");
    assert!(b.groups.len() < 6, "flipped past, not loaded: {:?}", b.groups);
    b.until("covers", |b| sleeves(b, 0..40));
    assert!(b.loud);
}
#[test]
fn themes_nobody_wants_go() {
    let mut b = Bench::ready(music(1, 1, 60_000));
    for theme in 0..16 {
        b.view().unwrap().groups = vec![0, theme];
        b.until("theme", |b| b.shown().ready(theme));
        assert!(b.shown().ready(0) && b.shown().groups.iter().map(|g| g.1).sum::<usize>() < 10 << 20);
        b.run(20);
        let have: Vec<u16> = b.shown().groups.iter().map(|g| g.0).collect();
        assert_eq!(b.groups, have, "the renderer has the same ones");
    }
    assert!(!b.shown().ready(3));
}
#[test]
fn a_damaged_group_is_asked_for_once() {
    let mut b = Bench::ready(music(1, 1, 60_000));
    b.fake.rom.put(&format!("/assets/{}.ftg", art::GROUPS[7]), vec![1; 5_000]);
    b.view().unwrap().groups = vec![0, 7];
    b.run(20_000);
    assert!(b.shown().ready(7), "a screen without some of its pictures, and not a dark one for ever");
    assert_eq!(b.trouble().matches("group 7").count(), 1);
    // and so is one that is not there at all
    b.fake.rom.remove(&format!("/assets/{}.ftg", art::GROUPS[8])).unwrap();
    b.view().unwrap().groups = vec![0, 8];
    b.run(20_000);
    assert!(b.shown().ready(8));
    assert_eq!(b.trouble().matches("group 8").count(), 1);
}
#[test]
fn the_large_cover() {
    let mut b = Bench::ready(music(3, 2, 20_000));
    b.run(2_000);
    b.wish(Intent::Play(Shelf::Album(1), 0));
    let ms = b.until("cover", |b| b.shown().now().cover);
    assert!(ms < 450, "{ms} ms: first the music gets three seconds in hand");
    b.run(1_000);
    b.wish(Intent::Next);
    assert!(b.shown().now().cover, "the same picture");
    b.run(1_000);
    assert_eq!(large_covers(&mut b), 1);
    // the first song of the next album: its cover was there before the song
    b.run(5_000);
    b.wish(Intent::Play(Shelf::Album(2), 0));
    b.until("cover", |b| b.shown().now().cover);
    let old = b.uploads.iter().position(|u| u.tex == Tex::COVER_OLD);
    assert!(old < b.uploads.iter().position(|u| u.tex == Tex::COVER), "the old one goes where it can fade out");
    assert_eq!(large_covers(&mut b), 1);
    // an album without a picture
    b.wish(Intent::Play(Shelf::Album(0), 0));
    b.run(1_000);
    assert!(!b.shown().now().cover);
    b.wish(Intent::Play(Shelf::Album(2), 1));
    b.run(500);
    assert!(b.shown().now().cover);
}
#[test]
fn small_covers() {
    let mut b = Bench::ready(music(150, 1, 5_000));
    b.until("all songs", |b| b.shown().status().scan.is_none());
    b.view().unwrap().covers = (30..60).collect();
    let ms = b.until("covers", |b| sleeves(b, 30..60));
    assert!(ms < 2_000, "{ms} ms for 30, made from pictures of 16 x 16");
    let first = b.uploads.iter().find(|u| matches!(u.tex, t if t == Tex::sleeve(0))).is_some();
    assert!(first);
    // looking through all of them
    for a in 0..115 {
        b.view().unwrap().covers = (a..a + 30).collect();
        b.run(150);
    }
    b.until("covers", |b| sleeves(b, 114..144));
    b.until("all of them on the card", |b| b.fake.mem.size("/3ds/Fliptune/covers.fcv").is_ok_and(|n| n > 95 * 32_768));
    assert!(matches!(b.shown().album(10).unwrap().cover, Cover::Coming(Some(_))), "its colours are known");
    // the second start reads them from one file
    b.run(10_000);
    let mut b = Bench::ready(b.leave());
    b.fake.opened.lock().unwrap().clear();
    b.view().unwrap().covers = (60..90).collect();
    let ms = b.until("covers", |b| sleeves(b, 60..90));
    assert!(ms < 800, "{ms} ms for 20 from the file");
    assert!(!b.fake.opened.lock().unwrap().iter().any(|p| p.ends_with(".png")));
}
/// A drawing goes before the picture in the folder at once, for a song or for the whole album, and away again.
#[test]
fn a_drawn_cover() {
    use ft_drawer::store::{self, Kind, Note, Pin, Song};
    let mut b = Bench::ready(music(6, 2, 60_000));
    b.until("all songs", |b| b.shown().status().scan.is_none());
    b.view().unwrap().covers = (0..6).collect();
    b.wish(Intent::Play(Shelf::Album(1), 0));
    b.until("covers", |b| sleeves(b, 0..6) && b.shown().now().cover);
    // red, green, blue of the middle of the last picture that went there
    fn seen(b: &Bench, tex: Tex, wide: usize) -> [u8; 3] {
        let last = b.uploads.iter().rev().find_map(|u| match &u.what {
            ft_draw::Fill::Tiles(t) if u.tex == tex => Some(t.clone()),
            _ => None,
        });
        // the first point of the tile in the middle
        let i = wide / 16 * (wide / 8 + 1) * 64 * 2;
        let c = last.map_or(0, |t| u16::from_le_bytes([t[i], t[i + 1]]));
        [(c >> 11) as u8, (c >> 6 & 31) as u8, (c & 31) as u8]
    }
    fn large(b: &Bench) -> [u8; 3] {
        seen(b, Tex::COVER, 256)
    }
    fn small(b: &Bench, album: u32) -> [u8; 3] {
        match b.shown().album(album).unwrap().cover {
            Cover::Here(tex) => seen(b, tex, 128),
            _ => [0; 3],
        }
    }
    let of_file = large(&b);
    assert_eq!(of_file, small(&b, 1));
    fn write(b: &mut Bench, change: impl Fn(&dyn ft_base::Files) + Send + 'static) {
        let mut out = vec![];
        let fake = b.fake.clone();
        _ = ft_table::work::write(&mut out, move |card, _| {
            // the pages write a note and the list of its month in one step
            fake.changes.store(2, Relaxed);
            change(card);
            Ok(())
        });
        out.into_iter().for_each(|i| b.wish(i));
    }
    let draw = |song: Song, rgb: [u8; 3]| {
        move |card: &dyn ft_base::Files| {
            let day = ft_base::Date { year: 2026, month: 12, day: 26, hour: 1 + rgb[0] % 20, min: 0, sec: 0 };
            let mut n = store::create(card, day, "png").unwrap();
            (n.kind, n.pin, n.date, n.song) = (Kind::Paint, Pin::Cover, day, song.clone());
            store::save(card, &n, None, |s| s.put(&picture(rgb))).unwrap();
        }
    };
    let album = |a: u32| Song { path: format!("/Music/Album {a:03}/"), ..Song::default() };
    // these files say nothing of their album
    let name = |b: &Bench, a: u32| b.shown().album(a).unwrap().name.to_string();
    let titled = |b: &Bench, a: u32| Song { title: name(b, a), ..album(a) };
    let (one, three) = (titled(&b, 1), titled(&b, 3));
    write(&mut b, draw(one, [255, 0, 0]));
    let ms = b.until("the album", |b| small(b, 1) == [31, 0, 0] && large(b) == [31, 0, 0]);
    assert!(ms < 2_500, "{ms} ms, most of it until the card may be written to");
    write(&mut b, draw(three, [0, 0, 255]));
    b.until("one that had none", |b| small(b, 3) == [0, 0, 31]);
    // the song alone
    let path = b.shown().file_of(b.shown().now().id).0;
    write(&mut b, draw(Song { path, ..Song::default() }, [0, 255, 0]));
    b.until("the song", |b| large(b) == [0, 31, 0]);
    assert_eq!(small(&b, 1), [31, 0, 0]);
    // the next start knows them from the beginning
    b.run(3_000);
    let mut b = Bench::ready(b.leave());
    b.view().unwrap().covers = (0..6).collect();
    b.until("after a start", |b| small(b, 1) == [31, 0, 0] && small(b, 3) == [0, 0, 31] && large(b) == [0, 31, 0]);
    write(&mut b, |card| {
        for month in store::months(card).unwrap() {
            let all: Vec<Note> = store::list(card, &month).unwrap();
            for n in all.iter().filter(|n| !n.trash()) {
                store::trash(card, n, n.date).unwrap();
            }
        }
    });
    b.until("all as it was", |b| small(b, 1) == of_file && large(b) == of_file);
    b.until("none", |b| matches!(b.shown().album(3).unwrap().cover, Cover::None { .. }));
}
/// The sticky notes on the present song are there when it begins, and new ones as soon as they are written.
#[test]
fn notes_that_stick_to_the_song() {
    use ft_drawer::{
        sticky::{Look, Slips},
        store::{self, Kind, Pin, Song},
    };
    let mut b = Bench::ready(music(3, 2, 60_000));
    b.until("all songs", |b| b.shown().status().scan.is_none());
    b.wish(Intent::Play(Shelf::Album(1), 0));
    b.until("a song", |b| b.shown().now().state == Playing::Yes);
    b.run(1_000);
    assert!(b.shown().slips().is_none());
    let path = b.shown().file_of(b.shown().now().id).0;
    let write = |b: &mut Bench, song: Song, at: Option<u32>, text: &'static str, minute: i64| {
        let (mut out, fake) = (vec![], b.fake.clone());
        _ = ft_table::work::write(&mut out, move |card, at_work| {
            fake.changes.store(2, Relaxed);
            let day = ft_base::Date::from_seconds(at_work.date.seconds() - 300 + minute * 60);
            let mut n = store::create(card, day, "txt").unwrap();
            (n.kind, n.pin, n.date, n.song, n.at) = (Kind::Sticky, Pin::Song, day, song.clone(), at);
            store::save(card, &n, None, |s| s.put(text.as_bytes())).map(drop)
        });
        out.into_iter().for_each(|i| b.wish(i));
    };
    let of = |s: &Slips| s.list.iter().map(|n| (n.at, n.look.clone(), n.fresh)).collect::<Vec<_>>();
    let words = |s: &str| Look::Words(s.into());
    write(&mut b, Song { path: path.clone(), ..Song::default() }, Some(30_000), "drums", 1);
    b.until("the first one", |b| b.shown().slips().is_some());
    assert_eq!(of(b.shown().slips().unwrap()), [(Some(30_000), words("drums"), true)]);
    let folder = path[..=path.rfind('/').unwrap()].to_string();
    write(&mut b, Song { path: folder, ..Song::default() }, None, "all of it", 2);
    b.until("one on the album", |b| b.shown().slips().is_some_and(|s| s.list.len() == 2));
    let both = [(Some(30_000), words("drums"), false), (None, words("all of it"), true)];
    assert_eq!(of(b.shown().slips().unwrap()), both);
    // the next song of the album has only that one
    let song = b.shown().slips().unwrap().song;
    b.wish(Intent::Next);
    b.until("the next song", |b| b.shown().slips().is_some_and(|s| s.song != song));
    assert_eq!(of(b.shown().slips().unwrap()), [(None, words("all of it"), false)]);
    b.wish(Intent::Play(Shelf::Album(2), 0));
    b.run(1_500);
    assert!(b.shown().slips().is_none(), "another album");
    // after a start they are known before all months are read
    b.wish(Intent::Play(Shelf::Album(1), 0));
    b.run(3_000);
    let mut b = Bench::ready(b.leave());
    b.until("after a start", |b| b.shown().slips().is_some_and(|s| s.list.len() == 2 && !s.list[1].fresh));
}
/// They stood there on white paper, and got the paper of their own when somebody looked for their covers.
#[test]
fn albums_without_a_cover_are_known_with_the_library() {
    let mut b = Bench::ready(music(30, 1, 5_000));
    b.until("all songs", |b| b.shown().status().scan.is_none());
    let mut b = Bench::on(b.leave());
    b.until("library", |b| b.shown().loaded);
    let bare = |a| matches!(b.shown().album(a).unwrap().cover, Cover::None { .. });
    assert!((0..30).all(|a| bare(a) == (a % 3 == 0)));
}
#[test]
fn words() {
    let card = music(1, 3, 30_000);
    card.put("/Music/Album 000/02 Song 0-2.lrc", b"[00:01.00]one\n[00:02.50]two\n".to_vec());
    let mut b = Bench::ready(card);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(5_000);
    assert_eq!(b.shown().lyrics(), None);
    b.wish(Intent::Next);
    b.until("words", |b| b.shown().lyrics().is_some());
    let lines = b.shown().lyrics().unwrap();
    assert_eq!((lines.len(), lines[1].ms, lines[1].text.as_str()), (2, Some(2_500), "two"));
    b.wish(Intent::Next);
    assert_eq!(b.shown().lyrics(), None, "not those of another song");
}
#[test]
fn the_opening_comes_first_and_with_its_music() {
    let mut b = Bench::on(Mem::new());
    b.p.ui.open();
    b.view().unwrap().groups = vec![art::FACE, 2, 3];
    b.groups.clear();
    let loud = |b: &mut Bench, sound| {
        let before = b.heard;
        b.wish(Intent::Sound(sound, 1.0, 0.0, 1.0));
        b.run(100);
        b.heard > before
    };
    b.until("its pictures and sounds", |b| b.shown().ready(art::FACE));
    assert_eq!(b.view().unwrap().fonts, 0, "it plays while they are read");
    assert!(!b.groups.contains(&2) && !b.groups.contains(&3), "{:?}", b.groups);
    assert!(loud(&mut b, art::FACE << 8));
    b.until("the first page", |b| b.shown().ready(2));
    assert!(b.view().unwrap().fonts >= 4, "no page without letters");
    b.until("the others", |b| b.shown().ready(3));
    b.run(500);
    assert!(!loud(&mut b, 0x300), "another bank would end the music");
    b.view().unwrap().groups = vec![2, 3];
    b.run(2_000);
    assert!(loud(&mut b, 0x300));
}
#[test]
fn sounds_of_buttons() {
    let mut b = Bench::ready(Mem::new());
    b.view().unwrap().groups = vec![0, 3];
    b.wish(Intent::Set(Setting::Clicks, 2));
    b.run(2_000);
    let loud = |b: &mut Bench, sound| {
        let before = b.heard;
        b.wish(Intent::Sound(sound, 1.0, 0.0, 1.0));
        b.run(100);
        b.heard > before
    };
    assert!(loud(&mut b, 0x300) && loud(&mut b, 0x303) && loud(&mut b, 0));
    assert!(!loud(&mut b, 0x304), "there are four");
    assert!(!loud(&mut b, 0x500), "not wanted, not loaded");
    b.wish(Intent::Set(Setting::Clicks, 0));
    assert!(!loud(&mut b, 0x300));
}
#[test]
fn nothing_is_loaded_in_the_dark() {
    let mut b = Bench::ready(music(4, 2, 60_000));
    b.wish(Intent::Play(Shelf::Songs, 2));
    b.run(3_000);
    b.uploads.clear();
    b.view().unwrap().lights = false;
    b.run(100);
    let v = b.view().unwrap();
    (v.groups, v.covers) = (vec![0, 9], vec![0, 1, 2, 3]);
    b.run(5_000);
    assert!(!b.shown().ready(9) && b.uploads.is_empty());
    b.view().unwrap().lights = true;
    b.wish(Intent::Set(Setting::Theme, 1));
    b.until("theme and covers", |b| b.shown().ready(9) && sleeves(b, 0..4));
}
#[test]
fn needle_and_bands() {
    let mut b = Bench::ready(music(1, 1, 60_000));
    b.view().unwrap().meters = true;
    b.view().unwrap().rest = 16;
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(1_000);
    assert!(b.shown().needle[0] > 0.1, "{:?}", b.shown().needle);
    b.wish(Intent::Toggle);
    b.run(3_000);
    assert!(b.shown().needle[0] < 0.01 && b.shown().bands.iter().all(|&b| b < 0.01));
}
/// Memory runs out: covers go, then themes nobody looks at, never the music.
#[test]
fn little_memory() {
    let mut b = Bench::ready(music(120, 1, 60_000));
    b.wish(Intent::Play(Shelf::Songs, 0));
    for a in [0, 30, 60] {
        b.view().unwrap().covers = (a..a + 30).collect();
        b.until("covers", |b| sleeves(b, a..a + 30));
    }
    b.view().unwrap().groups = vec![0, 4];
    b.until("theme", |b| b.shown().ready(4));
    b.view().unwrap().groups = vec![0, 5];
    b.until("theme", |b| b.shown().ready(5));
    b.p.ui.no_memory();
    assert!(!b.shown().ready(4) && b.shown().ready(5) && b.shown().ready(0));
    b.run(3_000);
    assert!(b.loud && sleeves(&b, 60..90), "what is on the picture chip stays");
}
/// German with two words
fn german() -> (i32, Vec<u8>) {
    let words = [(Pair("앨범", "Albums"), "Alben"), (Pair("설정", "Settings"), "Einstellungen")];
    (tongue::by_code("de").unwrap() as i32 + 1, ft_text::words::file(&words))
}
#[test]
fn another_language_comes_from_its_file() {
    let (n, file) = german();
    let mut b = Bench::ready(music(1, 1, 60_000));
    b.fake.rom.put("/words/de.ftw", file);
    b.fake.rom.put("/words/all.txt", "ko\nen\nde\nxy\n");
    let words = |b: &Bench| b.shown().words();
    assert_eq!(words(&b).tongue.code, "en");
    b.wish(Intent::Set(Setting::Language, n));
    let ms = b.until("German", |b| words(b).tongue.code == "de");
    assert!(ms < 200, "{ms} ms");
    assert_eq!((words(&b).tr("앨범", "Albums"), words(&b).next), ("Alben", "Next"));
    // there and back: at once, and the card is left alone
    b.wish(Intent::Set(Setting::Language, 1));
    assert_eq!(words(&b).tongue.code, "ko");
    b.fake.rom.remove("/words/de.ftw").unwrap();
    b.wish(Intent::Set(Setting::Language, n));
    assert_eq!(words(&b).tongue.code, "de");
    // one that is not there stays English, and is asked for once
    b.wish(Intent::Set(Setting::Language, n + 1));
    b.run(20_000);
    assert_eq!(words(&b).tongue.code, "en");
    assert_eq!(b.trouble().matches("words of language").count(), 1);
}
#[test]
fn the_console_says_which_language() {
    let (n, file) = german();
    let console = Console { language: n, ..Console::default() };
    let mut b = Bench::with(music(1, 1, 60_000), console);
    b.fake.rom.put("/words/de.ftw", file);
    b.fake.rom.put("/words/all.txt", "ko\nen\nde\nxy\n");
    b.until("the first page", |b| b.shown().letters);
    assert_eq!(b.shown().words().tongue.code, "de", "no page in another language before");
    b.until("the list of languages", |b| b.shown().languages().len() == 3);
    assert_eq!(b.shown().languages(), [1, 2, n as u8]);
}
/// The New ones run faster while somebody is at it, and not while the player lies there or in the dark. An old one never does.
#[test]
fn the_faster_clock() {
    for new in [true, false] {
        let mut b = Bench::with(music(1, 6, 60_000), Console { new, lid: true, ..Console::default() });
        b.until("the list", |b| b.shown().loaded && b.shown().status().scan.is_none());
        b.wish(Intent::Play(Shelf::Songs, 1));
        b.run(8_000);
        assert!(!b.w.fast && b.w.lights);
        let mut changes = 0;
        for _ in 0..10 {
            let was = b.w.fast;
            b.press(Keys::DOWN);
            b.run(700);
            changes += (b.w.fast != was) as u32;
        }
        assert_eq!((b.w.fast, changes), (new, new as u32));
        b.run(5_500);
        assert!(!b.w.fast);
        b.press(Keys::DOWN);
        b.happens(Happened::Lid(true));
        assert!(!b.w.fast && !b.w.lights);
    }
}

fn karaoke_wav() -> Vec<u8> {
    let mut wav = b"RIFF".to_vec();
    wav.extend(240036u32.to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(8000u32.to_le_bytes());
    wav.extend(8000u32.to_le_bytes());
    wav.extend([1, 0, 8, 0]);
    wav.extend(b"data");
    wav.extend(240000u32.to_le_bytes());
    wav.resize(240044, 128);
    wav
}

#[test]
fn karaoke_follows_the_selected_song() {
    let card = Mem::new();
    let wav = karaoke_wav();
    let mut cdg = [0; 24];
    cdg[..5].copy_from_slice(&[9, 1, 0, 0, 3]);
    for i in 1..=3 {
        card.put(&format!("/Music/{i}.wav"), wav.clone());
        if i != 3 {
            card.put(&format!("/Music/{i}.cdg"), cdg.to_vec());
        }
        if i != 1 {
            card.put(&format!("/Music/{i}.lrc"), format!("[00:01.00]line {i}\n"));
        }
    }
    let mut b = Bench::ready(card);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.until("picture without text", |b| b.shown().graphics().is_some());
    assert!(b.shown().lyrics().is_none());
    b.wish(Intent::Next);
    b.until("picture with text", |b| b.shown().lyrics().is_some());
    assert!(b.shown().graphics().is_some());
    assert_eq!(b.shown().lyrics().unwrap()[0].text, "line 2");
    b.wish(Intent::Next);
    b.until("just text", |b| b.shown().lyrics().is_some());
    assert!(b.shown().graphics().is_none());
    assert_eq!(b.shown().lyrics().unwrap()[0].text, "line 3");
}

#[test]
fn karaoke_follows_the_selected_song_in_a_zip() {
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut rows) = (Vec::new(), Vec::new());
        for (n, d) in files {
            let (at, size) = ((out.len() as u32).to_le_bytes(), (d.len() as u32).to_le_bytes());
            let same = [&[0; 16][..], &size, &size, &(n.len() as u16).to_le_bytes(), &[0; 2]].concat();
            out.extend([b"PK\x03\x04", &same[2..], n.as_bytes(), d].concat());
            rows.extend([b"PK\x01\x02", &same[..], &[0; 10], &at, n.as_bytes()].concat());
        }
        let (at, len, n) = (out.len() as u32, rows.len() as u32, files.len() as u16);
        out.extend(rows);
        let n = n.to_le_bytes();
        out.extend([b"PK\x05\x06", &[0; 4][..], &n, &n, &len.to_le_bytes(), &at.to_le_bytes(), &[0; 2]].concat());
        out
    }
    let card = Mem::new();
    let wav = karaoke_wav();
    let mut cdg = [0; 24];
    cdg[..5].copy_from_slice(&[9, 1, 0, 0, 3]);
    let data =
        zip(&[("one/1.wav", &wav), ("two/2.wav", &wav), ("two/2.cdg", &cdg), ("two/2.lrc", b"[00:01.00]inside")]);
    card.put("/Music/record.zip", data);
    card.put("/Music/record.lrc", b"[00:01.00]outside".to_vec());
    let mut b = Bench::ready(card);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.until("archive text", |b| b.shown().lyrics().is_some());
    assert_eq!(b.shown().lyrics().unwrap()[0].text, "outside");
    assert!(b.shown().graphics().is_none());
    b.wish(Intent::Next);
    b.until("second member", |b| b.shown().graphics().is_some());
    assert_eq!(b.shown().lyrics().unwrap()[0].text, "inside");
}

#[test]
fn no_per_track_decodes_during_fast_scrolling_or_changes_to_the_playing_picture() {
    let mut b = Bench::ready(music(6, 2, 60000));
    b.wish(Intent::Play(Shelf::Album(1), 0));
    b.until("playing", |b| b.shown().now().cover);
    let song = b.shown().now().id;
    let track = if song == 3 { 4 } else { 3 };
    let mark = b.shown().lib.mark(track);
    b.wish(Intent::Jacket(false, mark, Some("/Music/Album 002/cover.png".into())));
    b.until("saved cover", |b| b.shown().drawn.choices.get(false, mark).is_some());
    for i in (0..9).chain(1..7) {
        b.view().unwrap().track = Some(i);
        b.run(46);
    }
    assert!(!b.uploads.iter().any(|u| u.tex == Tex::TRACK));
    b.view().unwrap().track = Some(track);
    b.until("track jacket", |b| b.shown().track_jacket(track) == Some(Tex::TRACK));
    assert_eq!(b.shown().now().id, song);
    assert!(b.shown().now().cover);
    b.view().unwrap().track = None;
    b.run(80);
    assert!(b.shown().track_jacket(track).is_none());
    assert_eq!(b.uploads.iter().filter(|u| u.tex == Tex::TRACK).count(), 1);
}
