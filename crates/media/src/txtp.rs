// SPDX-License-Identifier: MIT
//! A single-file TXTP stays inside the playlist folder. Its target owns
//! the decoder, companion-file directory and, if present, track number.
use super::*;
use ft_base::{files, room::zeros};
use parse::{relative, Edits};
use render::Beside;

mod edit;
mod parse;
mod side;
#[cfg(test)]
mod tests;

const BAD: Error = Error::Bad("TXTP");
const MORE: Error = Error::Unsupported("TXTP command or additional segment");

pub(super) fn known(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("txtp"))
}

struct Selection {
    file: String,
    song: u16,
    edit: Edits,
}

// Share the exact same path handling between a borrowed scanner and an
// owned renderer. Only the latter keeps this object after open.
struct Target<P> {
    parent: P,
    file: String,
}

impl<P: core::ops::Deref + Send + Sync> Beside for Target<P>
where
    P::Target: Beside,
{
    fn open(&self, name: &str) -> Res<Box<dyn Source>> {
        match name {
            render::SELF => return self.parent.open(&self.file),
            render::BANK => return self.parent.open(render::BANK),
            _ => (),
        }
        let dir = self.file.rsplit_once('/').map(|v| v.0);
        // A trusted decoder can search by extension. The parent can only
        // enumerate its own directory. Never substitute a different folder.
        if let Some(refname) = name.strip_prefix('*') {
            if dir.is_none()
                && refname.split_once('.').is_some_and(|(n, ext)| {
                    n.len() == 1
                        && n.as_bytes()[0].is_ascii_digit()
                        && !ext.is_empty()
                        && ext.len() <= 8
                        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
                        && !known(name)
                })
            {
                return self.parent.open(name);
            }
            return Err(Error::Missing);
        }
        let side = relative(name)?;
        match dir {
            Some(folder) if folder.len() + 1 + side.len() <= 768 => self.parent.open(&files::join(folder, &side)),
            Some(_) => Err(Error::TooBig),
            None => self.parent.open(&side),
        }
    }
    fn rest(&self, done: u64, all: u64) -> Res<()> {
        self.parent.rest(done, all)
    }
    fn new_console(&self) -> bool {
        self.parent.new_console()
    }
    fn cancelled(&self) -> bool {
        self.parent.cancelled()
    }
    fn left(&self) -> Option<&packed::Left> {
        self.parent.left()
    }
}

struct Selected {
    info: Info,
    alias: String,
    bank: bool,
    wv: bool,
    number: u16,
}

fn inspect(
    src: &mut dyn Source,
    name: &str,
    song: u16,
    near: &dyn Beside,
    hint: &mut Option<ft_text::Charset>,
) -> Res<Selected> {
    let mut head = [0; 132];
    let n = src.len().min(head.len() as u64) as usize;
    src.read_full(0, &mut head[..n])?;
    let head = &head[..n];
    let mut info = probe_with(src, name, hint, Some(near))?;
    if info.film {
        return Err(BAD);
    }
    let number = if info.pieces.is_empty() {
        if song > 1 {
            return Err(BAD);
        }
        0
    } else {
        let index = song.max(1) as usize - 1;
        let count = info.pieces.len();
        let p = core::mem::take(info.pieces.get_mut(index).ok_or(BAD)?);
        if info.details.len() == count {
            info = info.details.swap_remove(index);
        } else if index != 0 {
            info.ms = 0;
        }
        if info.film {
            return Err(BAD);
        }
        if !p.title.is_empty() {
            info.title = p.title;
            info.said.title.clear();
        }
        if p.ms != 0 {
            info.ms = p.ms;
        }
        info.track = song.max(1);
        info.tracks = count.try_into().unwrap_or(u16::MAX);
        info.track
    };
    if info.codec == Some(Codec::Render) || new_ending(&files::ext(name)) {
        side::check(src, name, head, near, number.max(1))?;
    }
    info.pieces = Vec::new();
    info.details = Vec::new();
    // Embedded offsets and chapter ranges belong to the target. They cannot
    // be used to read data from the TXTP text itself.
    info.sheet = None;
    info.cover = Place::default();
    info.lyrics = Place::default();
    let alias = if number == 0 { String::from(name) } else { alloc::format!("{name}*{number}") };
    Ok(Selected {
        info,
        alias,
        bank: stream::bank::known(head, name),
        number,
        wv: ALL_CODECS && head.starts_with(b"wvpk") && files::ext(name) == "wv",
    })
}

#[inline(never)]
pub(super) fn probe(
    src: &mut dyn Source,
    path: &str,
    hint: &mut Option<ft_text::Charset>,
    near: Option<&dyn Beside>,
) -> Res<Info> {
    let Selection { file, song, edit } = Selection::read(src, path)?;
    let target = Target { parent: near.ok_or(Error::Missing)?, file };
    let name = files::name(&target.file);
    let mut input = target.open(render::SELF)?;
    let Selected { mut info, alias, bank, number, wv } = inspect(&mut *input, name, song, &target, hint)?;
    // A bank's first track does not establish the codec or timing of the
    // selected track. Inspect its actual stream, including required side files.
    if edit.any() || bank && number != 0 || wv || number > 1 && info.codec == Some(Codec::Pcm) {
        let original = if bank {
            stream::bank::open(input, name, number, Some(&target))?
        } else if wv {
            wavpack::open(input, name, &target)?
        } else if info.codec == Some(Codec::Pcm) {
            let d = crate::open(input, &alias)?;
            if number > 1 {
                d
            } else {
                stream::pair::join(d, name, Some(&target))
            }
        } else {
            return Err(MORE);
        };
        let d = edit.apply(original)?;
        let t = d.stream();
        if let Some(n) = t.frames {
            info.ms = (u128::from(n) * 1000 / u128::from(t.rate.max(1))).min(u128::from(u32::MAX)) as u32;
        }
        info.rate = t.rate;
        info.codec = Some(t.codec);
        info.channels = t.channels;
        info.bits = t.bits;
        // GAME packets may have been decoded from compressed data. Their
        // interleaved PCM width does not describe the source bitrate.
        if let Some(f) = t.pcm.filter(|_| t.extra.is_empty()) {
            info.kbps = (u64::from(f.channels) * u64::from(f.bytes) * 8 * u64::from(t.rate) / 1000)
                .min(u64::from(u16::MAX)) as u16;
        } else if number > 1 {
            info.kbps = 0;
        }
    }
    Ok(info)
}

#[inline(never)]
pub(super) fn open(mut src: Box<dyn Source>, path: &str, near: Option<Arc<dyn Beside>>) -> Res<Box<dyn Demux>> {
    let Selection { file, song, edit } = Selection::read(&mut *src, path)?;
    drop(src);
    let target = Target { parent: near.ok_or(Error::Missing)?, file };
    let mut input = target.open(render::SELF)?;
    let alias = inspect(&mut *input, files::name(&target.file), song, &target, &mut None)?.alias;
    edit.apply(open_with(input, &alias, Some(Arc::new(target)))?)
}
