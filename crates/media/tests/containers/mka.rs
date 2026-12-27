// SPDX-License-Identifier: MIT
use super::*;
use ft_media::{Codec, Wrapping};
use ogg::{opus, song_list, Song};

fn elem(id: u32, body: &[u8]) -> Vec<u8> {
    let id = id.to_be_bytes();
    let from = id.iter().position(|&b| b != 0).unwrap();
    let len = if body.len() < 127 {
        vec![0x80 | body.len() as u8]
    } else {
        (1 << 56 | body.len() as u64).to_be_bytes().to_vec()
    };
    [&id[from..], &len, body].concat()
}
fn list(id: u32, parts: &[Vec<u8>]) -> Vec<u8> {
    elem(id, &parts.concat())
}
fn number(id: u32, n: u64) -> Vec<u8> {
    let b = n.to_be_bytes();
    elem(id, &b[(n.leading_zeros() as usize / 8).min(7)..])
}

/// Everything that programs do differently
#[derive(Clone, Copy, Default)]
struct How {
    /// Packets in a block, and how their lengths are written
    lace: usize,
    mode: u8,
    /// Without lengths of clusters, index, and duration, as it is written while it is recorded
    live: bool,
    /// Every packet leaves out its first byte. Then all of them have to begin with the same one.
    strip: bool,
    /// Blocks in groups, with things around them; check sums at the beginning of everything
    rich: bool,
    /// Another track with a picture
    film: bool,
    /// The time of the first block
    from: u64,
}
fn laced(mode: u8, packets: &[&[u8]]) -> Vec<u8> {
    let mut b = vec![packets.len() as u8 - 1];
    for (i, &p) in packets[..packets.len() - 1].iter().enumerate() {
        match (mode, i) {
            (1, _) => {
                b.extend(vec![255; p.len() / 255]);
                b.push((p.len() % 255) as u8);
            }
            (2, _) => assert_eq!(p.len(), packets[i + 1].len()),
            (_, 0) => b.extend((0x4000 | p.len() as u16).to_be_bytes()),
            _ => {
                let by = p.len() as i32 - packets[i - 1].len() as i32 + (1 << 13) - 1;
                b.extend((0x4000 | by as u16).to_be_bytes());
            }
        }
    }
    [b, packets.concat()].concat()
}
fn file(s: &Song, x: How) -> Vec<u8> {
    let (codec, private, rate) = match s.headers[0][1] {
        b'p' => ("A_OPUS", s.headers[0].clone(), 48000.0),
        b'v' => {
            let mut b = vec![2];
            for h in &s.headers[..2] {
                b.extend(vec![255; h.len() / 255]);
                b.push((h.len() % 255) as u8);
            }
            ("A_VORBIS", [b, s.headers.concat()].concat(), 44100.0)
        }
        _ => ("A_FLAC", s.headers[0][9..].to_vec(), 44100.0),
    };
    let vorbis = codec == "A_VORBIS";
    let sum = if x.rich { elem(0xBF, &[1, 2, 3, 4]) } else { vec![] };
    let ms = |at: u64| x.from + (at as f64 * 1000.0 / rate).round() as u64;
    let sound = [elem(0xB5, &f64::to_be_bytes(rate)), number(0x9F, 2)];
    let mut track = vec![number(0xD7, 2), number(0x83, 2), elem(0x86, codec.as_bytes()), list(0xE1, &sound)];
    track.push(elem(0x63A2, &private));
    if x.strip {
        let how = list(0x5034, &[number(0x4254, 3), elem(0x4255, &s.packets[0].0[..1])]);
        track.push(list(0x6D80, &[list(0x6240, &[number(0x5031, 0), how])]));
    }
    let mut tracks = vec![sum.clone()];
    if x.film {
        tracks.push(list(0xAE, &[number(0xD7, 1), number(0x83, 1), elem(0x86, b"V_VP9")]));
    }
    tracks.push(list(0xAE, &track));
    let total: u64 = s.packets.iter().map(|p| p.1 as u64).sum();
    let mut about = vec![sum.clone(), number(0x2AD7B1, 1_000_000), elem(0x7BA9, "눈 오는 밤".as_bytes())];
    if !x.live {
        about.push(elem(0x4489, &f32::to_be_bytes((ms(total - s.cut as u64) - x.from) as f32)));
    }
    let name = |a: &str, b: &str| list(0x67C8, &[elem(0x45A3, a.as_bytes()), elem(0x4487, b.as_bytes())]);
    let album = list(0x63C0, &[number(0x68CA, 50)]);
    let tags = list(
        0x1254_C367,
        &[
            sum.clone(),
            list(0x7373, &[album, name("TITLE", "음반"), name("ARTIST", "모두"), name("TOTAL_PARTS", "12")]),
            list(
                0x7373,
                &[list(0x63C0, &[]), name("artist", "가수"), name("PART_NUMBER", "3"), name("LYRICS", "라라")],
            ),
        ],
    );
    let picture =
        |name: &[u8], b: &[u8]| list(0x61A7, &[elem(0x466E, name), elem(0x4660, b"image/png"), elem(0x465C, b)]);
    let pictures = list(0x1941_A469, &[picture(b"small_cover.png", b"small"), picture(b"cover.png", b"front")]);

    // Clusters of about half a second
    let (mut clusters, mut index) = (vec![], vec![]);
    let (mut blocks, mut begin, mut at) = (vec![], 0, 0);
    let mut i = 0;
    while i < s.packets.len() {
        let n = x.lace.max(1).min(s.packets.len() - i);
        let part = &s.packets[i..i + n];
        // Vorbis counts from where the first block would begin if it made a sound.
        let time = ms(if vorbis && i > 0 { at + 128 } else { at });
        if blocks.is_empty() {
            begin = time;
            blocks.extend([sum.clone(), number(0xE7, time)].concat());
        }
        let bodies: Vec<&[u8]> = part.iter().map(|p| &p.0[x.strip as usize..]).collect();
        let mode = if n > 1 { x.mode } else { 0 };
        let mut b = vec![0x82];
        b.extend(((time - begin) as i16).to_be_bytes());
        b.push(0x80 | mode << 1);
        b.extend(if mode > 0 { laced(mode, &bodies) } else { bodies[0].to_vec() });
        i += n;
        at += part.iter().map(|p| p.1 as u64).sum::<u64>();
        let last = i == s.packets.len();
        if x.film {
            blocks.extend(elem(0xA3, &[&[0x81, 0, 0, 0][..], &[9; 500]].concat()));
        }
        if x.rich || last {
            b[3] &= 0x7F;
            let cut = (s.cut as f64 * 1e9 / rate).round() as u64;
            let cut = if last { number(0x75A2, cut) } else { number(0x9B, 20) };
            blocks.extend(list(0xA0, &[elem(0xA1, &b), cut]));
        } else {
            blocks.extend(elem(0xA3, &b));
        }
        if last || time > begin + 500 {
            let place = clusters.len() as u64;
            index.push((begin, place));
            if x.live {
                clusters.extend([&0x1F43_B675u32.to_be_bytes()[..], &[0xFF], &blocks].concat());
            } else {
                clusters.extend(elem(0x1F43_B675, &blocks));
            }
            blocks.clear();
        }
    }
    let front = [list(0x1549_A966, &about), list(0x1654_AE6B, &tracks)].concat();
    let head = elem(0x1A45_DFA3, &elem(0x4282, b"webm"));
    if x.live {
        return [&head[..], &0x1853_8067u32.to_be_bytes(), &[1], &[0xFF; 7], &front, &tags, &pictures, &clusters]
            .concat();
    }
    // All things behind the clusters, with a table of contents in front whose length is known: numbers of 8 bytes
    let entry =
        |id: u32, at: usize| list(0x4DBB, &[elem(0x53AB, &id.to_be_bytes()), elem(0x53AC, &(at as u64).to_be_bytes())]);
    let table = |at: [usize; 3]| {
        let list = [sum.clone(), entry(0x1C53_BB6B, at[0]), entry(0x1254_C367, at[1]), entry(0x1941_A469, at[2])];
        elem(0x114D_9B74, &list.concat())
    };
    let first = table([0; 3]).len() + front.len();
    let cues: Vec<_> = index
        .iter()
        .map(|&(time, place)| {
            let to = [number(0xF7, 2), number(0xF1, first as u64 + place)];
            list(0xBB, &[number(0xB3, time), list(0xB7, &to)])
        })
        .collect();
    let cues = list(0x1C53_BB6B, &[std::slice::from_ref(&sum), &cues].concat());
    let a = first + clusters.len();
    let table = table([a, a + cues.len(), a + cues.len() + tags.len()]);
    [head, list(0x1853_8067, &[table, front, clusters, cues, tags, pictures])].concat()
}
fn ways() -> Vec<How> {
    let x = How::default();
    vec![
        x,
        How { live: true, ..x },
        How { rich: true, from: 5000, ..x },
        How { lace: 8, mode: 1, ..x },
        How { lace: 5, mode: 3, rich: true, ..x },
        How { lace: 3, mode: 3, live: true, film: true, ..x },
    ]
}
pub fn files() -> Vec<Vec<u8>> {
    let songs = song_list();
    ways().into_iter().enumerate().map(|(i, x)| file(&songs[i % songs.len()], x)).collect()
}

