// SPDX-License-Identifier: MIT
//! Every kind of file the player knows comes into the library, looked at by the real reader and not by a made-up one.
use crate::fake::{finish, Card};
use crate::table::UNREAD;
use crate::{Library, Scan};
use ft_media::Codec;
use std::sync::Arc;

/// All endings of `ft_media::playable` except THP and TS, which have separate film tests
const ALL: &str = "tta wv ape mac mpc mp+ mpp tak ac3 eac3 ec3 amr awb spx dsf dff wma asf wmv caf w64 au snd voc \
    dts dtshd thd truehd mlp oma aa3 at3 at9 aea hca xma xwma xwm shn osq rka wa bonk acm vqf qoa sbc msbc ra rm rmvb gsm g722 g723 g723_1 tco rco g728 g729 vox lbc ilbc qcp dss \
    aptx aptxhd nist sph pvf paf fap wve iss xa xai 8svx svx 16sv ircam htk avr hcom aud adp \
    lopus nop idsp hps bns mca str ads ss2 vgs msf xvag ktss kns rwsd brwsd fsb bank fev afs aax acb bcsar bfsar brsar rwar bcwar bfwar xwb sgxd sgd sgh sgb kvs nus3bank bnk pck wem brstm bcstm bfstm brwav bcwav bfwav bwav strm swav dsp adx vag ast \
    mp3 mp2 mp1 mpa m2a m1a aac adts alac m4a m4b m4r mp4 mov flac ogg oga opus wav wave aif aiff aifc mka mkv webm weba \
    mod xm s3m it mtm 669 med stm amf gdm ult uni asy imf okt stx far ptm dbm mmd mmd0 mmd1 mmd2 mmd3 nst wow psm mdl umx rtm liq sfx dsm mt2 ahx hvl ims digi dtm mptm mo3 plm c67 dmf ams gt2 j2b symmod fc fc13 fc14 smod hip hipc mdat tfx \
    mid midi rmi kar rcp r36 g36 g18 mus xmi hmi hmp nsf nsfe gbs spc hes ay sap kss vgm vgz gym s98 mdx ym vtx sndh sc68 pt3 psg pt1 pt2 stc stp asc as0 psc sqt ftc gtr rad hsc wlf lds a2m amd mad dfm rol d00 mkj ksm rix mkf xad dro cmf sid psid rsid sdat sseq ncsf minincsf 2sf mini2sf gsf minigsf psf minipsf usf miniusf qsf miniqsf ssf minissf minidsf psf2 minipsf2 \
    mdsp ste mpdsp ddsp dspw iadp csmp g1l dtk svag kwa itl lstm mcadpcm ndp adpcmx wsd was isws trk switch_audio sad sadl bms \
    3ga 3gp 3g2 dfpwm txtp mmf mld mfi bcseq cseq bfseq fseq brseq rseq bcwsd cwsd ssar latm loas oxm m15 stk ice st26 sfx2 mms pt36 mmcmp pp pp20 xpk cba etx gmc xmf gtk dsym itp puma 667 fmt rtttl rttl rtx imy imelody emy cmc cm3 cmr cms dmc dlt mpt mpd rmt tmc tm8 tm2 md1 md2";

fn scan(card: &Card, old: &Arc<Library>) -> Arc<Library> {
    finish(Scan::new(old.clone()), card).unwrap()
}
fn le(words: &[(u32, usize)]) -> Vec<u8> {
    words.iter().flat_map(|&(x, n)| x.to_le_bytes().into_iter().take(n)).collect()
}

