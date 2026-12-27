// SPDX-License-Identifier: MIT
use super::*;
use core::fmt::Write;
use ft_text::{charset::decode as letters, Charset};
struct Bits<'a> {
    b: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn read(&mut self, n: usize) -> Res<usize> {
        let mut value = 0;
        for _ in 0..n {
            let i = self.at;
            self.at += 1;
            value = (value << 1) | usize::from(self.b.get(i / 8).ok_or(BAD)? >> (7 - i % 8) & 1)
        }
        Ok(value)
    }
}
pub(super) fn payload(version: usize, data: &[u8]) -> Res<String> {
    const ALPHA: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    let mut r = Bits { b: data, at: 0 };
    let mut out = String::new();
    let mut charset = None;
    let large = usize::from(version >= 10);
    while r.at + 4 <= data.len() * 8 {
        let mode = r.read(4)?;
        match mode {
            0 => break,
            1 => {
                let mut n = r.read(10 + 2 * large)?;
                while n > 0 {
                    let k = n.min(3);
                    let v = r.read([0, 4, 7, 10][k])?;
                    if v >= [0, 10, 100, 1000][k] {
                        return Err(BAD);
                    }
                    let _ = write!(out, "{v:0k$}");
                    n -= k
                }
            }
            2 => {
                let mut n = r.read(9 + 2 * large)?;
                while n >= 2 {
                    let v = r.read(11)?;
                    out.push(*ALPHA.get(v / 45).ok_or(BAD)? as char);
                    out.push(ALPHA[v % 45] as char);
                    n -= 2;
                }
                if n == 1 {
                    out.push(*ALPHA.get(r.read(6)?).ok_or(BAD)? as char)
                }
            }
            3 => {
                r.read(16)?;
            }
            4 => {
                let n = r.read(8 + 8 * large)?;
                if n > data.len() {
                    return Err(BAD);
                }
                let mut bytes = array(n, 0)?;
                for c in &mut bytes {
                    *c = r.read(8)? as u8
                }
                if let Some(c) = charset {
                    out.push_str(&letters(&bytes, c))
                } else if let Ok(s) = core::str::from_utf8(&bytes) {
                    out.push_str(s)
                } else {
                    out.push_str(&letters(&bytes, ft_text::charset::guess(&bytes)))
                }
            }
            5 => {}
            7 => {
                let first = r.read(8)?;
                let id = match first {
                    0..=127 => first,
                    128..=191 => (first & 63) * 256 + r.read(8)?,
                    192..=223 => (first & 31) * 65536 + r.read(16)?,
                    _ => return Err(BAD),
                };
                charset = Some(match id {
                    3 | 23 => Charset::Cp1252,
                    20 => Charset::Cp932,
                    25 => Charset::Utf16Be,
                    26 => Charset::Utf8,
                    29 => Charset::Gbk,
                    30 => Charset::Cp949,
                    _ => return Err(Error::Unsupported("QR ECI")),
                })
            }
            8 => {
                let n = r.read(8 + 2 * large)?;
                for _ in 0..n {
                    let x = r.read(13)?;
                    let value = x / 192 * 256 + x % 192;
                    let code = value + if value < 0x1f00 { 0x8140 } else { 0xc140 };
                    out.push_str(&letters(&(code as u16).to_be_bytes(), Charset::Cp932));
                }
            }
            _ => return Err(Error::Unsupported("QR mode")),
        }
    }
    if out.is_empty() {
        return Err(BAD);
    }
    Ok(out)
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Form {
    Note,
    Song,
    Link,
    Wifi,
    Contact,
    Phone,
    Mail,
    Message,
    Place,
    Event,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Message {
    pub form: Form,
    pub text: String,
    pub host: String,
    /// Display-only name/value pairs, including unescaped contact fields.
    pub fields: Vec<(String, String)>,
}
fn unescape(s: &str) -> String {
    let mut b = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let (b'%', Some(v)) = (bytes[i], s.get(i + 1..i + 3).and_then(|s| u8::from_str_radix(s, 16).ok())) {
            b.push(v);
            i += 3;
            continue;
        }
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 1
        }
        b.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&b).into_owned()
}
pub fn classify(s: &str) -> Res<Message> {
    if s.len() > 9216 {
        return Err(Error::TooBig);
    }
    let mut m = Message { form: Form::Note, text: s.into(), host: String::new(), fields: Vec::new() };
    let s = s.trim();
    let Some((prefix, value)) = s.split_once(':') else { return Ok(m) };
    let prefix = prefix.to_ascii_lowercase();
    m.form = match prefix.as_str() {
        "http" | "https" if value.starts_with("//") && !s.contains(['\r', '\n']) => {
            let host = value[2..]
                .split(['/', '?', '#', '\\'])
                .next()
                .unwrap_or_default()
                .rsplit('@')
                .next()
                .unwrap_or_default();
            if host.is_empty() || host.len() > 99 {
                return Ok(m);
            }
            m.host = host.into();
            Form::Link
        }
        "song" | "fliptune-song" => Form::Song,
        "wifi" | "mecard" | "matmsg" => {
            let mut start = 0;
            let mut escape = false;
            for (i, c) in value.char_indices().chain(core::iter::once((value.len(), ';'))) {
                if escape {
                    escape = false;
                    continue;
                }
                if c == '\\' {
                    escape = true;
                    continue;
                }
                if c == ';' {
                    if let Some((key, v)) = value[start..i].split_once(':') {
                        m.fields.push((key.into(), unescape(v)))
                    }
                    start = i + 1
                }
            }
            match prefix.as_str() {
                "wifi" => Form::Wifi,
                "mecard" => Form::Contact,
                _ => Form::Mail,
            }
        }
        "begin" => {
            let mut lines = value.lines();
            let form = match lines.next().unwrap_or_default().trim().to_ascii_lowercase().as_str() {
                "vcard" => Form::Contact,
                "vevent" | "vcalendar" => Form::Event,
                _ => return Ok(m),
            };
            for line in lines {
                if let Some((k, v)) = line.split_once(':') {
                    let key = k.split(';').next().unwrap_or_default().to_ascii_uppercase();
                    if !matches!(key.as_str(), "BEGIN" | "END" | "VERSION") {
                        m.fields.push((key, unescape(v)))
                    }
                }
            }
            if m.fields.is_empty() {
                Form::Note
            } else {
                form
            }
        }
        "tel" | "mailto" | "sms" | "smsto" | "geo" => {
            let (to, query) = value.split_once('?').unwrap_or((value, ""));
            let (to, body) = if prefix.starts_with("sm") { to.split_once(':').unwrap_or((to, "")) } else { (to, "") };
            if !to.is_empty() {
                m.fields.push(("to".into(), unescape(to)))
            }
            if !body.is_empty() {
                m.fields.push(("body".into(), body.into()))
            }
            for arg in query.split('&') {
                if let Some((k, v)) = arg.split_once('=') {
                    m.fields.push((k.into(), unescape(v)))
                }
            }
            if m.fields.is_empty() {
                Form::Note
            } else {
                match prefix.as_str() {
                    "tel" => Form::Phone,
                    "mailto" => Form::Mail,
                    "geo" => Form::Place,
                    _ => Form::Message,
                }
            }
        }
        _ => Form::Note,
    };
    Ok(m)
}
