// SPDX-License-Identifier: MIT
use super::*;
use alloc::vec;

#[test]
fn paths_and_grammar() {
    fn parse(s: &str) -> Res<Selection> {
        Selection::read(&mut s.as_bytes(), "a.txtp")
    }
    for s in [
        "../a.wav",
        "..\\a.wav",
        "\\root\\a.wav",
        "//NAS/share/a.wav",
        "\\\\NAS\\share\\a.wav",
        "file://pc/music/a.wav",
        "http://pc/a.wav",
        "A:/x.wav",
        "a/b/./../c.wav",
        "a//b.wav",
        "a/.. /b.wav",
        "a/./.x.wav",
        "a/.//a.wav",
        "a./b.wav",
        "a /b.wav",
        ".a.wav",
        "a.wav\0.wav",
        "a.wav#0",
        "a.wav#s0",
        "a.wav#-1",
        "a.wav#327689",
        "a.wav#a",
        "a.wav#s1 #v 2",
        "a.wav\nb.wav",
        "a.wav*1",
        "a.wvc",
        "a/b.TxTP",
        "a.zip",
        "a.wav#",
        "a.wav#s",
        "a.wav#s1~2",
        "# no target",
        "plugins=module.wav",
        "<a.wav",
        "a.wav#h 8",
        "a.wav#h48000hz",
        "a.wav#h8000#h16000",
        "a.wav#s 1#2",
        "a.wav#L",
        "a.wav#i 1",
        "a.wav#r+1",
        "a.wav#R-1",
        "a.wav#t-",
        "a.wav#b NaN",
        "a.wav#P1.0.0",
        "a.wav#B 2:60",
        "a.wav#B1#b2",
        "a.wav#p1#p2",
        "a.wav#p0x",
        "a.wav#p0x-2",
        "a.wav#p4294967296",
        "mode = wrong\na.wav",
        "mode = layers\nmode = layers\na.wav",
        "commands = #s2\na.wav",
        "a.wav\ncommands = #X",
        "a.wav\ncommands = s1",
        "a.wav#t10.0\ncommands = #h 8000",
        "a.wav#v0.1 # a comment",
        "a.wav # #x\0",
        "a.wav\rignored.wav",
        "a.wav#p1.0000000001",
    ] {
        assert!(parse(s).is_err(), "{s:?}");
    }
    assert!(Selection::read(&mut vec![b' '; 16385].as_slice(), "a.wav.txtp").is_err());
    assert!(Selection::read(&mut b"\xff".as_slice(), "a.wav.txtp").is_err());
    let s = parse("\u{feff}# comment\r\n.\\audio/./방 1\\sound.FsB#s 2 # keep #X\r\nmode = mixed").unwrap();
    assert_eq!((s.file.as_str(), s.song), ("audio/방 1/sound.FsB", 2));
    let s = Selection::read(&mut b"".as_slice(), "/Music/a song.dfpwm #3.txtp").unwrap();
    assert_eq!((s.file.as_str(), s.song), ("a song.dfpwm", 3));
    assert_eq!(parse("a.wav# 2").unwrap().song, 0);
}

struct Directory {
    files: Vec<(&'static str, Arc<Vec<u8>>)>,
    new: bool,
}
impl Directory {
    fn with(files: Vec<(&'static str, Vec<u8>)>) -> Arc<Self> {
        Arc::new(Directory {
            files: files.into_iter().map(|(name, bytes)| (name, Arc::new(bytes))).collect(),
            new: true,
        })
    }
    fn probe(&self, raw: &str, name: &str) -> Res<Info> {
        probe_with(&mut raw.as_bytes(), name, &mut None, Some(self))
    }
    fn start(self: &Arc<Self>, raw: &str, name: &str) -> Res<Box<dyn Demux>> {
        open_with(Box::new(Arc::new(raw.as_bytes().to_vec())), name, Some(self.clone()))
    }
    fn reject(self: &Arc<Self>, raw: &str) {
        assert!(self.probe(raw, "x.txtp").is_err(), "probe {raw}");
        assert!(self.start(raw, "x.txtp").is_err(), "open {raw}");
    }
}
impl Beside for Directory {
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        self.files
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| Box::new(v.clone()) as Box<dyn Source>)
            .ok_or(Error::Missing)
    }
    fn new_console(&self) -> bool {
        self.new
    }
    fn rest(&self, _: u64, _: u64) -> Res<()> {
        Err(Error::Stopped)
    }
}

