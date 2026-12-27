// SPDX-License-Identifier: MIT
use super::*;
use alloc::format;
impl Archive {
    pub(super) async fn office(&mut self, input: &mut Input<'_>, slides: bool, toc: &mut Vec<Target>) -> Res<()> {
        let (part, rels, prefix) = if slides {
            ("ppt/presentation.xml", "ppt/_rels/presentation.xml.rels", "ppt/slides/slide")
        } else {
            ("xl/workbook.xml", "xl/_rels/workbook.xml.rels", "xl/worksheets/sheet")
        };
        if let (Some(p), Some(r)) = (self.find(part), self.find(rels)) {
            let rel = self.xml(input, r).await?;
            let mut map = Vec::new();
            for (name, a) in tags(&rel) {
                if name != "Relationship" {
                    continue;
                }
                if let (Some(id), Some(url)) = (attr(a, "Id"), attr(a, "Target")) {
                    if let Ok(i) = self.resolve(part, url) {
                        push(&mut map, (id, i), 4096)?
                    }
                }
            }
            let doc = self.xml(input, p).await?;
            for (name, a) in tags(&doc) {
                if name == "workbookPr" {
                    self.from1904 = matches!(attr(a, "date1904"), Some("1" | "true"))
                }
                if name != if slides { "sldId" } else { "sheet" }
                    || matches!(attr(a, "state"), Some("hidden" | "veryHidden"))
                {
                    continue;
                }
                if let Some((_, i)) = map.iter().find(|(k, _)| Some(*k) == attr(a, "r:id")) {
                    if let Some(v) = attr(a, "name").filter(|_| toc.len() < 512) {
                        push(
                            toc,
                            Target {
                                title: entities(short(v, 160))?,
                                place: Place { chapter: self.order.len() as u32, offset: 0 },
                            },
                            512,
                        )?
                    }
                    push(&mut self.order, *i, 4096)?
                }
            }
        }
        if self.order.is_empty() {
            self.numbered(|s| s.starts_with(prefix) && ext(s, "xml"))?
        }
        Ok(())
    }
    pub(super) async fn sheet(
        &self,
        input: &mut Input<'_>,
        index: usize,
        emit: &mut impl FnMut(Piece) -> Res<()>,
    ) -> Res<()> {
        let mut strings = Vec::new();
        let mut styles = Vec::new();
        if let Some(i) = self.find("xl/styles.xml") {
            let doc = self.xml(input, i).await?;
            let mut active = false;
            let mut custom = Vec::new();
            for (name, a) in tags(&doc) {
                if name == "cellXfs" {
                    active = true
                }
                let id = attr(a, "numFmtId").and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
                if name == "numFmt" && attr(a, "formatCode").is_some_and(|s| s.contains(['y', 'd'])) {
                    push(&mut custom, id, 4096)?
                }
                if name == "xf" && active {
                    push(&mut styles, if custom.contains(&id) { 14 } else { id }, 4096)?
                }
            }
        }
        if let Some(i) = self.find("xl/sharedStrings.xml") {
            let mut m = self.member(&mut *input.src, i)?;
            let mut buf = Vec::new();
            let mut total = 0;
            let mut word = String::new();
            let mut text = false;
            let mut ignore = false;
            while !m.state.done {
                let chunk = m.chunk().await?;
                reserve(&mut buf, chunk.len())?;
                buf.extend_from_slice(&chunk);
                let n = boundary(&buf, Charset::Utf8, m.state.done);
                let mut s = core::str::from_utf8(&buf[..n]).map_err(|_| BAD)?;
                while let Some((t, next)) = token(s, m.state.done)? {
                    s = next;
                    match t {
                        Token::Tag("rPh", close, _, _) => ignore = !close,
                        Token::Tag("t", close, _, _) => text = !close,
                        Token::Text(v) if text && !ignore => {
                            if word.len() + v.len() <= 4096 {
                                let t = entities(v)?;
                                word.try_reserve_exact(t.len()).map_err(|_| Error::NoMemory)?;
                                word.push_str(&t)
                            }
                        }
                        Token::Tag("si", true, _, _) => {
                            total += word.len();
                            if total > 512 * 1024 {
                                return Err(Error::TooBig);
                            }
                            push(&mut strings, core::mem::take(&mut word), 16384)?
                        }
                        _ => (),
                    }
                }
                let used = n - s.len();
                buf.drain(..used);
                if buf.len() > 32768 {
                    return Err(BAD);
                }
            }
        }
        let mut m = self.member(&mut *input.src, self.order[index])?;
        let mut p = Piece { start: Place { chapter: index as u32, offset: 0 }, ..Piece::default() };
        let mut buf = Vec::new();
        let mut capture = false;
        let mut kind = String::new();
        let mut style = 0;
        let mut start = 0;
        let mut col = 0;
        let mut raw = String::new();
        while !m.state.done {
            let chunk = m.chunk().await?;
            reserve(&mut buf, chunk.len())?;
            buf.extend_from_slice(&chunk);
            let n = boundary(&buf, Charset::Utf8, m.state.done);
            let mut s = core::str::from_utf8(&buf[..n]).map_err(|_| BAD)?;
            while let Some((t, next)) = token(s, m.state.done)? {
                s = next;
                match t {
                    Token::Tag("row", false, _, _) => {
                        col = 0;
                        start = p.text.len()
                    }
                    Token::Tag("row", true, _, _) => {
                        p.line(start, Kind::Row, false)?;
                        if p.text.len() >= 16384 || p.paragraphs.len() >= 1024 {
                            let offset = p.start.offset + p.text.len() as u32;
                            emit(core::mem::take(&mut p))?;
                            p.start = Place { chapter: index as u32, offset };
                            pause().await;
                        }
                        start = p.text.len();
                    }
                    Token::Tag("c", false, a, _) => {
                        let dest = attr(a, "r")
                            .unwrap_or("")
                            .bytes()
                            .take_while(u8::is_ascii_uppercase)
                            .take(3)
                            .fold(0usize, |n, c| n * 26 + (c - 64) as usize);
                        let dest = dest.max(col + 1);
                        if dest > 4096 {
                            return Err(Error::TooBig);
                        }
                        for _ in col.max(1)..dest {
                            p.add("\t", Style::Plain)?
                        }
                        col = dest;
                        kind = string(short(attr(a, "t").unwrap_or(""), 16))?;
                        style = attr(a, "s")
                            .and_then(|s| s.parse::<usize>().ok())
                            .and_then(|k| styles.get(k))
                            .copied()
                            .unwrap_or(0);
                        raw.clear()
                    }
                    Token::Tag("c", true, _, _) => match kind.as_str() {
                        "s" => p.add(
                            raw.parse::<usize>().ok().and_then(|k| strings.get(k)).map_or("…", String::as_str),
                            Style::Plain,
                        )?,
                        "b" => p.add(if raw == "1" { "TRUE" } else { "FALSE" }, Style::Plain)?,
                        "" | "n" => p.add(&number(&raw, style, self.from1904)?, Style::Plain)?,
                        _ => p.add(&raw, Style::Plain)?,
                    },
                    Token::Tag("t" | "v", close, _, empty) => capture = !close && !empty,
                    Token::Text(v) if capture => {
                        if raw.len() + v.len() > 32768 {
                            return Err(Error::TooBig);
                        }
                        raw.try_reserve(v.len()).map_err(|_| Error::NoMemory)?;
                        raw.push_str(&entities(v)?)
                    }
                    _ => (),
                }
            }
            let used = n - s.len();
            buf.drain(..used);
            if buf.len() > 32768 {
                return Err(BAD);
            }
        }
        if !p.text.is_empty() {
            emit(p)?
        }
        Ok(())
    }
}
fn number(s: &str, fmt: u16, from1904: bool) -> Res<String> {
    if s.len() > 64 {
        return string(s);
    }
    let Ok(v) = s.parse::<f64>() else { return string(s) };
    if !v.is_finite() || v.abs() > 1e15 {
        return string(s);
    }
    Ok(match fmt {
        14..=22 if (0.0..2958466.0).contains(&v) => {
            let d = ft_base::Date::from_seconds(
                (v * 86400.0 + 0.5) as i64
                    - 86400
                        * if from1904 {
                            24107
                        } else if v < 60.0 {
                            25568
                        } else {
                            25569
                        },
            );
            let date = format!("{}-{:02}-{:02}", d.year, d.month, d.day);
            let time = format!("{:02}:{:02}", d.hour, d.min);
            match fmt {
                22 => format!("{date} {time}"),
                18..=21 => time,
                _ => date,
            }
        }
        9 => format!("{:.0}%", v * 100.0),
        10 => format!("{:.2}%", v * 100.0),
        3 | 4 => {
            let mut s =
                if fmt == 3 { format!("{}", (v + if v < 0.0 { -0.5 } else { 0.5 }) as i64) } else { format!("{v:.2}") };
            let mut n = s.find('.').unwrap_or(s.len());
            while n > 3 + usize::from(v < 0.0) {
                n -= 3;
                s.insert(n, ',')
            }
            s
        }
        _ if s.len() > 15 && s.contains('.') => format!("{v:.12}").trim_end_matches('0').trim_end_matches('.').into(),
        _ => string(s)?,
    })
}
