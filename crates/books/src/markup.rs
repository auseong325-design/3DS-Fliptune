// SPDX-License-Identifier: MIT
use super::*;
pub(super) struct Parser {
    format: Format,
    pos: Place,
    tail: String,
    first: bool,
    code: bool,
    comment: bool,
    xml: Markup,
}
impl Parser {
    pub fn new(format: Format, index: usize) -> Self {
        Self {
            format,
            pos: Place { chapter: index as u32, offset: 0 },
            tail: String::new(),
            first: true,
            code: false,
            comment: false,
            xml: Markup::default(),
        }
    }
    pub async fn feed(&mut self, text: &str, last: bool, emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
        let xml = matches!(
            self.format,
            Format::Html
                | Format::Fb2
                | Format::Hwpx
                | Format::Docx
                | Format::Odt
                | Format::Hml
                | Format::Fodt
                | Format::Pptx
        );
        let mut buf = core::mem::take(&mut self.tail);
        let text = if self.first { text.trim_start_matches('\u{feff}') } else { text };
        self.first = false;
        buf.try_reserve(text.len()).map_err(|_| Error::NoMemory)?;
        buf.push_str(text);
        let mut rest = buf.as_str();
        while !rest.is_empty() {
            let mut p = Piece { start: self.pos, continued: self.xml.continued, ..Piece::default() };
            let before = rest.len();
            while !rest.is_empty() && before - rest.len() < 8192 && p.paragraphs.len() < 2048 && p.runs.len() < 4096 {
                if xml {
                    if self.comment || rest.starts_with("<!--") {
                        if let Some((_, after)) = rest.split_once("-->") {
                            rest = after;
                            self.comment = false;
                            continue;
                        }
                        self.comment = true;
                        rest = if rest.ends_with("--") {
                            "--"
                        } else if rest.ends_with('-') {
                            "-"
                        } else {
                            ""
                        };
                        break;
                    }
                    let Some((tok, next)) = token(rest, last)? else { break };
                    self.xml.consume(tok, &mut p)?;
                    rest = next;
                } else {
                    let n = rest.find(['\r', '\n']).unwrap_or(rest.len());
                    if !last && (n == rest.len() || &rest[n..] == "\r") && n < 8192 {
                        break;
                    }
                    let line = short(&rest[..n], 8192);
                    plain(&mut p, line, self.format, &mut self.code, n > line.len())?;
                    rest = &rest[line.len()..];
                    if n == line.len() {
                        rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix(['\r', '\n'])).unwrap_or(rest)
                    }
                }
            }
            if xml {
                self.xml.flush(&mut p, !last || !rest.is_empty())?;
            }
            if !p.text.is_empty() || !p.anchors.is_empty() {
                self.pos.offset = self.pos.offset.checked_add(p.text.len() as u32).ok_or(Error::TooBig)?;
                emit(p)?;
                pause().await;
            }
            if before == rest.len() {
                break;
            }
        }
        if rest.len() > 32768 {
            return Err(Error::TooBig);
        }
        self.tail = string(rest)?;
        Ok(())
    }
}
fn plain(p: &mut Piece, line: &str, fmt: Format, code: &mut bool, more: bool) -> Res<()> {
    let start = p.text.len();
    let md = fmt == Format::Markdown;
    let s = line.trim();
    let depth = ((line.len() - line.trim_start().len()) / 2).min(31) as u8;
    if md && (s.starts_with("~~~") || s.starts_with("\u{60}\u{60}\u{60}")) {
        *code = !*code;
        return Ok(());
    }
    let hashes = s.bytes().take_while(|b| *b == b'#').count();
    let number = s.trim_start_matches(|c: char| c.is_ascii_digit());
    let (kind, body) = if *code {
        (Kind::Code, line)
    } else if matches!(fmt, Format::Csv | Format::Tsv) || md && s.starts_with('|') {
        let delim = match fmt {
            Format::Csv => ',',
            Format::Tsv => '\t',
            _ => '|',
        };
        let mut quoted = false;
        let mut chars = if md { s.trim_matches('|') } else { line }.chars().peekable();
        if md && s.chars().all(|c| "|:- ".contains(c)) {
            return Ok(());
        }
        while let Some(c) = chars.next() {
            let c = if c == '"' && !md {
                if quoted && chars.peek() == Some(&'"') {
                    chars.next();
                    '"'
                } else {
                    quoted = !quoted;
                    continue;
                }
            } else if c == delim && !quoted {
                '\t'
            } else {
                c
            };
            p.add(c.encode_utf8(&mut [0; 4]), Style::Plain)?;
        }
        return p.line(start, Kind::Row, more);
    } else if hashes > 0 && s[hashes..].starts_with(' ') {
        (Kind::Heading(hashes.min(3) as u8), s[hashes..].trim())
    } else if s.get(..8).is_some_and(|v| v.eq_ignore_ascii_case("chapter "))
        || s.strip_prefix('제')
            .is_some_and(|v| v.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').starts_with('장'))
    {
        (Kind::Heading(1), s)
    } else if md && s.starts_with('>') {
        (Kind::Quote, s[1..].trim_start())
    } else if md && matches!(s, "---" | "***" | "___") {
        (Kind::Rule, "")
    } else if md
        && (s.starts_with("- ")
            || s.starts_with("* ")
            || s.starts_with("+ ")
            || number.len() < s.len() && number.starts_with(". "))
    {
        // a number tells something, a dash does not
        (Kind::List(depth), if number.len() < s.len() { s } else { s.split_once(' ').map_or(s, |x| x.1) })
    } else {
        (Kind::Body, line)
    };
    if md && !*code {
        if let Some((id, body)) =
            body.strip_prefix("[^").and_then(|v| v.split_once("]:")).filter(|(id, _)| !id.is_empty() && id.len() < 128)
        {
            p.anchor(id)?;
            inline(p, body.trim_start())?;
            return p.line(start, Kind::Quote, more);
        }
        if matches!(kind, Kind::Heading(_)) {
            let mut slug = string(short(body, 128))?;
            slug.make_ascii_lowercase();
            p.anchor(&slug.replace(' ', "-"))?
        }
        inline(p, body)?
    } else {
        p.add(body, Style::Plain)?
    }
    p.line(start, kind, more)
}
fn inline(p: &mut Piece, mut s: &str) -> Res<()> {
    while !s.is_empty() {
        if let Some(after) = s.strip_prefix('[') {
            if let Some((id, rest)) = after
                .strip_prefix('^')
                .and_then(|v| v.split_once(']'))
                .filter(|(id, _)| !id.is_empty() && id.len() < 128)
            {
                let at = p.text.len();
                p.add(&s[..s.len() - rest.len()], Style::Plain)?;
                p.link(at, &alloc::format!("#{id}"))?;
                s = rest;
                continue;
            }
            if let Some((label, tail)) = after.split_once("](") {
                if let Some((url, next)) = tail.split_once(')') {
                    let at = p.text.len();
                    p.add(label, Style::Plain)?;
                    p.link(at, url)?;
                    s = next;
                    continue;
                }
            }
        }
        let marker = if s.starts_with("**") {
            "**"
        } else if s.starts_with("__") {
            "__"
        } else if s.starts_with('*') {
            "*"
        } else if s.starts_with('_') {
            "_"
        } else {
            ""
        };
        if !marker.is_empty() {
            if let Some((body, next)) = s[marker.len()..].split_once(marker) {
                p.add(body, if marker.len() == 2 { Style::Strong } else { Style::Emphasis })?;
                s = next;
                continue;
            }
        }
        let n = s.find(['[', '*', '_']).unwrap_or(s.len()).max(1);
        p.add(&s[..n], Style::Plain)?;
        s = &s[n..];
    }
    Ok(())
}
#[derive(Clone, Copy)]
pub(super) enum Token<'a> {
    Text(&'a str),
    Tag(&'a str, bool, &'a str, bool),
    Skip,
}
pub(super) fn token(s: &str, last: bool) -> Res<Option<(Token<'_>, &str)>> {
    if s.is_empty() {
        return Ok(None);
    }
    if !s.starts_with('<') {
        let mut n = s.find('<').unwrap_or(s.len());
        if !last && n == s.len() {
            if let Some(i) = s.rfind('&').filter(|i| s.len() - i < 16 && !s[*i..].contains(';')) {
                n = i
            }
        }
        if n == 0 {
            return Ok(None);
        }
        let t = short(&s[..n], 8192);
        return Ok(Some((Token::Text(t), &s[t.len()..])));
    }
    let comment = s.starts_with("<!--");
    let stop = if comment { "-->" } else { ">" };
    let Some(n) = s.find(stop) else { return Ok(last.then_some((Token::Skip, ""))) };
    let next = &s[n + stop.len()..];
    let tag = s[1..n].trim();
    if tag.starts_with(['!', '?']) || tag.is_empty() {
        return Ok(Some((Token::Skip, next)));
    }
    let close = tag.starts_with('/');
    let tag = tag.trim_matches('/');
    let end = tag.find(char::is_whitespace).unwrap_or(tag.len());
    let name = tag[..end].rsplit(':').next().unwrap_or("");
    Ok(Some((Token::Tag(name, close, &tag[end..], s[..n].ends_with('/')), next)))
}
pub(super) fn attr<'a>(mut a: &'a str, key: &str) -> Option<&'a str> {
    while !a.trim().is_empty() {
        a = a.trim_start();
        let n = a.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(a.len());
        let name = &a[..n];
        a = a[n..].trim_start();
        let Some(t) = a.strip_prefix('=') else { continue };
        a = t.trim_start();
        let value = if a.starts_with(['\'', '"']) {
            let (v, r) = a[1..].split_once(a.as_bytes()[0] as char)?;
            a = r;
            v
        } else {
            let i = a.find(char::is_whitespace).unwrap_or(a.len());
            let v = &a[..i];
            a = &a[i..];
            v
        };
        if name.eq_ignore_ascii_case(key) || name.rsplit(':').next()?.eq_ignore_ascii_case(key) {
            return Some(value);
        }
    }
    None
}
pub(super) fn entities(s: &str) -> Res<String> {
    let mut out = String::new();
    out.try_reserve(s.len()).map_err(|_| Error::NoMemory)?;
    for (i, part) in s.split('&').enumerate() {
        if i != 0 {
            if let Some((k, _)) = short(part, 16).split_once(';') {
                let c = match k {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    "nbsp" => Some('\u{a0}'),
                    "mdash" => Some('—'),
                    "hellip" => Some('…'),
                    _ => k
                        .strip_prefix("#x")
                        .and_then(|v| u32::from_str_radix(v, 16).ok())
                        .or_else(|| k.strip_prefix('#')?.parse().ok())
                        .and_then(char::from_u32),
                };
                if let Some(c) = c {
                    out.push(c);
                    out.push_str(&part[k.len() + 1..]);
                    continue;
                }
            }
            out.push('&')
        }
        out.push_str(part)
    }
    Ok(out)
}
#[derive(Default)]
struct Markup {
    skip: String,
    kind: Kind,
    style: Style,
    depth: u8,
    /// The next number of each list one is in, 0 for a list without numbers
    order: [u16; 8],
    /// A point of a list has begun, but nothing of its text has come yet: how deep, and its number
    item: Option<(u8, u16)>,
    start: usize,
    title: bool,
    row: bool,
    cells: u16,
    href: String,
    link: usize,
    continued: bool,
}
impl Markup {
    fn flush(&mut self, p: &mut Piece, more: bool) -> Res<()> {
        if self.link < p.text.len() {
            p.link(self.link, &self.href)?;
        }
        if !more && self.continued && self.start == p.text.len() {
            p.add("\n", Style::Plain)?
        } else {
            p.line(self.start, self.kind, more)?;
        }
        self.continued = more && self.start < p.text.len();
        self.start = if more { 0 } else { p.text.len() };
        self.link = self.start;
        if !more {
            self.kind = Kind::Body
        }
        Ok(())
    }
    fn consume(&mut self, t: Token, p: &mut Piece) -> Res<()> {
        match t {
            Token::Skip => (),
            Token::Text(s) if self.skip.is_empty() => {
                let s = entities(s)?;
                if self.kind == Kind::Code
                    || !s.trim().is_empty()
                    || !s.contains(['\n', '\r']) && self.start < p.text.len()
                {
                    if let Some((depth, n)) = self.item.take_if(|_| !s.trim().is_empty()) {
                        // a paragraph inside of the point has begun since
                        self.kind = Kind::List(depth);
                        if n > 0 {
                            p.add(&alloc::format!("{n}. "), Style::Plain)?
                        }
                    }
                    p.add(&s, self.style)?
                }
            }
            Token::Text(_) => (),
            Token::Tag(name, close, a, empty) => {
                let name = name.to_ascii_lowercase();
                let tag = name.as_str();
                if !self.skip.is_empty() {
                    if close && self.skip == tag {
                        self.skip.clear()
                    }
                    return Ok(());
                }
                if !close
                    && !empty
                    && matches!(
                        tag,
                        "head"
                            | "meta"
                            | "styles"
                            | "automatic-styles"
                            | "script"
                            | "fallback"
                            | "instrtext"
                            | "style"
                            | "binary"
                            | "description"
                            | "rp"
                            | "del"
                            | "annotation"
                    )
                {
                    self.skip = name;
                    return Ok(());
                }
                if !self.row
                    && matches!(
                        tag,
                        "p" | "h"
                            | "linebreak"
                            | "line-break"
                            | "table-row"
                            | "div"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "br"
                            | "li"
                            | "pre"
                            | "blockquote"
                            | "hr"
                            | "tr"
                            | "title"
                            | "section"
                            | "img"
                            | "image"
                    )
                {
                    self.flush(p, false)?;
                }
                if !close {
                    if let Some(id) = attr(a, "id").or_else(|| attr(a, "name")) {
                        p.anchor(id)?
                    }
                }
                match tag {
                    "tab" if !close => p.add("\t", self.style)?,
                    "s" if empty => p.add(" ", self.style)?,
                    "h" if !close => {
                        self.kind = Kind::Heading(
                            attr(a, "outline-level").and_then(|s| s.parse::<u8>().ok()).unwrap_or(1).clamp(1, 3),
                        )
                    }
                    "pstyle" if !self.row => {
                        let name = attr(a, "val").unwrap_or("");
                        if name.starts_with("Heading") {
                            self.kind = Kind::Heading(
                                name.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(1).clamp(1, 3) as u8,
                            )
                        }
                    }
                    "r" if close => self.style = Style::Plain,
                    "ilvl" if !close && !self.row => {
                        self.kind = Kind::List(attr(a, "val").and_then(|v| v.parse().ok()).unwrap_or(0))
                    }
                    "bookmarkstart" if !close => p.anchor(attr(a, "name").unwrap_or(""))?,
                    "hyperlink" => {
                        if close {
                            p.link(self.link, &self.href)?;
                            self.href.clear()
                        } else if let Some(id) = attr(a, "anchor") {
                            self.link = p.text.len();
                            self.href = alloc::format!("#{}", short(id, 255))
                        }
                    }
                    "ph" if !close => self.title = matches!(attr(a, "type"), Some("title" | "ctrTitle")),
                    "sp" if close => self.title = false,
                    "ppr" if !close && !self.row && attr(a, "lvl").is_some() => {
                        self.kind = Kind::List(attr(a, "lvl").and_then(|v| v.parse().ok()).unwrap_or(0))
                    }
                    "title" => self.title = !close,
                    "p" if self.title => self.kind = Kind::Heading(1),
                    "h1" | "h2" | "h3" | "h4" if !close => self.kind = Kind::Heading((tag.as_bytes()[1] - b'0').min(3)),
                    "blockquote" if !close => self.kind = Kind::Quote,
                    "pre" if !close => self.kind = Kind::Code,
                    "ul" | "ol" => {
                        self.depth = if close { self.depth.saturating_sub(1) } else { self.depth.saturating_add(1) };
                        self.item = None;
                        if let (false, Some(o)) = (close, self.order.get_mut(self.depth as usize)) {
                            *o = (tag == "ol") as u16
                        }
                    }
                    "li" => {
                        self.item = None;
                        if !close {
                            let n = self.order.get_mut(self.depth as usize).filter(|n| **n > 0).map_or(0, |n| {
                                *n = n.saturating_add(1);
                                *n - 1
                            });
                            self.item = Some((self.depth.saturating_sub(1), n));
                        }
                    }
                    "hr" if !close => {
                        self.kind = Kind::Rule;
                        self.flush(p, false)?
                    }
                    "tr" | "table-row" => {
                        self.row = !close;
                        self.cells = 0;
                        if close {
                            self.flush(p, false)?
                        } else {
                            self.kind = Kind::Row
                        }
                    }
                    "th" | "td" | "tc" | "table-cell" if !close => {
                        if self.cells > 0 {
                            p.add("\t", Style::Plain)?
                        }
                        self.cells = self.cells.saturating_add(1)
                    }
                    "b" | "strong" | "emphasis" | "i" | "em" | "rt" => {
                        self.style = if close {
                            Style::Plain
                        } else {
                            match tag {
                                "b" | "strong" => Style::Strong,
                                "rt" => Style::Ruby,
                                _ => Style::Emphasis,
                            }
                        }
                    }
                    "a" => {
                        if close {
                            p.link(self.link, &self.href)?;
                            self.href.clear()
                        } else {
                            self.link = p.text.len();
                            self.href = string(short(attr(a, "href").unwrap_or(""), 256))?
                        }
                    }
                    "img" | "image" if !close => {
                        self.kind = Kind::Picture(u32::MAX);
                        p.add(attr(a, "alt").unwrap_or(""), Style::Plain)?;
                        p.link(self.start, attr(a, "src").or_else(|| attr(a, "href")).unwrap_or(""))?;
                        self.flush(p, false)?
                    }
                    _ => (),
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markup() {
        let mut data="<html><head>hidden</head><h1>가</h1><p id='n'><a href='#n'>本<rt>ほん</rt></a> &amp; <b>book</b></p></html>".as_bytes();
        let b = open(&mut data, "wrong.txt").unwrap();
        assert_eq!(b.toc[0].title, "가");
        finish(b.chapter(&mut data, 0, |p| {
            assert_eq!(p.text, "가\n本ほん & book\n");
            assert_eq!(p.links[0].1, "#n");
            assert!(p.runs.iter().any(|r| r.style == Style::Ruby));
            Ok(())
        }))
        .unwrap()
    }
    #[test]
    fn pieces() {
        let s = String::from("# 첫 장\n제1장\nCHAPTER 2\n- **하나**\n") + &"한글".repeat(90000);
        let mut data = s.as_bytes();
        let b = open(&mut data, "x.md").unwrap();
        assert_eq!(b.toc.len(), 3);
        let mut t = String::new();
        finish(b.chapter(&mut data, 0, |p| {
            assert_eq!(p.start.offset as usize, t.len());
            t.push_str(&p.text);
            Ok(())
        }))
        .unwrap();
        assert!(t.ends_with(&("한글".repeat(90000) + "\n")))
    }
}
