// SPDX-License-Identifier: MIT
//! Files of pictures and shapes: `assets/<name>.ftg`, one for each theme, toy or purpose, made by `tools/pack.py` from what the
//! scripts in `art/<name>/` draw. A group is loaded as a whole with one long read and thrown away as a whole.
//!
//! Layout (least significant byte first): `FTG1`, u16 number of entries (256 at most), u16 0, u32 length of the file, u32 CRC-32
//! of all that follows (for the tests: see `Group::parse`); for each entry 16 bytes: u8 kind, u8 flags, u16 w, u16 h, u16 0, u32 offset, u32 length; then the data,
//! every entry at a multiple of 128 bytes.
//!
//! Textures: `w` and `h` are powers of two from 8 to 1024, the data is laid out as the picture chip reads it (see `list`).
//! Meshes: u32 numbers of the opaque part, u32 numbers of the glass, `w` corners of 36 bytes, then the numbers of corners (u16),
//! opaque part first, three for each triangle, counter-clockwise seen from outside.
use alloc::{boxed::Box, vec::Vec};
use core::{ffi::c_void, ptr::NonNull};
use ft_base::{Error, Rd, Res};

/// Numbers as the picture chip counts its formats
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Rgba8 = 0,
    Rgb8 = 1,
    Rgba5551 = 2,
    Rgb565 = 3,
    Rgba4 = 4,
    La8 = 5,
    L8 = 7,
    A8 = 8,
    La4 = 9,
    L4 = 10,
    A4 = 11,
    Etc1 = 12,
    Etc1A4 = 13,
    /// Not a picture: corners (`Corner`) and u16 numbers of corners, three for each triangle. `w`: how many corners,
    /// the first u32 of the data: numbers of the opaque part, the second: of the glass
    Mesh = 0x80,
}
/// Bits for one point of each kind of texture, 0 where there is no such kind
const BITS: [u8; 14] = [32, 24, 16, 16, 16, 16, 0, 8, 8, 8, 4, 4, 4, 8];

/// Flags of a texture
pub const SMOOTH: u8 = 1;
pub const WRAP_X: u8 = 2;
pub const WRAP_Y: u8 = 4;
/// Smaller copies follow (each half as wide and high), down to 8x8
pub const SMALLER: u8 = 8;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    /// 0 to 1, v down
    pub uv: [f32; 2],
    /// Colour with the shade of corners and folds worked in, and in the fourth place how glossy it is
    pub rgba: [u8; 4],
}
pub const CORNER: usize = core::mem::size_of::<Corner>();

