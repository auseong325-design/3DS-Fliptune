// SPDX-License-Identifier: MIT
//! Made-up files of the kinds that people really have: sound that is cut anywhere, several frames in a packet, plain values,
//! packets that were made smaller, FLV and IVF.
use ft_media::{Codec, Demux};
use ft_video::{
    reel::{Link, Reel},
    Film, Kind, Sound, Video,
};
use std::sync::{atomic::Ordering::Relaxed, Arc, Mutex};

mod made;
use made::*;

/// Two seconds of pictures, and this sound in front of them in pieces of `cut` bytes, `rate` bytes a second
fn film(format: &[u8], rate: u32, sound: &[u8], cut: usize, kind: &[u8; 4], pictures: u32) -> Vec<u8> {
    let head = |what: &[u8], scale, rate, len, unit| {
        chunk(b"strh", &[what.to_vec(), words(&[0, 0, 0, 0, scale, rate, 0, len, 0, 0, unit, 0, 0])].concat())
    };
    let list = |name: &[u8], parts: &[Vec<u8>]| chunk(b"LIST", &[name.to_vec(), parts.concat()].concat());
    let video = [words(&[40, 320, 240u32.wrapping_neg(), 24 << 16 | 1]), kind.to_vec(), words(&[0; 5])].concat();
    let streams = [
        list(b"strl", &[head(b"vids", 1, FPS, pictures, 0), chunk(b"strf", &video)]),
        list(b"strl", &[head(b"auds", 1, rate, sound.len() as u32, 1), chunk(b"strf", format)]),
    ];
    let (mut movi, mut sound) = (Vec::new(), sound.chunks(cut));
    for i in 0..pictures {
        let mut p = vec![0xff, 0xd8];
        p.extend(i.to_le_bytes());
        movi.extend(sound.next().map(|s| chunk(b"01wb", &[s, &vec![0; s.len() % 2]].concat()[..s.len()])));
        if movi.last().is_some_and(|c| c.len() % 2 == 1) {
            movi.push(vec![0])
        }
        movi.push(chunk(b"00dc", &p));
    }
    chunk(b"RIFF", &[b"AVI ".to_vec(), list(b"hdrl", &streams), list(b"movi", &movi)].concat())
}
fn wave(tag: u16, channels: u16, rate: u32, block: u16, bits: u16) -> Vec<u8> {
    let mut b = words(&[tag as u32 | (channels as u32) << 16, rate, rate * block as u32, block as u32]);
    b[14..16].copy_from_slice(&bits.to_le_bytes());
    b
}
fn open(b: Vec<u8>, name: &str) -> Box<dyn Demux> {
    Sound::open(Box::new(Bytes(b)), name, 0).unwrap()
}
fn all(s: &mut Box<dyn Demux>) -> Vec<(u64, Vec<u8>)> {
    let mut b = vec![0; 65_536];
    std::iter::from_fn(|| s.next(&mut b).unwrap().map(|p| (p.at, b[..p.len].to_vec()))).collect()
}
/// Programs of old cut MP3 where the time was up, not where a frame ends.
#[test]
fn frames_that_are_cut() {
    // 128 kbit/s, 32 kHz: 576 bytes, 36 ms. In each of them stands something that looks like another one.
    let frames: Vec<Vec<u8>> = (0..100u8)
        .map(|i| {
            let mut f = vec![i; 576];
            f[..4].copy_from_slice(&[0xff, 0xfb, 0x98, 0xc4]);
            f[100 + i as usize..][..4].copy_from_slice(&[0xff, 0xfb, 0x98, 0xc4]);
            f
        })
        .collect();
    let bytes = frames.concat();
    for cut in [7001, 576, 16_001, 333] {
        let mut s = open(film(&wave(0x55, 2, 32_000, 1, 0), 16_000, &bytes, cut, b"XVID", 200), "a.avi");
        let got = all(&mut s);
        assert_eq!(got.len(), 100, "{cut}");
        for (i, (at, b)) in got.iter().enumerate() {
            assert_eq!(*b, frames[i], "{cut} {i}");
            assert!((i as u64 * 1152).abs_diff(*at) < 100, "{cut} {i} {at}");
        }
        for ms in [0u64, 500, 1_700, 3_000] {
            let to = ms * 32;
            let first = s.seek(to).unwrap();
            let got = all(&mut s);
            assert!(got.iter().all(|(_, b)| b.len() == 576 && frames.contains(b)), "{cut} {ms}");
            assert!(
                first <= to && got[0].0 <= to && got[0].0.abs_diff(got[0].1[9] as u64 * 1152) < 1_300,
                "{cut} {ms}"
            );
            assert_eq!(got.last().unwrap().1, frames[99]);
        }
    }
}
/// Cameras write a second of plain sound at once, more than a packet may have.
#[test]
fn a_second_at_once() {
    let bytes: Vec<u8> = (0..88_200 * 3u32).flat_map(|i| (i as u16).to_le_bytes()).collect();
    let mut s = open(film(&wave(1, 2, 44_100, 4, 16), 176_400, &bytes, 176_400, b"MJPG", 100), "a.avi");
    assert_eq!(all(&mut s).iter().flat_map(|p| p.1.clone()).collect::<Vec<_>>(), bytes);
    assert!(s.seek(50_000).unwrap() <= 50_000);
    let got = all(&mut s);
    let first = u16::from_le_bytes([got[0].1[0], got[0].1[1]]) as u64;
    assert!(
        (44_100..50_000).contains(&(got[0].0 + 88)) && (got[0].0 + 88) * 2 % 65_536 == first,
        "{} {first}",
        got[0].0
    );
}
/// Blocks of ADPCM become values of 16 bits.
#[test]
fn blocks_are_unpacked() {
    let block = [100u8, 0, 0, 0, 0, 0, 0, 0];
    let mut s = open(film(&wave(0x11, 1, 8_000, 8, 4), 8_000, &block.repeat(50), 24, b"MJPG", 50), "a.avi");
    let got = all(&mut s);
    assert_eq!((got.len(), got[0].1.len(), &got[0].1[..2]), (50, 18, &[100u8, 0][..]));
}
/// A picture that comes too late is not even decoded when no other one needs it.
#[test]
fn late_pictures_cost_nothing() {
    let (link, seen) = (Arc::new(Link::default()), Arc::new(Mutex::new(Seen { cost: 1, ..Seen::default() })));
    let lamp = Made { seen: seen.clone(), ..Made::default() };
    let b = film(&wave(1, 1, 8_000, 1, 8), 8_000, &[0; 8_000], 800, b"MJPG", 200);
    let mut reel = Reel::open(link.clone(), Bytes(b), "a.avi", lamp, false, 1 << 20, false).unwrap();
    assert!(link.go(0, false, 0));
    for i in 0..4_000 {
        reel.step();
        // the sound is always 5 seconds ahead of what can be decoded
        if link.take().is_some() || i % 20 == 0 {
            link.at(7_000);
        }
    }
    let (work, lost) = (seen.lock().unwrap().sent, link.lost.load(Relaxed));
    assert!(work < 60 && lost > 100 && work + lost >= 170, "{work} decoded, {lost} left out");
}