#[test]
fn packets_from_anywhere() {
    for (k, s) in song_list().iter().enumerate() {
        for (j, x) in ways().into_iter().enumerate() {
            println!("song {k}, way {j}");
            let data = file(s, x);
            let (stream, all) = check(&data, s.warm);
            let mut at = 0;
            assert_eq!(all.len(), s.packets.len());
            for ((p, b), (body, frames)) in all.iter().zip(&s.packets) {
                assert!((p.at, p.frames, b) == (at, *frames, body), "{p:?} {at} {frames}");
                at += *frames as u64;
            }
            // FLAC knows it from its own header.
            assert_eq!(stream.frames, Some(at - s.cut as u64 - stream.start as u64));
        }
    }
}
#[test]
fn equal_lengths_and_common_beginnings() {
    let mut s = opus(90, &[], 7);
    let len = s.packets.iter().map(|p| p.0.len()).max().unwrap();
    for (b, frames) in &mut s.packets {
        b.resize(len, 7);
        (b[0], *frames) = (0xFC, 960);
    }
    for (mode, lace) in [(0, 1), (2, 6)] {
        let (_, all) = check(&file(&s, How { mode, lace, strip: true, ..How::default() }), s.warm);
        assert!(all.iter().map(|p| &p.1).eq(s.packets.iter().map(|p| &p.0)));
    }
}
#[test]
fn names_and_pictures() {
    let s = &song_list()[0];
    for x in ways() {
        let data = file(s, x);
        let f = File::new(&Arc::new(data.clone()));
        let i = probe(&mut f.clone(), "a.webm").unwrap();
        let (reads, bytes) = f.spent();
        assert!(reads <= 6 || x.live, "{reads}");
        assert!(bytes < 128 << 10, "{bytes}");
        assert_eq!(
            (&i.title[..], &i.artist[..], &i.album[..], &i.album_artist[..]),
            ("눈 오는 밤", "가수", "음반", "모두")
        );
        assert_eq!((i.track, i.tracks, i.codec, i.rate, i.channels), (3, 12, Some(Codec::Opus), 48000, 2));
        assert_eq!(contents(&data, i.cover), b"front");
        assert_eq!((contents(&data, i.lyrics), i.lyrics.kind), ("라라".into(), Wrapping::Plain));
        let whole: u64 = s.packets.iter().map(|p| p.1 as u64).sum();
        let near = if x.live { 1500 } else { 10 };
        assert!((whole / 48).abs_diff(i.ms as u64) < near + 7, "{} {}", i.ms, whole / 48);
    }
}
#[test]
fn holes() {
    let s = opus(150, &[], 8);
    for live in [false, true] {
        let data = file(&s, How { live, ..How::default() });
        let whole = walk(&mut *start(&data));
        let mut broken = data.clone();
        broken[data.len() / 2..data.len() / 2 + 3000].fill(0x55);
        let some = walk(&mut *start(&broken));
        assert!(some.len() < whole.len() && some.len() > whole.len() * 2 / 3, "{} of {}", some.len(), whole.len());
        // What comes behind the hole is where it was.
        let same = some.iter().filter(|p| whole.contains(p)).count();
        assert!(same >= some.len() - 12, "{same} of {}", some.len());
        // A file that is cut off ends there.
        let some = walk(&mut *start(&data[..data.len() / 2]));
        assert!(whole.starts_with(&some) && some.len() > 50);
    }
    let none = file(&s, How::default()).iter().map(|&b| if b == 0xAE { 0xAF } else { b }).collect::<Vec<_>>();
    assert!(open(Box::new(Arc::new(none)), "").is_err());
}
#[test]
fn damage_matroska() {
    torture(&files(), 1500, 9);
}

