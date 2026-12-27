// SPDX-License-Identifier: GPL-3.0-only
//! Read the synthetic card of tools/formats/more.py. No card is required for ordinary tests.
use ft_base::{Error, Res, Source};
use std::{fs, path::PathBuf, sync::Arc};

fn card() -> Option<PathBuf> {
    let root = std::env::var_os("FT_FORMATS_MORE").map(PathBuf::from).filter(|path| path.is_dir());
    if root.is_none() {
        eprintln!("skipped: set FT_FORMATS_MORE to the synthetic card");
    }
    root
}

fn read(root: &std::path::Path, path: &str) -> Vec<u8> {
    fs::read(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn picture(bytes: Vec<u8>) -> Res<()> {
    let fit = ft_image::Fit { w: 400, h: 240, fill: false };
    let (_, mut job) = ft_photo::still(Box::new(Arc::new(bytes)), fit, 6 << 20)?;
    for _ in 0..20_000 {
        if job.step()? {
            let ft_photo::Answer::Pixels(p) = job.finish()? else { return Err(Error::Short) };
            assert!(p.w > 0 && p.h > 0 && p.rgb.len() == p.w as usize * p.h as usize * 3);
            return Ok(());
        }
    }
    panic!("unfinished picture")
}

#[test]
#[ignore]
fn long_pictures() {
    let Some(root) = card() else { return };
    let endings = "jpg jpeg jpe jfif mpo png gif webp bmp dib tiff tga icb vda vst ppm pgm pbm pnm sgi rgb bw \
                   ico cur psd xpm wbmp sun ras xbm rgba dds qoi pcx tif apng";
    assert_eq!(endings.split_ascii_whitespace().count(), 36);
    let mut failed = Vec::new();
    for ext in endings.split_ascii_whitespace() {
        let path = format!("Pictures/{ext}.{ext}");
        assert!(ft_image::supported(&path));
        if let Err(e) = picture(read(&root, &path)) {
            failed.push((ext, e));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
    for path in ["broken.jpg", "heic.heic"] {
        assert!(picture(read(&root, &format!("Pictures/{path}"))).is_err(), "{path}");
    }
}

fn chapter(mut bytes: &[u8], name: &str) -> Res<()> {
    let book = ft_books::open(&mut bytes, name)?;
    let mut content = false;
    ft_books::finish(book.chapter(&mut bytes, 0, |piece| {
        content |= !piece.text.is_empty() || !piece.paragraphs.is_empty();
        Ok(())
    }))?;
    assert!(content, "{name}");
    Ok(())
}

#[test]
#[ignore]
fn long_books() {
    let Some(root) = card() else { return };
    let names = "txt.txt md.md html.html csv.csv cbt.cbt cbz.cbz docx.docx epub.epub fbz.fbz fodt.fodt hml.hml \
                 hwp-text.hwp hwpx.hwpx layout.pdf mobi.mobi odt.odt pdb.pdb rtf.rtf sheets.xlsx slides.pptx tcr.tcr";
    let mut failed = Vec::new();
    for name in names.split_ascii_whitespace() {
        if let Err(e) = chapter(&read(&root, &format!("Books/{name}")), name) {
            failed.push((name, e));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
    for name in ["locked.pdf", "hwp-password.hwp", "cbr.cbr"] {
        assert!(chapter(&read(&root, &format!("Books/{name}")), name).is_err(), "{name}");
    }
}

#[test]
#[ignore]
fn long_films() {
    let Some(root) = card() else { return };
    use ft_video::{Film, Kind, Words};
    for ext in ["avi", "mp4", "mkv", "webm", "3gp", "mpg"] {
        let path = format!("Films/{ext}.{ext}");
        let data = read(&root, &path);
        let mut film = Film::open(&data[..], &path).unwrap_or_else(|e| panic!("{ext}: {e:?}"));
        let (mut video, mut audio, mut packet) = (0, 0, Vec::new());
        while let Some(p) = film.packet(&mut packet).unwrap() {
            match film.info().tracks[p.track].kind {
                Kind::Picture(_) => video += 1,
                Kind::Sound(_) => audio += 1,
                _ => {}
            }
            assert!(video + audio < 20_000, "{ext}");
        }
        assert!(video > 200 && audio > 0, "{ext}: {video} pictures, {audio} sounds");
    }
    for (name, ext) in [("avi", "srt"), ("mp4", "smi"), ("mkv", "vtt"), ("webm", "ass")] {
        let words = Words::parse(&read(&root, &format!("Films/{name}.{ext}")), ext).unwrap();
        assert!(words.iter().any(|w| w.at(2000).is_some_and(|c| c.text == format!("자막 {ext}"))), "{ext}: {words:?}");
    }
}

#[test]
#[ignore]
fn long_lyrics() {
    let Some(root) = card() else { return };
    use ft_text::lyrics::{parse, Kind};
    for (name, timed) in [("lrc.lrc", true), ("in the tag.m4a", false), ("timed in the tag.flac", true)] {
        let mut data = read(&root, &format!("Music/Words/{name}"));
        if !name.ends_with(".lrc") {
            let place = ft_media::probe(&mut &data[..], name).unwrap().lyrics;
            let mut source = ft_media::at_place(Box::new(Arc::new(data)), place).unwrap();
            data = vec![0; source.len() as usize];
            source.read_full(0, &mut data).unwrap();
        }
        let words = parse(&data, Kind::Lrc);
        assert_eq!(words.lines.len(), 3, "{name}");
        assert_eq!(words.lines[1].text, "둘째 줄");
        assert_eq!(words.lines[1].ms, timed.then_some(3000));
    }
}

#[test]
#[ignore]
fn long_ape() {
    let Some(root) = card() else { return };
    for name in ["ape 4000.ape", "renamed.mp3"] {
        let data = read(&root, &format!("Music/Heavy/{name}"));
        let track = ft_media::open(Box::new(Arc::new(data)), name).unwrap();
        assert_eq!(track.stream().work(), Some(138));
    }
    let data = read(&root, "Music/Heavy/ape 5000.ape");
    assert_eq!(ft_media::probe(&mut &data[..], "ape 5000.ape"), Err(Error::Unsupported("APE Insane")));
}
