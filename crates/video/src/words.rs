// SPDX-License-Identifier: MIT
use super::*;
use alloc::string::ToString;
use ft_base::{files, Files};
use ft_text::{charset, lyrics};
#[derive(Debug)]
pub struct Cue {
    pub start: u32,
    pub end: u32,
    pub top: bool,
    pub text: String,
}
#[derive(Debug, Default)]
pub struct Words {
    pub language: String,
    cues: Vec<Cue>,
    shift: i32,
}
impl Words {
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }
    /// Positive for later. Returns the new offset in milliseconds.
    pub fn shift(&mut self, steps: i32) -> i32 {
        self.shift = self.shift.saturating_add(steps.saturating_mul(500)).clamp(-60000, 60000);
        self.shift
    }
    pub fn at(&self, ms: u32) -> Option<&Cue> {
        let t = ms as i64 - self.shift as i64;
        if !(0..=u32::MAX as i64).contains(&t) {
            return None;
        }
        let t = t as u32;
        let i = self.cues.partition_point(|c| c.start <= t);
        self.cues[..i].iter().rev().take(16).find(|c| c.end > t)
    }
    fn push(&mut self, start: u32, end: u32, text: &str, top: bool) -> Res<()> {
        if start >= end || text.is_empty() {
            return Ok(());
        }
        if self.cues.len() >= 8000 || text.len() > 8192 {
            return Err(Error::TooBig);
        }
        let top =
            top || text.contains("\\an7") || text.contains("\\an8") || text.contains("\\an9") || text.contains("\\a6");
        let text = plain(text);
        if !text.is_empty() {
            self.cues.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.cues.push(Cue { start, end, top, text })
        }
        Ok(())
    }
    pub fn parse(bytes: &[u8], ext: &str) -> Res<Vec<Self>> {
        if bytes.len() > lyrics::MAX_BYTES {
            return Err(Error::TooBig);
        }
        let src = charset::decode(bytes, charset::guess(bytes));
        if ext.eq_ignore_ascii_case("smi") {
            return smi(&src);
        }
        let mut words = Self::default();
        if ext.eq_ignore_ascii_case("ass") || ext.eq_ignore_ascii_case("ssa") {
            for l in src.lines() {
                let Some(row) = l.trim().strip_prefix("Dialogue:") else { continue };
                let mut f = row.splitn(10, ',');
                f.next();
                let Some(a) = f.next().and_then(time) else { continue };
                let Some(b) = f.next().and_then(time) else { continue };
                if let Some(t) = f.nth(6) {
                    words.push(a, b, t, false)?
                }
            }
        } else {
            let mut lines = src.lines();
            while let Some(l) = lines.next() {
                let Some((a, b)) = l.split_once("-->") else { continue };
                let Some(start) = time(a) else { continue };
                let Some(end) = b.split_whitespace().next().and_then(time) else { continue };
                let mut text = String::new();
                for part in lines.by_ref() {
                    if part.trim().is_empty() {
                        break;
                    }
                    if text.len() + part.len() > 8192 {
                        return Err(Error::TooBig);
                    }
                    if !text.is_empty() {
                        text.push('\n')
                    }
                    text.push_str(part)
                }
                words.push(start, end, &text, b.contains("line:0"))?
            }
        }
        words.cues.sort_unstable_by_key(|x| x.start);
        Ok(alloc::vec![words])
    }
    /// Pass only the selected subtitle stream. Clear it on seek.
    pub fn embedded(&mut self, kind: Subtitle, p: Packet, b: &[u8]) -> Res<()> {
        if b.len() > 8192 {
            return Err(Error::TooBig);
        }
        let b = match kind {
            Subtitle::Tx3g => {
                let n = be(b.get(..2).ok_or(BAD)?) as usize;
                b.get(2..2 + n).ok_or(BAD)?
            }
            Subtitle::Vtt if b.get(4..8) == Some(b"vttc") => {
                let i = b.windows(4).position(|x| x == b"payl").ok_or(BAD)?;
                &b[i + 4..]
            }
            _ => b,
        };
        let s = charset::decode(b, charset::guess(b));
        let text = if kind == Subtitle::Ass { s.splitn(9, ',').nth(8).ok_or(BAD)? } else { &s };
        let ms = |t: i64| (t / 1000).clamp(0, u32::MAX as i64) as u32;
        let start = ms(p.pts);
        if self.cues.len() > 64 {
            self.cues.retain(|c| c.end.saturating_add(60000) >= start)
        }
        self.push(start, ms(p.pts.saturating_add(p.duration)), text, false)
    }
    /// The files with words beside a film: `film.smi`, `film.ko.srt`, `film_eng.ass`. What is in `language` comes first.
    pub fn beside(card: &dyn Files, path: &str, language: &str) -> Res<Vec<Self>> {
        let (dir, film) = (files::folder(path), files::stem(files::name(path)));
        let mut found = Vec::new();
        card.list(dir, &mut |e| {
            if let Some((rank, tongue)) = suits(e.name, film, language).filter(|_| !e.dir) {
                found.push((rank, e.name.to_string(), tongue));
            }
            true
        })?;
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut all = Vec::<Self>::new();
        for (_, name, tongue) in found.iter().take(FILES) {
            // one that cannot be read does not cost the others
            let Ok(b) = card.read(&files::join(dir, name), lyrics::MAX_BYTES) else { continue };
            for mut w in Self::parse(&b, &files::ext(name)).unwrap_or_default() {
                if w.language.is_empty() {
                    w.language = tongue.to_string();
                }
                if !w.cues.is_empty() {
                    all.push(w);
                }
            }
        }
        all.sort_by_key(|w| w.language != language);
        Ok(all)
    }
}
/// Files with words that are read for one film
const FILES: usize = 4;
/// Two letters for a language, however a file, a track or a class of a SAMI file calls it; empty: not known
pub fn tongue(name: &str) -> &'static str {
    const ALL: [(&str, &[&str]); 11] = [
        ("ko", &["ko", "kr", "kor", "korean", "한국어", "한글"]),
        ("en", &["en", "eg", "us", "eng", "english", "영어"]),
        ("ja", &["ja", "jp", "jpn", "japanese", "일본어", "日本語"]),
        ("zh", &["zh", "cn", "tw", "chi", "zho", "chs", "cht", "chinese", "중국어"]),
        ("fr", &["fr", "fre", "fra", "french"]),
        ("de", &["de", "ger", "deu", "german"]),
        ("es", &["es", "spa", "spanish"]),
        ("it", &["it", "ita", "italian"]),
        ("pt", &["pt", "por", "portuguese"]),
        ("ru", &["ru", "rus", "russian"]),
        ("nl", &["nl", "dut", "nld", "dutch"]),
    ];
    let is = |s: &str| ALL.iter().find(|l| l.1.iter().any(|n| n.eq_ignore_ascii_case(s))).map(|l| l.0);
    // `ko-KR`, `KRCC`
    let main = name.split(['-', '_']).next().unwrap_or(name);
    let class = main.len().checked_sub(2).filter(|&n| main.is_char_boundary(n) && main[n..].eq_ignore_ascii_case("cc"));
    is(name).or_else(|| is(main)).or_else(|| is(&main[..class?])).unwrap_or("")
}
/// How well a file suits a film, and its language. Between its name and the end there may be one or two words, and one that is
/// no language has to be plain letters: `film.2.smi` does not belong to `film.avi`.
fn suits(name: &str, film: &str, language: &str) -> Option<(u8, &'static str)> {
    let tail = name.get(film.len()..).filter(|_| name[..film.len()].eq_ignore_ascii_case(film))?;
    let (between, ext) = tail.rsplit_once('.')?;
    let kind = ["vtt", "ssa", "ass", "srt", "smi"].iter().position(|k| k.eq_ignore_ascii_case(ext))? as u8;
    if between.is_empty() {
        return Some((24 + kind, ""));
    }
    let words = || between.split(['.', '_', '-', ' ', '(', ')', '[', ']']).filter(|w| !w.is_empty());
    let known = words().map(tongue).find(|t| !t.is_empty());
    let plain = between.starts_with('.') && words().all(|w| w.bytes().all(|b| b.is_ascii_alphabetic()));
    if !between.starts_with(['.', '_', '-', ' ', '(', '[']) || !matches!(words().count(), 1..=2) {
        return None;
    }
    match known {
        Some(t) => Some((if t == language { 32 } else { 16 } + kind, t)),
        None => plain.then_some((8 + kind, "")),
    }
}
fn time(s: &str) -> Option<u32> {
    let (main, frac) = s.trim().split_once(['.', ','])?;
    if frac.is_empty() || frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut ms = 0u32;
    for n in main.split(':') {
        ms = ms.checked_mul(60)?.checked_add(n.parse().ok()?)?
    }
    ms.checked_mul(1000)?.checked_add(frac.parse::<u32>().ok()? * [1000, 100, 10, 1][frac.len()])
}
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut tail = s;
    while !tail.is_empty() {
        // `I <3 you` is no tag
        let tag = |c: char| c.is_ascii_alphabetic() || c == '/' || c == '!';
        if tail.starts_with('{') || tail.strip_prefix('<').is_some_and(|t| t.starts_with(tag)) {
            let closer = if tail.starts_with('<') { '>' } else { '}' };
            if let Some(i) = tail.find(closer) {
                if tail[..i].trim_end_matches('/').trim().eq_ignore_ascii_case("<br") {
                    out.push('\n')
                }
                tail = &tail[i + 1..];
                continue;
            }
        }
        let Some(c) = tail.chars().next() else { break };
        out.push(c);
        tail = &tail[c.len_utf8()..];
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("\\N", "\n")
        .replace("\\n", "\n")
        .trim()
        .to_string()
}
fn attr<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let rest = s
        .get(s.find(name)? + name.len()..)?
        .trim_start()
        .strip_prefix('=')?
        .trim_start()
        .trim_start_matches(['\'', '"']);
    rest.split([' ', '\t', '\'', '"', '>']).next()
}
fn smi(src: &str) -> Res<Vec<Words>> {
    let lower = src.to_ascii_lowercase();
    let mut words = Vec::<(String, Words)>::new();
    let mut syncs = lower.match_indices("<sync").peekable();
    while let Some((i, _)) = syncs.next() {
        let j = syncs.peek().map_or(src.len(), |v| v.0);
        let stamp = |k: usize| {
            let tag = lower[k..].split('>').next()?;
            attr(tag, "start")?.parse::<u32>().ok()
        };
        let Some(start) = stamp(i) else { continue };
        let end = stamp(j).unwrap_or(start.saturating_add(5000));
        let mut parts = lower[i..j].match_indices("<p").peekable();
        while let Some((p, _)) = parts.next() {
            let q = parts.peek().map_or(j, |v| i + v.0);
            let tag = &lower[i + p..q];
            let Some(k) = tag.find('>') else { continue };
            let lang = attr(&tag[..k], "class").unwrap_or("");
            if lang.len() > 32 {
                return Err(BAD);
            }
            let index = match words.iter().position(|w| w.0 == lang) {
                Some(v) => v,
                None => {
                    if words.len() >= 12 {
                        return Err(Error::TooBig);
                    }
                    words.push((lang.to_string(), Words { language: tongue(lang).to_string(), ..Words::default() }));
                    words.len() - 1
                }
            };
            words[index].1.push(start, end, &src[i + p + k + 1..q], false)?
        }
    }
    let sorted = |mut w: Words| {
        w.cues.sort_unstable_by_key(|x| x.start);
        w
    };
    Ok(words.into_iter().map(|w| sorted(w.1)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        for (ext, s) in [
            ("ass", "Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\an8}봄\\N비"),
            ("vtt", "WEBVTT\n\n00:01.000 --> 00:02.000 line:0\n봄\n비"),
            ("srt", "1\n00:00:01,000 --> 00:00:02,000\n<i>봄</i>\n비"),
        ] {
            let mut v = Words::parse(s.as_bytes(), ext).unwrap();
            let w = &mut v[0];
            let c = w.at(1000).unwrap();
            assert_eq!(c.text, "봄\n비");
            assert_eq!(c.top, ext != "srt");
            assert!(w.at(2000).is_none());
            assert_eq!(w.shift(1), 500);
            assert!(w.at(1200).is_none());
            assert!(w.at(2100).is_some());
        }
        let v = Words::parse(
            "<SYNC Start=100><P Class=KR>봄<br>비<P Class=EN>Rain<SYNC Start=300><P Class=EN>&nbsp;".as_bytes(),
            "smi",
        )
        .unwrap();
        assert_eq!(v[0].at(200).unwrap().text, "봄\n비");
        assert_eq!(v[1].at(200).unwrap().text, "Rain");
        assert!(v[1].at(300).is_none());
    }
    #[test]
    fn internal() {
        let mut w = Words::default();
        let p = Packet { duration: 1_000_000, ..Packet::default() };
        w.embedded(Subtitle::Tx3g, p, b"\0\x03sky").unwrap();
        assert_eq!(w.at(0).unwrap().text, "sky");
        assert!(w.embedded(Subtitle::Tx3g, p, b"\xff\xff").is_err());
        w.embedded(Subtitle::Ass, Packet { pts: 1_000_000, ..p }, b"0,0,Default,,0,0,0,,Blue").unwrap();
        assert_eq!(w.at(1000).unwrap().text, "Blue");
    }
}

#[cfg(test)]
mod more {
    use super::*;
    use alloc::format;
    #[test]
    fn sidecar() {
        use ft_base::Files;
        let fs = ft_base::Mem::default();
        fs.write("/a.ko.srt", b"00:01.000 --> 00:02.000\n\xba\xbd\xb3\xaf").unwrap();
        let w = Words::beside(&fs, "/a.avi", "ko").unwrap();
        assert_eq!(w[0].at(1100).unwrap().text, "봄날");
    }
    /// However they are called, and in the language of the console first
    #[test]
    fn names_of_sidecars() {
        let fs = ft_base::Mem::default();
        fs.make_dir("/M").unwrap();
        let line = |s: &str| format!("00:01.000 --> 00:02.000\n{s}").into_bytes();
        for name in
            ["Film.en.srt", "film_kor.srt", "Film.2.srt", "Film 2.srt", "Film.fr.vtt", "Films.srt", "Film.ko.txt"]
        {
            fs.write(&format!("/M/{name}"), &line(name)).unwrap();
        }
        fs.write("/M/Film.en.ass", b"broken").unwrap();
        let names = |language: &str| {
            let all = Words::beside(&fs, "/M/Film.mkv", language).unwrap();
            all.iter().map(|w| (w.language.clone(), w.at(1500).unwrap().text.clone())).collect::<Vec<_>>()
        };
        let [ko, en, fr] = [("ko", "film_kor.srt"), ("en", "Film.en.srt"), ("fr", "Film.fr.vtt")]
            .map(|x| (x.0.to_string(), x.1.to_string()));
        assert_eq!(names("ko"), [ko.clone(), en.clone(), fr.clone()]);
        assert_eq!(names("en")[0], en);
        assert!(Words::beside(&fs, "/M/Other.mkv", "ko").unwrap().is_empty());
        // both languages in one file; what the classes are called says which
        let two = "<SYNC Start=100><P Class=ENCC>Rain<P Class=KRCC>비 <3 <i>봄</i>";
        fs.write("/M/Two.smi", two.as_bytes()).unwrap();
        let w = Words::beside(&fs, "/M/Two.avi", "ko").unwrap();
        assert_eq!((w[0].language.as_str(), w[0].at(200).unwrap().text.as_str()), ("ko", "비 <3 봄"));
        assert_eq!(w[1].language, "en");
        assert_eq!([tongue("und"), tongue("kor"), tongue("en-US"), tongue("SUBTTL")], ["", "ko", "en", ""]);
    }
    #[test]
    fn stereo() {
        assert_eq!(Stereo::named("path/foo.3D.TAB.mkv").eye(true, 400, 480), [0, 240, 400, 240]);
        assert_eq!(Stereo::named("foo-hsbs.mp4").eye(false, 800, 240), [0, 0, 400, 240]);
        assert_eq!(Stereo::named("table.avi"), Stereo::Flat);
    }
}
