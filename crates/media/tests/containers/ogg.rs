// SPDX-License-Identifier: MIT
use super::*;
use flac::{block, crc};
use ft_media::{Codec, Wrapping};

/// One stream: header packets, then sound with the frames that every packet becomes.
#[derive(Clone)]
pub struct Song {
    pub serial: u32,
    pub headers: Vec<Vec<u8>>,
    pub packets: Vec<(Vec<u8>, u32)>,
    /// Position before the first packet
    pub first: i64,
    /// So many frames of the last packet are not real.
    pub cut: i64,
    pub warm: u64,
}
fn page(serial: u32, number: u32, flags: u8, granule: i64, laces: &[u8], data: &[u8]) -> Vec<u8> {
    let mut b =
        [b"OggS\0", &[flags][..], &granule.to_le_bytes(), &serial.to_le_bytes(), &number.to_le_bytes(), &[0; 4]]
            .concat();
    b.push(laces.len() as u8);
    b.extend(laces);
    b.extend(data);
    let sum = crc(&b, 0x04C1_1DB7, 32);
    b[22..26].copy_from_slice(&sum.to_le_bytes());
    b
}
/// Pages with at most `most` laces, which cut packets where it happens to be.
fn pages(s: &Song, most: usize) -> Vec<Vec<u8>> {
    let mut out = vec![];
    let (mut laces, mut data, mut granule, mut flags) = (vec![], vec![], -1, 2);
    let mut at = s.first;
    let all = s.headers.len() + s.packets.len();
    let sound = s.packets.iter().map(|p| (&p.0, p.1));
    for (i, (b, frames)) in s.headers.iter().map(|h| (h, 0)).chain(sound).enumerate() {
        at += frames as i64;
        let last = i + 1 == all;
        for k in 0..=b.len() / 255 {
            let piece = &b[k * 255..b.len().min(k * 255 + 255)];
            laces.push(piece.len() as u8);
            data.extend(piece);
            let ends = piece.len() < 255;
            if ends {
                granule = if i < s.headers.len() { 0 } else { at - if last { s.cut } else { 0 } };
            }
            // The first header and the last one each end their page.
            if laces.len() == most || ends && (i == 0 || i + 1 == s.headers.len() || last) {
                let flags = flags | if last && ends { 4 } else { 0 };
                out.push(page(s.serial, out.len() as u32, flags, granule, &laces, &data));
                (laces, data, granule) = (vec![], vec![], -1);
            }
            if laces.is_empty() {
                flags = !ends as u8;
            }
        }
    }
    out
}

