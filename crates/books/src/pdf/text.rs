// SPDX-License-Identifier: MIT
use super::*;
#[derive(Default)]
struct Font {
    euc: bool,
    wide: bool,
    enc: Option<Charset>,
    map: Vec<(u32, u32, u32)>,
}
fn code(s: &[u8]) -> Option<u32> {
    core::str::from_utf8(s).ok().and_then(|s| u32::from_str_radix(s, 16).ok())
}
fn point(v: u32) -> char {
    if v > 0xffff {
        let hi = v >> 16;
        let lo = v & 65535;
        if (0xd800..0xdc00).contains(&hi) && (0xdc00..0xe000).contains(&lo) {
            return char::from_u32(0x10000 + ((hi - 0xd800) << 10) + lo - 0xdc00).unwrap_or('\u{fffd}');
        }
    }
    char::from_u32(v).unwrap_or('\u{fffd}')
}
impl Font {
    fn cmap(&mut self, mut s: &[u8]) -> Res<()> {
        let mut mode = 0;
        let mut nums = [0; 3];
        let mut n = 0;
        let mut array = false;
        while !s.is_empty() {
            s = skip(s);
            if s.is_empty() {
                break;
            }
            match s[0] {
                b'<' if mode != 0 => {
                    let end = s.iter().position(|c| *c == b'>').ok_or(BAD)?;
                    let data = &s[1..end];
                    let v = code(data).ok_or(BAD)?;
                    s = &s[end + 1..];
                    if n == 0 {
                        self.wide = data.len() > 2
                    }
                    *nums.get_mut(n).ok_or(BAD)? = v;
                    n += 1;
                    if n == mode {
                        let [a, b, c] = nums;
                        let item = if mode == 2 || array { (a, a, v) } else { (a, b, c) };
                        push(&mut self.map, item, 16384)?;
                        if array && mode == 3 {
                            nums[0] = a.saturating_add(1);
                            n = 2
                        } else {
                            n = 0
                        }
                    }
                }
                b'[' => {
                    array = true;
                    s = &s[1..]
                }
                b']' => {
                    array = false;
                    n = 0;
                    s = &s[1..]
                }
                _ => match next(&mut s).ok_or(BAD)? {
                    b"beginbfchar" => {
                        mode = 2;
                        n = 0
                    }
                    b"beginbfrange" => {
                        mode = 3;
                        n = 0
                    }
                    b"endbfchar" | b"endbfrange" => {
                        mode = 0;
                        n = 0
                    }
                    _ => (),
                },
            }
        }
        self.map.sort_unstable_by_key(|r| r.0);
        Ok(())
    }
    fn decode(&self, b: &[u8]) -> Res<String> {
        if b.starts_with(&[254, 255]) {
            return Ok(decode(&b[2..], Charset::Utf16Be));
        }
        if self.map.is_empty() && self.euc {
            return japanese::decode_euc(b);
        }
        if self.map.is_empty() && !self.wide {
            return Ok(decode(b, self.enc.unwrap_or(Charset::Cp1252)));
        }
        let mut v = String::new();
        v.try_reserve(b.len() * 4).map_err(|_| Error::NoMemory)?;
        for bytes in b.chunks(if self.wide { 2 } else { 1 }) {
            let k = bytes.iter().fold(0u32, |n, c| (n << 8) | *c as u32);
            let j = self.map.partition_point(|r| r.0 <= k);
            let mapped = self.map.get(j.wrapping_sub(1)).filter(|r| r.1 >= k);
            v.push(if let Some(&(start, _, base)) = mapped { point(base.saturating_add(k - start)) } else { point(k) })
        }
        Ok(v)
    }
}
impl Pdf {
    async fn fonts(&self, input: &mut Input<'_>, page: &Obj) -> Res<Vec<u8>> {
        let mut dict = page.d.as_slice();
        let mut obj;
        for _ in 0..32 {
            if let Some(res) = key(dict, b"Resources") {
                if let Some(id) = int(res) {
                    obj = self.get(input, id).await?;
                    dict = &obj.d
                } else {
                    dict = res
                }
                break;
            }
            let Some(id) = num(dict, b"Parent") else { break };
            obj = self.get(input, id).await?;
            dict = &obj.d;
        }
        if let Some(id) = num(dict, b"Font") {
            return Ok(self.get(input, id).await?.d);
        }
        let d = key(dict, b"Font").unwrap_or(dict);
        let mut v = Vec::new();
        reserve(&mut v, d.len())?;
        v.extend_from_slice(d);
        Ok(v)
    }
    async fn font(&self, input: &mut Input<'_>, dict: &[u8], name: &[u8]) -> Res<Font> {
        let mut font = Font::default();
        let Some(id) = num(dict, name) else { return Ok(font) };
        let o = self.get(input, id).await?;
        let enc = val(&o.d, b"Encoding");
        if enc.starts_with(b"/EUC-") || enc.starts_with(b"/Ext-EUC-") {
            font.euc = true
        } else if enc.starts_with(b"/KSC") && !enc.windows(3).any(|w| w == b"UCS") {
            font.enc = Some(Charset::Cp949)
        } else if enc.starts_with(b"/90ms") || enc.starts_with(b"/90pv") || enc.starts_with(b"/RKSJ") {
            font.enc = Some(Charset::Cp932)
        } else {
            font.wide = val(&o.d, b"Subtype") == b"/Type0" || enc.starts_with(b"/Identity")
        }
        if let Some(id) = num(&o.d, b"ToUnicode") {
            let map = self.get(input, id).await?;
            font.cmap(&stream(input, &map).await?)?
        }
        Ok(font)
    }
    /// The largest JPEG picture of a page: where its bytes begin in the file
    async fn scan_of(&self, input: &mut Input<'_>, page: &Obj) -> Res<Option<u32>> {
        let resources = match key(&page.d, b"Resources") {
            Some(r) if !r.starts_with(b"<<") => match refs(r).next() {
                Some(id) => Some(self.get(input, id).await?),
                None => None,
            },
            _ => None,
        };
        let all = resources.as_ref().map_or(&page.d, |r| &r.d);
        let mut objects = key(all, b"XObject").unwrap_or_default();
        let apart;
        if !objects.starts_with(b"<<") {
            let Some(id) = refs(objects).next() else { return Ok(None) };
            apart = self.get(input, id).await?;
            objects = &apart.d;
        }
        let end = objects.windows(2).position(|w| w == b">>").unwrap_or(objects.len());
        // names and numbers in turn: /Im0 12 0 R
        let mut ids = Vec::new();
        for part in objects[..end].split(|&b| b == b'/').skip(1) {
            let n = part.iter().position(u8::is_ascii_whitespace).unwrap_or(part.len());
            if let Some(id) = refs(&part[n..]).next().filter(|_| ids.len() < 16) {
                push(&mut ids, id, 16)?
            }
        }
        let mut best = None;
        for id in ids {
            let o = self.get(input, id).await?;
            let filter = key(&o.d, b"Filter").unwrap_or_default();
            let filter = filter.strip_prefix(b"[").map_or(filter, skip);
            let points = num(&o.d, b"Width").unwrap_or(0).saturating_mul(num(&o.d, b"Height").unwrap_or(0));
            if o.at > 0 && filter.starts_with(b"/DCTDecode") && best.is_none_or(|(most, _)| points > most) {
                best = Some((points, o.at as u32))
            }
        }
        Ok(best.map(|b| b.1))
    }
    pub async fn read(&self, input: &mut Input<'_>, index: usize, emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
        let page = self.get(input, self.pages[index]).await?;
        let layout = self.plan(input, &page, true).await?;
        if !layout.visible && !layout.draws.is_empty() {
            let mut picture = Piece { start: Place { chapter: index as u32, offset: 0 }, ..Piece::default() };
            picture.line(0, Kind::Picture(PACKED | index as u32), false)?;
            return emit(picture);
        }
        let mut p = Piece { start: Place { chapter: index as u32, offset: 0 }, ..Piece::default() };
        let mut font = Font::default();
        let mut current = Vec::new();
        let mut changes = 0;
        let mut any = false;
        let mut owner = usize::MAX;
        let mut fonts = Vec::new();
        drop(layout.draws);
        for block in layout.blocks {
            let mut hidden = block.hidden;
            let mut modes = block.modes;
            let mut s = block.bytes.as_slice();
            let mut active = false;
            let mut name = &[][..];
            let mut size = 12;
            let mut number = 0;
            let mut start = p.text.len();
            let mut pending = String::new();
            let mut array = false;
            let mut budget = s.len();
            while !s.is_empty() {
                if budget - s.len() > 65536 {
                    pause().await;
                    budget = s.len()
                }
                s = skip(s);
                if s.is_empty() {
                    break;
                }
                if s[0] == b'%' {
                    s = &s[s.iter().position(|c| *c == 10 || *c == 13).unwrap_or(s.len())..];
                    continue;
                }
                if s[0] == b'(' || s[0] == b'<' && s.get(1) != Some(&b'<') {
                    let bytes = literal(&mut s)?;
                    if active {
                        let text = font.decode(&bytes)?;
                        if pending.len() + text.len() > 65536 {
                            return Err(Error::TooBig);
                        }
                        pending.try_reserve(text.len()).map_err(|_| Error::NoMemory)?;
                        pending.push_str(&text)
                    }
                    continue;
                }
                if s.starts_with(b"<<") {
                    s = &s[2..];
                    continue;
                }
                if s[0] == b'[' || s[0] == b']' {
                    array = s[0] == b'[';
                    s = &s[1..];
                    continue;
                }
                let t = next(&mut s).ok_or(BAD)?;
                match t {
                    b"q" => push(&mut modes, hidden, 64)?,
                    b"Q" => hidden = modes.pop().unwrap_or(block.hidden),
                    b"BT" => active = true,
                    b"Tr" => hidden = number == 3,
                    _ if !active => (),
                    b"Tf" => {
                        size = number;
                        if owner != block.owner {
                            owner = block.owner;
                            fonts = if owner == 0 {
                                self.fonts(input, &page).await?
                            } else {
                                let form = self.get(input, owner).await?;
                                self.fonts(input, &form).await?
                            };
                            current.clear();
                        }
                        if current != name && name.len() < 128 {
                            changes += 1;
                            if changes > 512 {
                                return Err(Error::TooBig);
                            }
                            font = self.font(input, &fonts, name).await?;
                            current.clear();
                            reserve(&mut current, name.len())?;
                            current.extend_from_slice(name)
                        }
                    }
                    b"Tj" | b"TJ" | b"'" | b"\"" => {
                        if matches!(t, b"'" | b"\"") {
                            line(&mut p, &mut start, size)?
                        }
                        if !hidden {
                            p.add(&pending, Style::Plain)?;
                        }
                        pending.clear();
                    }
                    b"Td" | b"TD" | b"Tm" | b"T*" | b"ET" => {
                        if t == b"ET" {
                            active = false
                        }
                        if p.text.ends_with('-') && t == b"T*" && start < p.text.len() {
                            p.text.pop();
                            if let Some(r) = p.runs.last_mut() {
                                r.bytes.end = p.text.len()
                            }
                        } else {
                            line(&mut p, &mut start, size)?
                        }
                        if p.text.len() > 16384 || p.paragraphs.len() >= 1024 {
                            any = true;
                            let next = Place { offset: p.start.offset + p.text.len() as u32, ..p.start };
                            emit(core::mem::take(&mut p))?;
                            p.start = next;
                            start = 0;
                            pause().await;
                        }
                    }
                    _ if t.starts_with(b"/") => name = &t[1..],
                    _ => {
                        if let Some(v) =
                            core::str::from_utf8(t).ok().and_then(|s| s.split('.').next()?.parse::<i32>().ok())
                        {
                            number = v;
                            if array && v <= -200 && pending.len() < 65536 {
                                pending.push(' ')
                            }
                        }
                    }
                }
            }
            line(&mut p, &mut start, size)?;
            if let Some(i) = block.picture {
                p.line(start, Kind::Picture(page::IMAGE | (i as u32) << 16 | index as u32), false)?;
            }
        }
        if !p.text.is_empty() || !p.paragraphs.is_empty() {
            emit(p)?
        } else if !any {
            let Some(at) = self.scan_of(input, &page).await? else {
                return Err(Error::Unsupported("only pictures"));
            };
            p.line(0, Kind::Picture(at), false)?;
            emit(p)?
        }
        Ok(())
    }
}
fn line(p: &mut Piece, start: &mut usize, size: i32) -> Res<()> {
    let kind = if size >= 18 {
        Kind::Heading(1)
    } else if p.text[*start..].starts_with('•') {
        Kind::List(0)
    } else {
        Kind::Body
    };
    p.line(*start, kind, false)?;
    *start = p.text.len();
    Ok(())
}
pub(super) fn literal(s: &mut &[u8]) -> Res<Vec<u8>> {
    if s[0] == b'<' {
        let n = s.iter().position(|x| *x == b'>').ok_or(BAD)?;
        let b = hex(&s[1..n])?;
        *s = &s[n + 1..];
        return Ok(b);
    }
    *s = &s[1..];
    let mut depth = 1;
    let mut v = Vec::new();
    while let Some((&c, rest)) = s.split_first() {
        *s = rest;
        let c = match c {
            b'(' => {
                depth += 1;
                if depth > 64 {
                    return Err(Error::TooBig);
                }
                c
            }
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(v);
                }
                c
            }
            b'\\' => {
                let (&x, t) = s.split_first().ok_or(BAD)?;
                *s = t;
                match x {
                    b'n' => 10,
                    b'r' => 13,
                    b't' => 9,
                    b'b' => 8,
                    b'f' => 12,
                    10 => continue,
                    13 => {
                        if s.first() == Some(&10) {
                            *s = &s[1..]
                        }
                        continue;
                    }
                    b'0'..=b'7' => {
                        let mut n = x - 48;
                        for _ in 0..2 {
                            if let Some(&d @ b'0'..=b'7') = s.first() {
                                n = n.wrapping_mul(8).wrapping_add(d - 48);
                                *s = &s[1..]
                            } else {
                                break;
                            }
                        }
                        n
                    }
                    _ => x,
                }
            }
            _ => c,
        };
        push(&mut v, c, LIMIT)?
    }
    Err(Error::Short)
}