fn atom(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    [&((8 + data.len()) as u32).to_be_bytes()[..], tag, data].concat()
}
fn big(n: &[u32]) -> Vec<u8> {
    n.iter().flat_map(|n| n.to_be_bytes()).collect()
}
/// MP4 with one picture and a track of sound: its description, the samples (size and count), and all bytes in one chunk
fn mp4(kind: &[u8; 4], bits: u16, rate: u32, size: u32, count: u32, each: u32, bytes: &[u8]) -> Vec<u8> {
    let mut picture = vec![0; 78];
    picture[24..28].copy_from_slice(&[1, 144, 0, 240]);
    let mut sound = vec![0; 28];
    sound[17] = 2;
    sound[18..20].copy_from_slice(&bits.to_be_bytes());
    sound[24..26].copy_from_slice(&(rate as u16).to_be_bytes());
    let track = |what: &[u8; 4], entry: Vec<u8>, scale, times: [u32; 2], size, at| {
        let table = [
            atom(b"stsd", &[big(&[0, 1]), entry].concat()),
            atom(b"stts", &big(&[0, 1, times[0], times[1]])),
            atom(b"stsz", &big(&[0, size, times[0]])),
            atom(b"stsc", &big(&[0, 1, 1, times[0], 1])),
            atom(b"stco", &big(&[0, 1, at])),
        ];
        let hdlr = atom(b"hdlr", &[big(&[0, 0]), what.to_vec(), big(&[0; 3])].concat());
        let mdhd = atom(b"mdhd", &big(&[0, 0, 0, scale, times[0] * times[1], 0]));
        atom(b"trak", &atom(b"mdia", &[mdhd, hdlr, atom(b"minf", &atom(b"stbl", &table.concat()))].concat()))
    };
    let mdat = [&[1, 2, 3, 4], bytes].concat();
    let tracks = [
        track(b"vide", atom(b"s263", &picture), 1, [1, 4], 4, 8),
        track(b"soun", atom(kind, &sound), rate, [count, each], size, 12),
    ];
    [atom(b"mdat", &mdat), atom(b"moov", &tracks.concat())].concat()
}
/// Phones put several frames of AMR into one packet, and say two channels where there is one.
#[test]
fn what_phones_record() {
    let frames: Vec<u8> = (0..20u8).flat_map(|i| [vec![0x3c], vec![i; 31]].concat()).collect();
    let mut s = open(mp4(b"samr", 16, 8_000, 32 * 5, 4, 800, &frames), "a.3gp");
    assert_eq!((s.stream().codec, s.stream().rate, s.stream().channels), (Codec::AmrNb, 8_000, 1));
    let got = all(&mut s);
    assert_eq!(got.len(), 20);
    assert!(got
        .iter()
        .enumerate()
        .all(|(i, (at, b))| b.len() == 32 && b[1] == i as u8 && at.abs_diff(i as u64 * 160) < 20));
}
/// QuickTime counts every value as a sample, and says that each is one byte long.
#[test]
fn plain_sound_of_quicktime() {
    let bytes: Vec<u8> = (0..4_100_000u32).flat_map(|i| [(i >> 8) as u8, i as u8]).collect();
    let mut b = mp4(b"twos", 8, 22_050, 1, 4_100_000, 1, &bytes);
    let mut s = open(b.clone(), "a.mov");
    assert!(s.stream().pcm.unwrap().big_endian);
    assert_eq!(all(&mut s).iter().map(|p| p.1.len()).sum::<usize>(), bytes.len());
    s.seek(1_000_000).unwrap();
    let got = all(&mut s);
    let value = u16::from_be_bytes([got[0].1[0], got[0].1[1]]);
    assert!((value as i32 - (got[0].0 + 44) as u16 as i32).abs() < 3, "{value} {}", got[0].0);
    // the sound of this one nobody can play: the film is seen, and says so
    let at = b.windows(4).position(|x| x == b"twos").unwrap();
    b[at..at + 4].copy_from_slice(b"what");
    let f = Film::open(Bytes(b), "a.mov").unwrap();
    assert_eq!(f.info().tracks[1].kind, Kind::Mute);
}