fn comments(words: &[&str]) -> Vec<u8> {
    let mut b = [&4u32.to_le_bytes()[..], b"test", &(words.len() as u32).to_le_bytes()].concat();
    words.iter().for_each(|w| b.extend([&(w.len() as u32).to_le_bytes(), w.as_bytes()].concat()));
    b
}
fn noise(rng: &mut Rng, n: u32) -> Vec<u8> {
    (0..n).map(|_| rng.next() as u8).collect()
}
pub fn opus(n: usize, words: &[&str], seed: u32) -> Song {
    let mut rng = Rng::new(seed);
    let head = [&b"OpusHead\x01\x02\x38\x01"[..], &44100u32.to_le_bytes(), &[0, 0, 0]].concat();
    let packets = (0..n).map(|_| {
        let len = 2 + rng.below(700);
        let mut b = noise(&mut rng, len);
        // 20 ms, 10 ms, twice 20 ms, three times 2.5 ms
        let (toc, more, frames) =
            [(0xFC, 9, 960), (0xF4, 9, 480), (0xFD, 9, 1920), (0xE7, 3, 360)][rng.below(4) as usize];
        (b[0], b[1]) = (toc, more);
        (b, frames)
    });
    let packets = packets.collect();
    let headers = vec![head, [b"OpusTags", &comments(words)[..]].concat()];
    Song { serial: seed + 77, headers, packets, first: 0, cut: 200, warm: 3840 }
}
/// `long` says for every mode whether its blocks are long: 256 and 2048.
fn vorbis(n: usize, long: &[bool], words: &[&str], seed: u32) -> Song {
    let mut rng = Rng::new(seed);
    let head = [&b"\x01vorbis\0\0\0\0\x02"[..], &44100u32.to_le_bytes(), &[0; 12], &[0xB8, 1]].concat();
    let mut bits: Vec<u8> = noise(&mut rng, 3003).iter().map(|b| b & 1).collect();
    let mut put = |v: u32, n: usize| (0..n).for_each(|i| bits.push((v >> i) as u8 & 1));
    put(long.len() as u32 - 1, 6);
    for (i, &l) in long.iter().enumerate() {
        put(l as u32, 1);
        put(0, 32);
        put(i as u32 % 2, 8);
    }
    put(1, 1);
    let setup = bits.chunks(8).map(|c| c.iter().enumerate().fold(0, |v, (i, b)| v | b << i));
    let setup = [&b"\x05vorbis"[..], &setup.collect::<Vec<u8>>()].concat();
    let mut before = 0;
    let packets = (0..n).map(|_| {
        let mode = rng.below(long.len() as u32);
        let size = if long[mode as usize] { 2048 } else { 256 };
        let len = 1 + rng.below(300);
        let mut b = noise(&mut rng, len);
        let width = 32 - (long.len() as u32 - 1).leading_zeros();
        b[0] = b[0] << (width + 1) | (mode as u8) << 1;
        let frames = if before == 0 { 0 } else { (before + size) / 4 };
        before = size;
        (b, frames)
    });
    let packets = packets.collect();
    let headers = vec![head, [b"\x03vorbis", &comments(words)[..], &[1]].concat(), setup];
    Song { serial: seed + 99, headers, packets, first: 0, cut: 100, warm: 1 }
}
fn flac_in_ogg(n: u32, more: &[Vec<u8>], seed: u32) -> Song {
    let s = flac::Song::new(flac::CD, n, 0, seed);
    let count = more.len() as u16;
    let head = [&b"\x7FFLAC\x01\0"[..], &count.to_be_bytes(), b"fLaC", &s.info(576, s.total())].concat();
    Song { serial: seed + 55, headers: [&[head], more].concat(), packets: s.frames, first: 0, cut: 0, warm: 0 }
}
pub fn song_list() -> Vec<Song> {
    vec![
        opus(150, &["TITLE=x"], 1),
        vorbis(200, &[false, true], &["TITLE=x"], 2),
        vorbis(200, &[true], &[], 3),
        vorbis(200, &[false, true, true], &[], 4),
        flac_in_ogg(60, &[block(0x84, &comments(&["TITLE=x"]))], 5),
    ]
}
const LAYOUTS: [usize; 4] = [1, 3, 17, 255];

/// The packets have to come out as they went in, from anywhere.
fn same(data: &[u8], songs: &[&Song]) -> Stream {
    let (stream, all) = check(data, songs[0].warm);
    let mut at = 0;
    let mut i = 0;
    for s in songs {
        // All but the packets that lie completely behind the end
        for (b, frames) in &s.packets {
            assert_eq!((all[i].0.at, all[i].0.frames), (at, *frames), "packet {i}");
            assert!(all[i].1 == *b);
            at += *frames as u64;
            i += 1;
        }
        at -= s.cut as u64;
    }
    assert_eq!(i, all.len());
    assert_eq!(stream.frames, Some(at - stream.start as u64));
    stream
}

#[test]
fn every_kind_of_page() {
    for s in song_list() {
        for most in LAYOUTS {
            let stream = same(&pages(&s, most).concat(), &[&s]);
            assert_eq!(stream.start, if stream.codec == Codec::Opus { 312 } else { 0 });
        }
    }
    let s = vorbis(5, &[false, true], &["TITLE=not needed by decoders"], 2);
    let extra = start(&pages(&s, 255).concat()).stream().extra.clone();
    let mut r = ft_base::Rd::new(&extra);
    for want in [&s.headers[0][..], b"\x03vorbis\0\0\0\0\0\0\0\0\x01", &s.headers[2]] {
        let n = r.u32le().unwrap() as usize;
        assert!(r.take(n).unwrap() == want);
    }
    assert_eq!(r.left(), 0);
}

