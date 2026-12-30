// SPDX-License-Identifier: MIT
use super::*;
use ft_media::{Codec, Wrapping};

fn atom(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    [&(body.len() as u32 + 8).to_be_bytes(), &kind[..], &body].concat()
}
fn be(n: &[u32]) -> Vec<u8> {
    n.iter().flat_map(|n| n.to_be_bytes()).collect()
}
/// A number whose width the version decides
fn wide(v: u32, n: u64) -> Vec<u8> {
    if v == 1 {
        n.to_be_bytes().to_vec()
    } else {
        (n as u32).to_be_bytes().to_vec()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sound {
    Aac,
    HeAac,
    Alac,
    Mp3,
    Opus,
    Flac,
    Amr,
    Dolby,
    DolbyPlus,
}
#[derive(Clone)]
struct Song {
    sound: Sound,
    scale: u32,
    /// Bytes and length of every packet
    packets: Vec<(Vec<u8>, u32)>,
}
fn song(sound: Sound, n: usize, seed: u32) -> Song {
    let mut rng = Rng::new(seed);
    let packets = (0..n).map(|_| {
        let mut b: Vec<u8> = (0..1 + rng.below(if n > 1000 { 3 } else { 60 })).map(|_| rng.next() as u8).collect();
        let long = match sound {
            Sound::Aac => 1024,
            Sound::HeAac => 1024,
            Sound::Alac => 4096,
            Sound::Mp3 => 1152,
            Sound::Flac => 1000 + rng.below(3) * 500,
            Sound::Amr => 160 * (1 + rng.below(50)),
            Sound::Dolby | Sound::DolbyPlus => 1536,
            Sound::Opus => {
                let short = rng.below(4) == 0;
                b[0] = if short { 0xF4 } else { 0xFC };
                if short {
                    480
                } else {
                    960
                }
            }
        };
        (b, long)
    });
    let scale = [44100, 22050, 44100, 44100, 48000, 44100, 8000, 48000, 48000][sound as usize];
    Song { sound, scale, packets: packets.collect() }
}

#[derive(Clone)]
struct Shape {
    /// The index before the sound
    front: bool,
    /// Numbers of 64 bits where there is a choice
    v: u32,
    co64: bool,
    /// Bits for the size of a packet
    bits: u32,
    /// Packets in the chunks, again and again
    chunks: Vec<usize>,
    quicktime: bool,
    /// A film: another track in front, its data between those of the sound
    film: bool,
    edits: Vec<(u32, i32)>,
    items: Vec<Vec<u8>>,
    /// The time ends so many units before the end of the last packet.
    roll: Vec<u8>,
    short: u32,
}
impl Default for Shape {
    fn default() -> Self {
        Shape {
            front: false,
            v: 0,
            co64: false,
            bits: 32,
            chunks: vec![5],
            quicktime: false,
            film: false,
            edits: vec![],
            items: vec![],
            roll: vec![],
            short: 0,
        }
    }
}

fn description(s: &Song, quicktime: bool) -> Vec<u8> {
    let esds = |object: u8, more: &[u8]| {
        let own = if more.is_empty() { vec![] } else { [&[5, 0x80, 0x80, 0x80, more.len() as u8], more].concat() };
        let four = [&[4, 13 + own.len() as u8, object, 0x15, 0, 0, 0, 0, 1, 0xF4, 0, 0, 1, 0xF4, 0][..], &own].concat();
        atom(b"esds", &[&[0; 4], &[3, 3 + four.len() as u8, 0, 1, 0], &four])
    };
    let (kind, inside) = match s.sound {
        Sound::Aac => (b"mp4a", esds(0x40, &[0x12, 0x10])),
        Sound::HeAac => (b"mp4a", esds(0x40, &[0x2B, 0x92, 0x08, 0])),
        Sound::Mp3 => (b"mp4a", esds(0x6B, &[])),
        Sound::Alac => {
            let cookie = [&be(&[4096])[..], &[0, 16, 40, 10, 14, 2, 0, 255], &be(&[8000, 128_000, 44100])].concat();
            (b"alac", atom(b"alac", &[&[0; 4], &cookie]))
        }
        Sound::Opus => (b"Opus", atom(b"dOps", &[&[0, 2, 1, 56], &be(&[48000]), &[0, 0, 0]])),
        Sound::Amr => (b"samr", atom(b"damr", &[b"FFMP\0\x81\xFF\0\x01"])),
        // 48000 Hz, 5.1
        Sound::Dolby => (b"ac-3", atom(b"dac3", &[&[0x10, 0x3D, 0xE0]])),
        Sound::DolbyPlus => (b"ec-3", atom(b"dec3", &[&[7, 0, 0x20, 0x0F, 0]])),
        Sound::Flac => {
            (b"fLaC", atom(b"dfLa", &[&[0; 4], &[0x80, 0, 0, 34], &flac::streaminfo(4608, 44100, 2, 16, 0)]))
        }
    };
    let entry =
        [&[0; 6][..], &[0, 1], &[0, quicktime as u8], &[0; 6], &[0, 2, 0, 16, 0, 0, 0, 0], &be(&[s.scale << 16])]
            .concat();
    if quicktime {
        let wave = atom(b"wave", &[&atom(b"frma", &[kind]), &atom(kind, &[&[0; 4]]), &inside, &be(&[8, 0])]);
        return atom(kind, &[&entry, &[0; 16], &wave]);
    }
    atom(kind, &[&entry, &atom(b"free", &[&[0; 3]]), &inside])
}

fn track(s: &Song, x: &Shape, chunks: &[(u64, usize)], id: u32) -> Vec<u8> {
    let v = x.v;
    let all: u64 = s.packets.iter().map(|p| p.1 as u64).sum::<u64>() - x.short as u64;
    let mut stts: Vec<[u32; 2]> = vec![];
    let n = s.packets.len();
    for (i, p) in s.packets.iter().enumerate() {
        let long = p.1 - if i + 1 == n { x.short } else { 0 };
        match stts.last_mut() {
            Some(r) if r[1] == long => r[0] += 1,
            _ => stts.push([1, long]),
        }
    }
    let mut stsc: Vec<[u32; 3]> = vec![];
    for (i, c) in chunks.iter().enumerate() {
        if stsc.last().is_none_or(|r| r[1] != c.1 as u32) {
            stsc.push([i as u32 + 1, c.1 as u32, 1]);
        }
    }
    let sizes: Vec<u32> = s.packets.iter().map(|p| p.0.len() as u32).collect();
    let sizes = match x.bits {
        0 => atom(b"stsz", &[&be(&[0, sizes[0], n as u32])]),
        32 => atom(b"stsz", &[&be(&[0, 0, n as u32]), &be(&sizes)]),
        bits => {
            let b: Vec<u8> = match bits {
                16 => sizes.iter().flat_map(|&n| (n as u16).to_be_bytes()).collect(),
                8 => sizes.iter().map(|&n| n as u8).collect(),
                _ => sizes.chunks(2).map(|n| (n[0] << 4 | n.get(1).unwrap_or(&0)) as u8).collect(),
            };
            atom(b"stz2", &[&be(&[0, bits, n as u32]), &b])
        }
    };
    let places: Vec<u8> = chunks.iter().flat_map(|c| wide(x.co64 as u32, c.0)).collect();
    let places = atom(if x.co64 { b"co64" } else { b"stco" }, &[&be(&[0, chunks.len() as u32]), &places]);
    let [stts_n, stsc_n] = [stts.len() as u32, stsc.len() as u32];
    let stbl = atom(
        b"stbl",
        &[
            &atom(b"stsd", &[&be(&[0, 1]), &description(s, x.quicktime)]),
            &atom(b"stts", &[&be(&[0, stts_n]), &be(&stts.concat())]),
            &atom(b"stsc", &[&be(&[0, stsc_n]), &be(&stsc.concat())]),
            &x.roll,
            &sizes,
            &places,
        ],
    );
    let times = [wide(v, 0), wide(v, 0)].concat();
    let edits: Vec<u8> = x
        .edits
        .iter()
        .flat_map(|&(n, at)| [wide(v, n as u64), wide(v, at as i64 as u64), be(&[1 << 16])].concat())
        .collect();
    let mdia = atom(
        b"mdia",
        &[
            &atom(b"mdhd", &[&be(&[v << 24]), &times, &be(&[s.scale]), &wide(v, all), &[0; 4]]),
            &atom(b"hdlr", &[&be(&[0, 0]), b"soun", &[0; 13]]),
            &atom(b"minf", &[&atom(b"smhd", &[&[0; 8]]), &stbl]),
        ],
    );
    let tkhd = atom(b"tkhd", &[&be(&[v << 24]), &times, &be(&[id, 0]), &wide(v, 0), &[0; 60]]);
    let edts = atom(b"edts", &[&atom(b"elst", &[&be(&[v << 24, x.edits.len() as u32]), &edits])]);
    atom(b"trak", &[&tkhd, if x.edits.is_empty() { &[] } else { &edts }, &mdia])
}
/// The film scale is 1000.
fn index(x: &Shape, tracks: &[Vec<u8>], more: &[u8]) -> Vec<u8> {
    let (v, ilst) = (x.v, atom(b"ilst", &[&x.items.concat()]));
    let hdlr = atom(b"hdlr", &[&be(&[0, 0]), b"mdirappl", &[0; 9]]);
    let meta = atom(b"meta", &[if x.quicktime { &[] } else { &[0; 4] }, &hdlr, &ilst]);
    let mvhd = atom(b"mvhd", &[&be(&[v << 24]), &wide(v, 0), &wide(v, 0), &be(&[1000]), &wide(v, 0), &[0; 80]]);
    atom(b"moov", &[&mvhd, &tracks.concat(), more, &atom(b"udta", &[&meta])])
}

fn file(s: &Song, x: &Shape) -> Vec<u8> {
    let ftyp = atom(b"ftyp", &[b"M4A \0\0\0\0isom"]);
    let (mut data, mut chunks, mut i) = (vec![], vec![], 0);
    for &n in x.chunks.iter().cycle() {
        if x.film {
            data.extend([7; 99]);
        }
        let n = n.min(s.packets.len() - i);
        chunks.push((data.len() as u64, n));
        s.packets[i..i + n].iter().for_each(|p| data.extend(&p.0));
        i += n;
        if i == s.packets.len() {
            break;
        }
    }
    let mdat = [&be(&[1])[..], b"mdat", &(data.len() as u64 + 16).to_be_bytes(), &data].concat();
    let moov = |begin: u64| {
        let chunks: Vec<_> = chunks.iter().map(|c| (c.0 + begin, c.1)).collect();
        let mut tracks = vec![track(s, x, &chunks, 2)];
        if x.film {
            let mut film = track(s, &Shape::default(), &chunks, 1);
            let at = film.windows(4).position(|w| w == b"soun").unwrap();
            film[at..at + 4].copy_from_slice(b"vide");
            tracks.insert(0, film);
        }
        index(x, &tracks, &[])
    };
    if x.front {
        let begin = ftyp.len() + moov(0).len() + 16;
        return [ftyp, moov(begin as u64), mdat].concat();
    }
    let begin = ftyp.len() as u64 + 16;
    [ftyp, mdat, moov(begin)].concat()
}

/// The way fragments are written
#[derive(Clone, Copy, Default)]
struct Pieces {
    /// Packets in a fragment
    n: usize,
    /// Places from the beginning of the file instead of the fragment
    absolute: bool,
    /// Two tables in every fragment, the second one without a place
    two: bool,
    /// Lengths and times by table, not once for all
    times: bool,
    times_off: u64,
    sidx: bool,
    /// This many packets in the index already
    before: usize,
}
fn fragmented(s: &Song, x: &Shape, f: Pieces) -> Vec<u8> {
    let first = Song { packets: s.packets[..f.before].to_vec(), ..s.clone() };
    let usual = s.packets[0].1;
    let trex =
        atom(b"mvex", &[&atom(b"trex", &[&be(&[0, 1, 1, 9, 9, 9])]), &atom(b"trex", &[&be(&[0, 2, 1, usual, 0, 0])])]);
    let ftyp = atom(b"ftyp", &[b"iso5\0\0\0\0iso5"]);
    let sound = first.packets.iter().flat_map(|p| p.0.clone()).collect::<Vec<u8>>();
    let make = |at: u64| index(x, &[track(&first, x, &[(at, f.before)][..(f.before > 0) as usize], 2)], &trex);
    let mut out = if f.before > 0 {
        let at = (ftyp.len() + make(0).len() + 8) as u64;
        [ftyp, make(at), atom(b"mdat", &[&sound])].concat()
    } else {
        [ftyp, make(0)].concat()
    };
    let mut time = f.times_off + first.packets.iter().map(|p| p.1 as u64).sum::<u64>();
    let mut rest = vec![];
    let mut table = vec![];
    for (i, part) in s.packets[f.before..].chunks(f.n).enumerate() {
        let make = |here: u32| {
            let base = if f.absolute { wide(1, (out.len() + rest.len()) as u64) } else { vec![] };
            let flags = if f.absolute { 1 } else { 0x2_0000 };
            let other = atom(b"traf", &[&atom(b"tfhd", &[&be(&[0x2_0000, 1])]), &atom(b"trun", &[&be(&[1, 3, 0])])]);
            let mut traf = atom(b"tfhd", &[&be(&[flags, 2]), &base]);
            traf.extend(atom(b"tfdt", &[&be(&[(i as u32 % 2) << 24]), &wide(i as u32 % 2, time)]));
            let cut = if f.two { part.len().div_ceil(2) } else { part.len() };
            for (k, p) in [&part[..cut], &part[cut..]].into_iter().enumerate().filter(|(_, p)| !p.is_empty()) {
                let flags = 0x200 | if f.times { 0x900 } else { 0 } | (k == 0) as u32;
                let mut rows = vec![];
                for (b, long) in p {
                    rows.extend(be(&[*long, b.len() as u32, 0][if f.times { 0..3 } else { 1..2 }]));
                }
                let place = if k == 0 { be(&[here]) } else { vec![] };
                traf.extend(atom(b"trun", &[&be(&[flags, p.len() as u32]), &place, &rows]));
            }
            atom(b"moof", &[&atom(b"mfhd", &[&be(&[0, i as u32 + 1])]), &other, &atom(b"traf", &[&traf])])
        };
        let here = make(0).len() as u32 + 8;
        let bytes: Vec<u8> = part.iter().flat_map(|p| p.0.clone()).collect();
        let whole = [make(here), atom(b"mdat", &[&bytes])].concat();
        let long = part.iter().map(|p| p.1).sum::<u32>();
        table.extend(be(&[whole.len() as u32, long, 0]));
        time += long as u64;
        rest.extend(whole);
    }
    if f.sidx {
        assert!(!f.absolute);
        let n = table.len() as u32 / 12;
        out.extend(atom(b"sidx", &[&be(&[0, 2, s.scale, 0, 0, n]), &table]));
    }
    [out, rest].concat()
}

/// Walks and jumps, and compares the packets with those that went in.
fn same(data: &[u8], s: &Song, warm: u64) -> Stream {
    let (stream, all) = check(data, warm);
    assert_eq!(all.len(), s.packets.len());
    let mut at = 0;
    for (i, (a, b)) in all.iter().zip(&s.packets).enumerate() {
        let frames = b.1 * if ft_media::EXTENDED_AUDIO && s.sound == Sound::HeAac { 2 } else { 1 };
        assert_eq!((a.0.at, a.0.frames), (at, frames));
        assert!(a.1 == b.0, "packet {i}");
        at += frames as u64;
    }
    stream
}

const ALL: [(Sound, u64); 9] = [
    (Sound::Aac, 1024),
    (Sound::HeAac, if ft_media::EXTENDED_AUDIO { 22050 } else { 11025 }),
    (Sound::Alac, 0),
    (Sound::Mp3, 9 * 1152),
    (Sound::Opus, 3840),
    (Sound::Flac, 0),
    (Sound::Amr, 4000),
    (Sound::Dolby, 4096),
    (Sound::DolbyPlus, 4096),
];
#[test]
fn every_kind_of_table() {
    let shapes = [
        Shape::default(),
        Shape { front: true, v: 1, co64: true, bits: 16, chunks: vec![1, 2, 3], ..Shape::default() },
        Shape { quicktime: true, bits: 8, chunks: vec![22, 21], ..Shape::default() },
        Shape { film: true, chunks: vec![7, 7, 1], ..Shape::default() },
        Shape { chunks: vec![100_000], v: 1, ..Shape::default() },
        Shape { bits: 4, front: true, ..Shape::default() },
        Shape { bits: 0, ..Shape::default() },
    ];
    for (k, (sound, warm)) in ALL.into_iter().enumerate() {
        if sound == Sound::DolbyPlus && !ft_media::ALL_CODECS {
            let data = file(&song(sound, 5, 1), &Shape::default());
            assert!(matches!(open(Box::new(Arc::new(data)), ""), Err(ft_base::Error::Unsupported(_))));
            continue;
        }
        for (i, x) in shapes.iter().enumerate() {
            let mut s = song(sound, 300, (k * 10 + i) as u32);
            match x.bits {
                4 => s.packets.iter_mut().for_each(|p| p.0.truncate(15)),
                0 => s.packets.iter_mut().for_each(|p| p.0.resize(33, 5)),
                _ => {}
            }
            let stream = same(&file(&s, x), &s, warm);
            let all: u64 = s.packets.iter().map(|p| p.1 as u64).sum();
            match sound {
                Sound::Aac => assert_eq!((stream.codec, &stream.extra[..]), (Codec::Aac, &[0x12, 0x10][..])),
                Sound::HeAac if !ft_media::EXTENDED_AUDIO => assert_eq!((stream.rate, stream.guess), (22050, all)),
                Sound::HeAac => assert_eq!((stream.rate, stream.guess), (44100, all * 2)),
                Sound::Alac => assert_eq!((stream.extra.len(), stream.bits, stream.frames), (24, 16, Some(all))),
                Sound::Mp3 => assert_eq!((stream.codec, stream.frames), (Codec::Mp3, None)),
                Sound::Opus => {
                    assert_eq!((stream.rate, stream.start, stream.frames), (48000, 312, Some(all - 312)));
                    assert_eq!(stream.extra, b"OpusHead\x01\x02\x38\x01\x80\xBB\0\0\0\0\0");
                }
                Sound::Flac => assert_eq!((stream.extra.len(), stream.packet_frames), (34, 4608)),
                Sound::Amr => assert_eq!((stream.codec, stream.rate, stream.channels), (Codec::AmrNb, 8000, 1)),
                Sound::Dolby => assert_eq!((stream.codec, stream.rate, stream.channels), (Codec::Ac3, 48000, 6)),
                Sound::DolbyPlus => assert_eq!((stream.codec, stream.rate, stream.channels), (Codec::Eac3, 48000, 6)),
            }
        }
    }
}

/// The index as QuickTime packed it before 2004, here with a packing that leaves everything as it is
#[test]
fn packed_index() {
    let s = song(Sound::Alac, 300, 5);
    let (plain, front) = (file(&s, &Shape::default()), Shape { film: true, ..Shape::default() });
    for (x, name) in [(&Shape::default(), "sound"), (&front, "film")] {
        let whole = file(&s, x);
        let at = whole.windows(4).rposition(|w| w == b"moov").unwrap() - 4;
        let index = &whole[at..];
        let (a, b) = index.iter().fold((1u32, 0u32), |(a, b), &v| {
            let a = (a + v as u32) % 65521;
            (a, (b + a) % 65521)
        });
        let mut z = vec![0x78, 0x01];
        for (i, part) in index.chunks(60_000).enumerate() {
            let n = part.len() as u16;
            z.push(((i + 1) * 60_000 >= index.len()) as u8);
            z.extend([n.to_le_bytes(), (!n).to_le_bytes()].concat());
            z.extend(part);
        }
        z.extend((b << 16 | a).to_be_bytes());
        let len = be(&[index.len() as u32]);
        let packed = atom(b"moov", &[&atom(b"cmov", &[&atom(b"dcom", &[b"zlib"]), &atom(b"cmvd", &[&len, &z])])]);
        let mut file = [&whole[..at], &packed].concat();
        let stream = same(&file, &s, 0);
        assert_eq!(stream.frames, same(&plain, &s, 0).frames, "{name}");
        // torn, it says so
        file.truncate(at + 60);
        assert!(open(Box::new(File::new(&Arc::new(file))), "").is_err());
    }
}

#[test]
fn fragments() {
    let base = Pieces { n: 20, ..Default::default() };
    let shapes = [
        base,
        Pieces { absolute: true, two: true, ..base },
        Pieces { times: true, sidx: true, times_off: 5000, ..base },
        Pieces { n: 1, two: true, before: 30, ..base },
        Pieces { n: 77, times: true, before: 1, ..base },
    ];
    for (k, (sound, warm)) in ALL.into_iter().enumerate() {
        if sound == Sound::DolbyPlus && !ft_media::ALL_CODECS {
            let data = file(&song(sound, 5, 1), &Shape::default());
            assert!(matches!(open(Box::new(Arc::new(data)), ""), Err(ft_base::Error::Unsupported(_))));
            continue;
        }
        for (i, f) in shapes.into_iter().enumerate() {
            // Lengths that are not all the same need the table.
            let f = Pieces { times: f.times || matches!(sound, Sound::Opus | Sound::Flac | Sound::Amr), ..f };
            let s = song(sound, 700, (k * 10 + i) as u32);
            let stream = same(&fragmented(&s, &Shape::default(), f), &s, warm);
            let all = s.packets.iter().map(|p| p.1 as u64).sum::<u64>() * stream.rate as u64 / s.scale as u64;
            // The end is known, but not whether all of it is real.
            assert_eq!((stream.frames, stream.guess + stream.start as u64), (None, all));
        }
    }
}

/// An hour in fragments of two seconds, without a table of them
#[test]
fn many_fragments() {
    let s = song(Sound::Aac, 150_000, 1);
    let f = Pieces { n: 86, ..Default::default() };
    let mut data = fragmented(&s, &Shape::default(), f);
    let file = File::new(&Arc::new(data.clone()));
    assert_eq!(probe(&mut file.clone(), "").unwrap().ms as u64, 150_000 * 1024 * 1000 / 44100);
    assert!(file.spent().0 <= 12);
    let mut d = open(Box::new(file.clone()), "").unwrap();
    file.spent();
    let mut buf = vec![0; 8192];
    for i in [149_990, 75_000, 3, 75_100, 100_000] {
        assert_eq!(d.seek(i as u64 * 1024 + 5).unwrap(), (i as u64 - 1) * 1024);
        let p = d.next(&mut buf).unwrap().unwrap();
        assert!(buf[..p.len] == s.packets[i - 1].0);
        let (reads, bytes) = file.spent();
        println!("to {i}: {reads} reads, {bytes} bytes");
        assert!(reads < 30);
    }
    // Cut off in the middle, as after a crash
    data.truncate(data.len() / 2);
    let mut d = start(&data);
    let n = walk(&mut *d).len() as u64;
    assert!((74_000..76_000).contains(&n));
    assert!(d.stream().guess.abs_diff(n * 1024) < 3 * 86 * 1024, "{} for {}", d.stream().guess, n * 1024);
}

fn smpb(skip: u32, pad: u32, real: u32) -> Vec<u8> {
    let text = format!(" 00000000 {skip:08X} {pad:08X} {real:016X} 00000000 00000000");
    free("iTunSMPB", text.as_bytes())
}
fn free(name: &str, text: &[u8]) -> Vec<u8> {
    let mean = atom(b"mean", &[&[0; 4], b"com.apple.iTunes"]);
    atom(b"----", &[&mean, &atom(b"name", &[&[0; 4], name.as_bytes()]), &data(1, text)])
}
fn data(kind: u32, b: &[u8]) -> Vec<u8> {
    atom(b"data", &[&be(&[kind, 0]), b])
}

/// Where the sound begins and how long it is, by everything that encoders write.
#[test]
fn no_gaps() {
    let hundred = |sound| song(sound, 100, 3);
    // Sound, edits (length in ms, begin), iTunSMPB, units missing at the end, and what should come out
    type Case = (Sound, Vec<(u32, i32)>, Option<[u32; 3]>, u32, (u32, Option<u64>));
    let cases: Vec<Case> = vec![
        // Nothing said, nothing cut
        (Sound::Aac, vec![], None, 0, (0, None)),
        (Sound::Mp3, vec![], None, 0, (0, None)),
        // iTunes before the edit list
        (Sound::Aac, vec![(5, 7)], Some([2112, 288, 100_000]), 0, (2112, Some(100_000))),
        // Numbers that do not fit
        (Sound::Aac, vec![], Some([2112, 288, 200_000]), 0, (0, None)),
        // FFmpeg: the edit in milliseconds, the end in the time of the track
        (Sound::Aac, vec![(2297, 1024)], None, 73, (1024, Some(101_303))),
        // An edit that really cuts something off
        (Sound::Aac, vec![(1000, 1024)], None, 0, (1024, Some(44100))),
        // Silence first, then the sound; several pieces have no clear end.
        (Sound::Aac, vec![(500, -1), (0, 2048)], None, 0, (2048, None)),
        (Sound::Aac, vec![(500, 1024), (700, 60_000)], None, 0, (1024, None)),
        // The end is in the time only.
        (Sound::Aac, vec![], None, 100, (0, Some(102_300))),
        (Sound::Mp3, vec![(2585, 1105)], None, 100, (1105, Some(113_995))),
        (
            Sound::Opus,
            vec![],
            None,
            0,
            (312, Some(song(Sound::Opus, 100, 3).packets.iter().map(|p| p.1 as u64).sum::<u64>() - 312)),
        ),
        (Sound::Alac, vec![], None, 4000, (0, Some(405_600))),
        // HE-AAC counted without the high band (iTunes, fdkaac), and with it and its delay (fdkaac on request, ffmpeg)
        (Sound::HeAac, vec![], Some([2048, 1352, 99_000]), 0, (4096 + 962, Some(198_000))),
        (Sound::HeAac, vec![], Some([4096, 2704, 198_000]), 0, (4096 + 962, Some(198_000))),
        (Sound::HeAac, vec![], Some([5058, 742, 199_000]), 0, (5058, Some(199_000))),
        (Sound::HeAac, vec![(4512, 2529)], None, 0, (5058, Some(198_979))),
        (Sound::HeAac, vec![], None, 0, (0, None)),
    ];
    for (i, (sound, edits, itunes, short, want)) in cases.into_iter().enumerate() {
        let items = itunes.map(|n| smpb(n[0], n[1], n[2])).into_iter().collect();
        let x = Shape { edits, items, short, ..Shape::default() };
        let data = file(&hundred(sound), &x);
        let s = start(&data).stream().clone();
        let want = if sound == Sound::HeAac && !ft_media::EXTENDED_AUDIO {
            (if want.0 > 0 { 2048 } else { 0 }, want.1.map(|n| n / 2))
        } else {
            want
        };
        assert_eq!((s.start, s.frames), want, "case {i}");
        assert_eq!(info(&data).ms as u64, s.length() * 1000 / s.rate as u64);
    }
}

#[test]
fn tags() {
    let text = |kind: &[u8; 4], s: &str| atom(kind, &[&data(1, s.as_bytes())]);
    let picture: Vec<u8> = (0..5000u32).map(|i| (i * 7) as u8).collect();
    let utf16: Vec<u8> = "저녁 우체국".encode_utf16().flat_map(|c| c.to_be_bytes()).collect();
    let x = Shape {
        items: vec![
            text(b"\xA9nam", "紙の夕焼け"),
            atom(b"\xA9ART", &[&data(2, &utf16)]),
            text(b"aART", "Many"),
            text(b"\xA9alb", "Album"),
            atom(b"gnre", &[&data(0, &[0, 18])]),
            text(b"\xA9day", "2011-05-01T07:00:00Z"),
            text(b"\xA9wrt", "A. Writer"),
            text(b"\xA9too", "nobody asks"),
            atom(b"trkn", &[&data(0, &[0, 0, 0, 3, 0, 12, 0, 0])]),
            atom(b"disk", &[&data(0, &[0, 0, 0, 1, 0, 2])]),
            atom(b"cpil", &[&data(21, &[1])]),
            atom(b"tmpo", &[&data(21, &[0, 120])]),
            atom(b"covr", &[&data(13, &picture), &data(13, &[1, 2, 3])]),
            text(b"\xA9lyr", "la la la"),
            free("replaygain_track_gain", b"-7.25 dB"),
            free("REPLAYGAIN_ALBUM_PEAK", b"0.5"),
            free("iTunNORM", b" 00000001 00000002"),
        ],
        ..Shape::default()
    };
    for x in [Shape { quicktime: true, ..x.clone() }, x] {
        let f = file(&song(Sound::Alac, 50, 1), &x);
        let i = info(&f);
        assert_eq!(
            [&i.title[..], &i.artist, &i.album_artist, &i.album],
            ["紙の夕焼け", "저녁 우체국", "Many", "Album"]
        );
        assert_eq!([&i.genre[..], &i.composer], ["Rock", "A. Writer"]);
        assert_eq!((i.year, i.track, i.tracks, i.disc, i.discs, i.compilation), (2011, 3, 12, 1, 2, true));
        assert_eq!((i.gain.track, i.gain.album_peak), (Some(-725), 16384));
        assert_eq!((i.codec, i.rate, i.channels, i.bits), (Some(Codec::Alac), 44100, 2, 16));
        assert_eq!(i.cover.kind, Wrapping::Plain);
        assert!(contents(&f, i.cover) == picture);
        assert_eq!(contents(&f, i.lyrics), b"la la la");
    }
}

/// Four minutes, the index behind the sound, a cover of 300 KB: this is what the library meets thousands of times.
#[test]
fn a_look_costs_little() {
    let title = atom(b"\xA9nam", &[&data(1, b"Title")]);
    let cover = atom(b"covr", &[&data(13, &vec![9; 300_000])]);
    let last = atom(b"\xA9alb", &[&data(1, b"Album")]);
    for front in [false, true] {
        let x = Shape {
            front,
            chunks: vec![22, 21],
            items: vec![title.clone(), cover.clone(), last.clone()],
            ..Shape::default()
        };
        let file = File::new(&Arc::new(file(&song(Sound::Aac, 10_300, 1), &x)));
        let i = probe(&mut file.clone(), "").unwrap();
        assert_eq!((&i.title[..], &i.album[..], i.ms), ("Title", "Album", 239_165));
        let (reads, bytes) = file.spent();
        assert!(reads <= 4 && bytes <= 128 << 10, "{reads} reads, {bytes} bytes");
    }
}

/// Ten hours in chunks of half a second: nothing is read as a whole, and nothing takes long.
#[test]
fn audio_book() {
    let s = song(Sound::Aac, 1_600_000, 1);
    let file = File::new(&Arc::new(file(&s, &Shape { chunks: vec![22, 21], ..Shape::default() })));
    LARGEST.set(0);
    let mut d = open(Box::new(file.clone()), "").unwrap();
    let (reads, _) = file.spent();
    assert!(reads <= 6, "{reads} reads");
    let mut buf = vec![0; 8192];
    for i in [1_599_990, 800_000, 3, 800_100, 1_000_000, 1_599_000, 42] {
        let to = i as u64 * 1024 + 5;
        assert_eq!(d.seek(to).unwrap(), to - 5 - 1024);
        for (k, want) in s.packets[i - 1..i + 9].iter().enumerate() {
            let p = d.next(&mut buf).unwrap().unwrap();
            assert!(buf[..p.len] == want.0 && p.at == (i - 1 + k) as u64 * 1024);
        }
        let (reads, bytes) = file.spent();
        println!("to {i}: {reads} reads, {bytes} bytes");
        assert!(reads < 40 && bytes < 1 << 20);
    }
    assert!(LARGEST.get() <= 32 << 10, "{} bytes at once", LARGEST.get());
}

/// Phones for CDMA write their speech so, FFmpeg DTS.
#[test]
fn numbers_that_are_not_of_mpeg() {
    let s = song(Sound::Mp3, 40, 9);
    let b = file(&s, &Shape::default());
    let at = b.windows(3).position(|w| w == [4, 13, 0x6B]).unwrap() + 2;
    for (object, codec, channels, frames) in [
        (0xE1, Codec::Qcelp, 1, 160),
        (0xA0, Codec::Evrc, 1, 160),
        (0xA5, Codec::Ac3, 2, 1536),
        (0xA6, Codec::Eac3, 2, 1536),
        (0xA9, Codec::Dts, 2, 4096),
    ] {
        let mut b = b.clone();
        b[at] = object;
        let result = ft_media::open(Box::new(std::sync::Arc::new(b)), "a.3g2");
        if !codec.available() {
            assert!(matches!(result, Err(ft_base::Error::Unsupported(_))));
            continue;
        }
        let mut m = result.unwrap();
        let t = m.stream();
        assert_eq!((t.codec, t.channels, t.packet_frames), (codec, channels, frames));
        let mut out = vec![0; t.packet_bytes as usize];
        for p in &s.packets {
            let n = m.next(&mut out).unwrap().unwrap().len;
            assert_eq!(out[..n], p.0, "{codec:?}");
        }
    }
    // The times wander by one, but all packets are of 512.
    let core = [&[0x7F, 0xFE, 0x80, 1, 0, 15 << 2, 31, 0xF0][..], &[0x55; 40]].concat();
    let packets = (0..40).map(|i| (core.clone(), [512, 511, 513][i % 3])).collect();
    let mut dts = file(&Song { sound: Sound::Mp3, scale: 44100, packets }, &Shape::default());
    let place = dts.windows(3).position(|w| w == [4, 13, 0x6B]).unwrap() + 2;
    dts[place] = 0xA9;
    let mut m = ft_media::open(Box::new(std::sync::Arc::new(dts)), "a.mp4").unwrap();
    let mut out = vec![0; 65536];
    for i in 0..40 {
        assert_eq!(m.next(&mut out).unwrap().unwrap().at, i * 512);
    }
    let mut b = b;
    b[at] = 0xDD;
    assert!(ft_media::open(Box::new(std::sync::Arc::new(b)), "a.mp4").is_err());
}
#[test]
fn refused() {
    let mut f = file(&song(Sound::Aac, 10, 1), &Shape::default());
    let at = f.windows(4).position(|w| w == b"mp4a").unwrap();
    for (kind, why) in [(b"drms", "protected music"), (b"xyzz", "this kind of sound in MP4")] {
        f[at..at + 4].copy_from_slice(kind);
        assert_eq!(open(Box::new(Arc::new(f.clone())), "").err(), Some(ft_base::Error::Unsupported(why)));
    }
    // The length is divided by the rate, already when the file is only looked at.
    let mut f = file(&song(Sound::Mp3, 10, 1), &Shape::default());
    let at = f.windows(4).position(|w| w == b"mp4a").unwrap() + 28;
    assert_eq!(f[at..at + 2], [0xAC, 0x44]);
    f[at..at + 2].fill(0);
    assert_eq!(probe(&mut Arc::new(f), "").err(), Some(ft_base::Error::Bad("rate of MP3")));
}

pub fn files() -> Vec<Vec<u8>> {
    let x = Shape { items: vec![smpb(1024, 0, 40_000), atom(b"covr", &[&data(13, &[8; 40])])], ..Shape::default() };
    let p = Pieces { n: 9, times: true, ..Default::default() };
    vec![
        file(&song(Sound::Aac, 60, 1), &x),
        file(&song(Sound::HeAac, 60, 1), &Shape { bits: 16, chunks: vec![1, 2, 3], ..x.clone() }),
        file(&song(Sound::Alac, 60, 1), &Shape { quicktime: true, v: 1, co64: true, ..x.clone() }),
        file(&song(Sound::Opus, 60, 1), &Shape { film: true, edits: vec![(900, 312)], ..x.clone() }),
        file(&song(Sound::Flac, 60, 1), &Shape { front: true, chunks: vec![99], ..x.clone() }),
        file(&song(Sound::Mp3, 60, 1), &Shape { bits: 8, ..x.clone() }),
        file(&song(Sound::Amr, 60, 1), &x),
        file(&song(Sound::DolbyPlus, 60, 1), &x),
        fragmented(&song(Sound::Aac, 60, 1), &x, Pieces { times: false, sidx: true, ..p }),
        fragmented(&song(Sound::Opus, 60, 1), &x, Pieces { two: true, before: 10, ..p }),
        fragmented(&song(Sound::Flac, 60, 1), &x, Pieces { absolute: true, ..p }),
    ]
}

#[test]
fn preroll_and_lyrics() {
    let words = "눈 오는 밤 🎵";
    let x = Shape {
        roll: atom(b"sgpd", &[&be(&[1 << 24]), b"roll", &be(&[2, 1]), &(-4i16).to_be_bytes()]),
        items: vec![atom(b"\xA9lyr", &[&data(1, words.as_bytes())])],
        ..Shape::default()
    };
    let f = file(&song(Sound::Aac, 30, 1), &x);
    assert_eq!(start(&f).seek(10240).unwrap(), 6144);
    assert_eq!(contents(&f, info(&f).lyrics), words.as_bytes());
}

#[test]
fn utf16_lyrics_keep_their_encoding() {
    for words in ["노래\nwords", "[00:01.234]눈\n[00:01.234]Snow"] {
        let wide: Vec<_> = words.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let x = Shape { items: vec![atom(b"\xA9lyr", &[&data(2, &wide)])], ..Shape::default() };
        let f = file(&song(Sound::Aac, 30, 1), &x);
        let lines = |b: &[u8]| ft_text::lyrics::parse(b, ft_text::lyrics::Kind::Lrc).lines;
        let place = info(&f).lyrics;
        assert!(place.len > 0);
        assert_eq!(lines(&contents(&f, place)), lines(words.as_bytes()));
    }
}