fn el(id: u32, data: &[u8]) -> Vec<u8> {
    let id = id.to_be_bytes();
    let from = id.iter().position(|b| *b != 0).unwrap();
    [&id[from..], &(0x1000_0000 | data.len() as u32).to_be_bytes(), data].concat()
}
fn mkv(name: &str, packed: Vec<u8>, packets: &[Vec<u8>]) -> Vec<u8> {
    let track = |no: u8, kind: u8, name: &str, more: Vec<u8>| {
        el(0xae, &[el(0xd7, &[no]), el(0x83, &[kind]), el(0x86, name.as_bytes()), more].concat())
    };
    let size = el(0xe0, &[el(0xb0, &[1, 64]), el(0xba, &[240])].concat());
    let rate = el(0xe1, &[el(0xb5, &32_000f32.to_be_bytes()), el(0x9f, &[2])].concat());
    let kind = if name.starts_with('S') { 17 } else { 2 };
    let tracks = [track(1, 1, "V_MPEG1", size), track(2, kind, name, [rate, packed].concat())].concat();
    let mut blocks = el(0xe7, &[0]);
    for (i, p) in packets.iter().enumerate() {
        blocks.extend(el(0xa3, &[&[0x81, 0, i as u8 * 36, 128, 0, 0, 1, 0][..], &[i as u8]].concat()));
        blocks.extend(el(0xa3, &[&[0x82, 0, i as u8 * 36, 128][..], p].concat()));
    }
    [
        el(0x1a45dfa3, &[]),
        el(0x18538067, &[el(0x1549a966, &[]), el(0x1654ae6b, &tracks), el(0x1f43b675, &blocks)].concat()),
    ]
    .concat()
}
fn encoding(kind: u8, settings: &[u8]) -> Vec<u8> {
    let how =
        el(0x5034, &[el(0x4254, &[kind]), if settings.is_empty() { vec![] } else { el(0x4255, settings) }].concat());
    el(0x6d80, &el(0x6240, &[el(0x5032, &[1]), how].concat()))
}
/// A program that many used leaves out what all packets begin with, and packs the words.
#[test]
fn packets_made_smaller() {
    let frames: Vec<Vec<u8>> = (0..5u8).map(|i| [vec![0xff, 0xfb, 0x98, 0xc4], vec![i; 572]].concat()).collect();
    let short: Vec<Vec<u8>> = frames.iter().map(|f| f[2..].to_vec()).collect();
    let mut s = open(mkv("A_MPEG/L3", encoding(3, &[0xff, 0xfb]), &short), "a.mkv");
    assert_eq!(all(&mut s).into_iter().map(|p| p.1).collect::<Vec<_>>(), frames);

    let text = b"Hello";
    let sum = text.iter().fold((1u32, 0u32), |(a, b), &x| (a + x as u32, b + a + x as u32));
    let mut zip = vec![0x78, 1, 1, 5, 0, 250, 255];
    zip.extend(text);
    zip.extend(((sum.1) << 16 | sum.0).to_be_bytes());
    let mut f = Film::open(Bytes(mkv("S_TEXT/UTF8", encoding(0, &[]), &[zip])), "a.mkv").unwrap();
    let mut b = Vec::new();
    while f.packet(&mut b).unwrap().unwrap().track != 1 {}
    assert_eq!(b, text);

    let f = Film::open(Bytes(mkv("A_ATRAC/AT1", vec![], &[vec![0; 9]])), "a.mkv").unwrap();
    assert_eq!(f.info().tracks[1].kind, Kind::Mute);
}

