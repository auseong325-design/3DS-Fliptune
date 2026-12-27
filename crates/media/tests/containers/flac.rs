// SPDX-License-Identifier: MIT
use super::*;
use ft_media::Codec;

/// Bit after bit, unlike the code under test
pub fn crc(b: &[u8], poly: u64, bits: u32) -> u32 {
    let top = 1 << (bits - 1);
    let step = |c: u64| if c & top != 0 { c << 1 ^ poly } else { c << 1 } & (2 * top - 1);
    b.iter().fold(0, |c, &b| (0..8).fold(c ^ (b as u64) << (bits - 8), |c, _| step(c))) as u32
}
pub fn streaminfo(block: u16, rate: u32, channels: u8, bits: u8, total: u64) -> Vec<u8> {
    let n = (rate as u64) << 44 | (channels as u64 - 1) << 41 | (bits as u64 - 1) << 36 | total;
    [&block.to_be_bytes()[..], &block.to_be_bytes(), &[0; 6], &n.to_be_bytes(), &[0; 16]].concat()
}
pub fn block(kind: u8, b: &[u8]) -> Vec<u8> {
    [&(b.len() as u32 | (kind as u32) << 24).to_be_bytes(), b].concat()
}

#[derive(Clone)]
pub struct Kind {
    rate: u32,
    channels: u8,
    bits: u8,
    /// Frames say where they are in frames of sound, and their lengths differ.
    by_sound: bool,
    block: u32,
    /// The first four bits about the rate, 0: see STREAMINFO
    code: u8,
}
pub const CD: Kind = Kind { rate: 44100, channels: 2, bits: 16, by_sound: false, block: 576, code: 9 };

fn header(k: &Kind, number: u64, long: u32) -> Vec<u8> {
    let (size, tail) = match long {
        192 => (1, vec![]),
        576 => (2, vec![]),
        1152 => (3, vec![]),
        4096 => (12, vec![]),
        n if n <= 256 => (6, vec![n as u8 - 1]),
        n => (7, (n as u16 - 1).to_be_bytes().to_vec()),
    };
    let rate = match k.code {
        12 => vec![(k.rate / 1000) as u8],
        13 => (k.rate as u16).to_be_bytes().to_vec(),
        14 => ((k.rate / 10) as u16).to_be_bytes().to_vec(),
        _ => vec![],
    };
    let bits = [8, 12, 0, 16, 20, 24, 32].iter().position(|&b| b == k.bits).map_or(0, |i| i as u8 + 1);
    let mut b = vec![0xFF, 0xF8 | k.by_sound as u8, size << 4 | k.code, (k.channels - 1) << 4 | bits << 1];
    // As UTF-8 would go on
    let more = (0..7).find(|n| number < if *n == 0 { 0x80 } else { 1 << (n * 5 + 6) }).unwrap();
    if more == 0 {
        b.push(number as u8);
    } else {
        b.push(!(0x7Fu16 >> more) as u8 | (number >> (6 * more)) as u8);
        (0..more).rev().for_each(|i| b.push(0x80 | (number >> (6 * i)) as u8 & 0x3F));
    }
    b.extend([tail, rate].concat());
    b.push(crc(&b, 7, 8) as u8);
    b
}
/// A frame with the bits as they are in every channel, or with one value for all of a channel. `inside` lies somewhere in it.
fn frame(k: &Kind, number: u64, long: u32, inside: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut b = header(k, number, long);
    let mut bits: Vec<u8> = vec![];
    let mut put = |v: u32, n: u8| (0..n).rev().for_each(|i| bits.push((v >> i) as u8 & 1));
    for _ in 0..k.channels {
        let constant = inside.is_empty() && rng.below(3) == 0;
        put(!constant as u32 * 2, 8);
        (0..if constant { 1 } else { long }).for_each(|_| put(rng.next(), k.bits));
    }
    b.extend(bits.chunks(8).map(|c| c.iter().enumerate().fold(0, |v, (i, b)| v | b << (7 - i))));
    let at = b.len() - inside.len() - 7;
    b[at..at + inside.len()].copy_from_slice(inside);
    let sum = crc(&b, 0x8005, 16) as u16;
    b.extend(sum.to_be_bytes());
    b
}

