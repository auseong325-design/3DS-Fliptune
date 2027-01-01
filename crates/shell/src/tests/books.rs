//! The library while everything goes on: finding, changing, searching, 20,000 songs.
use super::*;
use crate::model::LAST;
use ft_view::model::{Kind, Note};
use ft_view::Shelf;

#[test]
fn songs_come_and_go_while_one_plays() {
    let mut b = Bench::ready(Bench::ready(music(4, 3, 60_000)).leave());
    b.wish(Intent::Play(Shelf::Album(2), 1));
    b.run(1_000);
    assert_eq!(b.title(), "Song 2-2");
    b.fake.mem.remove("/Music/Album 001/01 Song 1-1.au").unwrap();
    b.fake.mem.remove("/Music/Album 002/03 Song 2-3.au").unwrap();
    b.fake.mem.put("/Music/Album 000/00 First.au", song(5_000));
    b.fake.mem.put("/Music/A new one/01 New.au", song(5_000));
    b.wish(Intent::Rescan);
    b.until("scan", |b| b.shown().note() == Some(Note::Scanned(2, 2)));
    assert!(b.loud);
    let now = b.shown().now();
    assert_eq!((now.title, now.album_name, b.shown().rows(Shelf::Queue)), ("Song 2-2", "Album 002", 2));
    assert_eq!(
        b.shown().find(Shelf::Songs, Kind::Song(now.id)).map(|r| b.shown().row(Shelf::Songs, r).unwrap().playing),
        Some(true)
    );
    assert_eq!(b.view().unwrap().moves, 1);
    b.wish(Intent::Next);
    assert_eq!(b.title(), "Song 2-1", "around");
}
#[test]
fn a_quiet_refresh_and_an_explicit_rescan() {
    let mut b = Bench::ready(music(1, 1, 30_000));
    b.run(8_000);
    let card = b.leave();
    // The tag reader needs to refresh this entry, but the list of songs is the same.
    card.put("/Music/Album 000/01 Song 0-1.au", song(36_000));
    let mut b = Bench::ready(card);
    assert_eq!(b.shown().lib.ms(0), 30_000);
    b.until("metadata refresh", |b| b.shown().lib.ms(0) == 36_000);
    b.run(1_000);
    assert_eq!(b.shown().note(), None);
    b.wish(Intent::Rescan);
    b.until("rescan acknowledged", |b| b.shown().note() == Some(Note::Scanned(0, 0)));
}

