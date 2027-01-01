// SPDX-License-Identifier: MIT
//! What songs that are computed (game machines, trackers, MIDI) say about themselves: a look into the first bytes, the
//! renderer is not started.
use super::*;
use ft_base::room::zeros;
use ft_text::charset;

/// What the renderer plays of a song that does not say how long it is, and how long it fades at the end of the others. The kinds
/// whose length it finds out by itself, or in a list of its own, have 0 here.
const UNKNOWN: u32 = 158_000;
const FADE: u32 = 8_000;
/// The same limit as in `render::RenderDemux::open`
const HEAD: usize = 16 << 10;
/// Longer lists of names are not read.
const LIST: usize = 32 << 10;

/// The songs of an archive of the DS. Its streams know how long they are.
fn archive(src: &mut dyn Source, songs: &sdat::Songs) -> Vec<Piece> {
    let mut piece = |s: &sdat::Song| {
        let mut h = [0; 0x40];
        let known = s.stream.filter(|&(at, _)| src.read_full(at, &mut h).is_ok());
        let ms = known.map_or(0, |_| le32(&h, 0x24) as u64 * 1000 / le16(&h, 0x1C).max(1) as u64);
        Piece { title: text(songs.name(s)), ms: ms as u32 }
    };
    songs.all.iter().map(&mut piece).collect()
}
/// Packed programs of game consoles with lines of text behind them. Most of them hold only a few bytes and name the file
/// with the rest, which several songs share.
fn psf(src: &mut dyn Source, h: &[u8], i: &mut Info) -> Res<()> {
    let (more, packed) = (le32(h, 4) as u64, le32(h, 8) as u64);
    let at = 16 + more + packed;
    if at > src.len() {
        return Err(Error::Short);
    }
    let mut b = alloc::vec![0; (src.len() - at).min(HEAD as u64) as usize];
    src.read_full(at, &mut b)?;
    let b = b.strip_prefix(b"[TAG]").unwrap_or(&[]);
    let coding = if b.windows(5).any(|w| w.eq_ignore_ascii_case(b"utf8=")) { None } else { Some(charset::guess(b)) };
    if matches!(h[3], 0x11 | 0x12 | 0x41) && more != 0 {
        return Err(Error::Unsupported("PSF reserved data"));
    }
    let day_limit = matches!(h[3], 0x02 | 0x11 | 0x12 | 0x21 | 0x41);
    let (mut long, mut fade) = (0, None);
    let duration = |value: &str| {
        if day_limit {
            // The PSF engine ignores a time outside a day and caps fade at two minutes.
            let ms = parsed_time(value);
            (ms <= 86_400_000).then_some(ms)
        } else {
            Some(time(value))
        }
    };
    for line in b.split(|&c| c == b'\n' || c == 0) {
        let Some(k) = line.iter().position(|&c| c == b'=') else { continue };
        let (Ok(key), value) = (core::str::from_utf8(&line[..k]), line[k + 1..].trim_ascii()) else { continue };
        let value = match coding {
            Some(c) => charset::decode(value, c),
            None => String::from_utf8_lossy(value).into(),
        };
        match key.trim() {
            k if k.eq_ignore_ascii_case("length") => long = duration(&value).unwrap_or(0),
            k if k.eq_ignore_ascii_case("fade") => fade = duration(&value),
            k if k.eq_ignore_ascii_case("game") => i.album = value,
            k => apev2::field_value(i, k, &value),
        }
    }
    let unknown = if matches!(h[3], 0x24 | 0x25) { 0 } else { UNKNOWN };
    i.ms = if day_limit {
        let end = fade.unwrap_or(if long == 0 { FADE } else { 0 }).min(120_000);
        (if long == 0 { UNKNOWN - FADE } else { long }) + end
    } else if long > 0 {
        long + fade.unwrap_or(0)
    } else {
        unknown
    };
    // an archive without the number of the song
    if h[3] == 0x25 && more < 4 && packed > 2 {
        let mut part = sdat::Part { src, at: 18 + more, len: packed - 2 };
        let mut whole = Unpacked {
            inflate: ft_image::Deflate::new(true)?,
            held: Vec::new(),
            used: 0,
            from: 0,
            len: u32::MAX as u64,
            at: 0,
            src: &mut part,
        };
        i.pieces = sdat::Songs::packed(&mut whole)?
            .map_or(Vec::new(), |s| alike(s.all.iter().filter(|s| s.stream.is_none()).count(), 0));
    }
    Ok(())
}
/// `1:02:03.5`, `.5`, `3 min`: as far as it is a time. At most six hours.
fn time(s: &str) -> u32 {
    let ms = parsed_time(s);
    ms.min(21_599_000 + ms % 1000)
}
fn parsed_time(s: &str) -> u32 {
    let s = &s[..s.find(|c: char| !c.is_ascii_digit() && !matches!(c, ':' | '.' | ',')).unwrap_or(s.len())];
    let (whole, part) = s.split_once(['.', ',']).unwrap_or((s, ""));
    let number = |p: &str| if p.is_empty() { 0 } else { p.parse().unwrap_or(u32::MAX).min(99_999) };
    let secs = whole.split(':').fold(0, |n: u32, p| n.min(99_999) * 60 + number(p));
    let ms = part.bytes().map_while(|c| char::from(c).to_digit(10)).zip([100, 10, 1]).map(|(d, n)| d * n).sum::<u32>();
    secs.min(99_999) * 1000 + ms
}

/// Text that ends with a zero or with its field. `?` is what some write when they do not know.
fn text(b: &[u8]) -> String {
    let b = b.split(|&c| c == 0).next().unwrap_or(&[]).trim_ascii();
    match b {
        b"?" | b"<?>" => String::new(),
        _ => charset::decode(b, charset::guess(b)),
    }
}
fn atari_text(b: &[u8]) -> String {
    const HIGH:&str="ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥ßƒáíóúñÑªº¿⌐¬½¼¡«»ãõØøœŒÀÃÕ¨´†¶©®™ĳĲאבגדהוזחטיכלמנסעפצקרשתןךםףץ§∧∞αβΓπΣσµτΦΘΩδ∮φ∈∩≡±≥≤⌠⌡÷≈°•·√ⁿ²³¯";
    let b = b.split(|&x| x == 0).next().unwrap_or_default().trim_ascii();
    if let Ok(s) = core::str::from_utf8(b) {
        return s.into();
    }
    b.iter()
        .map(|&x| if x < 128 { char::from(x) } else { HIGH.chars().nth((x - 128) as usize).unwrap_or('�') })
        .collect()
}
fn field(h: &[u8], at: usize, len: usize) -> String {
    text(h.get(at..(at + len).min(h.len())).unwrap_or(&[]))
}
fn le16(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as u32)
}
fn le32(b: &[u8], at: usize) -> u32 {
    le16(b, at) | le16(b, at + 2) << 16
}
/// `n` songs that are all alike as far as the file says
fn alike(n: usize, ms: u32) -> Vec<Piece> {
    alloc::vec![Piece { title: String::new(), ms }; n]
}

fn japanese(b: &[u8]) -> String {
    match core::str::from_utf8(b.trim_ascii()) {
        Ok(t) => t.into(),
        Err(_) => charset::decode(b.trim_ascii(), charset::Charset::Cp932),
    }
}