/// A recording that began in the middle of something: positions begin at 0 all the same.
#[test]
fn late_beginning() {
    for mut s in song_list() {
        if s.headers[0].starts_with(b"\x7FFLAC") {
            continue;
        }
        s.first = 1_000_000;
        // With a single page nobody could tell a late beginning from a cut end.
        for most in [1, 3, 17] {
            same(&pages(&s, most).concat(), &[&s]);
        }
    }
}

/// Vorbis can begin before 0. What lies there is not meant to be heard.
#[test]
fn early_beginning() {
    let mut s = vorbis(80, &[true], &[], 3);
    s.first = -700;
    let mut d = start(&pages(&s, 20).concat());
    let all: u64 = s.packets.iter().map(|p| p.1 as u64).sum();
    assert_eq!((d.stream().start, d.stream().frames), (700, Some(all - 800)));
    assert_eq!(walk(&mut *d).len(), 80);
}

/// A film: pages of pictures between those of the sound
#[test]
fn several_at_once() {
    for s in song_list() {
        let picture = Song { serial: 1, headers: vec![b"\x80theora".to_vec(), vec![5; 3000]], ..opus(90, &[], 9) };
        let (a, b) = (pages(&picture, 2), pages(&s, 9));
        let mut data = [&a[0][..], &b[0]].concat();
        let (mut a, mut b) = (a[1..].iter(), b[1..].iter());
        loop {
            let next = [a.next(), b.next(), a.next()];
            next.iter().flatten().for_each(|p| data.extend(*p));
            if next.iter().all(|p| p.is_none()) {
                break;
            }
        }
        same(&data, &[&s]);
    }
}

/// One stream behind the other
#[test]
fn chains() {
    for (i, s) in song_list().into_iter().enumerate() {
        let mut others = [s.clone(), s.clone()];
        for (k, o) in others.iter_mut().enumerate() {
            o.serial = 1000 + k as u32;
            o.packets.truncate(40 + 5 * k);
        }
        let all = [&s, &others[0], &others[1]];
        let data: Vec<u8> = all.iter().flat_map(|s| pages(s, 5).concat()).collect();
        if i == 0 {
            // The frames to skip at the beginning of a later stream are not heard: they lie before its first position.
            let mut d = start(&data);
            let real = |s: &Song| s.packets.iter().map(|p| p.1 as u64).sum::<u64>() - 200 - 312;
            assert_eq!(d.stream().frames, Some(all.iter().map(|s| real(s)).sum()));
            let all = walk(&mut *d);
            assert_eq!(all.len(), 150 + 40 + 45);
            assert!(all.iter().all(|p| p.0.warm_up == (p.0.at + p.0.frames as u64 <= 312 && p.0.at > 5000)));
        } else {
            same(&data, &all);
        }
        // Something else behind it is another song.
        let other = if i == 0 { vorbis(30, &[true], &[], 7) } else { opus(30, &[], 7) };
        same(&[pages(&s, 5).concat(), pages(&other, 5).concat()].concat(), &[&s]);
    }
}