/// tools/clips/mka.py makes them. Every codec, with the ends as exact as FFmpeg writes them.
#[test]
#[ignore = "needs ~/ctr/clips/mka"]
fn made_by_ffmpeg() {
    let folder = format!("{}/ctr/clips/mka", std::env::var("HOME").unwrap());
    if !std::path::Path::new(&folder).is_dir() {
        std::eprintln!("skipped: missing synthetic clips in {folder}");
        return;
    }
    let (cd, dat) = (Some(1_034_441), Some(1_125_922));
    for (name, codec, start, frames, warm) in [
        ("opus.webm", Codec::Opus, 312, dat, 3840),
        ("opus.mka", Codec::Opus, 312, dat, 3840),
        ("dash.webm", Codec::Opus, 312, dat, 3840),
        ("live.webm", Codec::Opus, 312, dat, 3840),
        ("film.webm", Codec::Opus, 312, dat, 3840),
        // The end of these two is not written.
        ("vorbis.webm", Codec::Vorbis, 0, Some(1_034_816), 1),
        ("pipe.mka", Codec::Vorbis, 0, Some(1_034_816), 1),
        ("aac.mka", Codec::Aac, 1024, None, 1024),
        ("mp3.mka", Codec::Mp3, 1105, cd, 9 * 1152),
        ("mp2.mka", Codec::Mp3, 481, None, 1152),
        ("flac.mka", Codec::Flac, 0, cd, 0),
        ("alac.mka", Codec::Alac, 0, cd, 0),
        ("ac3.mka", Codec::Ac3, 256, Some(1_127_168), 1536),
        ("eac3.mka", Codec::Eac3, 256, Some(1_127_168), 1536),
        ("s16.mka", Codec::Pcm, 0, cd, 0),
        ("s16be.mka", Codec::Pcm, 0, cd, 0),
        ("s24.mka", Codec::Pcm, 0, cd, 0),
        ("f32.mka", Codec::Pcm, 0, cd, 0),
    ] {
        let data = std::fs::read(format!("{folder}/{name}")).unwrap();
        if !codec.available() {
            assert!(matches!(open(Box::new(Arc::new(data)), name), Err(ft_base::Error::Unsupported(_))));
            continue;
        }
        let (s, _) = check(&data, warm);
        assert_eq!((s.codec, s.start, s.frames), (codec, start, frames), "{name}");
        let f = File::new(&Arc::new(data.clone()));
        let i = probe(&mut f.clone(), name).unwrap();
        assert!(f.spent().0 <= 2 || s.frames.is_some(), "{name}");
        assert!(i.ms.abs_diff(23_457) < 600, "{name}: {}", i.ms);
    }
}