const RAW: &[u8] = b"\xAA\xAA\x11\x11\xAA\xAA\x11\x11";

#[test]
fn direct_matches_wrapper() {
    let d = Directory::with(vec![("a song.dfpwm", RAW.to_vec()), ("sub/a song.dfpwm", RAW.to_vec())]);
    for (line, path) in [
        ("\u{feff}# comment\r\na song.dfpwm #s1 \r\n", "z.TXTP"),
        ("a song.dfpwm#1", "z.TXTP"),
        ("a song.dfpwm", "z.txtp"),
        ("sub\\a song.dfpwm", "z.txtp"),
        ("", "/Music/a song.dfpwm#s1.txtp"),
    ] {
        let i = d.probe(line, path).unwrap();
        let mut f = d.start(line, path).unwrap();
        assert_eq!(i.codec, Some(f.stream().codec));
        let mut original = crate::open(Box::new(RAW), "a song.dfpwm").unwrap();
        assert_eq!(original.stream(), f.stream());
        let mut a = vec![0; f.stream().packet_bytes as usize];
        let mut b = a.clone();
        assert_eq!(f.next(&mut a), original.next(&mut b));
        assert_eq!(a, b);
        assert_eq!(f.seek(16), original.seek(16));
    }
    for bad in ["a song.dfpwm#2", "sub/a song.dfpwm#h44100", "MISSING/a song.dfpwm", "b.txtp", "a song.dfpwm#B0"] {
        d.reject(bad);
    }
    assert!(d.start("a song.dfpwm", "z.txtp*2").is_err());
    assert!(d.probe("a song.dfpwm", "z.txtp*2").is_err());
    assert!(probe_with(&mut b"a song.dfpwm".as_slice(), "x.txtp", &mut None, None).is_err());
}

fn put(data: &mut [u8], pos: usize, n: u32) {
    data[pos..pos + 4].copy_from_slice(&n.to_le_bytes());
}

fn bank() -> Vec<u8> {
    // Two 16-frame mono signed PCM entries at 4 and 16 kHz.
    let mut b = vec![0; 156];
    b[..4].copy_from_slice(b"FSB5");
    for (at, value) in
        [(4, 1), (8, 2), (12, 16), (16, 16), (20, 64), (24, 2), (64, 64), (68, 128 + 8), (72, 64), (76, 8), (80, 12)]
    {
        put(&mut b, at, value);
    }
    b[84..92].copy_from_slice(b"One\0Two\0");
    for (i, byte) in b[92..].iter_mut().enumerate() {
        *byte = (i + 10) as u8;
    }
    b
}

fn packet_bytes(d: &mut dyn Demux) -> Vec<u8> {
    let mut out = vec![];
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    let f = d.stream().pcm.unwrap();
    let stride = f.bytes as usize * f.channels as usize;
    let mut pos = 0;
    while let Some(p) = d.next(&mut buf).unwrap() {
        assert_eq!(p.at, pos);
        assert_eq!(p.len, p.frames as usize * stride);
        assert!(p.len > 0 && !p.warm_up);
        out.extend_from_slice(&buf[..p.len]);
        pos += p.frames as u64;
        assert!(pos <= d.stream().length());
    }
    assert_eq!(pos, d.stream().length());
    out
}

