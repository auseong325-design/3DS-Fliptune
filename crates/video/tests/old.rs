// SPDX-License-Identifier: MIT
//! Films in the kinds that people still have. The small ones in `old/` are the test picture of FFmpeg, written by FFmpeg.
use ft_base::Rng;
use ft_video::{
    can::{Limit, Plan},
    Film, Kind, Sound, Video,
};

mod made;
use made::*;

struct Old {
    name: &'static str,
    data: &'static [u8],
    video: Video,
    size: (u16, u16),
    pictures: usize,
    /// Milliseconds of sound at least
    sound: u64,
}
macro_rules! old {
    ($name:literal, $video:ident, $size:expr, $pictures:literal, $sound:literal) => {
        Old {
            name: $name,
            data: include_bytes!(concat!("old/", $name)),
            video: Video::$video,
            size: $size,
            pictures: $pictures,
            sound: $sound,
        }
    };
}
// Theora does not write a picture that is the same as the one before.
const ALL: [Old; 7] = [
    old!("wmv2.wmv", Wmv2, (64, 48), 20, 1_900),
    old!("rv20.rm", Rv20, (64, 48), 20, 1_900),
    old!("theora.ogv", Theora, (64, 48), 15, 1_900),
    old!("svq1.mov", Svq1, (64, 48), 10, 950),
    old!("cinepak.avi", Cinepak, (32, 32), 10, 900),
    old!("roq.roq", Roq, (64, 48), 15, 450),
    old!("amv.amv", Amv, (64, 48), 8, 450),
];
/// Times of the pictures from here on, and which of them stand alone
fn pictures(f: &mut Film<impl ft_base::Source>) -> Vec<(i64, bool)> {
    let (mut all, mut b) = (Vec::new(), Vec::new());
    while let Some(p) = f.packet(&mut b).unwrap() {
        assert!(!b.is_empty());
        if matches!(f.info().tracks[p.track].kind, Kind::Picture(_)) {
            all.push((p.pts, p.key));
        }
    }
    all
}
/// The letters of MPEG-4 go to the decoder: `MP4S` has another size in its pictures than it is, DivX 4 puts the colours
/// elsewhere, and nothing but the letters says so.
#[test]
fn whose_mpeg4() {
    for (four, maker) in [(b"XVID", 1), (b"divx", 2), (b"mp4s", 3), (b"UMP4", 5), (b"DX50", 0), (b"FMP4", 0)] {
        let data = mpeg4(four);
        let f = Film::open(data.as_slice(), "a.avi").unwrap();
        let track = f.info().tracks.iter().find(|t| matches!(t.kind, Kind::Picture(_))).unwrap();
        assert_eq!(f.info().code(track), (Video::Mpeg4 as u32 | maker << 8, 320, 240), "{four:?}");
    }
}
#[test]
fn screen_recordings() {
    for (four, video) in [
        (b"VP40", Video::Vp4),
        (b"VP70", Video::Vp7),
        (b"VP71", Video::Vp7),
        (b"ZMBV", Video::Zmbv),
        (b"TSCC", Video::Tscc),
        (b"CSCD", Video::Cscd),
        (b"MSZH", Video::Mszh),
        (b"ZLIB", Video::Zlib),
    ] {
        let data = mpeg4(four);
        let f = Film::open(data.as_slice(), "wrong.flv").unwrap();
        assert_eq!(f.info().video(), Some(video));
    }
    for (tag, video) in [(3, Video::FlashSv), (6, Video::FlashSv2)] {
        let mut data = b"FLV\x01\x01\0\0\0\x09\0\0\0\0".to_vec();
        data.extend([9, 0, 0, 10, 0, 0, 0, 0, 0, 0, 0]);
        data.extend([16 + tag, 0x31, 0x40, 0x30, 200, 0, 0, 0, 0, 0]);
        data.extend([0, 0, 0, 21]);
        let mut f = Film::open(data.as_slice(), "wrong.avi").unwrap();
        let i = f.info();
        assert_eq!((i.video(), i.width, i.height), (Some(video), 320, 200));
        let mut b = Vec::new();
        assert!(f.packet(&mut b).unwrap().unwrap().key);
        assert_eq!(b, data[if tag == 6 { 24 } else { 25 }..34]);
    }
}
#[test]
fn pictures_and_places() {
    for o in &ALL {
        let mut f = Film::open(o.data, o.name).unwrap_or_else(|e| panic!("{}: {e:?}", o.name));
        let i = f.info();
        assert_eq!((i.video(), (i.width, i.height)), (Some(o.video), o.size), "{}", o.name);
        assert!(matches!(i.plan(false, false), Limit { plan: Plan::Software, half: false, .. }), "{}", o.name);
        let all = pictures(&mut f);
        assert_eq!(all.len(), o.pictures, "{}", o.name);
        assert!(all[0].1 && all.windows(2).all(|w| w[0].0 < w[1].0), "{}: {all:?}", o.name);
        // from the middle on: a whole picture that is not behind the place asked for, then all others
        let half = all[o.pictures / 2].0;
        f.seek(half).unwrap();
        let rest = pictures(&mut f);
        assert!(rest[0].1 && rest[0].0 <= half && rest.ends_with(&all[o.pictures / 2..]), "{}: {rest:?}", o.name);
        f.seek(0).unwrap();
        assert_eq!(pictures(&mut f), all, "{}", o.name);
    }
}
#[test]
fn ten_jumps_in_each_old_film() {
    use ft_video::reel::{Link, Reel};
    use std::sync::Arc;

    for o in &ALL {
        let mut f = Film::open(o.data, o.name).unwrap();
        let all = pictures(&mut f);
        let mut sound = Sound::open(Box::new(Bytes(o.data.to_vec())), o.name, 0).unwrap();
        let rate = sound.stream().rate as u64;
        let mut buf = vec![0; 1 << 17];
        let mut packets = Vec::new();
        while let Some(p) = sound.next(&mut buf).unwrap() {
            packets.push((p.at, buf[..p.len].to_vec()));
        }
        for new in [false, true] {
            let lamp = Made::default();
            let seen = lamp.seen.clone();
            let link = Arc::new(Link::default());
            let mut reel = Reel::open(link.clone(), o.data, o.name, lamp, new, 70_000, false).unwrap();
            for tenth in [8, 1, 6, 3, 7, 2, 0, 9, 4, 5] {
                let pts = all[tenth * all.len() / 10].0;
                let ms = (pts / 1000) as u32;
                assert!(link.go(ms, false, 0));
                let slot = (0..1000)
                    .find_map(|_| {
                        reel.step();
                        link.take()
                    })
                    .unwrap_or_else(|| panic!("{} {ms} ms", o.name));
                let shown = seen.lock().unwrap().slots[slot];
                assert_eq!(shown, pts, "{} {ms} ms", o.name);
                let to = ms as u64 * rate / 1000;
                assert!(sound.seek(to).unwrap() <= to);
                let p = sound.next(&mut buf).unwrap().unwrap_or_else(|| panic!("{} sound {to}", o.name));
                assert!(p.at <= to + rate / 10, "{} {} {to}", o.name, p.at);
                if o.video == Video::Svq1 {
                    // The mono ima4 in this MOV is regrouped on a seek. Each 34-byte block covers 64 samples.
                    let bytes: Vec<u8> = packets.iter().flat_map(|(_, d)| d.iter().copied()).collect();
                    let start = p.at as usize / 64 * 34;
                    assert_eq!(&bytes[start..start + p.len], &buf[..p.len]);
                    continue;
                }
                assert!(
                    packets.iter().any(|(at, data)| at.abs_diff(p.at) <= rate / 500 && data == &buf[..p.len]),
                    "{} {}",
                    o.name,
                    p.at
                );
            }
        }
    }
}
#[test]
fn their_sound() {
    for o in &ALL {
        let mut s =
            Sound::open(Box::new(Bytes(o.data.to_vec())), o.name, 0).unwrap_or_else(|e| panic!("{}: {e:?}", o.name));
        let rate = s.stream().rate as u64;
        let (mut b, mut end) = (vec![0; 1 << 17], 0);
        while let Some(p) = s.next(&mut b).unwrap() {
            assert!(p.len > 0 && p.at >= end, "{}", o.name);
            end = p.at + p.frames as u64;
        }
        let ms = end * 1000 / rate;
        assert!((o.sound..o.sound + 300).contains(&ms), "{}: {ms}", o.name);
    }
}
/// FLI and CDXL have nothing around them that FFmpeg could write.
#[test]
fn without_a_muxer() {
    // 128 bytes, then a picture of 40 bytes each the last of them leads back to the first
    let picture = |i: u8| {
        let mut p = vec![i; 40];
        p[..8].copy_from_slice(&[40, 0, 0, 0, 0xfa, 0xf1, 1, 0]);
        p
    };
    let mut fli = vec![0; 128];
    fli[4..14].copy_from_slice(&[0x12, 0xaf, 3, 0, 64, 1, 200, 0, 8, 0]);
    fli[16] = 100;
    fli[80] = 128;
    (0..4).for_each(|i| fli.extend(picture(i)));
    let n = fli.len() as u32;
    fli[..4].copy_from_slice(&n.to_le_bytes());
    let mut f = Film::open(&fli[..], "a.flc").unwrap();
    assert_eq!((f.info().video(), f.info().width, f.info().height), (Some(Video::Flic), 320, 200));
    let times: Vec<_> = pictures(&mut f).iter().map(|p| p.0).collect();
    assert_eq!(times, [0, 100_000, 200_000, 300_000]);
}
/// The first picture of a film says whether it has sound. One that finds its voice later stays silent, and nothing falls over it.
#[test]
fn sound_that_was_not_announced() {
    let picture = |sound: u16| {
        let mut p = vec![0; 32 + 16 * 16 / 8 + sound as usize];
        let all = p.len() as u32;
        p[2..6].copy_from_slice(&all.to_be_bytes());
        p[14..18].copy_from_slice(&[0, 16, 0, 16]);
        p[19] = 1;
        p[22..24].copy_from_slice(&sound.to_be_bytes());
        p
    };
    for (sizes, tracks) in [([0, 400, 400], 1), ([400, 400, 0], 2)] {
        let film: Vec<u8> = sizes.into_iter().flat_map(picture).collect();
        let mut f = Film::open(&film[..], "a.cdxl").unwrap();
        assert_eq!(f.info().tracks.len(), tracks);
        assert_eq!(f.seek(i64::MAX).unwrap(), pictures(&mut f).last().map_or(0, |p| p.0));
        f.want(!0);
        f.seek(0).unwrap();
        assert_eq!(pictures(&mut f).len(), 3);
    }
}
/// Whatever is broken in them: a no, an end or a picture, in the time that a file of this length may take.
#[test]
fn broken() {
    let mut rng = Rng::new(7);
    let mut out = Vec::new();
    for o in &ALL {
        let mut b = o.data.to_vec();
        for round in 0..3_000 {
            // most of what decides something stands in front
            let reach = if round % 3 == 0 { b.len() } else { 700.min(b.len()) } as u32;
            let hurt = [0; 3].map(|_| rng.below(reach) as usize);
            let was = hurt.map(|p| b[p]);
            hurt.iter().for_each(|&p| b[p] = [0, 255, rng.next() as u8][rng.below(3) as usize]);
            let len = if round % 4 == 0 { rng.below(b.len() as u32) as usize } else { b.len() };
            if let Ok(mut f) = Film::open(&b[..len], o.name) {
                _ = f.info().plan(false, false);
                _ = f.seek(rng.below(3_000_000) as i64);
                for _ in 0..60 {
                    if !matches!(f.packet(&mut out), Ok(Some(_))) {
                        break;
                    }
                }
            }
            hurt.iter().zip(was).rev().for_each(|(&p, w)| b[p] = w);
        }
    }
}