pub struct Song {
    kind: Kind,
    pub frames: Vec<(Vec<u8>, u32)>,
}
impl Song {
    pub fn new(kind: Kind, n: u32, first: u64, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let mut at = first;
        let frames = (0..n).map(|i| {
            let long = match (i + 1 == n, kind.by_sound) {
                (true, _) => 1 + rng.below(kind.block),
                (_, true) => [192, 576, 1000, kind.block][rng.below(4) as usize].min(kind.block),
                _ => kind.block,
            };
            let number = if kind.by_sound { at } else { i as u64 + first };
            at += long as u64;
            (frame(&kind, number, long, &[], &mut rng), long)
        });
        Song { frames: frames.collect(), kind: kind.clone() }
    }
    pub fn total(&self) -> u64 {
        self.frames.iter().map(|f| f.1 as u64).sum()
    }
    pub fn info(&self, block: u32, total: u64) -> Vec<u8> {
        self::block(0, &streaminfo(block as u16, self.kind.rate, self.kind.channels, self.kind.bits, total))
    }
    fn sound(&self) -> Vec<u8> {
        self.frames.iter().flat_map(|f| f.0.clone()).collect()
    }
    /// A table with a point every `every` frames, moved by `wrong`, and two free lines.
    fn table(&self, every: usize, wrong: u64) -> Vec<u8> {
        let (mut b, mut at, mut place) = (vec![], 0u64, 0u64);
        for (i, f) in self.frames.iter().enumerate() {
            if i % every == 0 {
                b.extend([at.to_be_bytes(), (place + wrong).to_be_bytes()].concat());
                b.extend((f.1 as u16).to_be_bytes());
            }
            at += f.1 as u64;
            place += f.0.len() as u64;
        }
        b.extend([0xFF; 36]);
        block(3, &b)
    }
}
fn file(blocks: &[Vec<u8>], s: &Song) -> Vec<u8> {
    [b"fLaC", &blocks.concat()[..], &block(0x81, &[0; 20]), &s.sound()].concat()
}
fn plain(s: &Song) -> Vec<u8> {
    file(&[s.info(s.kind.block, s.total())], s)
}
fn same(data: &[u8], s: &Song) -> Stream {
    let (stream, all) = check(data, 0);
    let mut at = 0;
    assert_eq!(all.len(), s.frames.len());
    for (i, (a, b)) in all.iter().zip(&s.frames).enumerate() {
        assert_eq!((a.0.at, a.0.frames, a.0.len), (at, b.1, b.0.len()), "frame {i}");
        assert!(a.1 == b.0);
        at += b.1 as u64;
    }
    assert_eq!(stream.length(), at);
    assert_eq!(
        (stream.codec, stream.rate, stream.channels, stream.bits),
        (Codec::Flac, s.kind.rate, s.kind.channels, s.kind.bits)
    );
    stream
}

#[test]
fn every_kind_of_frame() {
    let kinds = [
        CD,
        Kind { by_sound: true, block: 4096, ..CD },
        Kind { rate: 192_000, code: 3, bits: 24, channels: 8, block: 192, ..CD },
        Kind { rate: 48_000, code: 12, bits: 8, channels: 1, ..CD },
        Kind { rate: 37_800, code: 13, bits: 20, ..CD },
        Kind { rate: 655_350, code: 14, bits: 12, by_sound: true, ..CD },
        // Rate and bits only in STREAMINFO
        Kind { rate: 50_001, code: 0, bits: 17, block: 1000, ..CD },
        Kind { bits: 32, ..CD },
    ];
    for (i, k) in kinds.into_iter().enumerate() {
        let s = Song::new(k, 150, 0, i as u32);
        let total = s.total();
        same(&plain(&s), &s);
        same(&file(&[s.info(s.kind.block, total), s.table(9, 0)], &s), &s);
        // A table that lies
        same(&file(&[s.info(s.kind.block, total), s.table(5, 3333)], &s), &s);
        // Not even the length and the largest block are known.
        let stream = same(&file(&[s.info(0, 0)], &s), &s);
        assert_eq!(stream.frames, None);
        assert!(stream.packet_frames >= s.kind.block);
    }
}

