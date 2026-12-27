// SPDX-License-Identifier: MIT
//! Lists of other players, WPL, ZPL, ASX, B4S, XSPF, JSPF, AIMP and PLS, turned into the lines of an M3U.
use crate::lists::percent;
use alloc::string::String;

/// Longer ones are read up to here: taking them apart is done in one go.
pub const MOST: usize = 512 << 10;

pub fn known(ext: &str) -> bool {
    matches!(ext, "wpl" | "asx" | "pls" | "xspf" | "jspf" | "b4s" | "zpl" | "aimppl4")
}
pub fn lines(ext: &str, text: &str) -> String {
    let mut out = String::new();
    if ext == "pls" {
        // File1=… beside Title1=… and Length1=…
        for line in text.lines() {
            let Some((key, path)) = line.split_once('=') else { continue };
            let number = key.trim().get(4..).filter(|_| key.trim()[..4].eq_ignore_ascii_case("file"));
            if number.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())) {
                add(&mut out, "", path);
            }
        }
        return out;
    }
    if ext == "aimppl4" {
        // three parts: `Name=` stands in the first one, then `path|title|…` for each song and `-name` for each group
        let (head, songs) = text.split_once("#-----CONTENT-----#").unwrap_or((text, ""));
        if let Some(name) = head.lines().find_map(|l| l.strip_prefix("Name=")) {
            plain(&mut out, "#PLAYLIST:", name);
        }
        for path in songs.lines().filter(|l| !l.starts_with('-')).filter_map(|l| l.split('|').next()) {
            plain(&mut out, "", path);
        }
        return out;
    }
    if ext == "jspf" {
        json(text, &mut out);
        return out;
    }
    let (mut rest, mut titled) = (text, false);
    while let Some((_, from)) = rest.split_once('<') {
        let Some((tag, behind)) = from.split_once('>') else { break };
        rest = behind;
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        let is = |n: &str| name.eq_ignore_ascii_case(n);
        if is("media") || is("ref") {
            if let Some(path) = value(tag, if is("ref") { "href" } else { "src" }) {
                add(&mut out, "", path);
            }
        } else if is("location") {
            let mut path = String::new();
            add(&mut path, "", behind.split('<').next().unwrap_or(""));
            address(&mut out, path.trim_end());
        } else if is("entry") {
            titled = true;
            if let Some(path) = value(tag, "playstring") {
                add(&mut out, "", path);
            }
        } else if is("track") {
            titled = true;
        } else if is("playlist") {
            if let Some(name) = value(tag, "label") {
                add(&mut out, "#PLAYLIST:", name);
            }
        } else if is("title") && !titled {
            // of the whole list; those of the songs stand in their entries
            titled = true;
            add(&mut out, "#PLAYLIST:", behind.split('<').next().unwrap_or(""));
        }
    }
    out
}
/// The same as XSPF in JSON: `{"playlist": {"title": "…", "track": [{"location": ["…"], …}]}}`
fn json(text: &str, out: &mut String) {
    let (mut rest, mut depth, mut key) = (text, 0, String::new());
    while let Some(i) = rest.find(['"', '{', '}', '[', ']']) {
        let sign = rest.as_bytes()[i];
        rest = &rest[i + 1..];
        match sign {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            _ => {
                let Some(s) = quoted(&mut rest) else { break };
                if rest.trim_start().starts_with(':') {
                    key = s;
                    continue;
                }
                match &key[..] {
                    "title" if depth == 2 => plain(out, "#PLAYLIST:", &s),
                    "location" => address(out, &s),
                    _ => {}
                }
                // of several places of one song the first
                key.clear();
            }
        }
    }
}
/// The rest of a JSON string behind its first quote
fn quoted(rest: &mut &str) -> Option<String> {
    let (mut s, mut units) = (String::new(), alloc::vec::Vec::new());
    let mut all = rest.char_indices();
    loop {
        let (i, c) = all.next()?;
        let c = if c == '\\' { all.next()?.1 } else { c };
        let escaped = rest.as_bytes()[i] == b'\\';
        if escaped && c == 'u' {
            let mut hex = || all.next()?.1.to_digit(16);
            units.push((0..4).try_fold(0, |n, _| Some(n << 4 | hex()? as u16))?);
            continue;
        }
        s.extend(char::decode_utf16(units.drain(..)).map(|c| c.unwrap_or('\u{fffd}')));
        match c {
            '"' if !escaped => {
                *rest = &rest[i + 1..];
                return Some(s);
            }
            'n' | 'r' | 't' | 'b' | 'f' if escaped => s.push(' '),
            c => s.push(c),
        }
    }
}
/// The place of a song as on the net, where blanks are `%20` even if nothing stands before the path
fn address(out: &mut String, text: &str) {
    // the others are taken apart later
    let file = text.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("file:"));
    let plainer = if file { None } else { percent(text) };
    plain(out, "", plainer.as_deref().unwrap_or(text));
}
/// One line, as it is
fn plain(out: &mut String, what: &str, text: &str) {
    let text = text.trim();
    if !text.is_empty() && !text.contains(['\r', '\n']) && !(what.is_empty() && text.starts_with('#')) {
        out.extend([what, text, "\n"]);
    }
}
/// One line. An empty path or one that would be taken for a remark says nothing.
fn add(out: &mut String, what: &str, text: &str) {
    let at = out.len();
    out.push_str(what);
    let mut rest = text.trim();
    while let Some((before, from)) = rest.split_once('&') {
        out.push_str(before);
        let sign = from.split_once(';').filter(|(n, _)| n.len() < 9).and_then(|(n, rest)| Some((letter(n)?, rest)));
        let (c, behind) = sign.unwrap_or(('&', from));
        out.push(c);
        rest = behind;
    }
    out.push_str(rest);
    if out.len() == at + what.len() || what.is_empty() && out[at..].starts_with('#') || out[at..].contains(['\r', '\n'])
    {
        out.truncate(at);
    } else {
        out.push('\n');
    }
}
fn letter(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let n = name.strip_prefix('#')?;
            let hex = n.strip_prefix(['x', 'X']);
            char::from_u32(hex.map_or_else(|| n.parse(), |h| u32::from_str_radix(h, 16)).ok()?)?
        }
    })
}
/// `key="value"` in a tag
fn value<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        let (before, behind) = rest.split_once('=')?;
        let behind = behind.trim_start();
        let quote = behind.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, next) = behind[1..].split_once(quote)?;
        if before.split_whitespace().next_back().is_some_and(|k| k.eq_ignore_ascii_case(key)) {
            return Some(value);
        }
        rest = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_kinds() {
        let wpl = "<?wpl version=\"1.0\"?>\r\n<smil><head><meta name=\"Generator\" content=\"x\"/><title>비 &amp; 바람</title></head>\
            <body><seq>\r\n<media src=\"..\\Music\\a &apos;b&apos;.mp3\" tid=\"{1}\"/>\n<media tid='2' src='c.flac'/></seq></body></smil>";
        assert_eq!(lines("wpl", wpl), "#PLAYLIST:비 & 바람\n..\\Music\\a 'b'.mp3\nc.flac\n");
        let asx = "<ASX version = \"3.0\"><Title>Night</Title><Entry><Title>One</Title><Ref HREF = \"file://C:\\x&#44;y.wma\"/></Entry>\
            <entry><ref href=\"\"/><ref href=\"#a\"/></entry></ASX>";
        assert_eq!(lines("asx", asx), "#PLAYLIST:Night\nfile://C:\\x,y.wma\n");
        assert_eq!(lines("asx", "<asx><entry><title>One</title><ref href='a.mp3'/></entry></asx>"), "a.mp3\n");
        let pls = "[playlist]\r\nNumberOfEntries=2\r\nFile1=a=b.mp3\r\nTitle1=A\r\nLength1=-1\r\nfile2= /Music/c.ogg\r\nFiles=x\r\n파일=y\r\nVersion=2";
        assert_eq!(lines("pls", pls), "a=b.mp3\n/Music/c.ogg\n");
    }
    #[test]
    fn five_more() {
        let xspf = "<?xml version=\"1.0\"?><playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\"><title>A &amp; B</title><trackList>\
            <track><location>file:///C:/M/a%20b.mp3</location><title>One</title></track>\
            <track><title>x</title><location>../M/c%20&amp;%20d.mp3</location></track><track><location>#</location></track></trackList></playlist>";
        assert_eq!(lines("xspf", xspf), "#PLAYLIST:A & B\nfile:///C:/M/a%20b.mp3\n../M/c & d.mp3\n");
        let jspf = r#"{"playlist": {"title": "A \"\u00e9\ud83d\ude00", "creator": "title", "track": [
            {"title": "One", "location": ["a%20b.mp3", "http://x/y.mp3"]}, {"location": "\/M\/c.mp3", "title": "x"}]}}"#;
        assert_eq!(lines("jspf", jspf), "#PLAYLIST:A \"é😀\na b.mp3\n/M/c.mp3\n");
        let b4s =
            "<WinampXML><playlist num_entries=\"1\" label=\"Mix\">\n<entry Playstring=\"file:D:\\M\\a &amp; b.mp3\">\
            <Name>x</Name><Length>1000</Length></entry></playlist></WinampXML>";
        assert_eq!(lines("b4s", b4s), "#PLAYLIST:Mix\nfile:D:\\M\\a & b.mp3\n");
        let zpl = "<?zpl version=\"2.0\"?><smil><head><title>Z</title></head><body><seq>\
            <media src=\"C:\\M\\a.mp3\" trackTitle=\"A\" duration=\"1000\" /></seq></body></smil>";
        assert_eq!(lines("zpl", zpl), "#PLAYLIST:Z\nC:\\M\\a.mp3\n");
        let aimp = "#-----SUMMARY-----#\r\nID={1}\r\nName=Mine\r\n\r\n#-----SETTINGS-----#\r\nFlags=8\r\n\r\n\
            #-----CONTENT-----#\r\n-D:\\M\r\nD:\\M\\a&amp;.mp3|A|B|C\r\n";
        assert_eq!(lines("aimppl4", aimp), "#PLAYLIST:Mine\nD:\\M\\a&amp;.mp3\n");
    }
    #[test]
    fn broken_ones() {
        for ext in ["wpl", "asx", "pls", "xspf", "jspf", "b4s", "zpl", "aimppl4"] {
            for text in [
                "",
                "<",
                "<media",
                "<media src=",
                "<media src=\">",
                "<media src=é/>",
                "&",
                "<ref href='&#x110000;&;&#;&amp'/>",
                "File1",
                "é=1",
                "{\"location\": \"é\\",
                "\"\\u12",
                "\"\\ud83d\" ]]}}: \"",
                "<location>%<location",
                "#-----CONTENT-----#|",
                "<title>",
            ] {
                lines(ext, text);
            }
        }
        assert_eq!(lines("asx", "<ref href='&#x110000;&;&amp'/>"), "&#x110000;&;&amp\n");
    }
}
