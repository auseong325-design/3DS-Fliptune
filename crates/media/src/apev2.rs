// SPDX-License-Identifier: MIT
//! Trailing APE tags for Monkey's Audio, WavPack, Musepack and MPEG audio.
use crate::{chapters, second::*};
use alloc::string::ToString;
pub(crate) fn field_value(i: &mut Info, key: &str, value: &str) {
    if key.strip_prefix("WM/").unwrap_or(key).eq_ignore_ascii_case("genre") && value.len() <= 4096 {
        i.genre = field::genres(&[&i.genre, ";", value].concat());
        return;
    }
    let v = value.split('\0').next().unwrap_or("").trim();
    if v.is_empty() || v.len() > 4096 {
        return;
    }
    let k = key.strip_prefix("WM/").unwrap_or(key);
    match k.to_ascii_lowercase().as_str() {
        "title" => i.title = v.to_string(),
        "artist" | "author" => i.artist = v.to_string(),
        "album" | "albumtitle" => i.album = v.to_string(),
        "album artist" | "albumartist" => i.album_artist = v.to_string(),
        "titlesort" | "titlesortorder" => i.said.title = v.to_string(),
        "artistsort" | "artistsortorder" => i.said.artist = v.to_string(),
        "albumsort" | "albumsortorder" => i.said.album = v.to_string(),
        "albumartistsort" | "albumartistsortorder" => i.said.album_artist = v.to_string(),
        "composer" => i.composer = v.to_string(),
        "year" | "date" => i.year = field::year(v),
        "track" | "tracknumber" => (i.track, i.tracks) = field::pair(v),
        "disc" | "discnumber" | "partofset" => {
            let (d, n) = field::pair(v);
            i.disc = d.min(255) as u8;
            i.discs = n.min(255) as u8
        }
        "compilation" => i.compilation = v == "1",
        _ => {
            field::loudness(&mut i.gain, k, v);
        }
    }
}
/// Returns the audio end, excluding ID3v1 and the optional APE header too.
pub fn read_end(s: &mut dyn Source, mut end: u64, info: Option<&mut Info>) -> Res<u64> {
    if end > s.len() {
        return Err(Error::Short);
    }
    if end >= 128 && &read::<3>(s, end - 128)? == b"TAG" {
        end -= 128
    }
    if end < 32 {
        return Ok(end);
    }
    let f = read::<32>(s, end - 32)?;
    if &f[..8] != b"APETAGEX" {
        return Ok(end);
    }
    let mut r = Rd::new(&f[8..]);
    let version = r.u32le()?;
    let size = r.u32le()? as u64;
    let count = r.u32le()?;
    let flags = r.u32le()?;
    if !(1000..=2000).contains(&version) || size < 32 || size > end || flags & 0x20000000 != 0 {
        return Ok(end);
    }
    let mut at = end - size;
    let start = if flags >> 31 != 0 && at >= 32 && &read::<8>(s, at - 32)? == b"APETAGEX" { at - 32 } else { at };
    let Some(i) = info else { return Ok(start) };
    end -= 32;
    for _ in 0..count.min(256) {
        if at + 10 > end {
            break;
        }
        let mut b = [0; 264];
        let n = (end - at).min(b.len() as u64) as usize;
        s.read_full(at, &mut b[..n])?;
        let mut r = Rd::new(&b);
        let len = r.u32le()?;
        let kind = (r.u32le()? >> 1) & 3;
        let Some(k) = b[8..n].iter().position(|x| *x == 0) else { break };
        let key = core::str::from_utf8(&b[8..8 + k]).unwrap_or("");
        at += 9 + k as u64;
        if at + len as u64 > end {
            break;
        }
        if kind == 0 && key.eq_ignore_ascii_case("lyrics") {
            i.lyrics = Place { at, len, ..Default::default() }
        } else if kind == 0 && key.eq_ignore_ascii_case("cuesheet") && len as usize <= chapters::LONGEST {
            i.sheet = chapters::text(&bytes(s, at, len as u64, chapters::LONGEST as u32)?);
        } else if kind == 0 && len <= 4096 {
            let v = bytes(s, at, len as u64, 4096)?;
            if let Ok(v) = core::str::from_utf8(&v) {
                field_value(i, key, v)
            }
        } else if kind == 1
            && (key.eq_ignore_ascii_case("cover art (front)")
                || i.cover.len == 0 && key.to_ascii_lowercase().starts_with("cover art ("))
        {
            let v = bytes(s, at, len.min(1024) as u64, 1024)?;
            if let Some(n) = v.iter().position(|x| *x == 0) {
                let skip = n as u32 + 1;
                if skip < len {
                    i.cover = Place { at: at + skip as u64, len: len - skip, ..Default::default() }
                }
            }
        }
        at += len as u64;
    }
    Ok(start)
}
#[test]
fn footer() {
    let mut f = b"song".to_vec();
    f.extend_from_slice(b"\x03\0\0\0\0\0\0\0Title\0abcAPETAGEX");
    for n in [2000u32, 49, 1, 0, 0, 0] {
        f.extend_from_slice(&n.to_le_bytes())
    }
    let mut i = Info::default();
    assert_eq!(read_end(&mut &f[..], f.len() as u64, Some(&mut i)), Ok(4));
    assert_eq!(i.title, "abc");
}