#[test]
fn things_around() {
    let s = Song::new(CD, 40, 0, 7);
    let f = plain(&s);
    let id3 = |n: usize| [&b"ID3\x04\0\0\0\0"[..], &[(n >> 7) as u8, n as u8 & 127], &vec![b'x'; n]].concat();
    same(&[id3(1000), f.clone()].concat(), &s);
    same(&[id3(1000), id3(5), f.clone()].concat(), &s);
    // Something behind the last frame belongs to it, which decoders do not mind.
    let (_, all) = check(&[f.clone(), b"TAG".to_vec(), vec![b' '; 125]].concat(), 0);
    let last = all.last().unwrap();
    assert!(all.len() == 40 && last.1.starts_with(&s.frames[39].0));
    assert_eq!(last.0.at + last.0.frames as u64, s.total());
}

/// Headers in the middle of the sound, with a right check sum but another number
#[test]
fn false_headers() {
    let mut rng = Rng::new(9);
    let k = Kind { bits: 8, channels: 1, ..CD };
    let mut s = Song::new(k.clone(), 60, 0, 1);
    for i in 0..60 {
        let far = rng.below(60) as u64;
        let far = if far == i + 1 { 77 } else { far };
        s.frames[i as usize] = (frame(&k, i, 576, &header(&k, far, 576), &mut rng), 576);
    }
    same(&plain(&s), &s);
    same(&file(&[s.info(576, 0)], &s), &s);
}

/// A piece out of the middle of something longer: positions begin at 0 again.
#[test]
fn cut_out() {
    for by_sound in [false, true] {
        let s = Song::new(Kind { by_sound, ..CD }, 50, 1000, 3);
        let stream = same(&file(&[s.info(576, 1 << 30), s.table(3, 70)], &s), &s);
        assert_eq!(stream.frames, None);
    }
}

#[test]
fn damaged_places() {
    let s = Song::new(CD, 100, 0, 5);
    let f = plain(&s);
    let first = f.len() - s.sound().len();
    let place = |n: usize| first + s.frames[..n].iter().map(|f| f.0.len()).sum::<usize>();
    let walk_all = |f: &[u8]| walk(&mut *start(f)).iter().map(|p| p.0.at).collect::<Vec<_>>();
    // Without the header of number 50 its bytes go with the one before. Everything else is where it was.
    let mut broken = f.clone();
    broken[place(50)] = 0;
    let want: Vec<u64> = (0..100).filter(|&i| i != 50).map(|i| i * 576).collect();
    assert_eq!(walk_all(&broken), want);
    let mut d = start(&broken);
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    for i in [70, 51, 49, 99] {
        assert_eq!(d.seek(i * 576 + 9).unwrap(), i * 576);
        assert_eq!(d.next(&mut buf).unwrap().unwrap().at, i * 576);
    }
    // 30 frames are gone.
    let gone = [&f[..place(20)], &f[place(50)..]].concat();
    let want: Vec<u64> = (0..100).filter(|i| !(20..50).contains(i)).map(|i| i * 576).collect();
    assert_eq!(walk_all(&gone), want);
    // The file ends early.
    assert_eq!(walk_all(&f[..(place(60) + place(61)) / 2]).len(), 61);
}