fn tag(kind: u8, ms: u32, data: &[u8]) -> Vec<u8> {
    let (n, t) = ((data.len() as u32).to_be_bytes(), ms.to_be_bytes());
    let end = (11 + data.len() as u32).to_be_bytes();
    [&[kind], &n[1..], &t[1..], &t[..1], &[0; 3], data, &end].concat()
}
/// FLV has no list of its places: they are found by halving, in a file whose packets look like others inside.
#[test]
fn flv() {
    let spark = |i: u32| {
        let key = i.is_multiple_of(50);
        // start, version, number, size 5 (320x240), whole or not
        let no = i as u8;
        let mut b =
            vec![if key { 0x12 } else { 0x22 }, 0, 0, 0x80 | no >> 6, no << 2 | 2, if key { 0x80 } else { 0xa0 }];
        b.extend(tag(9, 77, &[1; 40]));
        b.resize(900, 0);
        b.extend(i.to_le_bytes());
        b
    };
    let mut b = b"FLV\x01\x05\0\0\0\x09\0\0\0\0".to_vec();
    b.extend(tag(18, 0, b"\x02\0\x0aonMetaData\x08\0\0\0\x01\0\x08duration\0\x40\x59\0\0\0\0\0\0\0\0\x09"));
    for i in 0..2_500 {
        b.extend(tag(8, i * 40, &[&[0x2f, 0xff, 0xfb, 0x98, 0xc4][..], &i.to_le_bytes(), &[0; 568]].concat()));
        b.extend(tag(9, i * 40, &spark(i)));
    }
    let mut f = Film::open(Bytes(b.clone()), "a.flv").unwrap();
    assert_eq!((f.info().video(), f.info().width, f.info().height), (Some(Video::Flv1), 320, 240));
    assert_eq!((f.info().duration, f.info().tracks[1].rate), (100_000_000, 32_000));
    let mut data = Vec::new();
    for to in [0, 50_000_000, 3_000_000, 99_999_000, 61_234_567, 61_999_999] {
        let key = f.seek(to).unwrap();
        assert_eq!(key, to / 2_000_000 * 2_000_000);
        let p = std::iter::from_fn(|| f.packet(&mut data).unwrap()).find(|p| p.track == 0).unwrap();
        assert!(p.key && p.pts == key && data.ends_with(&((key / 40_000) as u32).to_le_bytes()));
    }
    let mut s = open(b, "a.flv");
    let first = s.seek(32_000 * 70).unwrap();
    assert!((32_000 * 70 - 5_000..=32_000 * 70).contains(&first));
}
#[test]
fn ivf() {
    let mut b = b"DKIF\0\0\x20\0VP80\x40\x01\xf0\0".to_vec();
    b.extend(words(&[25, 1, 100, 0]));
    for i in 0..100u32 {
        b.extend(words(&[5, i, 0]));
        b.extend([!i.is_multiple_of(10) as u8, i as u8, 0, 0, 0]);
    }
    let mut f = Film::open(Bytes(b), "a.ivf").unwrap();
    assert_eq!((f.info().width, f.info().height, f.info().duration), (320, 240, 4_000_000));
    assert_eq!(f.seek(2_100_000).unwrap(), 2_000_000);
    let mut data = Vec::new();
    assert_eq!((f.packet(&mut data).unwrap().unwrap().pts, data[1]), (2_000_000, 50));
}
/// How many pictures there are in a second: MPEG files do not say it for H.264, and packets do not come in the order of their times.
#[test]
fn the_pace_of_pictures_that_look_ahead() {
    let ue = |bits: &mut String, n: u32| {
        let b = format!("{:b}", n + 1);
        bits.push_str(&"0".repeat(b.len() - 1));
        bits.push_str(&b);
    };
    // 320 x 240, four pictures to look at
    let mut set = String::new();
    for n in [0, 0, 2, 4] {
        ue(&mut set, n);
    }
    set.push('0');
    for n in [19, 14] {
        ue(&mut set, n);
    }
    set.push_str("11001");
    let set: Vec<u8> = (0..set.len().div_ceil(8))
        .map(|i| u8::from_str_radix(&format!("{:0<8}", &set[i * 8..set.len().min(i * 8 + 8)]), 2).unwrap())
        .collect();
    for order in [&[1][..], &[2, 1], &[4, 1, 2, 3], &[4, 2, 1, 3], &[8, 4, 2, 1, 3, 6, 5, 7]] {
        for pace in [24, 25, 30, 50, 60] {
            let mut film = vec![0, 0, 1, 0xba, 0x44, 0, 4, 0, 4, 1, 0, 0, 3, 0xf8];
            for i in 0..80 {
                let n = if i == 0 { 0 } else { (i - 1) / order.len() * order.len() + order[(i - 1) % order.len()] };
                let t = 90_000 + n as u32 * 90_000 / pace;
                let mut b = vec![0, 0, 1, 9, 16];
                if i == 0 {
                    b.extend([0, 0, 1, 0x67, 66, 0, 30]);
                    b.extend(&set);
                }
                b.extend([0, 0, 1, if i == 0 { 0x65 } else { 0x41 }, 0x88]);
                b.resize(600, 7);
                film.extend([0, 0, 1, 0xe0]);
                film.extend((b.len() as u16 + 8).to_be_bytes());
                film.extend([0x80, 0x80, 5, 0x21 | (t >> 29) as u8 & 14]);
                film.extend((((t >> 15) as u16) << 1 | 1).to_be_bytes());
                film.extend(((t as u16) << 1 | 1).to_be_bytes());
                film.extend(b);
            }
            let film = Film::open(film.as_slice(), "a.mpg").unwrap();
            let i = film.info();
            assert_eq!((i.video(), i.width, i.height), (Some(Video::H264), 320, 240));
            assert_eq!((i.fps.0 + i.fps.1 / 2) / i.fps.1, pace, "{order:?}");
        }
    }
}

