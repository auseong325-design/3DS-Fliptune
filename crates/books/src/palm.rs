// SPDX-License-Identifier: MIT
use super::*;
fn be(b: &[u8], i: usize) -> Res<usize> {
    Ok(u32::from_be_bytes(b.get(i..i + 4).ok_or(Error::Short)?.try_into().map_err(|_| BAD)?) as usize)
}
fn word(b: &[u8], i: usize) -> Res<usize> {
    Ok(u16::from_be_bytes(b.get(i..i + 2).ok_or(Error::Short)?.try_into().map_err(|_| BAD)?) as usize)
}
pub(super) struct Palm {
    offsets: Vec<usize>,
    count: usize,
    len: usize,
    flags: usize,
    packed: bool,
    html: bool,
    encoding: Option<Charset>,
}
impl Palm {
    pub async fn open(input: &mut Input<'_>, h: &[u8]) -> Res<Self> {
        let n = word(h, 76)?;
        if n < 2 {
            return Err(BAD);
        }
        let dir = input.get(78, n * 8).await?;
        let mut offsets = Vec::new();
        reserve(&mut offsets, n + 1)?;
        for record in dir.as_chunks::<8>().0 {
            offsets.push(be(record, 0)?)
        }
        offsets.push(input.src.len() as usize);
        if offsets.windows(2).any(|w| w[0] > w[1]) || offsets[0] < 78 + n * 8 {
            return Err(BAD);
        }
        let b = input.get(offsets[0] as u64, (offsets[1] - offsets[0]).min(512)).await?;
        if word(&b, 12)? != 0 {
            return Err(Error::Unsupported("password"));
        }
        let packed = match word(&b, 0)? {
            1 => false,
            2 => true,
            17480 => return Err(Error::Unsupported("HUFF/CDIC")),
            _ => return Err(Error::Unsupported("Palm compression")),
        };
        let mut len = be(&b, 4)?;
        let count = word(&b, 8)?;
        if count == 0 || count >= n || len > MAX {
            return Err(BAD);
        }
        let html = b.get(16..20) == Some(b"MOBI");
        let mut encoding = None;
        let mut flags = 0;
        if html {
            encoding = match be(&b, 28)? {
                1252 => Some(Charset::Cp1252),
                65001 => Some(Charset::Utf8),
                _ => None,
            };
            let size = be(&b, 20)?;
            if size >= 228 {
                flags = word(&b, 242)?;
            }
            if be(&b, 36)? >= 8 && size >= 184 && be(&b, 196)? > 1 {
                let flow = be(&b, 192)?;
                if flow >= n || offsets[flow + 1] - offsets[flow] < 20 {
                    return Err(BAD);
                }
                let fdst = input.get(offsets[flow] as u64, 20).await?;
                if !fdst.starts_with(b"FDST") || be(&fdst, 12)? != 0 || be(&fdst, 16)? > len {
                    return Err(BAD);
                }
                len = be(&fdst, 16)?;
            }
        }
        Ok(Self { offsets, count, len, flags, packed, html, encoding })
    }
    pub async fn read(&self, input: &mut Input<'_>, emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
        let mut parser = Parser::new(if self.html { Format::Html } else { Format::Text }, 0);
        let mut enc = self.encoding;
        let mut left = self.len;
        let mut carry = Vec::new();
        for i in 1..=self.count {
            let size = self.offsets[i + 1] - self.offsets[i];
            if size > 65536 {
                return Err(Error::TooBig);
            }
            let b = input.get(self.offsets[i] as u64, size).await?;
            let data = trim(&b, self.flags)?;
            let raw = if self.packed {
                unpack(data)?
            } else {
                let mut v = Vec::new();
                reserve(&mut v, data.len())?;
                v.extend_from_slice(data);
                v
            };
            let n = left.min(raw.len());
            left -= n;
            reserve(&mut carry, n)?;
            carry.extend_from_slice(&raw[..n]);
            let charset = *enc.get_or_insert_with(|| guess(&carry));
            let k = if carry.len() < 4 && left > 0 { 0 } else { boundary(&carry, charset, left == 0) };
            let t = decode(&carry[..k], charset);
            carry.drain(..k);
            parser.feed(&t, left == 0, emit).await?;
            if left == 0 {
                return Ok(());
            }
            pause().await;
        }
        Err(Error::Short)
    }
}
fn trim(mut b: &[u8], flags: usize) -> Res<&[u8]> {
    for _ in 0..(flags >> 1).count_ones() {
        let mut size = 0;
        for &c in &b[b.len().saturating_sub(4)..] {
            if c & 128 != 0 {
                size = 0
            }
            size = (size << 7) | (c & 127) as usize;
        }
        b = &b[..b.len().checked_sub(size).ok_or(BAD)?]
    }
    if flags & 1 != 0 {
        let n = 1 + (*b.last().ok_or(BAD)? & 3) as usize;
        b = &b[..b.len().checked_sub(n).ok_or(BAD)?]
    }
    Ok(b)
}
fn unpack(b: &[u8]) -> Res<Vec<u8>> {
    let mut v = Vec::new();
    let mut r = ft_base::Rd::new(b);
    while r.left() > 0 {
        match r.u8()? {
            n @ 1..=8 => {
                for &c in r.take(n as usize)? {
                    push(&mut v, c, 65536)?
                }
            }
            c @ 128..=191 => {
                let d = ((c as usize & 63) << 8) | r.u8()? as usize;
                let dist = d >> 3;
                if dist == 0 || dist > v.len() {
                    return Err(BAD);
                }
                for _ in 0..(d & 7) + 3 {
                    let c = v[v.len() - dist];
                    push(&mut v, c, 65536)?
                }
            }
            c @ 192.. => {
                push(&mut v, b' ', 65536)?;
                push(&mut v, c ^ 128, 65536)?
            }
            c => push(&mut v, c, 65536)?,
        }
    }
    Ok(v)
}
#[test]
fn compression() {
    assert_eq!(unpack(&[b'a', 128, 9, 0xc1]).unwrap(), b"aaaaa A");
    assert!(unpack(&[128, 0]).is_err())
}