// Follow the same IFF boundaries as the MIDI player. Only chunk headers and
// the two-byte directory count are needed to list songs, even in a large CAT.
fn xmi(src: &mut dyn Source, head: &[u8]) -> Res<Vec<Piece>> {
    struct Reader<'a> {
        src: &'a mut dyn Source,
        head: &'a [u8],
        left: u32,
        songs: usize,
    }
    impl Reader<'_> {
        fn read<const N: usize>(&mut self, at: u64) -> Res<[u8; N]> {
            let mut buf = [0; N];
            if let Some(b) = self.head.get(at as usize..at as usize + N) {
                buf.copy_from_slice(b);
            } else {
                self.src.read_full(at, &mut buf)?;
            }
            Ok(buf)
        }
        fn chunk(&mut self, at: &mut u64, end: u64) -> Res<([u8; 4], u64, u64)> {
            self.left = self.left.checked_sub(1).ok_or(Error::TooBig)?;
            if end - *at < 8 {
                return Err(Error::Short);
            }
            let h = self.read::<8>(*at)?;
            let size = u32::from_be_bytes([h[4], h[5], h[6], h[7]]) as u64;
            let start = *at + 8;
            let stop = start + size;
            if stop > end {
                return Err(Error::Short);
            }
            *at = (stop + (size & 1)).min(end);
            Ok(([h[0], h[1], h[2], h[3]], start, stop))
        }
        fn tracks(&mut self, mut at: u64, end: u64, cat: bool) -> Res<()> {
            if end - at < 4 || &self.read::<4>(at)? != b"XMID" {
                return Err(Error::Bad("XMI group"));
            }
            at += 4;
            let before = self.songs;
            while at < end {
                let (kind, start, stop) = self.chunk(&mut at, end)?;
                match &kind {
                    b"FORM" if cat => self.tracks(start, stop, false)?,
                    b"FORM" | b"CAT " => return Err(Error::Bad("XMI nesting")),
                    b"EVNT" => {
                        if start == stop {
                            return Err(Error::Short);
                        }
                        self.songs += 1;
                        if self.songs > 9999 {
                            return Err(Error::TooBig);
                        }
                    }
                    _ => {}
                }
            }
            if before == self.songs {
                return Err(Error::Bad("empty XMI group"));
            }
            Ok(())
        }
    }
    let len = src.len();
    let mut r = Reader { src, head, left: 32768, songs: 0 };
    let mut pos = 0;
    let (mut root, mut start, mut end) = r.chunk(&mut pos, len)?;
    let mut expected = None;
    if head.get(8..12) == Some(b"XDIR") {
        if end - start < 4 {
            return Err(Error::Short);
        }
        let mut at = start + 4;
        while at < end {
            let (kind, a, b) = r.chunk(&mut at, end)?;
            if &kind == b"INFO" {
                if b - a < 2 || expected.is_some() {
                    return Err(Error::Bad("XMI directory"));
                }
                expected = Some(u16::from_le_bytes(r.read(a)?) as usize);
            }
        }
        (root, start, end) = r.chunk(&mut pos, len)?;
        if expected.is_none() || &root != b"CAT " {
            return Err(Error::Bad("XMI directory"));
        }
    }
    r.tracks(start, end, &root == b"CAT ")?;
    if expected.is_some_and(|n| n != r.songs) {
        return Err(Error::Bad("XMI song count"));
    }
    let mut pieces = Vec::new();
    pieces.try_reserve_exact(r.songs).map_err(|_| Error::NoMemory)?;
    pieces.resize_with(r.songs, || Piece { title: String::new(), ms: 0 });
    Ok(pieces)
}