#[test]
fn playstation_sectors() {
    for (prefix, size, mode) in [(0, 2352, 2), (44, 2352, 8), (0, 2336, 8)] {
        let mut data = vec![0; prefix + 3 * size];
        if prefix != 0 {
            data[..4].copy_from_slice(b"RIFF");
            data[8..12].copy_from_slice(b"CDXA");
        }
        for (i, s) in data[prefix..].chunks_exact_mut(size).enumerate() {
            if size == 2352 {
                s[1..11].fill(255);
            }
            let h = &mut s[size - 2336..];
            if i == 1 {
                h[2..4].copy_from_slice(&[4, 1]);
                h[8..2312].fill(11);
                continue;
            }
            h[2] = mode;
            h[8..16].copy_from_slice(&[0x60, 1, 1, 0x80, (i / 2) as u8, 0, 2, 0]);
            h[20..28].copy_from_slice(&[0, 8, 0, 0, 64, 1, 240, 0]);
            h[40..2056].fill((i + 1) as u8);
        }
        let mut f = Film::open(data.as_slice(), "wrong.mov").unwrap();
        assert_eq!(f.info().video(), Some(Video::Mdec));
        let mut b = Vec::new();
        assert_eq!(f.packet(&mut b).unwrap().unwrap().track, 0);
        assert_eq!(b, [vec![1; 2016], vec![3; 32]].concat());
        assert_eq!(f.packet(&mut b).unwrap().unwrap().track, 1);
        assert_eq!(b, vec![11; 2304]);
        assert!(f.packet(&mut b).unwrap().is_none());
        assert_eq!(f.seek(1000).unwrap(), 0);
        let cut = &data[..prefix + 2 * size];
        let mut f = Film::open(cut, "short.str").unwrap();
        assert!(f.packet(&mut b).ok().flatten().is_none());
    }
}