#[test]
fn another_language_sorts_anew() {
    let m = music(0, 0, 0);
    for name in ["Åsa", "Zara", "Ärla", "가을", "王菲", "Anna", "周杰伦"] {
        m.put(&format!("/Music/{name}.au"), song(60_000));
    }
    let mut b = Bench::ready(m);
    let titles = |b: &Bench| -> Vec<String> {
        (0..b.shown().rows(Shelf::Songs)).map(|i| b.shown().row(Shelf::Songs, i).unwrap().name.into()).collect()
    };
    let heads = |b: &Bench| b.shown().heads(Shelf::Songs).iter().map(|h| h.letter).collect::<Vec<_>>();
    b.wish(Intent::Set(Setting::Language, 1));
    b.until("Korean", |b| titles(b)[0] == "가을");
    assert_eq!(heads(&b), ["ㄱ", "A", "Z", "漢"]);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(2_000);
    b.fake.opened.lock().unwrap().clear();
    b.wish(Intent::Set(Setting::Language, 2));
    b.until("English", |b| titles(b)[0] != "가을");
    assert_eq!(titles(&b), ["Anna", "Ärla", "Åsa", "Zara", "가을", "周杰伦", "王菲"].map(String::from));
    assert_eq!(heads(&b), ["A", "Z", "ㄱ", "漢"]);
    // the song goes on, and nobody has looked at the card
    assert!(b.title() == "가을" && b.loud && b.shown().status().scan.is_none());
    assert!(!b.fake.opened.lock().unwrap().iter().any(|p| p.starts_with("/Music") && !p.contains("가을")));
    for (code, all) in [
        ("sv", ["Anna", "Zara", "Åsa", "Ärla", "가을", "周杰伦", "王菲"]),
        ("zh-Hans", ["Anna", "Ärla", "Åsa", "王菲", "周杰伦", "Zara", "가을"]),
        ("zh-Hant", ["王菲", "周杰伦", "Anna", "Ärla", "Åsa", "Zara", "가을"]),
    ] {
        let order = ft_text::Order::of(ft_text::tongue::by_code(code).unwrap());
        b.p.ui.send(crate::trade::Order::Sort(order));
        b.until(code, |b| titles(b) == all);
    }
    for (typed, name) in [("wang fei", "王菲"), ("zjl", "周杰伦"), ("ㄓㄡ", "周杰伦"), ("おう", "王菲")] {
        b.wish(Intent::Search(typed.into()));
        b.until("answers", |b| b.p.ui.answers(typed) && !b.shown().status().searching);
        assert!(
            (0..b.shown().rows(Shelf::Found)).any(|i| b.shown().row(Shelf::Found, i).unwrap().name == name),
            "{typed}"
        );
    }
    b.wish(Intent::Search(String::new()));
    // the next start has the names as they were left
    b.wish(Intent::Set(Setting::Language, 1));
    b.until("Korean", |b| titles(b)[0] == "가을");
    b.run(10_000);
    let mut b = Bench::on(b.leave());
    b.until("library", |b| b.shown().rows(Shelf::Songs) > 0);
    assert_eq!((titles(&b)[0].as_str(), heads(&b)[0]), ("가을", "ㄱ"));
}
#[test]
fn search_answers_soon_and_stands_still() {
    let m = music(0, 0, 0);
    for i in 0..3_000 {
        m.put(&format!("/Music/{:02}/Song number {i}.au", i / 100), small());
    }
    let mut b = Bench::ready(m);
    b.until("whole library", |b| b.shown().rows(Shelf::Songs) == 3_000 && b.shown().status().scan.is_none());
    // the index is being written: a letter may have to wait for one write, the ones after it do not
    b.run(1_000);
    for (text, most) in [("nu", 200), ("numb", 100), ("number 1", 100)] {
        b.wish(Intent::Search(text.into()));
        let ms = b.until("answers", |b| b.p.ui.answers(text));
        assert!(ms <= most, "{text}: {ms} ms");
        b.run(300);
    }
    let seen: Vec<Kind> = (0..6).map(|i| b.shown().row(Shelf::Found, i).unwrap().kind).collect();
    b.until("the end", |b| !b.shown().status().searching);
    assert!(b.shown().rows(Shelf::Found) >= 300);
    assert_eq!((0..6).map(|i| b.shown().row(Shelf::Found, i).unwrap().kind).collect::<Vec<_>>(), seen);
    // while somebody types only the last question counts
    for text in ["n", "nu", "num", "number 29", "number 2999"] {
        b.wish(Intent::Search(text.into()));
    }
    b.until("the end", |b| !b.shown().status().searching);
    assert_eq!((b.shown().typed(), b.shown().rows(Shelf::Found), b.shown().found()), ("number 2999", 1, [1, 0, 0]));
    b.wish(Intent::Play(Shelf::Found, 0));
    assert_eq!(b.title(), "Song number 2999");
    // until there is an answer the rows of the question before stay, and the model says so
    b.view().unwrap().wishes.push(Intent::Search("nothing like this".into()));
    b.fake.wakes[MAIN].store(true, Relaxed);
    let mut last = (String::from("number 2999"), 1);
    b.until("the end", |b| {
        let now = (b.shown().typed().to_string(), b.shown().rows(Shelf::Found));
        assert!(now == last || now == ("nothing like this".into(), 0), "{now:?}");
        last = now;
        last.1 == 0
    });
    b.wish(Intent::Search(String::new()));
    b.run(200);
    assert_eq!(b.shown().rows(Shelf::Found), 0);
}
/// Measure the model's response while the scanner is still reading tags. The clock and card here are simulated.
#[test]
fn a_hundred_searches_on_a_large_korean_card() {
    let m = Mem::new();
    let au = small();
    m.put("/Music/aaa/현재곡.au", song(180_000));
    for i in 1..20_000 {
        // Keep the 100 playable targets among the small index fixtures.
        let target = i % 200 == 1;
        let title = if target { format!("노래 {:02}번", i / 200) } else { format!("연주 {i}") };
        let path = format!(
            "/Music/이름이 긴 가수 {:02}/표지가 없는 오래된 음반 {:04}/{:02} {title} 멀리서 들려오는 바다 소리와 산책길의 발자국.au",
            i / 1000, i / 12, i % 12 + 1
        );
        m.put(&path, if target { song(12_000) } else { au.clone() });
    }
    let mut b = Bench::ready(m);
    assert_eq!(b.shown().rows(Shelf::Songs), 20_000);
    let row = (0..20_000).find(|&i| b.shown().row(Shelf::Songs, i).unwrap().name == "현재곡").unwrap();
    b.wish(Intent::Play(Shelf::Songs, row));
    b.until("sound", |b| b.loud);
    let (heard, start, playing) = (b.heard, b.now(), b.shown().now().id);
    let mut times = [0; 100];
    for (i, time) in times.iter_mut().enumerate() {
        assert!(b.shown().status().scan.is_some());
        let text = format!("ㄴㄹ {i:02}번");
        let before = b.now();
        b.wish(Intent::Search(text.clone()));
        b.until("answers", |b| b.p.ui.answers(&text));
        *time = b.now() - before;
        let found = b.shown().row(Shelf::Found, 0).expect("a search result");
        assert!(found.name.contains(&format!("노래 {i:02}번")), "{text}: {found:?}");
        let Kind::Song(song) = found.kind else { panic!("expected a song") };
        b.wish(Intent::Push(song, true));
        b.wish(Intent::Search(String::new()));
        b.run(60);
        assert_eq!(b.shown().now().id, playing);
        assert_eq!(b.shown().player.queue.next(), Some(song), "{text}: {}", b.trouble());
        if i < 99 {
            b.wish(Intent::Push(song, false));
        }
    }
    times.sort_unstable();
    println!("100 searches during indexing, simulated p95 {} ms, max {} ms", times[94], times[99]);
    assert_eq!(b.now() - start, (b.heard - heard) as u64);
    let next = b.shown().player.queue.next().unwrap();
    b.wish(Intent::Next);
    b.until("the selected song", |b| b.shown().now().id != playing);
    assert_eq!(b.shown().now().id, next);
}
#[test]
fn a_large_card() {
    let m = Mem::new();
    let au = small();
    for i in 0..19_999 {
        m.put(&format!("/Music/Artist {:02}/Album {:03}/{:02} Song {i}.au", i / 1_000, i / 12, i % 12 + 1), au.clone());
    }
    m.put("/Music/zz/long.au", song(600_000));
    // three more than there is room for
    (0..3).for_each(|i| m.put(&format!("/Music/zzz/{i}.au"), au.clone()));
    let mut b = Bench::on(m);
    b.until("some songs", |b| b.shown().loaded && b.view().is_some());
    assert!(b.now() < 2_500 && b.shown().rows(Shelf::Songs) > 50, "{} ms", b.now());
    // everything can be played long before all of it was read
    b.whole();
    assert!(b.now() < 25_000, "{} ms", b.now());
    assert_eq!(b.shown().rows(Shelf::Songs), 20_000);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.until("sound", |b| b.loud);
    let (heard, start) = (b.heard, b.now());
    let mut moves = 0;
    while b.shown().status().scan.is_some() {
        // the music never stops, and the screens answer while the card is read
        b.wish(Intent::Set(Setting::Depth, moves % 5));
        b.run(1_000);
        assert_eq!((b.now() - start, b.shown().setting(Setting::Depth)), ((b.heard - heard) as u64, moves % 5));
        moves += 1;
    }
    // said once, not at every start
    assert_eq!(b.shown().note(), Some(Note::TooMany));
    assert!(moves > 60 && b.now() < 240_000, "{moves}, {} ms", b.now());
    b.run(20_000);
    let mut b = Bench::on(b.leave());
    let ms = b.until("library", |b| b.shown().loaded);
    assert!(ms < 3_000, "{ms} ms");
    b.run(30_000);
    assert_eq!((b.shown().rows(Shelf::Songs), b.shown().note()), (20_000, None));
    assert_eq!((b.shown().rows(Shelf::Queue), b.title().as_str()), (20_000, "long"));
}
/// A record of 60 seconds in one file, a sheet that cuts it into three songs, and words for the whole.
#[test]
fn a_record_in_one_file() {
    let m = Mem::new();
    m.put("/Music/r/record.au", song(60_000));
    m.put("/Music/r/z.au", song(20_000));
    let sheet = "TITLE \"Record\"\nPERFORMER \"She\"\nFILE \"record.wav\" WAVE\n\
                 TRACK 01 AUDIO\nTITLE \"One\"\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nTITLE \"Two\"\nINDEX 01 00:10:00\n\
                 TRACK 03 AUDIO\nTITLE \"Three\"\nINDEX 01 00:40:00\n";
    m.put("/Music/r/record.cue", sheet);
    m.put("/Music/r/record.lrc", "[00:05.00]first\n[00:12.00]second\n[00:45.00]third\n");
    let mut b = Bench::ready(m);
    b.until("scan", |b| b.shown().status().scan.is_none() && b.shown().rows(Shelf::Songs) == 4);
    let row = |b: &Bench, i| b.shown().row(Shelf::Songs, i).map(|r| String::from(r.name));
    assert_eq!([0, 1, 2].map(|i| row(&b, i).unwrap()), ["One", "Three", "Two"]);
    b.wish(Intent::Play(Shelf::Album(1), 0));
    b.run(8_000);
    let (heard, now) = (b.heard, b.now());
    let words = |b: &Bench| b.shown().words.iter().flatten().map(|l| (l.ms, l.text.clone())).collect::<Vec<_>>();
    assert_eq!((b.title(), b.shown().now().len_ms), ("One".into(), 10_000));
    assert_eq!(words(&b), [(Some(5_000), "first".into())]);
    b.until("the next song", |b| b.title() == "Two");
    b.run(1_000);
    assert_eq!((b.shown().now().len_ms, words(&b)), (30_000, vec![(Some(2_000), "second".into())]));
    // nothing was missing between the two
    assert!(b.now() - now - ((b.heard - heard) as u64) < 20, "{} of {}", b.heard - heard, b.now() - now);
    b.wish(Intent::Seek(29_000));
    b.until("the last song", |b| b.title() == "Three");
    b.run(4_000);
    // the next start plays the same piece before the library is there
    let mut b = Bench::on(b.leave());
    b.run(20);
    let now = b.shown().now();
    assert_eq!((now.id, now.title, now.len_ms), (LAST, "Three", 20_000));
    assert!((3_000..6_000).contains(&now.ms), "{}", now.ms);
    b.until("library", |b| b.shown().loaded && b.view().is_some());
    assert_eq!((b.title(), b.shown().rows(Shelf::Queue)), ("Three".into(), 3));
    b.wish(Intent::Toggle);
    assert!(b.until("sound", |b| b.loud) < 100, "it was loaded already");
    b.until("the end", |b| b.shown().now().ms > 19_000 || !b.loud);
    assert!(b.loud);
}
#[test]
fn what_cannot_be_played_is_counted() {
    let m = music(1, 2, 5_000);
    for f in ["a.wma", "b.wma", "c.au"] {
        m.put(&format!("/Music/Album 000/{f}"), vec![0; 500]);
    }
    let mut b = Bench::ready(m);
    b.run(3_000);
    assert_eq!(b.shown().left_out(), [("WMA".into(), 2), ("AU".into(), 1)]);
    assert_eq!(b.shown().status().left_out, 3);
}
/// A record of the DSi edition
fn dsm(data: &[u8]) -> Vec<u8> {
    [format!("#DSM1 {:08X} {:08X}\n", data.len(), ft_base::crc32(0, data)).as_bytes(), data].concat()
}
/// Only two missing files mean a first start. A failed read is no invitation to import an old queue.
#[test]
fn first_start_is_decided_when_the_marks_are_read() {
    for path in ["/marks.a", "/marks.b"] {
        let mut b = Bench::on(music(1, 1, 30_000));
        *b.fake.bad.lock().unwrap() = (path, 1);
        b.until("library", |b| b.shown().loaded);
        let asked = b.fake.asked.lock().unwrap();
        assert!(asked.iter().any(|s| s.ends_with(path)));
        assert!(!asked.iter().any(|s| s.starts_with("/_dsimusic")), "{path}");
    }
}
/// The first start on a card of the DSi edition: its songs are known in parts, and nothing of the owner's may be lost.
#[test]
fn from_the_dsi_edition() {
    let m = music(200, 1, 30_000);
    let path = |a| format!("sd:/Music/Album {a:03}/01 Song {a}-1.au");
    m.put("/_dsimusic/favorites.dat", dsm(format!("#EXTM3U\n{}\n{}\n", path(190), path(3)).as_bytes()));
    m.put("/_dsimusic/recent.dat", dsm(format!("#EXTM3U\n{}\n{}\n", path(4), path(191)).as_bytes()));
    m.put("/_dsimusic.cfg", dsm(format!("path={}\npos_ms=12000\n", path(180)).as_bytes()));
    let mut b = Bench::on(m);
    b.until("some songs", |b| b.shown().loaded && b.view().is_some());
    assert!(b.shown().rows(Shelf::Songs) < 100);
    b.whole();
    let names = |b: &Bench, s| (0..b.shown().rows(s)).map(|i| b.shown().row(s, i).unwrap().name.into()).collect();
    let rows: Vec<String> = names(&b, Shelf::Stars);
    assert_eq!(rows, ["Song 190-1", "Song 3-1"]);
    let rows: Vec<String> = names(&b, Shelf::Recent);
    assert_eq!(rows, ["Song 4-1", "Song 191-1"]);
    b.until("its last song", |b| b.title() == "Song 180-1");
    assert_eq!((b.shown().now().ms, b.heard), (12_000, 0));
    b.wish(Intent::Toggle);
    b.until("sound", |b| b.loud);
    b.run(1_000);
    assert!((12_500..13_200).contains(&b.shown().now().ms), "{}", b.shown().now().ms);
}
#[test]
fn dsi_resume_keeps_the_selected_copy() {
    for track in [3, 1] {
        let m = music(3, 1, 30_000);
        let path = |a| format!("sd:/Music/Album {a:03}/01 Song {a}-1.au");
        let queue = [path(0), path(1), path(9), path(0), path(2)].join("\n");
        let sum = ft_base::crc32(0, queue.as_bytes());
        m.put("/_dsimusic/queue.dat", dsm(queue.as_bytes()));
        m.put(
            "/_dsimusic.cfg",
            dsm(format!("path={}\npos_ms=12000\nqueue_crc={sum}\nqueue_track={track}\n", path(0)).as_bytes()),
        );
        let mut b = Bench::ready(m);
        let q = &b.shown().player.queue;
        if track == 3 {
            // One entry before this occurrence has disappeared.
            assert_eq!((q.now_row(), q.len()), (Some(2), 4));
            assert_eq!(b.shown().now().ms, 12_000);
            b.wish(Intent::Next);
            assert_eq!(b.title(), "Song 2-1");
        } else {
            assert!(q.is_empty(), "the queue and settings disagree");
        }
    }
}