pub(crate) fn probe(src: &mut dyn Source, kind: u8, name: &str) -> Res<Info> {
    let len = src.len();
    if len == 0 {
        return Err(Error::Short);
    }
    let ext = name.rsplit_once('.').map_or("", |n| n.1);
    let ext = render::split(ext).map_or("", |n| n.0);
    if len > render::LARGEST && kind < render::ARCHIVE {
        return Err(Error::TooBig);
    }
    let mut i = Info { codec: Some(Codec::Render), rate: render::rate(kind, ext), channels: 2, ..Info::default() };
    if kind == 4 {
        let mut magic = [0; 11];
        if ext == "667" || src.read_at(0, &mut magic)? == magic.len() && magic == *b"FMTracker\x01\x01" {
            dosfm::probe(src, name, &mut i)?;
            return Ok(i);
        }
    }
    if kind == render::ATARI {
        atari::probe(src, name, &mut i)?;
        return Ok(collapse(i));
    }
    let mut h = alloc::vec![0; len.min(HEAD as u64) as usize];
    src.read_full(0, &mut h)?;
    match &h[..] {
        _ if ext.eq_ignore_ascii_case("mdx") && h.get(2..5) == Some(b"-lh") => {}
        _ if ext.eq_ignore_ascii_case("mdx") => {
            let n = h.windows(3).take(4096).position(|w| w == b"\r\n\x1a").ok_or(Error::Short)?;
            i.title = japanese(&h[..n]);
        }
        [b'N', b'E', b'S', b'M', 0x1A, ..] => {
            // of songs, title, artist
            (i.album, i.artist, i.pieces) =
                (field(&h, 14, 32), field(&h, 46, 32), alike(h.get(6).map_or(1, |&n| n.max(1)) as usize, UNKNOWN));
            // the second version has chunks behind the music
            let music = le32(&h, 0x7C) >> 8;
            if h.get(5).is_some_and(|&v| v >= 2) && music > 0 {
                chunks(src, 128 + music as u64, &mut i)?;
            }
        }
        [b'N', b'S', b'F', b'E', ..] => chunks(src, 4, &mut i)?,
        [b'G', b'B', b'S', ..] => {
            (i.album, i.artist, i.pieces) =
                (field(&h, 16, 32), field(&h, 48, 32), alike(h.get(4).map_or(1, |&n| n.max(1)) as usize, UNKNOWN));
        }
        // the others do not say how many songs they have
        [b'K', b'S', b'S', b'X', ..] if h.get(14).is_some_and(|&n| n >= 12) && le16(&h, 26) < 256 => {
            i.pieces = alike(le16(&h, 26) as usize + 1, UNKNOWN);
        }
        [b'K', b'S', b'C', b'C', ..] | [b'K', b'S', b'S', b'X', ..] | [b'H', b'E', b'S', b'M', ..] => {
            i.pieces = alike(1, UNKNOWN)
        }
        [b'Z', b'X', b'A', b'Y', b'E', b'M', b'U', b'L', ..] => ay(src, &h, &mut i)?,
        [b'S', b'A', b'P', b'\r' | b'\n', ..] => sap(&h, len, &mut i)?,
        _ if h.starts_with(b"SNES-SPC700 Sou") => spc(src, &h, &mut i)?,
        [b'S', b'9', b'8', b'1'..=b'3', ..] if h.len() >= (if h[3] == b'1' { 28 } else { 32 }) => {
            let at = le32(&h, 16) as u64;
            let dump = le32(&h, 20) as u64;
            let limit = if dump > at { dump.min(len) } else { len };
            if ((if h[3] == b'1' { 28 } else { 32 })..limit).contains(&at) {
                let mut tag = alloc::vec![0; (limit - at).min(4096) as usize];
                src.read_full(at, &mut tag)?;
                let t = tag.split(|&c| c == 0).next().unwrap_or_default();
                let t = t.strip_prefix(b"\xef\xbb\xbf").unwrap_or(t);
                if let Some(b) = t.strip_prefix(b"[S98]") {
                    for line in b.split(|&c| c == b'\n') {
                        let line = japanese(line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(line));
                        let Some((key, value)) = line.split_once(['=', '＝']) else { continue };
                        let mut ascii = [0u8; 8];
                        let mut n = 0;
                        for c in key.trim().chars().take(9) {
                            let c = if ('！'..='～').contains(&c) { c as u32 - 0xfee0 } else { c as u32 };
                            if n == 8 || c > 127 {
                                n = 0;
                                break;
                            }
                            ascii[n] = (c as u8).to_ascii_lowercase();
                            n += 1;
                        }
                        let field = match &ascii[..n] {
                            b"title" => &mut i.title,
                            b"artist" | b"composer" => &mut i.artist,
                            b"game" | b"album" => &mut i.album,
                            b"genre" => &mut i.genre,
                            _ => continue,
                        };
                        if field.is_empty() {
                            *field = value.trim().into();
                        }
                    }
                } else if h[3] != b'3' {
                    i.title = japanese(t);
                }
            }
        }
        _ if h.get(12..16) == Some(b"SNDH") => {
            let tags = &h[16..h.len().min(8192)];
            let tags = &tags[..tags.windows(4).position(|w| w == b"HDNS").unwrap_or(tags.len())];
            let tag = |key: &[u8]| {
                tags.windows(key.len()).position(|w| w == key).map(|p| &tags[p + key.len()..]).unwrap_or_default()
            };
            let count =
                tag(b"##").get(..2).and_then(|s| core::str::from_utf8(s).ok()?.parse::<usize>().ok()).unwrap_or(1);
            if count == 0 {
                return Err(Error::Short);
            }
            i.album = atari_text(tag(b"TITL"));
            i.artist = atari_text(tag(b"COMM"));
            i.pieces = alike(count, UNKNOWN);
            for (song, bytes) in i.pieces.iter_mut().zip(tag(b"TIME").chunks_exact(2)) {
                let sec = u16::from_be_bytes([bytes[0], bytes[1]]);
                if sec > 0 {
                    song.ms = u32::from(sec) * 1000;
                }
            }
        }
        _ if h.starts_with(b"SC68 M") => {
            let mut at = if h.starts_with(b"SC68 M2") { 8 } else { 56 };
            if h.get(at..at + 4) != Some(b"SC68") {
                return Err(Error::Short);
            }
            at += 8;
            for _ in 0..4096 {
                if at + 8 > len as usize {
                    break;
                }
                let mut q = [0; 8];
                src.read_full(at as u64, &mut q)?;
                let n = le32(&q, 4) as usize;
                at += 8;
                if n > len as usize - at || &q[..2] != b"SC" {
                    return Err(Error::Short);
                }
                match &q[2..4] {
                    b"EF" => break,
                    b"MU" => {
                        if i.pieces.len() >= 99 {
                            return Err(Error::Short);
                        }
                        i.pieces.push(Piece { title: String::new(), ms: UNKNOWN });
                    }
                    id @ (b"FN" | b"AN" | b"MN") => {
                        let mut b = [0; 128];
                        src.read_full(at as u64, &mut b[..n.min(128)])?;
                        let s = atari_text(&b);
                        if id == b"FN" {
                            i.album = s;
                        } else if id == b"AN" && i.artist.is_empty() {
                            i.artist = s;
                        } else if id == b"MN" {
                            if let Some(piece) = i.pieces.last_mut() {
                                piece.title = s;
                            }
                        }
                    }
                    _ => {}
                }
                at += n;
            }
            if i.pieces.is_empty() {
                return Err(Error::Short);
            }
        }
        _ if h.starts_with(b"Vgm ") => vgm(src, &h, &mut i)?,
        _ if h.starts_with(b"GYMX") => {
            // `Unknown Song`, `Unknown Game`
            let known = |at| Some(field(&h, at, 32)).filter(|s| !s.starts_with("Unknown ")).unwrap_or_default();
            (i.title, i.album, i.artist) = (known(4), known(36), known(68));
        }
        [b'P' | b'R', b'S', b'I', b'D', ..] if h.len() >= 0x76 => {
            // how long they are says only a list for all such songs, which the decoder reads
            i.pieces = alike(u16::from_be_bytes([h[14], h[15]]).clamp(1, 256) as usize, 0);
            (i.album, i.artist) = (field(&h, 0x16, 32), field(&h, 0x36, 32));
            i.year = core::str::from_utf8(&h[0x56..0x5A]).ok().and_then(|y| y.parse().ok()).unwrap_or(0);
        }
        [b'S', b'D', b'A', b'T', ..] | [b'S', b'S', b'A', b'R', ..] => {
            let songs = sdat::Songs::read(src, true)?.ok_or(Error::Short)?;
            i.pieces = archive(src, &songs);
        }
        [b'S', b'S', b'E', b'Q', ..] => {}
        [b'P', b'S', b'F', ..] if h.len() >= 16 => psf(src, &h, &mut i)?,
        // packed ones, and one kind without any sign
        [0x1F, 0x8B, ..] => {
            let mut whole = Unpacked::new(src, &h)?;
            let mut h = alloc::vec![0; whole.len().min(64) as usize];
            whole.read_full(0, &mut h)?;
            if h.starts_with(b"Vgm ") {
                // the names stand behind the header, however long that is: nothing goes back in here
                if le32(&h, 8) >= 0x150 && le32(&h, 0x34) >= 0x4C {
                    h.resize(128, 0);
                    whole.read_full(64, &mut h[64..])?;
                }
                vgm(&mut whole, &h, &mut i)?;
            }
        }
        _ if ext.eq_ignore_ascii_case("rix") && h.starts_with(b"\xaa\x55") => {}
        _ if ext.eq_ignore_ascii_case("mkf") => {
            let end = le32(&h, 0) as usize;
            if !(8..=4096).contains(&end) || end % 4 != 0 || end > h.len() {
                return Err(Error::Short);
            }
            let mut count = 0;
            for at in (4..end).step_by(4) {
                let a = le32(&h, at - 4) as usize;
                let b = le32(&h, at) as usize;
                if a == b {
                    continue;
                }
                if b.saturating_sub(a) < 16 || b as u64 > len {
                    return Err(Error::Short);
                }
                if count == 0 && h.get(a..a + 2) != Some(b"\xaa\x55") {
                    return Err(Error::Short);
                }
                count += 1;
            }
            if count == 0 {
                return Err(Error::Short);
            }
            i.pieces = alike(count, UNKNOWN);
        }
        _ if ext.eq_ignore_ascii_case("ksm") && h.len() >= 86 && h[43] <= 1 && 82 + 4 * le16(&h, 80) as u64 <= len => {}
        _ if h.starts_with(b"MKJamz") => {}
        _ if ext.eq_ignore_ascii_case("rol") && h.starts_with(b"\0\0\x04\0") && h.len() >= 203 => {}
        _ if h.starts_with(b"JCH\x26\x02\x66") || ext.eq_ignore_ascii_case("d00") => {
            let count = if h.starts_with(b"JCH\x26\x02\x66") && h.len() >= 119 {
                i.album = old::dos_name(&h[11..43]);
                i.artist = old::dos_name(&h[43..75]);
                if h[7] & 128 != 0 {
                    *h.get(109).ok_or(Error::Short)?
                } else {
                    h[9]
                }
            } else if h.len() >= 15 && h[0] <= 1 {
                h[2]
            } else {
                return Err(Error::Short);
            };
            if count == 0 {
                return Err(Error::Short);
            }
            i.pieces = alike(count as usize, UNKNOWN);
        }
        _ if h.starts_with(b"TFMX-") || h.starts_with(b"TFMX ") || h.starts_with(b"TFHD") => {
            let big = |b: &[u8], at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as u64;
            if h.len() < 512 {
                return Err(Error::Short);
            }
            let (start, size) = if h.starts_with(b"TFHD") {
                (big(&h, 4), big(&h, 10))
            } else if h.starts_with(b"TFMX-MOD") {
                (20, (le32(&h, 8) as u64).saturating_sub(20))
            } else {
                (0, len)
            };
            if size < 512 || start + size > len {
                return Err(Error::Short);
            }
            if start != 0 {
                src.read_full(start, &mut h[..512])?;
            }
            if !h.starts_with(b"TFMX-SONG") && !h.starts_with(b"TFMX ") {
                return Err(Error::Short);
            }
            let word = |at: usize| u16::from_be_bytes([h[at], h[at + 1]]) as u64;
            let order = if h[464..476].iter().all(|&b| b == 0) { 2048 } else { big(&h, 464) };
            let mut count = 0;
            for n in 0..32 {
                let (a, b, t) = (word(256 + 2 * n), word(320 + 2 * n), word(384 + 2 * n));
                if a <= b
                    && b <= 511
                    && (n == 0 || (b != 511 && (b | t) != 0))
                    && t <= 511
                    && order + 16 * (b + 1) <= size
                {
                    count += 1;
                }
            }
            if count == 0 {
                return Err(Error::Short);
            }
            let line: String = h[16..56].iter().take_while(|&&b| b >= 32).map(|&b| char::from(b)).collect();
            i.album = line.trim().into();
            i.pieces = alike(count, UNKNOWN);
        }
        _ if h.starts_with(b"TFMX\0") || h.starts_with(b"COSO") => {
            let coso = h[0] == b'C';
            let header = h.get(if coso { 32..64 } else { 0..32 }).ok_or(Error::Short)?;
            let word = |at: usize| u16::from_be_bytes([header[at], header[at + 1]]) as u64;
            let steps = word(10) + 1;
            let songs = word(16);
            if !(1..=32).contains(&songs) || steps > 4096 {
                return Err(Error::Short);
            }
            let list = if coso {
                u32::from_be_bytes(h[20..24].try_into().unwrap()) as u64
            } else {
                32 + 64 * (3 + word(4) + word(6) + word(8)) + 12 * steps
            };
            let mut count = 0;
            for n in 0..songs {
                let mut q = [0; 4];
                src.read_full(list + n * 6, &mut q)?;
                let last = u16::from_be_bytes([q[2], q[3]]) as u64;
                if (u16::from_be_bytes([q[0], q[1]]) as u64) < last && last < steps {
                    count += 1;
                }
            }
            if count == 0 {
                return Err(Error::Short);
            }
            i.pieces = alike(count, UNKNOWN);
        }
        _ if old::tracker(&h, ext, &mut i) => {}
        _ if h.starts_with(b"PSG\x1a") => {}
        _ if h.starts_with(b"ProTracker 3.") || h.starts_with(b"Vortex Tracker II") => old::spectrum(&h, &mut i)?,
        _ if ext.eq_ignore_ascii_case("ym") || ext.eq_ignore_ascii_case("vtx") => old::tags(&h, &mut i)?,
        _ if h.starts_with(b"CTMF") && h.len() >= 37 => {
            for (at, dst) in [(14, &mut i.title), (16, &mut i.artist)] {
                let off = le16(&h, at) as usize;
                if off != 0 {
                    *dst = field(&h, off, 256);
                }
            }
        }
        _ if h.starts_with(b"DBRAWOPL") => {}
        _ if h.starts_with(b"RAD by REALiTY!!") => {}
        _ if ext.eq_ignore_ascii_case("hsc") && (2739..=59188).contains(&len) => {}
        _ if ext.eq_ignore_ascii_case("lds") && h.len() >= 17 && h[0] <= 2 => {}
        _ if ext.eq_ignore_ascii_case("wlf") => {}
        _ if ext.eq_ignore_ascii_case("imf") && h.get(60..64) != Some(b"IM10") => {}
        _ if ext.eq_ignore_ascii_case("gym") => {}
        _ if h.len() >= 14 && matches!(h.get(..3), Some(b"HVL" | b"THX")) => {
            let at = u16::from_be_bytes([h[4], h[5]]) as u64;
            if at < len {
                let mut title = [0; 128];
                let n = (len - at).min(128) as usize;
                src.read_full(at, &mut title[..n])?;
                i.album = title.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
            }
            i.pieces = alike(1 + h[13] as usize, 0);
        }
        _ if kind == 1 => i.title = tracker(&h, ext),
        _ if render::is_xmi(&h) => i.pieces = xmi(src, &h)?,
        _ if kind == 2 => midi(&h, &mut i),
        _ => return Err(Error::Bad("game music")),
    }
    Ok(collapse(i))
}