#[test]
fn saturn_planes() {
    let mut data = vec![0; 96];
    data[..4].copy_from_slice(b"FILM");
    data[7] = 96;
    data[8..12].copy_from_slice(b"1.09");
    data[16..20].copy_from_slice(b"FDSC");
    data[24..28].copy_from_slice(b"cvid");
    data[31] = 224;
    data[35] = 64;
    data[37..42].copy_from_slice(&[2, 16, 0, 0x56, 0x22]);
    data[48..52].copy_from_slice(b"STAB");
    data[59] = 15;
    data[63] = 2;
    data[71] = 8;
    data[72..76].fill(255);
    data[83] = 8;
    data[87] = 12;
    data[95] = 1;
    data.extend(0..20);
    let mut f = Film::open(data.as_slice(), "wrong.str").unwrap();
    assert_eq!(f.info().video(), Some(Video::Cinepak));
    let mut b = Vec::new();
    assert_eq!(f.packet(&mut b).unwrap().unwrap().track, 1);
    assert_eq!(b, [0, 1, 4, 5, 2, 3, 6, 7]);
    assert_eq!(f.packet(&mut b).unwrap().unwrap().track, 0);
    assert_eq!(b, (8..20).collect::<Vec<_>>());
}

#[test]
fn films_from_a_game_disc() {
    fn check(data: Vec<u8>, video: Video, bytes: &[u8]) {
        let mut f = Film::open(data.as_slice(), "wrong.avi").unwrap();
        let i = f.info();
        assert_eq!((i.video(), i.width, i.height), (Some(video), 320, 200));
        let mut buf = Vec::new();
        for _ in 0..2 {
            let p = f.packet(&mut buf).unwrap().unwrap();
            assert_eq!((p.track, p.key, p.pts), (0, true, 0));
            assert!(buf.ends_with(bytes));
            assert_eq!(f.seek(0).unwrap(), 0);
        }
    }
    let mut vqa = vec![0; 62];
    vqa[..4].copy_from_slice(b"FORM");
    vqa[8..16].copy_from_slice(b"WVQAVQHD");
    vqa[19] = 42;
    vqa[20] = 2;
    vqa[24..30].copy_from_slice(&[1, 0, 64, 1, 200, 0]);
    vqa[32] = 15;
    vqa.extend(b"VQFL\0\0\0\x02XYVQFR\0\0\0\x04abcd");
    check(vqa, Video::Vqa, b"abcdXY");

    let mut mve = b"Interplay MVE File\x1a\0".to_vec();
    mve.resize(26, 0);
    let frame = [4, 0, 5, 0, 40, 0, 25, 0, 6, 0, 2, 0, 0x50, 0xc3, 0, 0, 1, 0, 4, 0, 17, 0, 1, 2, 3, 4];
    mve.extend([frame.len() as u8, 0, 3, 0]);
    mve.extend(frame);
    check(mve, Video::Interplay, &[1, 2, 3, 4]);

    let mut vmd = vec![0; 816 + 22];
    vmd[0..2].copy_from_slice(&[0x2e, 3]);
    vmd[6] = 1;
    vmd[12..16].copy_from_slice(&[64, 1, 200, 0]);
    vmd[18] = 1;
    vmd[812..816].copy_from_slice(&816u32.to_le_bytes());
    vmd[818..822].copy_from_slice(&838u32.to_le_bytes());
    vmd[822] = 2;
    vmd[824] = 4;
    vmd.extend(b"test");
    check(vmd, Video::Vmd, b"test");

    let mut four = b"RIFF\0\0\0\x004XMVLIST\x40\0\0\0HEADstd_".to_vec();
    four.resize(36, 0);
    four.extend(15f32.to_le_bytes());
    four.extend(b"vtrk");
    four.resize(76, 0);
    four.extend(320u32.to_le_bytes());
    four.extend(200u32.to_le_bytes());
    four.extend(b"LIST\0\0\0\0MOVILIST\0\0\0\0FRAMifrm\x04\0\0\0test");
    check(four, Video::FourXm, b"ifrm\x04\0\0\0test");
}

