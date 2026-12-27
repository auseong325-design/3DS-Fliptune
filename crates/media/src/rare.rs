// SPDX-License-Identifier: MIT
//! Files of rare kinds, made by hand: that they are known, how long they are, where a jump lands, and that broken ones do no
//! harm.
use crate::made::{damaged, same_everywhere, walk, Counted};
use crate::Codec;
use alloc::vec::Vec;

fn le(words: &[(u32, usize)]) -> Vec<u8> {
    words.iter().flat_map(|&(x, n)| x.to_le_bytes().into_iter().take(n)).collect()
}
fn be(words: &[(u32, usize)]) -> Vec<u8> {
    words.iter().flat_map(|&(x, n)| x.to_be_bytes().into_iter().skip(4 - n)).collect()
}
fn noise(n: usize) -> Vec<u8> {
    let mut r = ft_base::Rng::new(n as u32);
    (0..n).map(|_| r.next() as u8).collect()
}
/// A WAV of this kind: number, channels, bytes of a block, bits, what follows, sound
fn wav(tag: u16, ch: u16, block: u16, bits: u16, more: &[u8], sound: usize) -> Vec<u8> {
    let long = 18 + more.len() as u32;
    let mut b =
        [b"RIFF\0\0\0\0WAVEfmt ".to_vec(), le(&[(long, 4), (tag as u32, 2), (ch as u32, 2), (8000, 4)])].concat();
    b.extend(le(&[
        (if tag == 0x45 { 4000 } else { 8000 }, 4),
        (block as u32, 2),
        (bits as u32, 2),
        (more.len() as u32, 2),
    ]));
    b.extend(more);
    b.extend(b"data");
    b.extend((sound as u32).to_le_bytes());
    b.extend(noise(sound));
    b
}
struct Bits(Vec<u8>, usize);
impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            if self.1.is_multiple_of(8) {
                self.0.push(0);
            }
            *self.0.last_mut().unwrap() |= ((v >> i & 1) as u8) << (7 - self.1 % 8);
            self.1 += 1;
        }
    }
    fn small(&mut self, v: u32, low: u32) {
        self.put(1, (v >> low) + 1);
        self.put(v & ((1 << low) - 1), low);
    }
    fn large(&mut self, v: u32) {
        let n = 32 - v.leading_zeros();
        self.small(n, 2);
        self.small(v, n);
    }
}
fn shorten() -> Vec<u8> {
    let mut b = Bits(b"ajkg\x02".to_vec(), 0);
    for v in [5, 2, 256, 0, 0, 0] {
        b.large(v);
    }
    b.small(9, 2);
    let mut head = wav(1, 2, 4, 16, &[], 4000);
    head.truncate(head.len() - 4000);
    b.small(head.len() as u32, 5);
    head.iter().for_each(|&x| b.small(x as u32, 8));
    b.0.extend(noise(9000));
    b.0
}
fn oma(kind: u32, word: u32, sound: usize) -> Vec<u8> {
    let mut b = [&b"ea3\x03\0\0\0\0\0\x0fTIT2\0\0\0\x05\0\0\x03Song"[..], b"EA3\x01\0\x60\xFF\xFF"].concat();
    b.resize(25 + 32, 0);
    b.extend(be(&[(kind, 1), (word, 3)]));
    b.resize(25 + 96, 0);
    b.extend(noise(sound));
    b
}
fn hca(lock: u32) -> Vec<u8> {
    let mut b = [&b"HCA\0\x02\0\0\x60fmt\0"[..], &be(&[(2 << 24 | 48_000, 4), (20, 4), (128, 2), (100, 2)])].concat();
    b.extend(b"comp\x01\0\x01\x0f\x01\0\x80\0\0\0\0\0ciph");
    b.extend(be(&[(lock, 2)]));
    b.resize(96, 0);
    b.extend(noise(20 * 256));
    b
}
fn vqf() -> Vec<u8> {
    let mut b =
        [&b"TWIN97012000\0\0\0\x40COMM"[..], &be(&[(12, 4), (1, 4), (80, 4), (44, 4)]), b"NAME\0\0\0\x04Song"].concat();
    b.extend(b"DATA");
    b.extend(noise(464 * 10 + 30));
    b
}
fn rka() -> Vec<u8> {
    let sizes = [700u32, 900, 0];
    let mut b = [&b"RKA7"[..], &le(&[(300_000, 4), (44_100, 4), (2, 1), (16, 1), (0, 2), (20 + 2000, 4)])].concat();
    b.extend(noise(2000));
    b.extend(sizes.iter().flat_map(|n| le(&[(*n, 3)])));
    b
}
fn osq() -> Vec<u8> {
    let mut b =
        [&b"OSQ \x30\0\0\0\x01\0\x10\x02"[..], &le(&[(44_100, 4), (4096, 2), (0, 4), (0, 2), (1000, 4)])].concat();
    b.resize(56, 0);
    b.extend(b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0");
    b.resize(68 + 24, 0);
    b.extend(b"data\0\0\0\0");
    b.extend(noise(9000));
    b
}
fn qoa() -> Vec<u8> {
    let mut b = b"qoaf\0\0\x28\0".to_vec();
    for n in [5120, 5120] {
        let size = 8 + 16 * 2 + n / 20 * 8 * 2;
        b.extend(be(&[(2, 1), (44_100, 3), (n, 2), (size, 2)]));
        b.extend(noise(size as usize - 8));
    }
    b
}
fn minor() -> Vec<(&'static str, Vec<u8>, Codec, u64)> {
    let mut h = alloc::vec![0;128];
    h[65..69].copy_from_slice(b"FSSD");
    h[83..87].copy_from_slice(&(36u32 + 8192).to_be_bytes());
    h.extend(b"HCOM");
    h.extend(be(&[
        (65537, 4),
        (0, 4),
        (1, 4),
        (1, 4),
        (3, 2),
        (1, 2),
        (2, 2),
        (65535, 2),
        (5, 2),
        (65535, 2),
        (251, 2),
        (128, 2),
    ]));
    h.extend(noise(8192));
    let mut aud = le(&[(22050, 2), (1032 * 64, 4), (2048 * 64, 4), (0, 1), (1, 1)]);
    for _ in 0..64 {
        aud.extend(le(&[(1024, 2), (2048, 2), (0xdeaf, 4)]));
        for _ in 0..16 {
            aud.push(125);
            aud.extend(noise(62));
            aud.push(0xc3);
        }
    }
    let aif = |id: &[u8; 4]| {
        let mut b = b"FORM".to_vec();
        b.extend((50u32 + 131072).to_be_bytes());
        b.extend(b"AIFCCOMM");
        b.extend(be(&[(22, 4), (2, 2), (65536, 4), (16, 2), (0x400e, 2), (0xac44, 2), (0, 4), (0, 2)]));
        b.extend(id);
        b.extend(b"SSND");
        b.extend(be(&[(131080, 4), (0, 4), (0, 4)]));
        b.extend(noise(131072));
        b
    };
    alloc::vec![
        ("aud", aud, Codec::Snd1, 131072),
        ("hcom", h, Codec::Pcm, 65537),
        ("aifc", aif(b"SDX2"), Codec::Sdx2, 65536),
        ("aifc", aif(b"CBD2"), Codec::Cbd2, 65536)
    ]
}
#[test]
fn minor_sound() {
    for (name, b, codec, n) in minor() {
        let file = Counted::new(b.clone());
        let m = file.open().unwrap();
        assert_eq!((m.stream().codec, m.stream().length()), (codec, n));
        same_everywhere(&file, 5);
        damaged(&[b], &alloc::format!("broken.{name}"), 183, 1000);
    }
}
#[test]
#[ignore]
fn write_minor() {
    let dir = std::path::PathBuf::from(std::env::var("RARE").unwrap());
    for (name, b, codec, _) in minor() {
        std::fs::write(dir.join(alloc::format!("{codec:?}.{name}")), b).unwrap();
    }
}
/// Every file with its codec and length, 0 where only the decoder knows
fn all() -> Vec<(&'static str, Vec<u8>, Codec, u64)> {
    let mut aea = [&[0, 8, 0, 0][..], b"Song"].concat();
    aea.resize(264, 0);
    aea.push(2);
    aea.resize(2048, 0);
    aea.extend(noise(424 * 6));
    let mut bonk = b"\0BON\x05".to_vec();
    bonk.extend(le(&[(2000, 4)]));
    bonk.splice(
        4..,
        [&b"K\0"[..], &le(&[(4000, 4), (44_100, 4), (2, 1), (0, 1), (1, 1), (32, 2), (2, 1), (512, 2)])].concat(),
    );
    bonk.extend(noise(9000));
    let acm =
        [b"\x97\x28\x03\x01".to_vec(), le(&[(4000, 4), (2, 2), (22_050, 2), (4 << 4 | 7, 2)]), noise(9000)].concat();
    let nine = le(&[
        (0x800, 2),
        (0, 4),
        (0x47E142D2, 4),
        (0x4D8D36BA, 4),
        (0x6561FC88, 4),
        (0x6C838C4F, 4),
        (1, 4),
        (0x6003_75FE, 4),
        (0, 4),
    ]);
    let mut at3 = le(&[(1, 2), (0x1000, 4)]);
    at3.resize(14, 0);
    let mut head = wav(1, 2, 4, 16, &[], 4000);
    head.truncate(head.len() - 4000);
    let arc = [b"\x05a.wav\x001DIF".to_vec(), alloc::vec![0; 16], head, noise(9000)].concat();
    let mut call = b"RIFF\0\0\0\0QLCMfmt \x96\0\0\0\x01\0".to_vec();
    call.extend(b"\x8d\xd4\x89\xe6\x76\x90\xb5\x46\x91\xef\x73\x6a\x51\x00\xce\xb4");
    call.resize(122, 0);
    call.extend(le(&[(23, 2), (160, 2), (8000, 2), (16, 2), (0, 4)]));
    call.resize(170, 0);
    call.extend(b"data\xe6\0\0\0");
    call.extend(noise(230).iter().enumerate().map(|(i, &b)| if i % 23 == 0 { 4 } else { b }));
    let svx = |pack| {
        let mut b = b"FORM\0\0\0\x008SVXVHDR\0\0\0\x14".to_vec();
        b.extend(be(&[(5000, 4), (0, 4), (0, 4), (11_025, 2), (1, 1), (pack, 1), (65_536, 4)]));
        b.extend(b"BODY");
        b.extend(be(&[(5000, 4)]));
        b.extend(noise(5000));
        b
    };
    alloc::vec![
        ("wa", arc, Codec::WavArc, 1000),
        ("qcp", call, Codec::Evrc, 1600),
        ("8svx", svx(0), Codec::Pcm, 5000),
        ("8svx", svx(1), Codec::Pcm, 9996),
        ("8svx", svx(2), Codec::Pcm, 9996),
        ("lbc", [&b"#!iLBC30\n"[..], &noise(500)].concat(), Codec::Ilbc, 2400),
        ("g729", noise(200), Codec::G729, 1600),
        ("vox", noise(3000), Codec::Adpcm, 6000),
        ("aptx", noise(4096), Codec::AptX, 4096),
        ("shn", shorten(), Codec::Shorten, 1000),
        ("osq", osq(), Codec::Osq, 1000),
        ("rka", rka(), Codec::Rka, 75_000),
        ("bonk", bonk, Codec::Bonk, 2000),
        ("acm", acm, Codec::Acm, 2000),
        ("vqf", vqf(), Codec::TwinVq, 0),
        ("qoa", qoa(), Codec::Qoa, 10_240),
        ("aea", aea, Codec::Atrac1, 3072),
        ("oma", oma(0, 1 << 13 | 48, 384 * 7), Codec::Atrac3, 7168),
        ("oma", oma(1, 1 << 13 | 2 << 10 | 91, 736 * 7), Codec::Atrac3p, 14_336),
        ("hca", hca(0), Codec::Hca, 20 * 1024 - 228),
        ("wav", wav(0x270, 2, 384, 0, &at3, 384 * 9), Codec::Atrac3, 9216),
        ("wav", wav(0xFFFE, 2, 192, 0, &nine, 192 * 9), Codec::Atrac9, 0),
        ("wav", wav(0x31, 1, 65, 0, &[64, 1], 650), Codec::GsmMs, 3200),
        ("wav", wav(0x20, 2, 1, 4, &[], 4000), Codec::Adpcm, 4000),
        ("wav", wav(0x69, 1, 36, 4, &[64, 0], 3600), Codec::Adpcm, 6400),
        ("wav", wav(0x61, 2, 512, 4, &[0, 0], 5120), Codec::Adpcm, 5050),
        ("wav", wav(0x45, 1, 1, 4, &[], 4000), Codec::G726, 8000),
        ("wav", wav(0x42, 1, 24, 0, &[], 2400), Codec::G7231, 24_000),
    ]
}

#[test]
fn rare_kinds_are_known() {
    for (name, b, codec, frames) in all() {
        let file = Counted::new(b);
        // only the ending tells what these are
        let name = alloc::format!("a.{name}");
        let bare = [".g729", ".vox", ".aptx"].iter().any(|e| name.ends_with(e));
        if !codec.available() {
            assert!(matches!(crate::open(alloc::boxed::Box::new(file), &name), Err(ft_base::Error::Unsupported(_))));
            continue;
        }
        let m = crate::open(alloc::boxed::Box::new(file.clone()), &name)
            .unwrap_or_else(|e| panic!("{name} {codec:?}: {e}"));
        let s = m.stream();
        assert_eq!(s.codec, codec, "{name}");
        assert!(frames == 0 || s.length() == frames, "{name} {codec:?}: {} {frames}", s.length());
        let end = s.length() + s.start as u64;
        if matches!(codec, Codec::Shorten | Codec::Osq | Codec::Bonk | Codec::Acm | Codec::WavArc) {
            // only the decoder counts, and a jump begins at the beginning
            let mut m = m;
            let all = walk(&mut *m);
            m.seek(end / 2).unwrap();
            assert_eq!(walk(&mut *m).iter().map(|a| a.1.len()).sum::<usize>(), all.iter().map(|a| a.1.len()).sum());
        } else if codec != Codec::TwinVq && !bare {
            let all = same_everywhere(&file, 30);
            assert!(all.last().is_some_and(|p| p.0.at < end), "{name} {codec:?}");
        }
    }
}
/// The encoder of Bonk writes its words before the sign, so only the ending tells what the file is.
#[test]
fn bonk_behind_its_words() {
    let (_, bare, ..) = all().into_iter().find(|f| f.2 == Codec::Bonk).unwrap();
    let mut b = "Artist: 가수\nTitle: A song: one\nany words\n".as_bytes().to_vec();
    b.extend(&bare);
    let m = crate::open(alloc::boxed::Box::new(Counted::new(b.clone())), "a.bonk").unwrap();
    assert_eq!((m.stream().codec, m.stream().length()), (Codec::Bonk, 2000));
    let of = |b: Vec<u8>| walk(&mut *crate::open(alloc::boxed::Box::new(Counted::new(b)), "a.bonk").unwrap());
    let (with, without) = (of(b.clone()), of(bare));
    assert!(with.iter().map(|p| &p.1).eq(without.iter().map(|p| &p.1)), "the same packets");
    let i = crate::probe(&mut &b[..], "a.bonk").unwrap();
    assert_eq!((&*i.artist, &*i.title), ("가수", "A song: one"));
    // no sign at all, and one that lies too far behind
    for b in [alloc::vec![b'a'; 3000], [&alloc::vec![b'a'; 70_000][..], &b].concat()] {
        assert!(matches!(crate::probe(&mut &b[..], "a.bonk"), Err(crate::Error::Bad(_))));
    }
    damaged(&[b], "a.bonk", 77, 2000);
}
#[test]
fn what_is_locked_stays_so() {
    let open = |b: Vec<u8>| Counted::new(b).open().err().map(|e| alloc::format!("{e}")).unwrap_or_default();
    assert!(open(hca(1)).contains("locked HCA"));
    assert!(open(hca(56)).contains("locked HCA"));
    let mut b = oma(0, 1 << 13 | 48, 384 * 7);
    b[25 + 6] = 0;
    assert!(open(b).contains("locked OMA"));
}
#[test]
fn rare_broken_files() {
    for (i, (name, b, ..)) in all().into_iter().enumerate() {
        damaged(&[b], &alloc::format!("x.{name}"), 100 + i as u32, 1000);
    }
}
/// For codec/damage.sh: what no real file could be found of, as files in the folder RARE
#[test]
#[ignore]
fn write_them_down() {
    let dir = std::path::PathBuf::from(std::env::var("RARE").unwrap());
    for (name, b, codec, _) in all() {
        std::fs::write(dir.join(alloc::format!("{codec:?}.{name}")), b).unwrap();
    }
}
/// Real files in the folder SAMPLES, each broken in a thousand ways. Only their first part is kept: that is where the heads are.
#[test]
#[ignore]
fn real_ones_broken() {
    let mut names = Vec::new();
    for dir in std::env::var("SAMPLES").unwrap().split(':') {
        names.extend(std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.is_file()));
    }
    names.sort();
    let mut count = 0;
    for (i, f) in names.iter().enumerate() {
        let mut b = std::fs::read(f).unwrap();
        let name = f.file_name().unwrap().to_str().unwrap();
        // the index of an old film stands at its end
        if !name.ends_with(".mov") && !name.ends_with(".mp4") {
            b.truncate(100_000);
        } else if b.len() > 400_000 {
            continue;
        }
        if crate::open(alloc::boxed::Box::new(Counted::new(b.clone())), name).is_ok() {
            count += 1;
            damaged(&[b], name, i as u32, 1000);
        }
    }
    assert!(count > 100, "only {count} files");
}