#[test]
fn lists_of_the_card() {
    let m = music(2, 3, 30_000);
    m.put("/Music/night.m3u8", b"#EXTM3U\nAlbum 001/02 Song 1-2.au\nAlbum 000/01 Song 0-1.au\n".to_vec());
    let mut b = Bench::ready(m);
    b.until("lists", |b| b.shown().rows(Shelf::Lists) > 0);
    let row = b.shown().row(Shelf::Lists, 0).unwrap();
    assert_eq!((row.name, row.count), ("night", 2));
    b.wish(Intent::PlayAll(Shelf::List(0), false));
    assert_eq!(b.title(), "Song 1-2");
    b.wish(Intent::Next);
    assert_eq!(b.title(), "Song 0-1");
}
/// An index as the last version wrote it, without genres
fn before_genres(index: &[u8]) -> Vec<u8> {
    const SIZES: [usize; 19] = [1, 76, 8, 22, 28, 24, 8, 4, 10, 8, 24, 2, 2, 2, 2, 2, 2, 2, 2];
    // Magic, version, side marks, 19 (length, CRC) pairs, console flags and CRC.
    let end = &index[index.len() - (16 + SIZES.len() * 8 + 8)..];
    let (mut lists, mut table, mut at) = (vec![], vec![], 0);
    for (i, size) in SIZES.into_iter().enumerate() {
        let n = u32::from_le_bytes(end[16 + 8 * i..][..4].try_into().unwrap());
        let list = &index[at..at + n as usize * size];
        at += list.len();
        if matches!(i, 9 | 10 | 17 | 18) {
            continue;
        }
        let list: Vec<u8> = match i {
            1 => list.chunks(76).flat_map(|s| &s[..72]).copied().collect(),
            // the places to jump to among the genres
            7 => list.chunks(4).filter(|s| s[3] < 3).flatten().copied().collect(),
            _ => list.to_vec(),
        };
        let n = if i == 7 { list.len() as u32 / 4 } else { n };
        table.extend([n, ft_base::crc32(0, &list)].map(u32::to_le_bytes).concat());
        lists.extend(list);
    }
    let table = [&end[..4], &[4, 0, 0, 0], &end[8..16], &table].concat();
    [&lists[..], &table, &ft_base::crc32(0, &table).to_le_bytes()].concat()
}
#[test]
fn genres_come_without_a_word() {
    const INDEX: &str = "/3ds/Fliptune/library.ftl";
    let mut b = Bench::ready(music(100, 10, 20_000));
    b.until("index", |b| b.shown().status().scan.is_none() && b.fake.mem.size(INDEX).is_ok());
    b.run(10_000);
    let m = b.leave();
    m.put(INDEX, before_genres(&m.read(INDEX, usize::MAX).unwrap()));
    let mut b = Bench::ready(m);
    assert_eq!((b.shown().rows(Shelf::Songs), b.shown().lib.unasked()), (1_000, 1_000));
    b.wish(Intent::Play(Shelf::Songs, 0));
    let mut parts = 0;
    let (mut unasked, mut start) = (1_000, None);
    b.until("all genres", |b| {
        let left = b.shown().lib.unasked();
        parts += (std::mem::replace(&mut unasked, left) != left) as u32;
        assert_eq!((b.shown().status().scan, b.shown().note(), b.shown().rows(Shelf::Songs)), (None, None, 1_000));
        if b.loud && start.is_none() {
            start = Some(b.now() - b.heard as u64);
        }
        assert!(start.is_none_or(|s| b.now() - b.heard as u64 == s), "a gap");
        left == 0
    });
    assert!(parts == 4 && b.shown().lib.genres() == 1, "{parts}");
    b.wish(Intent::Play(Shelf::Genre(0), 700));
    b.run(20_000);
    let mut b = Bench::ready(b.leave());
    b.run(5_000);
    assert_eq!((b.shown().lib.unasked(), b.shown().note()), (0, None));
    // the queue still knows where its songs are from
    assert_eq!(b.shown().player.queue.origin(), ft_play::Origin::Genre(b.shown().lib.genre(0).mark));
    let (m, song) = (b.shown(), b.shown().now().id);
    assert_eq!(
        (m.find(Shelf::Genres, Kind::Song(song)), m.find(Shelf::Genre(0), Kind::Song(song))),
        (Some(0), Some(700))
    );
    assert!(m.row(Shelf::Genres, 0).unwrap().playing);
}