#[test]
fn ringtones_and_short_lc3_survive_game_sound_filter_and_rescan() {
    let card = Card::default();
    card.mem.put("/Music/Test.RTTTL", b"Test:d=4,o=5,b=120:p,8p".to_vec());
    // A single 10 ms LC3 packet, 60 samples plus 20 samples of decoder delay.
    let mut lc = le(&[(0xcc1c, 2), (18, 2), (80, 2), (160, 2), (1, 2), (1000, 2), (0, 2), (60, 4), (20, 2)]);
    lc.resize(40, 0);
    card.mem.put("/Music/Probe.Lc3", lc);
    for i in 0..5 {
        let mut wav =
            b"RIFF\x74\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0dataP\0\0\0".to_vec();
        wav.resize(124, 128);
        card.mem.put(&format!("/Music/noise{i}.wav"), wav);
    }
    let mut lib = Arc::new(Library::empty());
    for _ in 0..2 {
        lib = scan(&card, &lib);
        assert_eq!(lib.len(), 7);
        assert_eq!(lib.songs().len(), 2);
        for (file, codec) in [("/Music/Test.RTTTL", Codec::Pcm), ("/Music/Probe.Lc3", Codec::Lc3)] {
            let id = lib.by_path(file).unwrap();
            assert!(lib.row(id).is_some());
            let song = lib.song(id);
            if codec == Codec::Lc3 && !ft_media::ALL_CODECS {
                // Keep the file address for saved lists even when this build
                // has no decoder. Never present an unavailable codec as ready.
                assert_eq!((song.broken, song.codec, song.ms), (true, None, 0), "{file}");
            } else {
                assert_eq!((song.broken, song.codec), (false, Some(codec)), "{file}");
                assert!((1..5000).contains(&song.ms), "{file}");
            }
        }
    }
}

#[test]
fn short_usf_cues_do_not_hide_a_music_folder() {
    let card = Card::default();
    for (name, ext, len) in [("Alpha", "usf", "1.1"), ("Bravo", "miniusf", "0.7"), ("Charlie", "USF", "6")] {
        let mut bytes = b"PSF!\0\0\0\0\0\0\0\0\0\0\0\0[TAG]".to_vec();
        bytes.extend_from_slice(format!("title={name}\nlength={len}\n").as_bytes());
        card.mem.put(&format!("/Music/{name}.{ext}"), bytes);
    }
    let lib = scan(&card, &Arc::new(Library::empty()));
    assert_eq!(lib.songs().len(), 3);
    assert_eq!(lib.songs().iter().map(|&i| lib.song(i).ms).collect::<Vec<_>>(), [1100, 700, 6000]);
}

/// One SD can travel between generations. A cached entry cannot grant USF support.
#[test]
fn usf_follows_the_console_and_libraries_stay_hidden() {
    let card = Card::default();
    for (name, tags) in
        [("one.USF", "length=0:01.2\nfade=0.05"), ("two.miniUSF", "_lib=bank.usflib\nfade=0"), ("bank.usflib", "")]
    {
        let mut bytes = b"PSF!\0\0\0\0\0\0\0\0\0\0\0\0[TAG]title=Signal\nartist=Tester\ntrack=2\n".to_vec();
        bytes.extend_from_slice(tags.as_bytes());
        card.mem.put(&format!("/Music/{name}"), bytes);
    }
    card.mem.put("/Music/keep.mp3", vec![0x55; 700]);
    let mut lib = Arc::new(Library::empty());
    for new in [true, true, false, false, true] {
        lib = finish(Scan::for_console(lib, new), &card).unwrap();
        assert!(lib.by_path("/Music/keep.mp3").is_some());
        assert!(lib.by_path("/Music/bank.usflib").is_none());
        assert_eq!(lib.songs.len(), if new { 3 } else { 1 });
        for (name, ms) in [("one.USF", 1250), ("two.miniUSF", 150_000)] {
            let found = lib.by_path(&format!("/Music/{name}"));
            assert_eq!(found.is_some(), new);
            if let Some(id) = found {
                let song = lib.song(id);
                assert_eq!((song.title, song.artist, song.track, song.ms), ("Signal", "Tester", 2, ms));
                assert_eq!(song.codec, Some(Codec::Render));
            }
        }
    }
}