#[test]
fn track_is_one_based_and_metadata_follows_audio() {
    let b = bank();
    let d = Directory::with(vec![("set/a.fsb", b.clone()), ("a.fsb", b.clone())]);
    for (line, path) in [
        ("set/a.fsb#2", "z.txtp"),
        ("mode = segments\nset\\a.fsb #s 2 # selected", "z.txtp"),
        ("commands = #s2", "a.fsb.txtp"),
        ("", "/set/a.fsb#2.txtp"),
    ] {
        let i = d.probe(line, path).unwrap();
        assert_eq!((i.title.as_str(), i.track, i.tracks, i.rate, i.ms), ("Two", 2, 2, 16000, 1));
        assert!(i.pieces.is_empty() && i.details.is_empty() && i.sheet.is_none());
        assert_eq!((i.cover, i.lyrics), (Place::default(), Place::default()));
        let mut f = d.start(line, path).unwrap();
        assert_eq!(packet_bytes(&mut *f), &b[124..]);
    }
    for line in ["a.fsb#s 3", "a.fsb#s0", "set/a.fsb#2#1", "a.fsb#1~2", "a.fsb#2#v2"] {
        d.reject(line);
    }
    let mut first = d.start("set/a.fsb", "z.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *first), &b[92..124]);
    let mut edited = d.start("set/a.fsb#2#i#r2#R1", "z.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *edited), &b[128..154]);
}

fn wav(frames: usize, bytes: u16, channels: u16) -> Vec<u8> {
    let block = u32::from(bytes) * u32::from(channels);
    let len = block as usize * frames;
    let mut b = vec![0; 44 + len];
    b[..4].copy_from_slice(b"RIFF");
    b[8..16].copy_from_slice(b"WAVEfmt ");
    b[36..40].copy_from_slice(b"data");
    for (p, n) in [
        (4, 36 + len as u32),
        (16, 16),
        (20, 1 + 65536 * u32::from(channels)),
        (24, 32000),
        (28, 32000 * block),
        (32, block + 65536 * 8 * u32::from(bytes)),
        (40, len as u32),
    ] {
        put(&mut b, p, n);
    }
    for (i, v) in b[44..].iter_mut().enumerate() {
        *v = (41 * i + i / 3 + 71) as u8;
    }
    b
}

fn assert_seeks(d: &mut dyn Demux, expected: &[u8], stride: usize) {
    let n = d.stream().length();
    assert_eq!(expected.len() as u64, n * stride as u64);
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    for at in [
        n,
        n / 2,
        0,
        n.saturating_sub(1),
        1,
        2,
        31,
        32,
        33,
        511,
        512,
        513,
        1023,
        1024,
        1025,
        7500,
        7551,
        7552,
        7553,
        n / 3,
        0,
        u64::MAX,
    ] {
        let frame = at.min(n);
        assert_eq!(d.seek(at), Ok(frame));
        let mut off = frame as usize * stride;
        while let Some(p) = d.next(&mut buf).unwrap() {
            assert_eq!(p.at, off as u64 / stride as u64);
            assert_eq!(p.len, p.frames as usize * stride);
            assert!(p.len > 0 && !p.warm_up);
            assert_eq!(buf[..p.len], expected[off..off + p.len]);
            off += p.len;
        }
        assert_eq!(off, expected.len());
    }
}

#[test]
fn exact_pcm_edits_and_random_access() {
    for (bytes, channels) in [(1, 1), (2, 2), (3, 2), (4, 1)] {
        let b = wav(8600, bytes, channels);
        let stride = (bytes * channels) as usize;
        let dir = Directory::with(vec![("folder/a.wav", b.clone())]);
        let line = "folder/a.wav#h8000#t -0.125#b 1.0#r0:00.01#R0x40\ncommands = #p0x20#P3#i";
        let i = dir.probe(line, "z.txtp").unwrap();
        let mut d = dir.start(line, "z.txtp").unwrap();
        let silence = if bytes == 1 { 128 } else { 0 };
        let mut expected = vec![silence; stride * 32];
        expected.extend_from_slice(&b[44 + 80 * stride..44 + 7600 * stride]);
        expected.resize(7891 * stride, silence);
        assert_eq!((i.rate, i.ms, i.channels, i.bits), (8000, 986, channels as u8, (8 * bytes) as u8));
        assert_eq!(d.stream().rate, 8000);
        assert_eq!(packet_bytes(&mut *d), expected);
        assert_seeks(&mut *d, &expected, stride);
        let mut e = dir.start("folder/a.wav #t 0x10 #r1#R1 #i", "z.txtp").unwrap();
        assert_eq!(packet_bytes(&mut *e), b[44 + stride..44 + 15 * stride]);
        let mut e = dir.start("folder/a.wav #B 10 #r1 #R2 #p2 #P3", "z.txtp").unwrap();
        let mut want = vec![silence; 12 * stride];
        want[2 * stride..9 * stride].copy_from_slice(&b[44 + stride..44 + 8 * stride]);
        assert_eq!(packet_bytes(&mut *e), want);
        for bad in [
            "#t0",
            "#t -8600",
            "#t -8601",
            "#r8600",
            "#R8600",
            "#B0",
            "#B3#R3",
            "#r2#R8598",
            "#P999999.0",
            "#P4294967295",
            "#h0",
            "#t0.000000001",
        ] {
            dir.reject(&alloc::format!("folder/a.wav{bad}"));
        }
    }
}

#[test]
fn explicit_single_pass_overrides_repeat() {
    let mut b = vec![0; 44];
    b[..4].copy_from_slice(b"SWAV");
    b[16..20].copy_from_slice(b"DATA");
    b[24..28].copy_from_slice(&[1, 1, 128, 62]);
    b[30] = 1;
    b[32] = 1;
    b[36..].copy_from_slice(&[4, 5, 6, 7, 8, 9, 10, 11]);
    let dir = Directory::with(vec![("x/a.swav", b)]);
    let repeated = dir.start("x/a.swav", "z.txtp").unwrap();
    assert_eq!((repeated.stream().length(), repeated.stream().loop_points()), (128006, Some((2, 4))));
    let mut d = dir.start("x/a.swav #i", "z.txtp").unwrap();
    assert_eq!((d.stream().length(), d.stream().loop_points()), (4, None));
    assert_seeks(&mut *d, &[4, 5, 6, 7, 8, 9, 10, 11], 2);
    let mut d = dir.start("x/a.swav #i #r1 #t3 #p1", "z.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *d), [0, 0, 6, 7, 8, 9]);
    assert_eq!(dir.probe("x/a.swav #i #p 1.0", "z.txtp").unwrap().ms, 1000);
    dir.reject("x/a.swav#h8000");
    for line in ["x/a.swav#B9", "x/a.swav#e#B9"] {
        let mut d = dir.start(line, "x.txtp").unwrap();
        assert_eq!(packet_bytes(&mut *d), [4, 5, 6, 7, 8, 9, 10, 11, 8, 9, 10, 11, 8, 9, 10, 11, 8, 9]);
    }
    let mut d = dir.start("x/a.swav#E#B9", "x.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *d), [4, 5, 6, 7, 8, 9, 10, 11, 4, 5, 6, 7, 8, 9, 10, 11, 4, 5]);
    let mut d = dir.start("x/a.swav#l3#F", "x.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *d), [4, 5, 6, 7, 8, 9, 10, 11, 8, 9, 10, 11, 8, 9, 10, 11]);
}

fn psf(version: u8, body: &str) -> Vec<u8> {
    // Metadata and dependency resolution only. These contain no guest program.
    let mut b = vec![0; 16];
    b[..3].copy_from_slice(b"PSF");
    b[3] = version;
    b.extend_from_slice(b"[TAG]length=0:01\n");
    b.extend_from_slice(body.as_bytes());
    b
}

#[test]
fn psf_dependencies_and_owner_are_scoped() {
    let track = psf(0x11, "_lib=shared/base.ssflib\n_lib2=patch.ssflib\n");
    let dir = Directory::with(vec![
        ("pack/start.minissf", track.clone()),
        ("pack/shared/base.ssflib", psf(0x11, "_lib=common.ssflib\n")),
        ("pack/patch.ssflib", psf(0x11, "")),
        ("pack/common.ssflib", psf(0x11, "")),
        ("patch.ssflib", vec![0; 4]),
        ("shared/base.ssflib", vec![0; 4]),
    ]);
    let raw = "pack/start.minissf";
    let i = dir.probe(raw, "tmp.txtp").unwrap();
    assert_eq!((i.rate, i.ms), (44100, 1000));
    let d = dir.start(raw, "tmp.txtp").unwrap();
    let w = d.stream().whole.as_ref().unwrap();
    assert_eq!((w.kind, w.name.as_str()), (render::SSF, "start.minissf"));
    let beside = w.beside.as_ref().unwrap();
    assert!(beside.new_console());
    assert!(matches!(beside.rest(0, 10), Err(Error::Stopped)));
    assert_eq!(beside.open(render::SELF).unwrap().len(), track.len() as u64);
    assert!(beside.open("shared/base.ssflib").unwrap().len() > 4);
    for name in
        ["../patch.ssflib", "/patch.ssflib", "X:patch.ssflib", "*0.ssflib", "local.txtp", "sub\\..\\patch.ssflib"]
    {
        assert!(beside.open(name).is_err());
    }
    let old = Arc::new(Directory { files: dir.files.clone(), new: false });
    old.reject(raw);
    let absent = Directory::with(vec![
        ("pack/start.minissf", track),
        ("shared/base.ssflib", psf(0x11, "")),
        ("pack/patch.ssflib", psf(0x11, "")),
    ]);
    absent.reject(raw);
    for line in [
        "",
        "_lib=bad.ssflib",
        "_lib=../patch.ssflib",
        "_lib=/patch.ssflib",
        "_lib=\\\\nas\\patch.ssflib",
        "_lib=other.txtp",
        "_lib=cycle.ssflib",
        "_lib3=patch.ssflib",
        "_lib=patch.ssflib\n_lib=patch.ssflib",
        "_lib=patch.ssflib\n_lib2=missing.ssflib",
    ] {
        let d = Directory::with(vec![
            ("pack/start.minissf", psf(0x11, line)),
            ("pack/bad.ssflib", psf(0x12, "")),
            ("pack/patch.ssflib", psf(0x11, "")),
            ("pack/cycle.ssflib", psf(0x11, "_lib=cycle.ssflib")),
            ("pack/other.txtp", psf(0x11, "")),
        ]);
        d.reject(raw);
    }
}

#[test]
fn detached_sequence_and_bank_permissions() {
    let mut b = vec![0; 58];
    b[..8].copy_from_slice(b"SSAR\xff\xfe\0\x01");
    b[16..20].copy_from_slice(b"DATA");
    b[56..].copy_from_slice(&[0xff, 0xff]);
    for (p, n) in [(8, 58), (12, 0x10010), (20, 42), (24, 56), (28, 2), (32, 0), (44, 1)] {
        put(&mut b, p, n);
    }
    let raw = "folder/a.ssar#s2";
    let mut sbnk = vec![0; 60];
    sbnk[..4].copy_from_slice(b"SBNK");
    put(&mut sbnk, 8, 60);
    sbnk[16..20].copy_from_slice(b"DATA");
    let rootbank = Directory::with(vec![("folder/a.ssar", b.clone()), ("a.sbnk", b"SBNK".to_vec())]);
    rootbank.reject(raw);
    let single = Directory::with(vec![("folder/a.ssar", b.clone()), ("folder/a.sbnk", sbnk.clone())]);
    assert_eq!(single.probe(raw, "a.txtp").unwrap().track, 2);
    let d = single.start(raw, "a.txtp").unwrap();
    let w = d.stream().whole.as_ref().unwrap();
    assert_eq!((&w.name[..], w.song), ("a.ssar", 2));
    assert_eq!(w.beside.as_ref().unwrap().open("a.sbnk").unwrap().len(), 60);
    b[48] = 1;
    let two = Directory::with(vec![("folder/a.ssar", b.clone()), ("folder/a.sbnk", sbnk.clone())]);
    two.reject(raw);
    // INFO has two bank entries, only entry 1 points to a bank in FAT.
    let mut sdat = vec![0; 156];
    sdat[..4].copy_from_slice(b"SDAT");
    sdat[64..68].copy_from_slice(b"INFO");
    sdat[128..132].copy_from_slice(b"FAT ");
    for (pos, n) in [
        (8, 216),
        (12, 64),
        (24, 64),
        (28, 64),
        (32, 128),
        (36, 28),
        (80, 40),
        (104, 2),
        (112, 52),
        (136, 1),
        (140, 156),
        (144, 60),
    ] {
        put(&mut sdat, pos, n);
    }
    sdat[120..128].fill(0xff);
    sdat.extend_from_slice(&sbnk);
    for idx in [0usize, 24, 28, 32, 36, 80, 104, 112, 116, 140, 144, 156, 164, 172, 212] {
        let mut broken = sdat.clone();
        put(&mut broken, idx, u32::MAX);
        let invalid = Directory::with(vec![("folder/a.ssar", b.clone()), ("folder/a.sdat", broken)]);
        assert!(invalid.probe(raw, "a.txtp").is_err(), "corrupted SDAT field {idx}");
        invalid.reject(raw);
    }
    let archive = Directory::with(vec![("folder/a.ssar", b), ("folder/a.sdat", sdat)]);
    archive.reject("folder/a.ssar#1");
    assert_eq!(archive.probe(raw, "a.txtp").unwrap().track, 2);
}

#[test]
fn paired_mono_inside_subdir_and_original_tail() {
    fn dsp(x: u8) -> Vec<u8> {
        let mut b = vec![0; 104];
        for (at, value) in [(3, 14), (7, 16), (10, 0x7d), (13, 1), (19, 5), (23, 12), (97, x)] {
            b[at] = value;
        }
        b
    }
    let dir = Directory::with(vec![("fx/a_l.dsp", dsp(0x12)), ("fx/a_r.dsp", dsp(0x34)), ("a_r.dsp", dsp(0x56))]);
    for raw in ["fx/a_l.dsp#i", "fx/a_r.dsp#i"] {
        let i = dir.probe(raw, "a.txtp").unwrap();
        assert_eq!(i.channels, 2);
        let mut d = dir.start(raw, "a.txtp").unwrap();
        assert_eq!((d.stream().length(), d.stream().loop_points()), (14, None));
        let b = packet_bytes(&mut *d);
        assert_eq!(&b[..8], [1, 0, 3, 0, 2, 0, 4, 0]);
        assert_seeks(&mut *d, &b, 4);
    }
}

#[test]
#[cfg(ft_all_codecs)]
fn correction_file_is_optional_but_never_taken_from_the_parent() {
    let block = |count, kind| {
        let mut b = vec![0; 36];
        b[..4].copy_from_slice(b"wvpk");
        put(&mut b, 4, 28);
        put(&mut b, 8, 0x410);
        put(&mut b, 12, count);
        put(&mut b, 20, count);
        put(&mut b, 24, 0x1809 | (9 << 23));
        b[32] = kind;
        b[33] = 1;
        b
    };
    let raw = "fx/a.wv";
    let main = block(441, 10);
    let absent = Directory::with(vec![("fx/a.wv", main.clone()), ("a.wvc", block(442, 11))]);
    let d = absent.start(raw, "a.txtp").unwrap();
    assert_ne!(d.stream().extra, b"WVC");
    let pair = Directory::with(vec![("fx/a.wv", main.clone()), ("fx/a.wvc", block(441, 11))]);
    let mut d = pair.start(raw, "a.txtp").unwrap();
    assert_eq!(d.stream().extra, b"WVC");
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    let p = d.next(&mut buf).unwrap().unwrap();
    assert_eq!((p.len, p.frames), (76, 441));
    assert_eq!((&buf[4..40], &buf[40..76]), (&main[..], &block(441, 11)[..]));
    assert_eq!(pair.probe(raw, "a.txtp").unwrap().ms, 10);
    for bad in [vec![0; 32], block(442, 11)] {
        Directory::with(vec![("fx/a.wv", main.clone()), ("fx/a.wvc", bad)]).reject(raw);
    }
}

#[test]
fn atari_sample_tables_use_the_target_folder() {
    let mut m = vec![0; 0x270];
    m[..6].copy_from_slice(&[0xff, 0xff, 0, 0x40, 0x69, 0x42]);
    for ch in 0..4 {
        let pos = 0x1d0 + ch * 8;
        m[0x1c6 + ch] = (pos - 6) as u8;
        m[0x1ca + ch] = 0x41;
        m[pos..pos + 8].copy_from_slice(&[0, 0, 254, 0, 0, 0, 254, 0]);
    }
    m[0x1ce] = 64;
    m[0x1cf] = 1;
    m[6..8].copy_from_slice(&[0xea, 0x41]);
    m[0x46..0x48].copy_from_slice(&[0x2a, 0x42]);
    m[0x1f0] = 0xaf;
    m[0x230..0x234].copy_from_slice(&[0x40, 24, 0xbf, 0xfe]);
    let mut side = vec![0; 288];
    side[0] = 0x80;
    side[16] = 0x81;
    let dir = Directory::with(vec![
        ("mod/a.md1", m.clone()),
        ("mod/a.md2", m.clone()),
        ("mod/a.d15", side.clone()),
        ("a.d8", side.clone()),
    ]);
    assert_eq!(dir.probe("mod/a.md1", "x.txtp").unwrap().codec, Some(Codec::Render));
    dir.reject("mod/a.md2");
    let both = Directory::with(vec![("mod/a.md1", m.clone()), ("mod/a.md2", m.clone()), ("mod/a.d8", side.clone())]);
    for raw in ["mod/a.md1", "mod/a.md2"] {
        assert_eq!(both.start(raw, "x.txtp").unwrap().stream().whole.as_ref().unwrap().kind, render::ATARI);
    }
    side[16] = 0x82;
    Directory::with(vec![("mod/a.md2", m), ("mod/a.d8", side)]).reject("mod/a.md2");
}

#[test]
fn finite_loops_match_explicit_sample_sequences() {
    let b = wav(8600, 2, 2);
    let dir = Directory::with(vec![("a.wav", b.clone())]);
    let input = &b[44..];
    // Short loops, a period crossing two packet boundaries and uncached long loops.
    for (a, b) in [(0, 1), (2, 7), (1021, 1028), (66, 1090), (327, 1352), (900, 5003), (0, 8600)] {
        let line = alloc::format!("a.wav#I {a} {b}#l3.0#F");
        let mut d = dir.start(&line, "x.txtp").unwrap();
        let mut expected = input[..a * 4].to_vec();
        for _ in 0..3 {
            expected.extend_from_slice(&input[a * 4..b * 4]);
        }
        expected.extend_from_slice(&input[b * 4..]);
        assert_eq!(dir.probe(&line, "x.txtp").unwrap().ms, ((expected.len() / 4) * 1000 / 32000) as u32);
        assert_eq!(packet_bytes(&mut *d), expected);
        assert_seeks(&mut *d, &expected, 4);

        let mut expected = vec![0; 3 * 4];
        for frame in 3..12890 {
            let at = if frame < a { frame } else { a + (frame - a) % (b - a) };
            expected.extend_from_slice(&input[at * 4..at * 4 + 4]);
        }
        expected.extend_from_slice(&[0; 4 * 5]);
        let line = alloc::format!("a.wav#I{a} {b}#B12900#r3#R10#p3#P5");
        let mut d = dir.start(&line, "x.txtp").unwrap();
        assert_eq!(packet_bytes(&mut *d), expected);
        assert_seeks(&mut *d, &expected, 4);
    }
    let mut d = dir.start("a.wav #E #l2 #F", "x.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *d), input.repeat(2));
    let mut d = dir.start("a.wav #e #B 9000", "x.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *d), input.repeat(2)[..36000]);
    let mut d = dir.start("a.wav #I0.005 0.010 #l2 #F #h8000", "x.txtp").unwrap();
    assert_eq!(packet_bytes(&mut *d), [&input[..320], &input[160..]].concat());
    for bad in [
        "#I3",
        "#I1 3#F",
        "#l2#F",
        "#E#i#B1",
        "#E#B20#l2#F",
        "#I2 2#B3",
        "#I 10 8601#B20",
        "#I0#B0",
        "#I4 6#B10#t3",
        "#I4 6 7#B8",
        "#I0#F#l1.5",
        "#I0#l-1#F",
        "#I0#l4294967295#F",
        "#I2 1.0#B10",
        "#I0#b60",
        "#I0#L",
        "#I0#F#F#l3",
        "#E#e#B10",
    ] {
        dir.reject(&alloc::format!("a.wav{bad}"));
    }
}

#[test]
fn cached_one_frame_repeat_minimizes_decoder_reads() {
    use core::sync::atomic::{AtomicUsize, Ordering};
    static READS: AtomicUsize = AtomicUsize::new(0);
    struct Count(Box<dyn Demux>);
    impl Demux for Count {
        fn stream(&self) -> &Stream {
            self.0.stream()
        }
        fn next(&mut self, buf: &mut [u8]) -> Res<Option<Packet>> {
            READS.fetch_add(1, Ordering::Relaxed);
            self.0.next(buf)
        }
        fn seek(&mut self, p: u64) -> Res<u64> {
            self.0.seek(p)
        }
    }
    let input = wav(6, 2, 1);
    let d = crate::open(Box::new(Arc::new(input.clone())), "a.wav").unwrap();
    let spec = Selection::read(&mut b"a.wav#I 2 3#B 1.0".as_slice(), "a.txtp").unwrap();
    let mut d = spec.edit.apply(Box::new(Count(d))).unwrap();
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    let mut packets = 0;
    while let Some(p) = d.next(&mut buf).unwrap() {
        if p.at >= 2 {
            assert_eq!(buf[..p.len], input[48..50].repeat(p.frames as usize));
        }
        packets += 1;
    }
    assert!(packets <= 33);
    assert_eq!(READS.load(Ordering::Relaxed), 2);
    assert_eq!(d.seek(19000), Ok(19000));
    assert!(d.next(&mut buf).unwrap().is_some());
    assert_eq!(READS.load(Ordering::Relaxed), 2);
}
