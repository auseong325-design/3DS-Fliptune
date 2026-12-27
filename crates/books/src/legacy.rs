// SPDX-License-Identifier: MIT
use super::*;
pub async fn tcr(input: &mut Input<'_>, emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
    let mut dict = Vec::new();
    reserve(&mut dict, 256)?;
    let mut at = 9;
    for _ in 0..256 {
        let n = input.get(at, 1).await?[0] as usize;
        at += 1;
        dict.push(input.get(at, n).await?);
        at += n as u64;
    }
    let mut parser = Parser::new(Format::Text, 0);
    let mut buf = Vec::new();
    reserve(&mut buf, CHUNK + 256)?;
    let mut enc = None;
    let mut total = 0;
    while at < input.src.len() {
        let b = input.get(at, CHUNK.min((input.src.len() - at) as usize)).await?;
        for &c in &b {
            at += 1;
            let part = &dict[c as usize];
            buf.extend_from_slice(part);
            total += part.len();
            if total > MAX {
                return Err(Error::TooBig);
            }
            let end = at == input.src.len();
            if buf.len() >= CHUNK || end {
                let encoding = *enc.get_or_insert_with(|| guess(&buf));
                let n = boundary(&buf, encoding, end);
                parser.feed(&decode(&buf[..n], encoding), end, emit).await?;
                buf.drain(..n);
                pause().await;
            }
        }
    }
    Ok(())
}
#[derive(Clone, Copy)]
struct Group {
    hidden: bool,
    uc: u8,
    style: Style,
    enc: Charset,
}
struct Rtf {
    group: Group,
    stack: Vec<Group>,
    p: Piece,
    start: usize,
    bytes: Vec<u8>,
    fallback: u8,
    skip: usize,
    kind: Kind,
    high: Option<u16>,
}
impl Rtf {
    fn flush(&mut self) -> Res<()> {
        if !self.bytes.is_empty() {
            self.p.add(&decode(&self.bytes, self.group.enc), self.group.style)?;
            self.bytes.clear()
        }
        Ok(())
    }
    fn add(&mut self, c: u8) -> Res<()> {
        if self.fallback > 0 {
            self.fallback -= 1
        } else if !self.group.hidden {
            push(&mut self.bytes, c, 65536)?
        }
        Ok(())
    }
    fn consume(&mut self, s: &[u8], last: bool) -> Res<usize> {
        if self.skip > 0 {
            let n = s.len().min(self.skip);
            self.skip -= n;
            return Ok(n);
        }
        match s[0] {
            b'{' => {
                self.flush()?;
                push(&mut self.stack, self.group, 128)?
            }
            b'}' => {
                self.flush()?;
                self.group = self.stack.pop().ok_or(BAD)?;
            }
            b'\r' | b'\n' => (),
            b'\\' => {
                if s.len() < 2 {
                    return if last { Err(BAD) } else { Ok(0) };
                }
                if s[1] == b'\'' {
                    if s.len() < 4 {
                        return if last { Err(BAD) } else { Ok(0) };
                    }
                    let byte =
                        u8::from_str_radix(core::str::from_utf8(&s[2..4]).map_err(|_| BAD)?, 16).map_err(|_| BAD)?;
                    self.add(byte)?;
                    return Ok(4);
                }
                if !s[1].is_ascii_alphabetic() {
                    match s[1] {
                        b'*' => self.group.hidden = true,
                        b'\\' | b'{' | b'}' => self.add(s[1])?,
                        b'~' => self.add(32)?,
                        _ => (),
                    }
                    return Ok(2);
                }
                let n = 1 + s[1..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
                let start = n + usize::from(s.get(n) == Some(&b'-'));
                let end = start + s[start..].iter().take_while(|c| c.is_ascii_digit()).count();
                if end > 64 {
                    return Err(BAD);
                }
                if end == s.len() && !last {
                    return Ok(0);
                }
                let arg = core::str::from_utf8(&s[n..end]).ok().and_then(|s| s.parse::<i32>().ok()).unwrap_or(1);
                self.flush()?;
                match &s[1..n] {
                    b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict" | b"object" | b"header"
                    | b"footer" | b"fldinst" => self.group.hidden = true,
                    b"bin" => self.skip = arg.max(0) as usize,
                    _ if self.group.hidden => (),
                    b"uc" => self.group.uc = arg.clamp(0, 32) as u8,
                    b"u" => {
                        let u = arg as u16;
                        self.fallback = self.group.uc;
                        if (0xd800..=0xdbff).contains(&u) {
                            self.high = Some(u)
                        } else {
                            let decoded: String = char::decode_utf16(self.high.take().into_iter().chain([u]))
                                .map(|v| v.unwrap_or(char::REPLACEMENT_CHARACTER))
                                .collect();
                            self.p.add(&decoded, self.group.style)?
                        }
                    }
                    b"ansicpg" => {
                        self.group.enc = match arg {
                            949 => Charset::Cp949,
                            932 => Charset::Cp932,
                            936 => Charset::Gbk,
                            65001 => Charset::Utf8,
                            _ => Charset::Cp1252,
                        }
                    }
                    b"b" | b"i" | b"plain" => {
                        self.group.style = if arg == 0 || &s[1..n] == b"plain" {
                            Style::Plain
                        } else if s[1] == b'b' {
                            Style::Strong
                        } else {
                            Style::Emphasis
                        }
                    }
                    b"fs" if arg >= 32 => self.kind = Kind::Heading(1),
                    b"tab" | b"cell" => self.p.add("\t", Style::Plain)?,
                    b"par" | b"line" | b"page" | b"row" => {
                        self.p.line(self.start, if &s[1..n] == b"row" { Kind::Row } else { self.kind }, false)?;
                        self.kind = Kind::Body;
                        self.start = self.p.text.len()
                    }
                    _ => (),
                }
                return Ok(end + usize::from(s.get(end) == Some(&32)));
            }
            c => self.add(c)?,
        }
        Ok(1)
    }
}
pub async fn rtf(input: &mut Input<'_>, emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
    let mut r = Rtf {
        group: Group { hidden: false, style: Style::Plain, enc: Charset::Cp1252, uc: 1 },
        stack: Vec::new(),
        p: Piece::default(),
        start: 0,
        bytes: Vec::new(),
        fallback: 0,
        skip: 0,
        high: None,
        kind: Kind::Body,
    };
    let mut at = 0;
    while at < input.src.len() {
        let b = input.get(at, CHUNK.min((input.src.len() - at) as usize)).await?;
        let last = at + b.len() as u64 == input.src.len();
        let mut s = b.as_slice();
        while !s.is_empty() {
            let n = r.consume(s, last)?;
            if n == 0 {
                break;
            }
            s = &s[n..];
            at += n as u64;
            if r.p.text.len() + r.bytes.len() >= 16384 || r.p.paragraphs.len() >= 1024 || r.p.runs.len() >= 4096 {
                r.flush()?;
                let more = r.start < r.p.text.len();
                r.p.line(r.start, r.kind, true)?;
                let off = r.p.start.offset + r.p.text.len() as u32;
                emit(core::mem::take(&mut r.p))?;
                r.p.start.offset = off;
                r.p.continued = more;
                r.start = 0;
                pause().await
            }
        }
    }
    if !r.stack.is_empty() || r.skip != 0 {
        return Err(Error::Short);
    }
    r.flush()?;
    r.p.line(r.start, r.kind, false)?;
    if !r.p.text.is_empty() {
        emit(r.p)?
    }
    Ok(())
}