#[test]
fn dsf_sharing_a_card_preserves_recordings() {
    let card = Card::default();
    let files = [
        ("a.dsf", 0x12),
        ("b.minidsf", 0x12),
        ("c.ssf", 0x11),
        ("d.minissf", 0x11),
        ("x.psf2", 2),
        ("y.minipsf2", 2),
        ("z.psf2lib", 2),
        ("e.qsf", 0x41),
        ("f.miniqsf", 0x41),
        ("a.dsflib", 0x12),
        ("a.ssflib", 0x11),
        ("a.qsflib", 0x41),
    ];
    for (file, id) in files {
        let mut b = b"PSF!\0\0\0\0\0\0\0\0\0\0\0\0[TAG]length=0:01\ntitle=Signal\n".to_vec();
        b[3] = id;
        card.mem.put(&format!("/Music/{file}"), b);
    }
    card.mem.put("/Music/take.dsf", b"DSD \x1c\0\0\0".to_vec());
    let mut lib = Arc::new(Library::empty());
    for new in [true, true, false, false, true] {
        lib = finish(Scan::for_console(lib, new), &card).unwrap();
        assert!(lib.by_path("/Music/take.dsf").is_some());
        for (file, _) in files {
            let id = lib.by_path(&format!("/Music/{file}"));
            assert_eq!(id.is_some(), new && !file.ends_with("lib"), "{file} on New={new}");
            if let Some(id) = id {
                let s = lib.song(id);
                assert_eq!((s.codec, s.ms), (Some(Codec::Render), 1000));
            }
        }
    }
}

#[test]
fn spectrum_and_transport_streams() {
    let card = Card::default();
    let mut data = vec![0; 240];
    data[..13].copy_from_slice(b"ProTracker 3.");
    data[30] = 0x80;
    card.mem.put("/Music/dual.TS", data);
    card.mem.put("/Music/video.ts", vec![0x47; 188 * 4]);
    let lib = scan(&card, &Arc::new(Library::empty()));
    assert!(lib.by_path("/Music/dual.TS").is_some());
    assert_eq!(lib.film(0), Some(("/Music/video.ts", 752)));
    assert_eq!(lib.songs.len(), 1);
}

#[test]
fn films_with_the_endings_of_songs() {
    let card = Card::default();
    card.mem.put("/Music/a.wmv", include_bytes!("../../video/tests/old/wmv2.wmv").to_vec());
    card.mem.put("/Music/b.asf", include_bytes!("../../video/tests/old/wmv2.wmv").to_vec());
    card.mem.put("/Music/c.rm", include_bytes!("../../video/tests/old/rv20.rm").to_vec());
    let lib = scan(&card, &Arc::new(Library::empty()));
    assert_eq!((lib.songs.len(), lib.films.len()), (0, 3));
}

#[test]
fn console_films() {
    let card = Card::default();
    let mut sector = vec![0; 2352];
    sector[1..11].fill(255);
    sector[18] = 8;
    sector[24..28].copy_from_slice(&[0x60, 1, 1, 0x80]);
    for ext in ["xa", "str", "cpk", "film", "vqa", "mve", "4xm", "vmd", "anm", "rpl", "cmv", "tgq", "tgv", "tqi"] {
        card.mem.put(&format!("/Music/a.{ext}"), sector.clone());
    }
    sector[..4].copy_from_slice(b"MADk");
    card.mem.put("/Music/a.mad", sector.clone());
    sector[..8].copy_from_slice(b"SCHl(\0\0\0");
    sector[40..44].copy_from_slice(b"pIQT");
    card.mem.put("/Music/a.wve", sector);
    let lib = scan(&card, &Arc::new(Library::empty()));
    assert_eq!((lib.songs.len(), lib.films.len()), (0, 16));
}