#[derive(Clone, Copy, Debug)]
pub struct Texture {
    pub kind: u8,
    pub flags: u8,
    pub w: u16,
    pub h: u16,
    pub at: usize,
    pub len: usize,
}
impl Texture {
    pub fn is_mesh(&self) -> bool {
        self.kind == Kind::Mesh as u8
    }
    /// Opacity without colour: the renderer has to take the colour from the corners alone.
    pub fn no_colour(&self) -> bool {
        self.kind == Kind::A8 as u8 || self.kind == Kind::A4 as u8
    }
    /// How many smaller copies follow the picture. The shorter side of the last one is 8.
    pub fn smaller(&self) -> u32 {
        if self.flags & SMALLER != 0 {
            (self.w.min(self.h) / 8).max(1).ilog2()
        } else {
            0
        }
    }
    /// Bytes of copy number `level`, 0 being the picture itself
    pub fn size(&self, level: u32) -> usize {
        let bits = BITS.get(self.kind as usize).copied().unwrap_or(0) as usize;
        (self.w as usize >> level) * (self.h as usize >> level) * bits / 8
    }
}
/// The parts of a mesh, as they lie in the file
#[derive(Clone, Copy, Debug)]
pub struct Solid<'a> {
    /// `CORNER` bytes for each corner
    pub corners: &'a [u8],
    /// u16 each: first the opaque part, then the glass
    pub numbers: [&'a [u8]; 2],
}
/// Where the file of a group lies. Ordinary memory will do. The app has some that the picture chip can read, so that the main
/// thread need not copy a file: that would take longer than half a picture.
pub trait Room: Send {
    fn bytes(&self) -> &[u8];
    fn bytes_mut(&mut self) -> &mut [u8];
    /// The file is whole and in order: whatever else can be done before the renderer gets it.
    fn ready(&mut self, _entries: &[Texture]) {}
    /// Made ready for the renderer, which it belongs to from now on
    fn take(&mut self) -> Option<NonNull<c_void>> {
        None
    }
}
impl Room for Vec<u8> {
    fn bytes(&self) -> &[u8] {
        self
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        self
    }
}
/// A loaded file
pub struct Group {
    pub data: Box<dyn Room>,
    pub entries: Vec<Texture>,
}
impl Group {
    /// Checks every place and number: a damaged file must not reach the picture chip. The sum over the points is left to the
    /// test of `assets/`: it would take the old console 0.2 s for a theme, and a wrong point is only a wrong point.
    pub fn parse(data: Vec<u8>) -> Res<Group> {
        Group::of(Box::new(data))
    }
    /// The same for a file that lies somewhere else
    pub fn of(mut room: Box<dyn Room>) -> Res<Group> {
        let entries = Group::check(room.bytes())?;
        room.ready(&entries);
        Ok(Group { data: room, entries })
    }
    fn check(data: &[u8]) -> Res<Vec<Texture>> {
        let mut r = Rd::new(data);
        if r.take(4)? != b"FTG1" {
            return Err(Error::Bad("group"));
        }
        let (n, _) = (r.u16le()?, r.u16le()?);
        if n > 256 {
            return Err(Error::Bad("group: entries"));
        }
        if r.u32le()? as usize != data.len() {
            return Err(Error::Short);
        }
        r.u32le()?;
        let mut entries = Vec::new();
        entries.try_reserve_exact(n as usize).map_err(|_| Error::NoMemory)?;
        for _ in 0..n {
            let (kind, flags, w, h, _) = (r.u8()?, r.u8()?, r.u16le()?, r.u16le()?, r.u16le()?);
            let (at, len) = (r.u32le()? as usize, r.u32le()? as usize);
            entries.push(Texture { kind, flags, w, h, at, len });
        }
        let table = r.at;
        for t in &entries {
            if t.at < table || t.at % 128 != 0 || t.at > data.len() || t.len > data.len() - t.at {
                return Err(Error::Bad("group: place"));
            }
            if t.is_mesh() {
                check_mesh(t, &data[t.at..t.at + t.len])?;
            } else {
                check_texture(t)?;
            }
        }
        Ok(entries)
    }
    pub fn bytes(&self, t: &Texture) -> &[u8] {
        self.data.bytes().get(t.at..t.at + t.len).unwrap_or(&[])
    }
    /// `None` if entry `i` is a picture or does not exist
    pub fn solid(&self, i: usize) -> Option<Solid<'_>> {
        let t = self.entries.get(i).filter(|t| t.is_mesh())?;
        split_mesh(t, self.bytes(t)).ok()
    }
}
fn check_texture(t: &Texture) -> Res<()> {
    let side = |v: u16| v.is_power_of_two() && (8..=1024).contains(&v);
    if !side(t.w) || !side(t.h) || t.size(0) == 0 {
        return Err(Error::Bad("group: texture"));
    }
    if (0..=t.smaller()).map(|l| t.size(l)).sum::<usize>() != t.len {
        return Err(Error::Bad("group: size of a texture"));
    }
    Ok(())
}
fn split_mesh<'a>(t: &Texture, data: &'a [u8]) -> Res<Solid<'a>> {
    let mut r = Rd::new(data);
    let n = [r.u32le()? as usize, r.u32le()? as usize];
    if n.iter().any(|&n| n % 3 != 0 || n > data.len()) {
        return Err(Error::Bad("group: mesh"));
    }
    let corners = r.take(t.w as usize * CORNER)?;
    Ok(Solid { corners, numbers: [r.take(2 * n[0])?, r.take(2 * n[1])?] })
}
fn check_mesh(t: &Texture, data: &[u8]) -> Res<()> {
    let s = split_mesh(t, data)?;
    if s.numbers.iter().any(|n| n.as_chunks().0.iter().any(|&c| u16::from_le_bytes(c) >= t.w)) {
        return Err(Error::Bad("group: number of a corner"));
    }
    // eight numbers, then the colour
    let finite = |c: &[u8; CORNER]| c.as_chunks().0[..8].iter().all(|&v| f32::from_le_bytes(v).is_finite());
    if !s.corners.as_chunks().0.iter().all(finite) {
        return Err(Error::Bad("group: corner"));
    }
    Ok(())
}