#[test]
fn damaged_places() {
    for s in song_list() {
        let mut p = pages(&s, 4);
        let whole = walk(&mut *start(&p.concat()));
        let n = p.len();
        // A page with a wrong bit, and one that is gone
        let at = p[n / 2].len() - 1;
        p[n / 2][at] ^= 1;
        p.remove(n / 3);
        let data = p.concat();
        let mut d = start(&data);
        let all = walk(&mut *d);
        assert!(all.len() < whole.len() && all.len() + 20 > whole.len());
        // Everything that is left ends where it did.
        let end = |p: &Packet| p.at + p.frames as u64;
        for (q, b) in &all {
            assert!(whole.iter().any(|(p, c)| b == c && end(p) == end(q)), "{q:?}");
        }
        let mut rng = Rng::new(3);
        let mut buf = vec![0; d.stream().packet_bytes as usize];
        for _ in 0..50 {
            let to = rng.below(d.stream().length() as u32) as u64;
            let from = d.seek(to).unwrap();
            let p = d.next(&mut buf).unwrap().unwrap();
            assert!(from <= to && p.at >= from && all.iter().any(|(q, b)| q.at == p.at && b[..] == buf[..p.len]));
        }
    }
}

/// Without a single position on the pages the song still plays; only its length is not known.
#[test]
fn without_positions() {
    let mut s = opus(50, &[], 1);
    s.first = -1 << 40;
    let mut d = start(&pages(&s, 5).concat());
    assert_eq!(d.stream().frames, None);
    assert_eq!(walk(&mut *d).len(), 50);
}

#[test]
fn looks_and_jumps_cost_little() {
    for s in [opus(20_000, &["TITLE=x"], 1), vorbis(20_000, &[false, true], &["TITLE=x"], 1)] {
        let file = File::new(&Arc::new(pages(&s, 40).concat()));
        probe(&mut file.clone(), "").unwrap();
        let look = file.spent();
        assert!(look.0 <= 4 && look.1 <= 200 << 10, "{look:?}");
        let mut d = open(Box::new(file.clone()), "").unwrap();
        file.spent();
        let mut rng = Rng::new(1);
        let mut most = (0, 0);
        for _ in 0..200 {
            d.seek(rng.below(d.stream().length() as u32) as u64).unwrap();
            let (reads, bytes) = file.spent();
            most = (reads.max(most.0), bytes.max(most.1));
        }
        let (size, bytes) = (file.len() >> 20, most.1 >> 10);
        println!("{size} MB: {look:?} for a look, at most {} reads and {bytes} KB for a jump", most.0);
        assert!(most.0 <= 20);
    }
}

fn base64(b: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (0..3).fold(0, |n, i| n << 8 | *c.get(i).unwrap_or(&0) as usize);
        (0..4).for_each(|i| s.push(if i > c.len() { '=' } else { LETTERS[n >> (18 - 6 * i) & 63] as char }));
    }
    s
}
#[test]
fn tags() {
    let image = cover_png;
    let picture = |kind: u32, data: &[u8]| {
        let n = |n: u32| n.to_be_bytes();
        [&n(kind)[..], &n(9), b"image/png", &n(0), &[0; 16], &n(data.len() as u32), data].concat()
    };
    let words: Vec<String> = vec![
        "title=하늘".into(),
        "ARTIST=A".into(),
        "artist=B".into(),
        "R128_TRACK_GAIN=-512".into(),
        format!("LYRICS={}", "la ".repeat(500)),
        format!("COVERART={}", base64(&image(400))),
        format!("METADATA_BLOCK_PICTURE={}", base64(&picture(4, &image(500)))),
        format!("METADATA_BLOCK_PICTURE={}", base64(&picture(3, &image(90_001)))),
        "ALBUM=behind the picture".into(),
    ];
    let words: Vec<&str> = words.iter().map(|w| &w[..]).collect();
    let flac = [block(4, &comments(&words[..5])), block(0x86, &picture(3, &image(90_001)))];
    for (i, s) in
        [opus(50, &words, 1), vorbis(50, &[false, true], &words, 1), flac_in_ogg(50, &flac, 1)].iter().enumerate()
    {
        for most in [7, 255] {
            let f = pages(s, most).concat();
            let info = info(&f);
            assert_eq!([&info.title[..], &info.artist], ["하늘", "A, B"]);
            assert_eq!(info.album, if i < 2 { "behind the picture" } else { "" });
            assert!(info.gain.track.is_some());
            assert_eq!(info.cover.kind, if i < 2 { Wrapping::OggBase64 } else { Wrapping::Ogg });
            assert!(contents(&f, info.cover) == image(90_001));
            assert_eq!(contents(&f, info.lyrics), "la ".repeat(500).as_bytes());
            same(&f, &[s]);
        }
        // The bare picture that old files have
        let f = pages(&opus(9, &words[..6], 1), 30).concat();
        assert!(contents(&f, info(&f).cover) == image(400));
    }
}