#[test]
fn catalogue_pages_and_chunks() {
    let mut anm = vec![0; 2816 + 10 + 8];
    anm[..12].copy_from_slice(b"LPF \0\x01\x01\0\x01\0\0\0");
    anm[14..24].copy_from_slice(b"\0\x05ANIM\x40\x01\xc8\0");
    anm[29] = 1;
    anm[31] = 1;
    anm[68] = 30;
    anm[1282] = 1;
    anm[2824] = 8;
    anm[2826..].copy_from_slice(b"one page");
    let mut cin = vec![0; 48];
    cin[2..4].copy_from_slice(&[170, 85]);
    cin[8..17].copy_from_slice(&[64, 1, 200, 0, 34, 86, 0, 0, 16]);
    cin[24] = 12;
    cin[32..36].copy_from_slice(&[85, 170, 85, 170]);
    cin[36..].copy_from_slice(b"first packet");
    let mut ea = vec![0; 48];
    ea[..4].copy_from_slice(b"TGQs");
    ea[7..12].copy_from_slice(&[48, 1, 64, 0, 200]);
    ea[44..].copy_from_slice(b"last");
    let mut rpl = b"ARMovie\nname\nrights\nvideo\n130\n320\n200\n16\n15\n0\n0\n0\n0\n1\n0\n0\n0\n100\n".to_vec();
    rpl.resize(100, 0);
    rpl.extend(b"128,8;0\n");
    rpl.resize(128, 0);
    rpl.extend(b"one part");
    for (data, video, tail) in [
        (anm, Video::Anm, b"one page".as_slice()),
        (cin, Video::Delphine, b"first packet"),
        (ea, Video::Tgq, b"last"),
        (rpl, Video::Escape130, b"one part"),
    ] {
        let mut f = Film::open(data.as_slice(), "other.avi").unwrap();
        assert_eq!((f.info().video(), f.info().width, f.info().height), (Some(video), 320, 200));
        let mut b = Vec::new();
        for _ in 0..2 {
            let p = f.packet(&mut b).unwrap().unwrap();
            assert_eq!((p.track, p.pts, p.key), (0, 0, true));
            assert!(b.ends_with(tail));
            assert_eq!(f.seek(0).unwrap(), 0);
        }
        for n in (0..data.len()).step_by(7) {
            if let Ok(mut f) = Film::open(&data[..n], "cut.avi") {
                let _ = f.packet(&mut b);
            }
        }
    }
}