/// 20 MB
pub fn long() -> Vec<u8> {
    plain(&Song::new(Kind { bits: 24, block: 4096, ..CD }, 1500, 0, 2))
}
#[test]
fn looks_and_jumps_cost_little() {
    let s = Song::new(Kind { bits: 24, block: 4096, ..CD }, 1500, 0, 2);
    let file = File::new(&Arc::new(plain(&s)));
    probe(&mut file.clone(), "").unwrap();
    assert!(file.spent().0 <= 2);
    let mut d = open(Box::new(file.clone()), "").unwrap();
    file.spent();
    let mut rng = Rng::new(1);
    let mut most = (0, 0);
    for _ in 0..200 {
        d.seek(rng.below(s.total() as u32) as u64).unwrap();
        let (reads, bytes) = file.spent();
        most = (reads.max(most.0), bytes.max(most.1));
    }
    println!("{} MB, at most {} reads and {} KB for a jump", file.len() >> 20, most.0, most.1 >> 10);
    assert!(most.0 <= 25);
}

#[test]
fn tags() {
    let comment = |names: &[&str]| {
        let mut b = [&3u32.to_le_bytes()[..], b"abc", &(names.len() as u32).to_le_bytes()].concat();
        names.iter().for_each(|n| b.extend([&(n.len() as u32).to_le_bytes(), n.as_bytes()].concat()));
        block(4, &b)
    };
    let picture = |kind: u32, data: &[u8]| {
        let n = |n: u32| n.to_be_bytes();
        let b = [&n(kind)[..], &n(9), b"image/png", &n(5), b"cover", &[0; 16], &n(data.len() as u32), data].concat();
        block(6, &b)
    };
    let s = Song::new(CD, 30, 0, 1);
    let image: Vec<u8> = (0..9000u32).map(|i| (i * 13) as u8).collect();
    let words = [
        "title=Paper Skies",
        "Artist=One",
        "ARTIST=Two",
        "ALBUM=風の色",
        "ALBUM ARTIST=Several",
        "genre=Rock",
        "GENRE=Jazz",
        "Composer=Writer",
        "TRACKNUMBER=3/12",
        "DISCNUMBER=1",
        "disctotal=2",
        "DATE=2011-05-01",
        "COMPILATION=1",
        "REPLAYGAIN_TRACK_GAIN=-6.50 dB",
        "REPLAYGAIN_ALBUM_GAIN=+1.25 dB",
        "replaygain_track_peak=1.0",
        "LYRICS=la la",
        "EMPTY=",
        "nothing at all",
        "TITLE=Second",
    ];
    let blocks =
        [s.info(576, s.total()), comment(&words), picture(4, &[1; 50]), picture(3, &image), picture(3, &[2; 9])];
    let f = file(&blocks, &s);
    let i = info(&f);
    assert_eq!([&i.title[..], &i.artist, &i.album, &i.album_artist], ["Paper Skies", "One, Two", "風の色", "Several"]);
    assert_eq!([&i.genre[..], &i.composer], ["Rock; Jazz", "Writer"]);
    assert_eq!((i.track, i.tracks, i.disc, i.discs, i.year, i.compilation), (3, 12, 1, 2, 2011, true));
    assert_eq!((i.gain.track, i.gain.album, i.gain.track_peak), (Some(-650), Some(125), 32768));
    assert_eq!((i.ms as u64, i.bits, i.codec), (s.total() * 1000 / 44100, 16, Some(Codec::Flac)));
    assert!(contents(&f, i.cover) == image);
    assert_eq!(contents(&f, i.lyrics), b"la la");
}

pub fn files() -> Vec<Vec<u8>> {
    let small = Song::new(Kind { bits: 8, channels: 1, block: 192, ..CD }, 90, 0, 1);
    let varied = Song::new(Kind { bits: 8, by_sound: true, ..CD }, 40, 0, 2);
    vec![
        file(&[small.info(192, small.total()), small.table(7, 0)], &small),
        file(&[small.info(0, 0)], &small),
        plain(&varied),
        file(&[varied.info(0, 0)], &varied),
    ]
}