fn collapse(mut i: Info) -> Info {
    if let [one] = &mut i.pieces[..] {
        (i.title, i.ms) = (core::mem::take(&mut one.title), one.ms);
        i.pieces.clear();
        if i.title.is_empty() {
            i.title.clone_from(&i.album);
        }
    }
    i
}

/// NSFe: songs with names and lengths, in the order of a list. Behind an NSF the number of songs is known already.
fn chunks(src: &mut dyn Source, mut at: u64, i: &mut Info) -> Res<()> {
    let own = i.pieces.is_empty();
    let (mut names, mut times, mut fades, mut order) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut n = i.pieces.len();
    for _ in 0..64 {
        let mut h = [0; 8];
        if src.read_full(at, &mut h).is_err() {
            break;
        }
        let len = le32(&h, 0) as u64;
        at += 8;
        let into = match &h[4..] {
            b"NEND" => break,
            b"INFO" if own => {
                let mut b = [0; 9];
                src.read_full(at, &mut b[..len.min(9) as usize])?;
                // the decoder allows 256 when none are written
                n = if len > 8 { b[8].max(1) as usize } else { 1 };
                at += len;
                continue;
            }
            b"auth" => {
                let mut b = alloc::vec![0; len.min(1024) as usize];
                src.read_full(at, &mut b)?;
                let mut all = b.split(|&c| c == 0).map(text);
                for to in [&mut i.album, &mut i.artist] {
                    if let Some(s) = all.next().filter(|s| !s.is_empty()) {
                        *to = s;
                    }
                }
                at += len;
                continue;
            }
            b"tlbl" => &mut names,
            b"time" => &mut times,
            b"fade" => &mut fades,
            b"plst" => &mut order,
            _ => {
                at += len;
                continue;
            }
        };
        *into = zeros(len.min(LIST as u64) as usize)?;
        src.read_full(at, into)?;
        at += len;
    }
    if n == 0 {
        return Err(Error::Bad("NSFe"));
    }
    let mut names = names.split(|&c| c == 0);
    let names: Vec<String> = (0..256).map_while(|_| names.next()).map(text).collect();
    let song = |k: usize| {
        let known = |b: &[u8]| b.get(4 * k..4 * k + 4).map(|_| le32(b, 4 * k)).filter(|&ms| (ms as i32) >= 0);
        let ms = known(&times).filter(|&ms| ms > 0).map(|ms| ms.saturating_add(known(&fades).unwrap_or(FADE)));
        Piece { title: names.get(k).cloned().unwrap_or_default(), ms: ms.unwrap_or(UNKNOWN) }
    };
    order.truncate(999);
    i.pieces =
        if order.is_empty() { (0..n).map(song).collect() } else { order.iter().map(|&k| song(k as usize)).collect() };
    Ok(())
}
/// Pointers are relative to their own place, big endian.
fn ay(src: &mut dyn Source, h: &[u8], i: &mut Info) -> Res<()> {
    let mut all;
    let b = if src.len() > h.len() as u64 {
        all = zeros(src.len().min(1 << 17) as usize)?;
        src.read_full(0, &mut all)?;
        &all[..]
    } else {
        h
    };
    let be = |at: usize| b.get(at..at + 2).map(|b| i16::from_be_bytes([b[0], b[1]]));
    let follow = |at: usize| be(at).filter(|&o| o != 0).and_then(|o| at.checked_add_signed(o as isize));
    let string = |at: usize| follow(at).map_or(String::new(), |at| field(b, at, 200));
    let songs = follow(18).ok_or(Error::Bad("AY"))?;
    i.artist = string(12);
    for k in 0..b.get(16).map_or(0, |&n| n as usize) + 1 {
        let data = follow(songs + 4 * k + 2).ok_or(Error::Bad("AY"))?;
        let ticks = |at| be(at).map_or(0, |t| t as u16 as u32 * 20);
        let ms = match (ticks(data + 4), ticks(data + 6)) {
            (0, _) => UNKNOWN,
            (ms, 0) => ms + FADE,
            (ms, fade) => ms + fade,
        };
        i.pieces.push(Piece { title: string(songs + 4 * k), ms });
    }
    Ok(())
}
/// The renderer reads minutes, seconds and up to three fractional digits.
fn sap_time(rest: &[u8]) -> Option<u32> {
    let value = core::str::from_utf8(rest).ok()?.split_ascii_whitespace().next()?;
    let (minutes, seconds) = value.split_once(':')?;
    let (seconds, part) = seconds.split_once('.').unwrap_or((seconds, ""));
    let minutes = minutes.parse::<u32>().ok().filter(|&m| m <= 600)?;
    let seconds = seconds.parse::<u32>().ok().filter(|&s| s < 60)?;
    let fraction =
        part.bytes().map_while(|c| char::from(c).to_digit(10)).zip([100, 10, 1]).map(|(d, n)| d * n).sum::<u32>();
    Some((minutes * 60 + seconds) * 1000 + fraction)
}
/// A register recording ends its header with an empty line or FF FF.
/// Stop there even if the first register bytes look like more text.
fn sap(h: &[u8], len: u64, i: &mut Info) -> Res<()> {
    let (mut n, mut times) = (1, Vec::new());
    let (mut recording, mut ntsc, mut stereo) = (false, false, false);
    let (mut fast, mut data) = (None, None);
    let mut tail = h;
    while !tail.is_empty() {
        if tail.starts_with(&[255, 255]) {
            data = Some(h.len() - tail.len() + 2);
            break;
        }
        let Some(end) = tail.iter().position(|&c| c == b'\n') else { break };
        let line = tail[..end].strip_suffix(b"\r").unwrap_or(&tail[..end]);
        tail = &tail[end + 1..];
        if recording && line.is_empty() {
            data = Some(h.len() - tail.len());
            break;
        }
        let (word, rest) = line.split_at(line.iter().position(|&c| c == b' ').unwrap_or(line.len()));
        let rest = rest.trim_ascii();
        let quoted = || text(rest.strip_prefix(b"\"").and_then(|r| r.split(|&c| c == b'"').next()).unwrap_or(&[]));
        match word {
            b"NAME" => i.album = quoted(),
            b"AUTHOR" => i.artist = quoted(),
            b"SONGS" => n = number(rest).filter(|n| (1..=256).contains(n)).unwrap_or(1),
            b"TYPE" => recording = rest == b"R",
            b"NTSC" => ntsc = true,
            b"STEREO" => stereo = true,
            b"FASTPLAY" => fast = Some(number(rest).unwrap_or(0)),
            b"TIME" if times.len() < 256 => {
                times.push((sap_time(rest).unwrap_or(0), rest.ends_with(b"LOOP")));
            }
            _ => {}
        }
    }
    if recording {
        // The header might exceed the probe window. Leave the duration to the renderer in that case.
        let Some(data) = data else {
            i.pieces = alike(1, 0);
            return Ok(());
        };
        let bytes = len - data as u64;
        let stride = if stereo { 18 } else { 9 };
        let lines = fast.unwrap_or(if ntsc { 262 } else { 312 });
        if n != 1 || bytes == 0 || bytes % stride != 0 || !(1..=32767).contains(&lines) {
            return Err(Error::Bad("SAP"));
        }
        let clock = if ntsc { 1_789_773 } else { 1_773_447 };
        let clocks = bytes / stride * u64::from(lines) * 114;
        // A short TIME can trim the capture. No loop position is stored in a register dump.
        let trim = times.first().filter(|&&(ms, looped)| ms > 0 && !looped).map_or(u32::MAX, |t| t.0);
        let ms = (clocks * 1000 / clock).max(1).min(u64::from(trim));
        if clocks > u64::from(u32::MAX) * clock / u64::from(i.rate) || ms > 86_400_000 {
            return Err(Error::TooBig);
        }
        i.pieces = alike(1, ms as u32);
    } else {
        i.pieces = alike(n as usize, UNKNOWN);
        for (piece, (ms, looped)) in i.pieces.iter_mut().zip(times) {
            if ms > 0 {
                piece.ms = if looped { 2 * ms + FADE } else { ms };
            }
        }
    }
    Ok(())
}
fn number(b: &[u8]) -> Option<u32> {
    core::str::from_utf8(b).ok()?.trim().parse().ok()
}
fn spc(src: &mut dyn Source, h: &[u8], i: &mut Info) -> Res<()> {
    i.ms = UNKNOWN;
    if h.get(0x23) != Some(&27) {
        (i.title, i.album) = (field(h, 0x2E, 32), field(h, 0x4E, 32));
        // the artist begins one byte later when the lengths are written as text
        let moved = h.get(0xB0).is_some_and(|&c| c < b' ' || c.is_ascii_digit()) as usize;
        i.artist = field(h, 0xB0 + moved, 32 - moved);
        let digits = |at: usize, n: usize| {
            let b = h.get(at..at + n)?.split(|&c| c == 0).next()?;
            if b.is_empty() {
                None
            } else {
                number(b)
            }
        };
        let (secs, fade) = match digits(0xA9, 3) {
            Some(secs) => (secs, digits(0xAC, 5).unwrap_or(0)),
            None => (le16(h, 0xA9), le32(h, 0xAC) & 0xFF_FFFF),
        };
        if (1..0x1FFF).contains(&secs) {
            i.ms = secs * 1000 + if fade <= 60_000 { fade } else { FADE };
        }
    }
    // names that did not fit, and exact lengths, behind the memory of the console
    let mut b = alloc::vec![0; src.len().saturating_sub(0x10200).min(4096) as usize];
    src.read_full(0x10200, &mut b)?;
    if !b.starts_with(b"xid6") {
        return Ok(());
    }
    let (mut at, mut long, mut fade, mut looped, mut loops) = (8, 0u64, 0, 0, 1);
    while let Some(&[id, kind, a, c]) = b.get(at..at + 4) {
        let short = u16::from_le_bytes([a, c]) as usize;
        let n = if kind == 0 { 0 } else { short };
        let value = if kind == 4 { le32(&b, at + 4) } else { short as u32 };
        at += 4;
        match id {
            1 => i.title = field(&b, at, n),
            2 => i.album = field(&b, at, n),
            3 => i.artist = field(&b, at, n),
            0x12 => i.track = c as u16,
            0x14 => i.year = value as u16,
            0x30 | 0x32 => long += value as u64,
            0x31 => looped = value as u64,
            0x33 => fade = value / 64,
            0x35 => loops = value as u64 & 255,
            _ => {}
        }
        at += n.next_multiple_of(4);
    }
    let long = (long + looped * loops) / 64;
    if (1..=0x1FFF000).contains(&long) {
        i.ms = long as u32 + fade;
    }
    Ok(())
}
/// A file of gzip as what is inside. It can only be read on and on.
struct Unpacked<'a> {
    src: &'a mut dyn Source,
    inflate: ft_image::Deflate,
    /// Packed bytes that were read and not yet used, and where the next ones lie
    held: Vec<u8>,
    used: usize,
    from: u64,
    /// Length and place of the unpacked bytes
    len: u64,
    at: u64,
}
impl<'a> Unpacked<'a> {
    fn new(src: &'a mut dyn Source, h: &[u8]) -> Res<Self> {
        let bad = Error::Bad("gzip");
        if src.len() < 18 || h.len() < 18 || h[2] != 8 {
            return Err(bad);
        }
        let mut size = [0; 4];
        src.read_full(src.len() - 4, &mut size)?;
        let mut used = 10 + if h[3] & 4 > 0 { 2 + le16(h, 10) as usize } else { 0 };
        // a name and a remark, each up to its zero
        for flag in [8, 16] {
            if h[3] & flag > 0 {
                used += h.get(used..).and_then(|h| h.iter().position(|&c| c == 0)).ok_or(bad)? + 1;
            }
        }
        used += (h[3] & 2) as usize;
        if used >= h.len() {
            return Err(bad);
        }
        let inflate = ft_image::Deflate::new(true)?;
        Ok(Unpacked { src, inflate, held: h.to_vec(), used, from: h.len() as u64, len: le32(&size, 0) as u64, at: 0 })
    }
}
impl Source for Unpacked<'_> {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let mut n = 0;
        while n < buf.len() {
            let ahead = at.checked_sub(self.at).ok_or(Error::Bad("gzip"))?;
            let mut away = [0; 1024];
            let out = if ahead > 0 { &mut away[..ahead.min(1024) as usize] } else { &mut buf[n..] };
            let end = self.from >= self.src.len();
            let (used, made, over) = self.inflate.decode(&self.held[self.used..], end, out)?;
            self.used += used;
            if ahead > 0 {
                self.at += made as u64;
            } else {
                n += made;
            }
            if made == 0 && over {
                break;
            }
            if made == 0 && self.used == self.held.len() {
                if end {
                    return Err(Error::Short);
                }
                self.held.resize(HEAD.min((self.src.len() - self.from) as usize), 0);
                self.src.read_full(self.from, &mut self.held)?;
                (self.from, self.used) = (self.from + self.held.len() as u64, 0);
            }
        }
        self.at += n as u64;
        Ok(n)
    }
}
/// The names stand behind the music in UTF-16: title, the same in Japanese, game, console, artist, date.
fn vgm(src: &mut dyn Source, h: &[u8], i: &mut Info) -> Res<()> {
    let ms = |samples: u32| (samples as u64 * 10 / 441) as u32;
    i.ms = ms(le32(h, 0x18));
    if le32(h, 0x1C) > 0 && le32(h, 0x20) > 0 {
        // how often the loop is played: twice, unless a longer header says otherwise
        let start = if le32(h, 8) >= 0x150 { le32(h, 0x34) } else { 0 };
        let (less, factor) = if start >= 0x4C && h.len() >= 0x80 { (h[0x7E] as i8, h[0x7F]) } else { (0, 0) };
        let times = (2 * if factor > 0 { factor as i32 } else { 16 } / 16 - less as i32).max(1) as u64;
        let long = ms(le32(h, 0x18)) as u64 + ms(le32(h, 0x20)) as u64 * (times - 1);
        i.ms = u32::try_from(long).unwrap_or(u32::MAX).saturating_add(FADE);
    }
    let at = le32(h, 0x14) as u64 + 0x14;
    let mut g = [0; 12];
    if at == 0x14 || at + 12 > src.len() || src.read_full(at, &mut g).is_err() || !g.starts_with(b"Gd3 ") {
        return Ok(());
    }
    let mut b = alloc::vec![0; (le32(&g, 8) as u64).min(src.len() - at - 12).min(4096) as usize];
    src.read_full(at + 12, &mut b)?;
    let units: Vec<u16> = b.as_chunks().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
    let mut all = units.split(|&u| u == 0).map(|u| String::from_utf16_lossy(u).trim().into());
    // English first, Japanese when there is nothing else
    let mut pair = || {
        let two: [String; 2] = [all.next().unwrap_or_default(), all.next().unwrap_or_default()];
        let [a, b] = two;
        if a.is_empty() {
            b
        } else {
            a
        }
    };
    i.title = pair();
    i.album = pair();
    pair();
    i.artist = pair();
    i.year = pair().get(..4).and_then(|y| y.parse().ok()).unwrap_or(0);
    Ok(())
}
fn tracker(h: &[u8], ext: &str) -> String {
    let is = |at: usize, sign: &[u8]| h.get(at..at + sign.len()) == Some(sign);
    // Unreal wraps a song of another kind in a package
    if is(0, &[0xC1, 0x83, 0x2A, 0x9E]) {
        let inside = |w: &[u8]| w == b"IMPM" || w == b"Exte" || w == b"SCRM";
        let Some(at) = h.windows(4).take(512).position(inside) else { return String::new() };
        return tracker(&h[if is(at, b"SCRM") { at.saturating_sub(44) } else { at }..], "");
    }
    let (at, len) = match h {
        _ if is(0, b"DIGI Booster module") => (610, 32),
        _ if is(0, b"D.T.") => (
            22,
            (u32::from_be_bytes([
                h.get(4).copied().unwrap_or(0),
                h.get(5).copied().unwrap_or(0),
                h.get(6).copied().unwrap_or(0),
                h.get(7).copied().unwrap_or(0),
            ]) as usize)
                .saturating_sub(14)
                .min(128),
        ),
        _ if ext.eq_ignore_ascii_case("ims") => (0, 20),
        _ if is(0, b"Extended Module: ") => (17, 20),
        _ if is(0, b"IMPM") || is(0, b"FAR\xFE") => (4, 26),
        _ if is(44, b"SCRM") || is(44, b"PTMF") => (0, 28),
        _ if is(60, b"SCRM") || is(60, b"IM10") || h.get(20..29).is_some_and(|w| w.is_ascii() && w[8] == 0x1A) => {
            (0, 20)
        }
        _ if is(0, b"MTM") => (4, 20),
        _ if is(0, b"GDM\xFE") => (4, 32),
        _ if is(0, b"RIFF") && is(8, b"DSMF") => (20, 28),
        _ if is(0, b"MAS_UTrack_V00") => (15, 32),
        _ if is(0, b"Liquid Module:") => (14, 30),
        _ if is(0, b"DBM0") && is(8, b"NAME") => (16, 44),
        _ if is(0, b"UN06") && h.get(24..26).is_some_and(|n| n[0] <= 64 && n[1] == 0) => (26, h[24] as usize),
        // the first line of its message
        _ if ext == "669" && (is(0, b"if") || is(0, b"JN")) => (2, 36),
        // four letters behind the pattern table tell the kind of MOD; the oldest have none
        _ if ext.eq_ignore_ascii_case("mod") && h.len() > 1084 && h[1080..1084].iter().all(u8::is_ascii_graphic)
            || ext.eq_ignore_ascii_case("nst") =>
        {
            (0, 20)
        }
        _ => return String::new(),
    };
    // what is no text is a file of another kind
    let s = field(h, at, len);
    if s.chars().any(char::is_control) {
        String::new()
    } else {
        s
    }
}
/// The name of the first track; Recomposer has one in its header; songs for singing along have title and artist in lines that begin with `@T`.
fn midi(h: &[u8], i: &mut Info) {
    if h.starts_with(b"RCM-PC98") || h.starts_with(b"COME ON MUSIC") {
        i.title = field(h, 32, 64);
        return;
    }
    let Some(at) = h.windows(4).take(256).position(|w| w == b"MThd") else { return };
    let Some(at) = h[at..].windows(4).take(256).position(|w| w == b"MTrk").map(|n| at + n + 8) else { return };
    // the first two tracks are enough
    let (mut r, mut tracks, mut status, mut sung) = (ft_base::Rd::new(h.get(at..).unwrap_or(&[])), 0, 0, Vec::new());
    let length = |r: &mut ft_base::Rd| -> Option<usize> {
        let mut n = 0;
        for _ in 0..4 {
            let b = r.u8().ok()?;
            n = n << 7 | (b & 127) as usize;
            if b < 128 {
                return Some(n);
            }
        }
        None
    };
    let mut event = || -> Option<()> {
        length(&mut r)?;
        let mut first = r.u8().ok()?;
        let mut had = 1;
        if first >= 128 {
            status = first;
            had = 0;
        }
        match status {
            0xFF => {
                first = r.u8().ok()?;
                let n = length(&mut r)?;
                let b = r.take(n).ok()?;
                match first {
                    3 if i.title.is_empty() => i.title = text(b),
                    1 if b.starts_with(b"@T") => sung.push(text(&b[2..])),
                    0x2F => {
                        tracks += 1;
                        r.skip(8).ok()?;
                        return (tracks < 2).then_some(());
                    }
                    _ => {}
                }
            }
            0xF0 | 0xF7 => {
                let n = length(&mut r)?;
                r.skip(n).ok()?;
            }
            0xC0..0xE0 => r.skip(1 - had).ok()?,
            0x80..0xF0 => r.skip(2 - had).ok()?,
            _ => return None,
        }
        Some(())
    };
    while event().is_some() {}
    let mut sung = sung.into_iter();
    if let Some(title) = sung.next() {
        (i.title, i.artist) = (title, sung.next().unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(b: &[u8], name: &str) -> Res<Info> {
        crate::probe(&mut &b[..], name)
    }
    #[test]
    fn spectrum_names() {
        let data = at(230, &[(0, b"ProTracker 3."), (30, b"\x80\x81 "), (66, b"Test")]);
        let i = info(&data, "a.pt3").unwrap();
        assert_eq!((i.title.as_str(), i.artist.as_str()), ("АБ", "Test"));
        assert!(info(&[0x47; 376], "video.ts").is_err());
    }
    #[test]
    fn atari_album() {
        let data = at(96, &[(12, b"SNDHTITLCaf\x82\0COMMTest\0##02\0TIME\0\x06\0\x07HDNS")]);
        let i = info(&data, "song.sndh").unwrap();
        assert_eq!((i.album.as_str(), i.pieces.len(), i.pieces[1].ms), ("Café", 2, 7000));
        let data = at(42, &[(0, b"SC68 M2\0SC68"), (16, b"SCMU\0\0\0\0SCMN\x02\0\0\0A\0SCMU")]);
        let i = info(&data, "song.sc68").unwrap();
        assert_eq!((i.pieces.len(), i.pieces[0].title.as_str()), (2, "A"));
    }
    #[test]
    fn tfmx_album() {
        let data = at(2080, &[(0, b"TFMX-SONG "), (16, b"Caf\xe9"), (259, &[1]), (323, &[1]), (385, &[5, 0, 4])]);
        let i = info(&data, "song.mdat").unwrap();
        assert_eq!((i.album.as_str(), i.pieces.len()), ("Café", 2));
    }
    #[test]
    fn hippel_album() {
        let data =
            at(80, &[(0, b"COSO"), (23, &[64]), (43, &[3]), (49, &[2]), (64, &[0, 0, 0, 1, 0, 4, 0, 2, 0, 3, 0, 5])]);
        assert_eq!(info(&data, "song.hipc").unwrap().pieces.len(), 2);
    }
    #[test]
    fn rix_album() {
        let data = at(48, &[(0, &[16, 0, 0, 0, 16, 0, 0, 0, 32, 0, 0, 0, 48]), (16, b"\xaa\x55"), (32, b"\xaa\x55")]);
        assert_eq!(info(&data, "song.mkf").unwrap().pieces.len(), 2);
    }
    #[test]
    fn edlib_album() {
        let data = at(256, &[(0, b"JCH\x26\x02\x66\0\x04\x32\x02\0Steps"), (43, b"Tester")]);
        let i = info(&data, "song.d00").unwrap();
        assert_eq!((i.album.as_str(), i.artist.as_str(), i.pieces.len()), ("Steps", "Tester", 2));
    }
    #[test]
    fn cmf_title() {
        let mut data = [0; 49];
        data[..4].copy_from_slice(b"CTMF");
        data[14] = 40;
        data[16] = 45;
        data[40..].copy_from_slice(b"Test\0ABC\0");
        let i = info(&data, "a.cmf").unwrap();
        assert_eq!((i.title.as_str(), i.artist.as_str()), ("Test", "ABC"));
    }
    #[test]
    fn xmi_album() {
        let data = b"FORM\0\0\0\x18XMIDEVNT\0\0\0\x02\x90\0EVNT\0\0\0\x02\x90\0";
        let i = info(data, "two.xmi").unwrap();
        assert_eq!(i.pieces.len(), 2);
        let mut cat = b"CAT \0\0\0\x24XMID".to_vec();
        cat.extend_from_slice(data);
        assert_eq!(info(&cat, "direct.xmi").unwrap().pieces.len(), 2);
        let mut dir = b"FORM\0\0\0\x0eXDIRINFO\0\0\0\x02\x02\0".to_vec();
        dir.extend_from_slice(&cat);
        assert_eq!(info(&dir, "dir.xmi").unwrap().pieces.len(), 2);
        dir[20] = 1;
        assert!(info(&dir, "dir.xmi").is_err());
        cat[7] -= 1;
        assert!(info(&cat, "overrun.xmi").is_err());
        assert!(info(b"CAT \0\0\0\x0cXMIDEVNT\0\0\0\0", "empty.xmi").is_err());
    }
    #[test]
    fn titles_before_registers() {
        let title = "S983 오르골";
        let data = [title.as_bytes(), b"\r\n\x1a\0"].concat();
        assert_eq!(info(&data, "marker.mdx").unwrap().title, title);
        let tags = "[S98]ＴＩＴＬＥ＝Game\nCOMPOSER = Score\nalbum=Chip\ngenre=Test";
        let b =
            at(128, &[(0, b"S982"), (16, &32u32.to_le_bytes()), (20, &110u32.to_le_bytes()), (32, tags.as_bytes())]);
        let i = info(&b, "two.s98").unwrap();
        assert_eq!(
            (i.title.as_str(), i.artist.as_str(), i.album.as_str(), i.genre.as_str()),
            ("Game", "Score", "Chip", "Test")
        );
    }
    #[test]
    fn s98_after_the_dump() {
        let b = at(
            19000,
            &[
                (0, b"S983"),
                (16, &18000u32.to_le_bytes()),
                (18000, b"[S98]\xef\xbb\xbftitle=\x82\xa0\nartist=Test\ngame=Chip"),
            ],
        );
        let i = info(&b, "a.s98").unwrap();
        assert_eq!((i.title.as_str(), i.artist.as_str(), i.album.as_str()), ("あ", "Test", "Chip"));
    }
    fn at(len: usize, parts: &[(usize, &[u8])]) -> Vec<u8> {
        let mut b = vec![0; len];
        parts.iter().for_each(|&(at, p)| b[at..at + p.len()].copy_from_slice(p));
        b
    }
    fn pieces(i: &Info) -> Vec<(&str, u32)> {
        i.pieces.iter().map(|p| (&p.title[..], p.ms)).collect()
    }
    #[test]
    fn sap_register_rows_and_delimiters() {
        let mut file = b"SAP\nNAME \"Capture\"\nTYPE R\nNTSC\nSTEREO\nFASTPLAY 39\nTIME 0:01 LOOP\n\n".to_vec();
        let at = file.len();
        file.resize(at + 18 * 640, 0);
        // Both the blank line and the apparent tags after it belong to the payload.
        file[at..at + 12].copy_from_slice(b"\r\nSONGS 8\n\xff\xff");
        let i = info(&file, "dump.sap").unwrap();
        assert_eq!((&i.title[..], i.ms), ("Capture", (640u64 * 39 * 114 * 1000 / 1_789_773) as u32));
        file.pop();
        assert!(info(&file, "short.sap").is_err());

        let mut file = b"SAP\r\nTYPE R\r\n\xff\xff".to_vec();
        file.resize(file.len() + 9 * 9000, 0);
        assert_eq!(info(&file, "long.sap").unwrap().ms, (9000u64 * 312 * 114 * 1000 / 1_773_447) as u32);
        let mut file = b"SAP\r\nTYPE R\r\nTIME 0:00.375\r\n\r\n".to_vec();
        file.resize(file.len() + 9 * 120, 0);
        assert_eq!(info(&file, "trim.sap").unwrap().ms, 375);
    }

    #[test]
    fn sap_legacy_program_times() {
        let file = b"SAP\nTYPE M\nCOVOX D600\nSONGS 2\nDEFSONG 1\nTIME 0:01.5 LOOP\nTIME 0:02.025\n\xff\xff";
        assert_eq!(pieces(&info(file, "legacy.sap").unwrap()), [("", 11_000), ("", 2_025)]);
    }

    fn chunk(id: &[u8], b: &[u8]) -> Vec<u8> {
        [&(b.len() as u32).to_le_bytes(), id, b].concat()
    }

    #[test]
    fn several_songs() {
        let mut b = at(200, &[(0, b"NESM\x1a\x01\x03\x01"), (14, b"Some Game"), (46, b"<?>")]);
        let i = info(&b, "a.nsf").unwrap();
        assert_eq!(
            (&i.album[..], &i.artist[..], &i.title[..], pieces(&i)),
            ("Some Game", "", "", vec![("", UNKNOWN); 3])
        );
        assert_eq!((i.codec, i.bits, i.rate), (Some(Codec::Render), 0, 32728));
        b[6] = 1;
        let i = info(&b, "a.nsf").unwrap();
        assert_eq!((&i.title[..], i.ms, i.pieces.len()), ("Some Game", UNKNOWN, 0));
        // the second version has names behind the music
        (b[5], b[6], b[0x7D]) = (2, 2, 72);
        b.extend([chunk(b"tlbl", b"One\0Two\0"), chunk(b"time", &[0x10, 0x27, 0, 0]), chunk(b"NEND", b"")].concat());
        assert_eq!(pieces(&info(&b, "a.nsf").unwrap()), [("One", 18_000), ("Two", UNKNOWN)]);

        let list = [
            b"NSFE".to_vec(),
            chunk(b"INFO", &[0, 0, 0, 0, 0, 0, 0, 0, 3, 0]),
            chunk(b"DATA", &[9; 40]),
            chunk(b"auth", "겜\0작곡가\0".as_bytes()),
            chunk(b"tlbl", b"A\0B\0C"),
            chunk(b"time", &[1, 0, 0, 0, 2, 0, 0, 0, 255, 255, 255, 255]),
            chunk(b"fade", &[0; 8]),
        ];
        let i = info(&list.concat(), "a.nsfe").unwrap();
        assert_eq!(
            (&i.album[..], &i.artist[..], pieces(&i)),
            ("겜", "작곡가", vec![("A", 1), ("B", 2), ("C", UNKNOWN)])
        );
        let i = info(&[&list.concat()[..], &chunk(b"plst", &[2, 0])].concat(), "a.nsfe").unwrap();
        assert_eq!(pieces(&i), [("C", UNKNOWN), ("A", 1)]);

        let i = info(&at(112, &[(0, b"GBS\x01\x0c"), (16, b"Land"), (48, b"Hip")]), "a.gbs").unwrap();
        assert_eq!((&i.album[..], &i.artist[..], i.pieces.len()), ("Land", "Hip", 12));
        assert_eq!(info(&at(64, &[(0, b"KSSX"), (14, &[16]), (26, &[4])]), "a.kss").unwrap().pieces.len(), 5);
        assert_eq!(info(&at(64, &[(0, b"KSCC")]), "a.kss").unwrap().pieces.len(), 0);
        assert_eq!(info(&at(64, &[(0, b"HESM")]), "a.hes").unwrap().ms, UNKNOWN);

        let s = b"SAP\r\nAUTHOR \"Me\"\r\nNAME \"Game\"\r\nSONGS 3\r\nTIME 1:02.5\r\nTIME 0:10 LOOP\r\n\xff\xff\x00";
        let i = info(s, "a.sap").unwrap();
        assert_eq!(
            (&i.album[..], &i.artist[..], pieces(&i)),
            ("Game", "Me", vec![("", 62_500), ("", 28_000), ("", UNKNOWN)])
        );

        // two songs at 20, their names at 40 and 44, their data at 50
        let be = |v: i16| v.to_be_bytes();
        let b = at(
            80,
            &[
                (0, b"ZXAYEMUL"),
                (12, &be(48)),
                (16, &[1]),
                (18, &be(2)),
                (20, &be(20)),
                (22, &be(28)),
                (24, &be(20)),
                (26, &be(24)),
                (40, b"Uno"),
                (44, b"Due"),
                (54, &be(100)),
                (60, b"Clive"),
            ],
        );
        let i = info(&b, "a.ay").unwrap();
        assert_eq!((&i.artist[..], pieces(&i)), ("Clive", vec![("Uno", 10_000), ("Due", 10_000)]));
    }
    #[test]
    fn names_and_lengths() {
        let sign = b"SNES-SPC700 Sound File Data v0.30\x1a\x1a\x1a";
        let mut b = at(
            0x10200,
            &[(0, sign), (0x2E, b"Title"), (0x4E, b"Game"), (0xA9, b"100"), (0xAC, b"10000"), (0xB1, b"Who")],
        );
        let i = info(&b, "a.spc").unwrap();
        assert_eq!((&i.title[..], &i.album[..], &i.artist[..], i.ms), ("Title", "Game", "Who", 110_000));
        b.extend(
            b"xid6\x40\0\0\0\x01\x01\x05\0Long\0\0\0\0\x12\x00\0\x07\x30\x04\x04\0\0\xfa\0\0\x33\x04\x04\0\x80\x0c\0\0",
        );
        let i = info(&b, "a.spc").unwrap();
        assert_eq!((&i.title[..], &i.album[..], i.track, i.ms), ("Long", "Game", 7, 1_050));

        let gd3: Vec<u8> = "T\0티\0\0게임\0S\0\0A\0\0\u{31}999/1\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut b = at(64, &[(0, b"Vgm "), (0x14, &[44]), (0x18, &44_100u32.to_le_bytes())]);
        b.extend([&b"Gd3 \0\x01\0\0"[..], &(gd3.len() as u32).to_le_bytes(), &gd3].concat());
        // the same inside of gzip, as it lies on most cards
        let mut gz = vec![0x1F, 0x8B, 8, 8, 0, 0, 0, 0, 0, 0, b'a', 0, 1];
        gz.extend([b.len() as u16, !(b.len() as u16)].iter().flat_map(|n| n.to_le_bytes()));
        gz.extend(&b);
        gz.extend(ft_base::crc32(0, &b).to_le_bytes());
        gz.extend((b.len() as u32).to_le_bytes());
        assert_eq!(info(&gz, "a.vgz").unwrap(), info(&b, "a.vgm").unwrap());
        for n in 0..gz.len() {
            info(&gz[..n], "a.vgz").ok();
        }
        let i = vgm_of(&b);
        assert_eq!((&i.title[..], &i.album[..], &i.artist[..], i.year, i.ms), ("T", "게임", "A", 1999, 1_000));
        // a long header, whose loop is played three times
        let mut b = at(128, &[(0, b"Vgm \0\0\0\0\x70\x01"), (0x18, &[68, 172]), (0x1C, &[99]), (0x20, &[68, 172])]);
        (b[0x34], b[0x7E], b[0x7F]) = (0x4C, 1, 32);
        assert_eq!(vgm_of(&b).ms, 11_000);
        assert_eq!(vgm_of(&b[..64]).ms, 10_000);

        let mut b = at(500, &[(0, b"GYMXUnknown Song"), (36, b"Game"), (68, b"Who")]);
        let i = info(&b, "a.gym").unwrap();
        assert_eq!((&i.title[..], &i.album[..], &i.artist[..]), ("", "Game", "Who"));
        b[4..16].copy_from_slice(b"Known\0\0\0\0\0\0\0");
        assert_eq!(info(&b, "a.gym").unwrap().title, "Known");

        let sid =
            |n| at(0x7C, &[(0, b"PSID\0\x02"), (15, &[n]), (0x16, b"Tune"), (0x36, b"Some One"), (0x56, b"1987 Us")]);
        let i = info(&sid(1), "a.sid").unwrap();
        assert_eq!((&i.title[..], &i.artist[..], i.year, i.ms, i.pieces.len()), ("Tune", "Some One", 1987, 0, 0));
        let i = info(&sid(3), "a.sid").unwrap();
        assert_eq!((&i.title[..], &i.album[..], i.pieces), ("", "Tune", alike(3, 0)));

        // a song of the DS that takes its music from another file
        let b = [
            &b"PSF\x25\x04\0\0\0\x02\0\0\0\0\0\0\0\x07\0\0\0ab"[..],
            b"[TAG]title = Tune\ngame=Game\n_lib=x.ncsflib\n",
            b"length=1:02.5\nFade=2\nartist=\xec\x9c\xa0\nutf8=1\nyear=2005",
        ]
        .concat();
        let i = info(&b, "a.minincsf").unwrap();
        assert_eq!((&i.title[..], &i.album[..], &i.artist[..], i.year, i.ms), ("Tune", "Game", "유", 2005, 64_500));
        assert!(info(&b[..21], "a.minincsf").is_err());
        for (s, ms) in [
            ("1:00:01", 3_601_000),
            ("2,25", 2_250),
            (".5", 500),
            ("2.", 2_000),
            ("3 min.", 3_000),
            ("rubbish", 0),
            ("99999999999999:9", 21_599_000),
        ] {
            assert_eq!(time(s), ms, "{s}");
        }

        let title = |b: &[u8], name| info(b, name).unwrap().title;
        assert_eq!(title(&at(80, &[(0, b"Extended Module: Tune      ")]), "a.xm"), "Tune");
        assert_eq!(title(&at(80, &[(0, b"IMPMTune")]), "a.it"), "Tune");
        assert_eq!(title(&at(80, &[(0, b"Tune"), (44, b"SCRM")]), "a.s3m"), "Tune");
        assert_eq!(title(&at(2000, &[(0, b"Tune"), (1080, b"M.K.")]), "a.mod"), "Tune");
        assert_eq!(title(&[7; 80], "a.stm"), "");
        let song = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x40\0\xff\x03\x04Tune\0\x90\x40\x40\x10\x40\0\0\xc0\x05\0\xff\x01\x05@TSun";
        assert_eq!(title(&song[..song.len() - 9], "a.mid"), "Tune");
        let i = info(&[&song[..], b"\0\xff\x01\x04@TMe\0\xff\x2f\0"].concat(), "a.kar").unwrap();
        assert_eq!((&i.title[..], &i.artist[..]), ("Sun", "Me"));
    }
    fn vgm_of(b: &[u8]) -> Info {
        let mut i = Info::default();
        vgm(&mut &b[..], b, &mut i).unwrap();
        i
    }
    #[test]
    fn anything_else() {
        assert_eq!(info(b"", "a.nsf"), Err(Error::Short));
        assert!(info(b"no music", "a.nsf").is_err());
        assert!(info(&vec![0; render::LARGEST as usize + 1], "a.mod").is_err());
        let mut r = ft_base::Rng::new(3);
        let signs: [&[u8]; 12] = [
            b"NESM\x1a\x02",
            b"NSFE\x0a\0\0\0INFO",
            b"GBS",
            b"KSSX",
            b"ZXAYEMUL",
            b"SAP\r\nTIME ",
            b"SNES-SPC700 Sou",
            b"MThd",
            b"Vgm ",
            b"RSID",
            b"SDAT",
            b"PSF\x25\0\0\0\0\x07\0\0\0abcdefghijk[TAG]a=",
        ];
        for k in 0..20_000 {
            let mut b = signs[k % 12].to_vec();
            let long = if k % 12 == 6 && k % 7 == 0 { 0x10200 + r.below(80) } else { r.below(300) };
            b.extend((0..long).map(|_| if r.below(3) == 0 { 0 } else { r.next() as u8 }));
            if let (6, Some(x)) = (k % 12, b.get_mut(0x10200..0x10204)) {
                x.copy_from_slice(b"xid6");
            }
            _ = info(&b, ["a.nsf", "a.mid", "a.gym"][k / 12 % 3]);
            vgm(&mut &b[..], &b, &mut Info::default()).ok();
        }
    }
}