#[test]
fn every_ending_comes_in() {
    let card = Card::default();
    let mut count = 0;
    for ext in ALL.split_ascii_whitespace() {
        card.mem.put(&format!("/Music/{ext}/a song.{ext}"), vec![0x55; 700]);
        card.mem.put(&format!("/Music/{ext}/LOUD.{}", ext.to_uppercase()), vec![]);
        count += 2;
    }
    for other in [
        "txt", "jpg", "lrc", "wvc", "d8", "d15", "sbnk", "swar", "bcbnk", "ibnk", "wsys", "aw", "qsflib", "ssflib",
        "dsflib", "psf2lib", "exe", "mp33",
    ] {
        card.mem.put(&format!("/Music/other/a.{other}"), vec![0x55; 700]);
    }
    let lib = scan(&card, &Arc::new(Library::empty()));
    for ext in ALL.split_ascii_whitespace() {
        assert!(lib.by_path(&format!("/Music/{ext}/a song.{ext}")).is_some(), "{ext}");
    }
    assert_eq!(lib.songs.len(), count);
    // rubbish has been looked at once, keeps its place, and is not opened at the next start
    assert!(lib.songs.iter().all(|s| s.flags & UNREAD == 0));
    card.opened();
    assert_eq!(scan(&card, &lib).songs.len(), count);
    assert_eq!(card.opened(), 0);
}

#[test]
fn whole_files_are_read() {
    let card = Card::default();
    let mut tta = b"TTA1".to_vec();
    tta.extend(le(&[(1, 2), (2, 2), (16, 2), (44_100, 4), (44_100, 4)]));
    tta.extend(ft_base::crc32(0, &tta).to_le_bytes());
    tta.extend(le(&[(16, 4)]));
    tta.extend(ft_base::crc32(0, &tta[22..]).to_le_bytes());
    tta.extend([0; 16]);
    let mut au = b".snd".to_vec();
    au.extend([24, 88_200, 3, 44_100, 1].iter().flat_map(|x: &u32| x.to_be_bytes()));
    au.resize(24 + 88_200, 0);
    card.mem.put("/Music/one.tta", tta);
    card.mem.put("/Music/two.au", au);
    let lib = scan(&card, &Arc::new(Library::empty()));
    for (path, codec) in [("/Music/one.tta", Codec::Tta), ("/Music/two.au", Codec::Pcm)] {
        let s = lib.song(lib.by_path(path).unwrap());
        assert_eq!((s.codec, s.rate, s.broken), (Some(codec), 44_100, false), "{path}");
        assert!((900..=1100).contains(&s.ms), "{path}: {}", s.ms);
    }
}

/// The files `tools/formats2.py` lets FFmpeg make, as a card
#[test]
#[ignore]
fn files_of_others() {
    let dir = std::path::PathBuf::from(std::env::var_os("CARGO_TARGET_DIR").unwrap()).join("formats2");
    let card = Card::default();
    let mut all = vec![];
    for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
        let name = f.file_name().unwrap().to_str().unwrap();
        if !name.ends_with(".packets") && !name.ends_with(".pcm") {
            card.mem.put(&format!("/Music/{name}"), std::fs::read(&f).unwrap());
            all.push(format!("/Music/{name}"));
        }
    }
    assert!(!all.is_empty());
    let lib = scan(&card, &Arc::new(Library::empty()));
    for path in &all {
        if path.ends_with(".eac3") && !ft_media::Codec::Eac3.available() {
            // The index preserves playlist addresses across builds.
            let entry = lib.song(lib.by_path(path).unwrap());
            assert_eq!((entry.broken, entry.codec, entry.ms), (true, None, 0), "{path}");
            continue;
        }
        let s = lib.song(lib.by_path(path).unwrap());
        println!("{path}: {:?}, {} Hz, {} ms, {:?}", s.codec, s.rate, s.ms, s.title);
        // `z-`: hand-made ones of a few packets, shorter than a millisecond or without a true length
        assert!(!s.broken && s.codec.is_some() && (s.ms > 0 || path.contains("/z-")), "{path}");
    }
}