pub fn files() -> Vec<Vec<u8>> {
    let cover =
        format!("METADATA_BLOCK_PICTURE={}", base64(&[&[0, 0, 0, 3][..], &[0; 24], &[0, 0, 0, 30], &[7; 30]].concat()));
    let words = ["TITLE=x", &cover, "LYRICS=la la"];
    let small = |mut s: Song| {
        s.packets.iter_mut().for_each(|p| p.0.truncate(20));
        s
    };
    let (a, b) = (small(opus(60, &words, 1)), small(vorbis(60, &[false, true], &words, 2)));
    vec![
        pages(&a, 5).concat(),
        pages(&b, 5).concat(),
        pages(&flac_in_ogg(8, &[block(0x84, &comments(&words))], 5), 5).concat(),
        [pages(&a, 9), pages(&Song { serial: 5, ..a.clone() }, 2)].concat().concat(),
        [pages(&b, 9), pages(&Song { serial: 5, ..b.clone() }, 2)].concat().concat(),
    ]
}

#[test]
fn switch_codec_at_link() {
    let a = pages(&opus(16, &[], 12), 4).concat();
    let mut b = vorbis(12, &[true], &[], 13);
    b.headers[2].truncate(7);
    let both = [&a[..], &pages(&b, 4).concat()].concat();
    assert_eq!(info(&both).ms, info(&a).ms);
}

#[test]
fn damaged_front_in_an_ogg_flac_keeps_the_valid_back() {
    let picture = |kind: u32, data: &[u8]| {
        let n = |n: u32| n.to_be_bytes();
        [&n(kind)[..], &n(9), b"image/png", &n(0), &[0; 16], &n(data.len() as u32), data].concat()
    };
    let back = cover_png(2100);
    let mut short = picture(3, &cover_png(20));
    short.truncate(short.len() - 7);
    let mut linked = picture(3, &back);
    linked[8..11].copy_from_slice(b"-->");
    for front in [picture(3, &[1; 50]), short, linked, vec![0; 3]] {
        let blocks = [block(6, &picture(4, &back)), block(0x86, &front)];
        let music = flac_in_ogg(21, &blocks, 1);
        let data = pages(&music, 4).concat();
        assert!(contents(&data, info(&data).cover) == back);
        same(&data, &[&music]);
    }
}

#[test]
fn coverart_with_line_breaks_in_only_the_middle() {
    let art = cover_png(42_000);
    let mut text = base64(&art);
    text.insert_str(20_000, "\r\n\r\n");
    let field = format!("COVERART={text}");
    let f = pages(&opus(9, &[&field], 1), 7).concat();
    assert!(contents(&f, info(&f).cover) == art);
}

/// The end time on a non-final page is stale, but all packets and checksums are valid.
/// A page can mark missing audio, never give a second packet the preceding packet's start.
#[test]
fn stale_page_clock_and_trimmed_tail() {
    let mut s = opus(0, &[], 72);
    s.packets = vec![(vec![0xfc, 0], 960); 7];
    let mut p = pages(&s, 1);
    p[4] = page(s.serial, 4, 0, 1920, &[2], &[0xfc, 0]);
    let mut d = start(&p.concat());
    assert_eq!(d.stream().frames, Some(7 * 960 - 312 - 200));
    let all = walk(&mut *d);
    assert_eq!(all.len(), 7);
    for (k, (packet, _)) in all.iter().enumerate() {
        assert_eq!(packet.at, k as u64 * 960);
    }
}