#[test]
fn a_missing_sound_decoder_keeps_the_picture() {
    let bytes = mkv("A_EAC3", vec![], &[vec![0; 32]]);
    let film = Film::open(Bytes(bytes), "one.mkv").unwrap();
    assert_eq!(film.info().video(), Some(Video::Mpeg1));
    let track = &film.info().tracks[1];
    assert_eq!(track.kind, if ft_media::ALL_CODECS { Kind::Sound(Codec::Eac3) } else { Kind::Mute });
    assert_eq!(track.audio_stream().is_ok(), ft_media::ALL_CODECS);
}

#[test]
#[ignore = "needs codec/video/samples.py"]
fn edition_samples() {
    let root = std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("ctr/codec/samples/film");
    for (name, video) in [
        ("V-codecs_WMV9_wmv3.avi", Video::Wmv3),
        ("V-codecs_WVC1_glitch-ffvc1.avi", Video::Vc1),
        ("game-formats_moflex_B7.moflex", Video::Mobiclip),
    ] {
        let film = Film::open(Bytes(std::fs::read(root.join(name)).unwrap()), name).unwrap();
        let info = film.info();
        assert_eq!(info.video(), Some(video), "{name}");
        assert_eq!(video.software(), ft_media::ALL_CODECS);
        if video == Video::Mobiclip {
            assert_eq!(info.tracks.iter().any(|t| matches!(t.kind, Kind::Sound(_))), ft_media::ALL_CODECS);
        }
        if !ft_media::ALL_CODECS {
            for new in [false, true] {
                assert_eq!(info.plan(new, new).plan, ft_video::can::Plan::Refuse);
            }
        }
    }
}
