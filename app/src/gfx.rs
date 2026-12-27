// SPDX-License-Identifier: GPL-3.0-only
//! The safe side of `csrc/gfx.c`: turns the lists of `ft_draw` into what the C part takes, spreads new pictures over several
//! frames, and draws only what has changed. Belongs to the main thread.
use crate::eye::{self, Pictures};
use crate::film;
use alloc::{
    boxed::Box,
    collections::VecDeque,
    sync::{Arc, Weak},
    vec::Vec,
};
use core::{ffi::c_void, marker::PhantomData, ptr::NonNull};
use ft_base::spent::{self, Part};
use ft_draw::{asset::Texture, Camera, Cmd, Fill, Group, List, Look, Mat, Room, Tex, Upload, Vtx};
use ft_view::Fresh;

#[repr(C)]
#[derive(Clone, Copy)]
struct GfxCmd {
    op: u8,
    how: u8,
    tex: u16,
    /// The union of the C side
    rest: [u32; 3],
}
#[repr(C)]
struct GfxLook {
    colours: [[u8; 3]; 4],
    at: [[f32; 3]; 2],
    room: u32,
    tables: [[u32; 256]; 2],
}
#[repr(C)]
struct GfxList {
    corners: *const Vtx,
    cmds: *const GfxCmd,
    cameras: *const Camera,
    mats: *const Mat,
    looks: *const *const GfxLook,
    n: [u32; 5],
    ground: [u8; 4],
}
#[repr(C)]
struct GfxEntry {
    kind: u8,
    flags: u8,
    w: u16,
    h: u16,
    pad: u16,
    at: u32,
    len: u32,
}
#[repr(C)]
#[derive(Default)]
struct GfxTimes {
    cpu_us: u32,
    chip_us: u32,
    cut: bool,
}
#[repr(C)]
struct GfxLost {
    words: *const u32,
    n: u32,
    over: bool,
}
const _: () = assert!(size_of::<Vtx>() == 16 && size_of::<Mat>() == 48 && size_of::<Camera>() == 68);
const _: () = assert!(size_of::<GfxCmd>() == 16 && size_of::<GfxLook>() == 2088 && size_of::<GfxEntry>() == 16);

extern "C" {
    fn gfx_open() -> bool;
    fn gfx_close();
    fn gfx_begin(top: *const GfxList, low: *const GfxList, depth: f32, wide: bool) -> bool;
    fn gfx_pause();
    fn gfx_group(group: u32, data: *const u8, len: u32, e: *const GfxEntry, n: u32) -> bool;
    fn gfx_room(len: u32) -> *mut u8;
    fn gfx_no_room(mem: *mut u8);
    fn gfx_ready(mem: *mut u8, len: u32, e: *const GfxEntry, n: u32) -> *mut c_void;
    fn gfx_unready(ready: *mut c_void);
    fn gfx_place(group: u32, ready: *mut c_void) -> bool;
    fn gfx_drop(group: u32);
    fn gfx_letters(tex: u32, x: u32, y: u32, w: u32, h: u32, rows: *const u8) -> bool;
    fn gfx_cover(tex: u32, side: u32, tiles: *const u8) -> bool;
    fn gfx_swap(a: u32, b: u32);
    fn gfx_make(tex: u32, w: u32, h: u32, clear: bool, smooth: bool) -> bool;
    fn gfx_part(tex: u32, x: u32, y: u32, w: u32, h: u32, tiles: *const u8) -> bool;
    fn gfx_forget(tex: u32);
    fn gfx_borrow(tex: u32, w: u32, h: u32, tiles: *const u16) -> bool;
    fn gfx_end(t: *mut GfxTimes);
    fn gfx_lost(what: *mut GfxLost) -> bool;
    fn gfx_by_hand(top: *const GfxList, low: *const GfxList);
    fn gfx_busy() -> u32;
    fn gfx_back() -> bool;
    fn gfx_try_again();
    #[cfg(debug_assertions)]
    fn gfx_pretend(how: i32);
}
/// For `tools/emu`: the chip does not come back from one frame (1), or from none (2) until it is told to (0).
#[cfg(debug_assertions)]
pub fn pretend(how: i32) {
    // SAFETY: only sets a number
    unsafe { gfx_pretend(how) }
}

/// Bytes of covers for one frame: one large one or four small ones, estimated 3 ms with the smaller copies.
const BUDGET: usize = 0x20000;
/// The least step of the depth slider that is worth a new picture
const STEP: f32 = 1.0 / 64.0;

/// What a chip gets that has stopped before: no solid things and one picture for both eyes. What it takes for them is asked of it
/// nowhere else: a second program, lamps, depth.
pub const FLAT: u8 = 1;
/// And what it gets if it stopped at that too: letters and plain colours
pub const BARE: u8 = 2;
/// Under those, instead of what the pictures would cover: dark letters and light ones can both be read on it.
const GREY: [u8; 4] = [0x8A, 0x86, 0x80, 0xFF];
/// What it has come back from so often is not what stops it.
const ENOUGH: u32 = 300;

/// How a frame went, for the trouble log
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// Pictures are still waiting for their turn: call `frame` again after the next VBlank, whatever the lists do.
    pub again: bool,
    /// Something was drawn or taken over. If not, the numbers below are 0.
    pub drawn: bool,
    /// Groups and pictures that were refused: no memory, or something in them was wrong
    pub refused: u32,
    /// A list was longer than the memory for orders, and its end is missing; or there was no memory for its corners, and nothing
    /// was drawn.
    pub cut: bool,
    /// Microseconds of the main thread, and of the picture chip for the frame before
    pub cpu: u32,
    pub chip: u32,
}
/// The picture chip has not come back from a frame within a second.
pub struct Lost<'a> {
    /// What it had been given
    pub words: &'a [u32],
    /// The second time in a row: it gets nothing more to do.
    pub over: bool,
}
pub struct Gfx {
    /// Screens that do not show what they should
    stale: Fresh,
    depth: f32,
    gone: Vec<u16>,
    groups: Vec<(u16, Group)>,
    /// Letters and what the pages of the drawer paint: small, wanted at once, and in this order
    quick: Vec<Upload>,
    covers: VecDeque<Upload>,
    /// What lies in `Tex::COVER`. When the shell sends it for `Tex::COVER_OLD`, the two change places instead.
    cover: Weak<Vec<u8>>,
    looks: Vec<Known>,
    /// The picture chip has stopped for good.
    over: bool,
    /// 0, or how much is left out: `FLAT`, `BARE`
    plain: u8,
    /// The last picture it was given: is it one that `FLAT` would leave something out of?
    out: Option<bool>,
    /// How many it has come back from, of all and of those
    fine: [u32; 2],
    /// The C side has only one of everything.
    _one: PhantomData<*mut ()>,
}
/// A look worked out for the chip, and in how many frames since then it was not needed
struct Known {
    look: Look,
    chip: Box<GfxLook>,
    idle: u8,
}

impl Gfx {
    /// The screens. `None`: no memory for them. Only one can be open. `plain`: 0, or what `plainer` said when the chip had stopped.
    pub fn open(plain: u8) -> Option<Gfx> {
        // SAFETY: may be called at any time; a second one is refused by the C side
        unsafe { gfx_open() }.then(|| Gfx {
            stale: Fresh { top: true, bottom: true },
            depth: 0.0,
            gone: Vec::new(),
            groups: Vec::new(),
            quick: Vec::new(),
            covers: VecDeque::new(),
            cover: Weak::new(),
            looks: Vec::new(),
            over: false,
            plain,
            out: None,
            fine: [0; 2],
            _one: PhantomData,
        })
    }
    /// Groups that came in and ones that are not needed any more. A group with the number of an old one takes its place.
    pub fn groups(&mut self, new: Vec<(u16, Group)>, gone: Vec<u16>) {
        self.groups.retain(|(n, _)| !gone.contains(n));
        self.gone.extend(gone);
        self.groups.extend(new);
    }
    pub fn uploads(&mut self, new: Vec<Upload>) {
        // while nothing can be taken over a page may go on painting: only the last of what lies on one place is kept
        let waiting = !self.quick.is_empty();
        for u in new {
            self.covers.retain(|old| !hides(&u, old));
            if waiting {
                self.quick.retain(|old| !hides(&u, old));
            }
            if let Fill::Tiles(_) = u.what {
                self.covers.push_back(u);
            } else {
                self.quick.push(u);
            }
        }
    }
    /// Both screens have to be drawn again: HOME or the sleep had them.
    pub fn redraw(&mut self) {
        self.stale = Fresh { top: true, bottom: true };
    }
    /// After a frame that did not come about: has the chip failed to come back from the one before? Told once each time.
    pub fn lost(&mut self) -> Option<Lost<'_>> {
        let mut l = GfxLost { words: core::ptr::null(), n: 0, over: false };
        // SAFETY: the words stay as they are until the next gfx_begin, which needs `self`
        let words = unsafe {
            if !gfx_lost(&mut l) {
                return None;
            }
            if l.words.is_null() {
                &[][..]
            } else {
                core::slice::from_raw_parts(l.words, l.n as usize)
            }
        };
        self.over = l.over;
        Some(Lost { words, over: l.over })
    }
    /// How to `open` the next time, after the chip has stopped for good. `again`: this very program has seen that before. If it
    /// stops at something new to it, that is left out from now on; at something it knows well, only when it happens again.
    pub fn plainer(&self, again: bool) -> u8 {
        let rich = self.out == Some(true);
        if self.fine[rich as usize] >= ENOUGH && !again {
            self.plain
        } else if rich {
            FLAT
        } else {
            BARE
        }
    }
    /// Letters and plain rectangles on both screens without the chip, after it has stopped
    pub fn by_hand(&mut self, top: &List, low: &List) {
        for u in self.quick.drain(..) {
            give(&u);
        }
        let lists = [top, low].map(|l| self.translate(l, &[]));
        let raw = [&lists[0], &lists[1]].map(Lent::raw);
        // SAFETY: the lists live until it returns. A chip that is only late still reads letters and writes pictures, in memory that
        // stays where it is: at worst it spoils what is seen.
        unsafe { gfx_by_hand(&raw[0], &raw[1]) }
    }
    /// One bit for each part of the chip that is still at work. The system may be gone together with the chip and never answer:
    /// the last thing to ask.
    pub fn busy(&self) -> u32 {
        // SAFETY: may be called at any time
        unsafe { gfx_busy() }
    }
    /// It has come back, or HOME or another program has had it and may have set it right.
    pub fn try_again(&mut self) {
        self.over = false;
        // SAFETY: may be called at any time
        unsafe { gfx_try_again() }
    }
    pub fn pause(&mut self) {
        // SAFETY: between frames, before the system takes the GPU.
        unsafe { gfx_pause() }
        self.redraw();
    }
    /// At most once for each VBlank; waits until the picture chip has finished the frame before. `depth`: 0 to 1.
    pub fn frame(&mut self, top: &List, low: &List, fresh: Fresh, depth: f32) -> Done {
        if self.over {
            // SAFETY: may be called at any time
            if !unsafe { gfx_back() } {
                return Done::default();
            }
            self.try_again();
            self.redraw();
        }
        self.stale.top |= fresh.top;
        self.stale.bottom |= fresh.bottom;
        // changing between one picture and two costs a frame, so a slider that trembles near the end must not do it all the time
        let wide = top.wide && self.plain == 0 && top.cameras.is_empty();
        let least = if self.depth > 0.0 { STEP } else { 2.0 * STEP };
        let depth = if wide || depth < least || self.plain >= FLAT { 0.0 } else { depth.min(1.0) };
        // a new list was made for just this depth: the pictures of a 3D photo lie exactly so deep that each fills the screen of one eye
        let exact = fresh.top && depth > 0.0 && self.depth > 0.0 && depth != self.depth;
        if exact || (depth - self.depth).abs() >= STEP || (depth == 0.0 && self.depth != 0.0) {
            self.depth = depth;
            self.stale.top = true;
        }
        let news = eye::news()
            || film::news()
            || !(self.gone.is_empty() && self.groups.is_empty() && self.quick.is_empty() && self.covers.is_empty());
        self.stale.top = self.stale.top || news && self.is_new_in(top);
        self.stale.bottom = self.stale.bottom || news && self.is_new_in(low);
        if !news && !self.stale.top && !self.stale.bottom {
            return Done::default();
        }

        let moves = self.covers.iter().any(|u| u.tex == Tex::COVER_OLD && holds(u, &self.cover))
            && self.covers.iter().any(|u| u.tex == Tex::COVER);
        let mut room = BUDGET;
        let fits = |u: &&Upload| {
            let fits = room > 0;
            let bytes = if let Fill::Tiles(d) = &u.what { d.len() } else { 0 };
            room = room.saturating_sub(if moves && u.tex == Tex::COVER_OLD { 0 } else { bytes });
            fits
        };
        let now = self.covers.iter().take_while(fits).count();
        let late: Vec<Tex> = self.covers.iter().skip(now).map(|u| u.tex).collect();
        spent::on(Part::Surfaces, || self.work_out_looks(&[top, low]));
        let lists =
            [(self.stale.top, top), (self.stale.bottom, low)].map(|(old, l)| old.then(|| self.translate(l, &late)));
        let raw = [&lists[0], &lists[1]].map(|l| l.as_ref().map(Lent::raw));
        let [top, low] = [&raw[0], &raw[1]].map(|l| l.as_ref().map_or(core::ptr::null(), |l| l as *const GfxList));

        // SAFETY: `lists`, `raw` and `self.looks` live and stay as they are until `gfx_end`; the C side checks every number in
        // them against the lengths.
        if !unsafe { gfx_begin(top, low, self.depth, wide) } {
            return Done { again: true, ..Done::default() };
        }
        // it waits for the one before
        if let Some(rich) = self.out.take() {
            self.fine[0] += 1;
            self.fine[1] += rich as u32;
        }
        let mut refused = 0;
        for g in self.gone.drain(..) {
            // SAFETY: between gfx_begin and gfx_end; unknown numbers are fine
            unsafe { gfx_drop(g as u32) };
        }
        for (n, mut g) in self.groups.drain(..) {
            refused += !spent::on(Part::Files, || give_group(n, &mut g)) as u32;
        }
        match eye::fetch() {
            Some(Pictures::New([left, right])) => {
                // one eye alone is seen by both
                let right = if right.is_null() { left } else { right };
                for (tex, tiles) in [(Tex::EYE, left), (Tex::EYE_RIGHT, right)] {
                    // SAFETY: as above; the cameras leave this picture alone until the next one is fetched
                    refused += !unsafe { gfx_borrow(tex.0 as u32, 512, 256, tiles) } as u32;
                }
            }
            Some(Pictures::Over) => {
                // SAFETY: as above
                unsafe {
                    gfx_forget(Tex::EYE.0 as u32);
                    gfx_forget(Tex::EYE_RIGHT.0 as u32);
                }
                eye::forget();
            }
            None => {}
        }
        match film::fetch() {
            Some(film::Picture::New { w, h, tiles }) => {
                // SAFETY: as above; the film leaves this picture alone until the next one is fetched
                refused += !unsafe { gfx_borrow(Tex::FILM.0 as u32, w, h, tiles) } as u32;
            }
            Some(film::Picture::Over) => {
                // SAFETY: as above
                unsafe { gfx_forget(Tex::FILM.0 as u32) };
                film::forget();
            }
            None => {}
        }
        for u in self.quick.drain(..).chain(self.covers.drain(..now)) {
            if moves && u.tex == Tex::COVER_OLD {
                // SAFETY: as above
                unsafe { gfx_swap(Tex::COVER.0 as u32, Tex::COVER_OLD.0 as u32) };
                continue;
            }
            let good = spent::on(Part::Pictures, || give(&u));
            refused += !good as u32;
            if let (Tex::COVER, Fill::Tiles(d)) = (u.tex, &u.what) {
                self.cover = if good { Arc::downgrade(d) } else { Weak::new() };
            }
        }
        let mut t = GfxTimes::default();
        // SAFETY: follows the gfx_begin above
        unsafe { gfx_end(&mut t) };
        if lists.iter().any(Option::is_some) {
            let solid = lists.iter().flatten().any(|l| l.n_cameras > 0);
            self.out = Some(solid || lists[0].is_some() && (wide || self.depth > 0.0));
        }
        self.stale = Fresh::default();
        Done { again: !self.covers.is_empty(), drawn: true, refused, cut: t.cut, cpu: t.cpu_us, chip: t.chip_us }
    }

    /// Is anything that came in or goes away part of this list? Letters do not count: a list that did not change has all of its
    /// letters, and where new ones took their place its picture on the screen is better than another one.
    fn is_new_in(&self, l: &List) -> bool {
        let (seen, film) = (eye::news(), film::news());
        let painted = || self.quick.iter().filter(|u| !matches!(u.what, Fill::Letters { .. }));
        let new = |t: Tex| match t.split() {
            Some((g, _)) => self.gone.contains(&g) || self.groups.iter().any(|(n, _)| *n == g),
            None if t == Tex::FILM => film,
            None if t == Tex::EYE || t == Tex::EYE_RIGHT => seen,
            None => t != Tex::NONE && painted().chain(&self.covers).any(|u| u.tex == t),
        };
        let mut last = Tex::NONE;
        l.looks.iter().any(|k| new(k.room))
            || l.cmds.iter().any(|c| match *c {
                // letters and pieces of one picture come in rows
                Cmd::Tris { tex, .. } => core::mem::replace(&mut last, tex) != tex && new(tex),
                Cmd::Mesh { mesh, tex, .. } => new(mesh) || new(tex),
                _ => false,
            })
    }
    /// Makes sure that every look of the lists has its numbers. The tables take about 512 powers, estimated 2 ms, so they are
    /// kept, and a look that only turns its lights keeps them, too.
    fn work_out_looks(&mut self, lists: &[&List]) {
        self.looks.iter_mut().for_each(|k| k.idle = k.idle.saturating_add(1));
        for l in lists.iter().flat_map(|l| &l.looks) {
            if let Some(k) = self.looks.iter_mut().find(|k| k.look == *l) {
                k.idle = 0;
            } else if let Some(k) = self.looks.iter_mut().find(|k| k.idle > 0 && k.look.same_tables(l)) {
                // Retarget the same allocation. Only an idle look with identical tables may
                // give up its place, and unused looks still leave after 100 frames.
                k.look = *l;
                k.idle = 0;
                k.chip.colours = l.colours();
                k.chip.at = [l.key, l.fill].map(one_long);
                k.chip.room = l.room.0 as u32;
            } else {
                self.looks.retain(|k| k.idle < 100);
                // The other eye or the other screen may already have computed these powers.
                let tables =
                    self.looks.iter().find(|k| k.look.same_tables(l)).map_or_else(|| l.tables(), |k| k.chip.tables);
                self.looks.push(Known { look: *l, chip: Box::new(known(l, tables)), idle: 0 });
            }
        }
    }
    fn translate<'a>(&self, l: &'a List, late: &[Tex]) -> Lent<'a> {
        let find = |l: &Look| {
            self.looks.iter().find(|k| k.look == *l).map_or(core::ptr::null(), |k| &*k.chip as *const GfxLook)
        };
        let cmds = l.cmds.iter().filter(|c| self.plain == 0 || fits(c, self.plain)).filter_map(|c| translate(c, late));
        Lent {
            list: l,
            cmds: cmds.collect(),
            n_cameras: if self.plain < FLAT { l.cameras.len() } else { 0 },
            ground: if self.plain < BARE { l.ground.0 } else { GREY },
            looks: l.looks.iter().map(find).collect(),
        }
    }
}
impl Drop for Gfx {
    fn drop(&mut self) {
        // SAFETY: opened in `open`, and nothing else uses the C side
        unsafe { gfx_close() }
    }
}
/// A list with its orders and looks as the C side reads them
struct Lent<'a> {
    list: &'a List,
    cmds: Vec<GfxCmd>,
    n_cameras: usize,
    ground: [u8; 4],
    looks: Vec<*const GfxLook>,
}
impl Lent<'_> {
    fn raw(&self) -> GfxList {
        let l = self.list;
        GfxList {
            corners: l.verts.as_ptr(),
            cmds: self.cmds.as_ptr(),
            cameras: l.cameras.as_ptr(),
            mats: l.mats.as_ptr(),
            looks: self.looks.as_ptr(),
            n: [l.verts.len(), self.cmds.len(), self.n_cameras, l.mats.len(), self.looks.len()].map(|n| n as u32),
            ground: self.ground,
        }
    }
}
fn known(l: &Look, tables: [[u32; 256]; 2]) -> GfxLook {
    GfxLook { colours: l.colours(), at: [l.key, l.fill].map(one_long), room: l.room.0 as u32, tables }
}
/// With length 1. What is none, or without end, would stop the chip: then the light comes from the eye.
fn one_long(v: [f32; 3]) -> [f32; 3] {
    let n = libm::sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if n > 1e-6 && n.is_finite() {
        v.map(|a| a / n)
    } else {
        [0.0, 0.0, 1.0]
    }
}
/// Is this order for a chip that gets only plain ones?
fn fits(c: &Cmd, plain: u8) -> bool {
    match *c {
        Cmd::Camera(_) | Cmd::Mesh { .. } => plain < FLAT,
        // no picture, or letters
        Cmd::Tris { tex, .. } => plain < BARE || tex.0 < Tex::COVER.0,
        Cmd::Clip(_) => true,
    }
}
/// `None` for an order whose picture has not had its turn yet: the old one in its place would be the wrong one.
fn translate(c: &Cmd, late: &[Tex]) -> Option<GfxCmd> {
    let two = |a: u16, b: u16| a as u32 | (b as u32) << 16;
    let (op, how, tex, rest) = match *c {
        Cmd::Tris { tex, blend, first, count } => (0, blend as u8, tex, [first, count, 0]),
        Cmd::Clip(r) => {
            let r = r.unwrap_or(ft_draw::Rect::new(0.0, 0.0, 400.0, 240.0));
            let (x, y) = (r.x as u16, r.y as u16);
            (1, 0, Tex::NONE, [two(x, y), two(x + r.w as u16, y + r.h as u16), 0])
        }
        Cmd::Camera(i) => (2, 0, Tex::NONE, [i as u32, 0, 0]),
        Cmd::Mesh { mesh, part, tex, look, at, tint } => {
            (3, part, tex, [two(mesh.0, look), at as u32, u32::from_le_bytes(tint)])
        }
    };
    (!late.contains(&tex)).then_some(GfxCmd { op, how, tex: tex.0, rest })
}
/// Nothing of `old` is left when `new` has been taken over.
fn hides(new: &Upload, old: &Upload) -> bool {
    let place = |f: &Fill| match *f {
        Fill::Letters { x, y, w, h, .. } | Fill::Part { x, y, w, h, .. } => {
            Some([x, y, x.saturating_add(w), y.saturating_add(h)])
        }
        _ => None,
    };
    let inside = |n: [u16; 4], o: [u16; 4]| n[0] <= o[0] && n[1] <= o[1] && n[2] >= o[2] && n[3] >= o[3];
    new.tex == old.tex
        && match (place(&new.what), place(&old.what)) {
            (None, _) => true,
            (Some(n), Some(o)) => inside(n, o),
            (Some(_), None) => false,
        }
}
fn holds(u: &Upload, d: &Weak<Vec<u8>>) -> bool {
    matches!(&u.what, Fill::Tiles(new) if core::ptr::eq(Arc::as_ptr(new), d.as_ptr()))
}
/// Room for a group in the memory of the chip. Any thread may ask for one, fill it and make it ready.
pub struct Chips {
    mem: *mut u8,
    len: usize,
    /// What the C side has made of it; then `mem` belongs to that.
    ready: Option<NonNull<c_void>>,
}
// SAFETY: the only owner of its memory, and the C side guards what it takes it from
unsafe impl Send for Chips {}
impl Chips {
    pub fn new(len: usize) -> Option<Chips> {
        // SAFETY: may be called at any time, by any thread
        let mem = unsafe { gfx_room(u32::try_from(len).ok()?) };
        (!mem.is_null()).then_some(Chips { mem, len, ready: None })
    }
}
impl Room for Chips {
    fn bytes(&self) -> &[u8] {
        // SAFETY: `len` bytes that are ours, or that nobody writes any more once they are ready
        unsafe { core::slice::from_raw_parts(self.mem, self.len) }
    }
    fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as above. What is ready is given to nobody for writing.
        unsafe { core::slice::from_raw_parts_mut(self.mem, if self.ready.is_none() { self.len } else { 0 }) }
    }
    fn ready(&mut self, entries: &[Texture]) {
        if self.ready.is_none() {
            let e = raw(entries);
            // SAFETY: the true lengths of both; the entries are copied, and `mem` is ours
            self.ready = NonNull::new(unsafe { gfx_ready(self.mem, self.len as u32, e.as_ptr(), e.len() as u32) });
        }
    }
    fn take(&mut self) -> Option<NonNull<c_void>> {
        let ready = self.ready.take()?;
        // it goes with what was made of it
        (self.mem, self.len) = (NonNull::dangling().as_ptr(), 0);
        Some(ready)
    }
}
impl Drop for Chips {
    fn drop(&mut self) {
        // SAFETY: nobody has taken it, or there is nothing left
        unsafe {
            match self.ready {
                Some(r) => gfx_unready(r.as_ptr()),
                None if self.len > 0 => gfx_no_room(self.mem),
                None => {}
            }
        }
    }
}
fn raw(entries: &[Texture]) -> Vec<GfxEntry> {
    let entry = |t: &Texture| GfxEntry {
        kind: t.kind,
        flags: t.flags,
        w: t.w,
        h: t.h,
        pad: 0,
        at: t.at as u32,
        len: t.len as u32,
    };
    entries.iter().map(entry).collect()
}
fn give_group(n: u16, g: &mut Group) -> bool {
    if let Some(ready) = g.data.take() {
        // SAFETY: called between gfx_begin and gfx_end; it belongs to the C side now
        return unsafe { gfx_place(n as u32, ready.as_ptr()) };
    }
    let (e, data) = (raw(&g.entries), g.data.bytes());
    // SAFETY: as above, with the true lengths of both; everything is copied
    unsafe { gfx_group(n as u32, data.as_ptr(), data.len() as u32, e.as_ptr(), e.len() as u32) }
}
fn give(u: &Upload) -> bool {
    let tex = u.tex.0 as u32;
    match &u.what {
        Fill::Letters { x, y, w, h, rows } => {
            let [x, y, w, h] = [*x, *y, *w, *h].map(|v| v as u32);
            // SAFETY: as above; `rows` holds as many bytes as the C side reads
            rows.len() == (w * h) as usize && unsafe { gfx_letters(tex, x, y, w, h, rows.as_ptr()) }
        }
        Fill::Tiles(d) => {
            let side = (d.len() / 2).isqrt();
            // SAFETY: as above
            d.len() == 2 * side * side && unsafe { gfx_cover(tex, side as u32, d.as_ptr()) }
        }
        // SAFETY: as above; the C side checks the sides
        Fill::Make { w, h, clear, smooth } => unsafe { gfx_make(tex, *w as u32, *h as u32, *clear, *smooth) },
        Fill::Part { x, y, w, h, tiles } => {
            let [x, y, w, h] = [*x, *y, *w, *h].map(|v| v as u32);
            // SAFETY: as above; `tiles` holds as many bytes as the C side reads
            tiles.len() % 2 == 0
                && tiles.len() / 2 == (w * h) as usize
                && unsafe { gfx_part(tex, x, y, w, h, tiles.as_ptr()) }
        }
        Fill::Drop => {
            // SAFETY: as above; unknown numbers are fine
            unsafe { gfx_forget(tex) };
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::slice::from_raw_parts;
    use ft_draw::{Rect, Rgba};
    use std::cell::RefCell;

    /// What the C side was asked to do
    #[derive(Default)]
    struct Fake {
        said: Vec<String>,
        /// Orders of the upper and the lower list of the last frame
        orders: [Option<Vec<GfxCmd>>; 2],
        looks: Vec<(*const GfxLook, [[f32; 3]; 2])>,
        busy: bool,
        /// The chip has not come back, the last time first: is it over?
        lost: Vec<bool>,
        back: bool,
    }
    thread_local!(static FAKE: RefCell<Fake> = RefCell::default());
    fn said() -> Vec<String> {
        FAKE.with_borrow_mut(|f| core::mem::take(&mut f.said))
    }
    fn say(s: String) -> bool {
        FAKE.with_borrow_mut(|f| f.said.push(s));
        true
    }
    #[no_mangle]
    extern "C" fn gfx_open() -> bool {
        true
    }
    #[no_mangle]
    extern "C" fn gfx_close() {}
    #[no_mangle]
    extern "C" fn gfx_pause() {}
    #[no_mangle]
    unsafe extern "C" fn gfx_begin(top: *const GfxList, low: *const GfxList, depth: f32, _: bool) -> bool {
        FAKE.with_borrow_mut(|f| {
            if f.busy {
                return false;
            }
            f.orders = [top, low].map(|l| Some(l.as_ref()?).map(|l| from_raw_parts(l.cmds, l.n[1] as usize).to_vec()));
            f.looks.clear();
            for l in [top, low].into_iter().filter_map(|l| l.as_ref()) {
                f.looks.extend(from_raw_parts(l.looks, l.n[4] as usize).iter().map(|k| (*k, (**k).at)));
            }
            f.said.push(format!("draw {} {} {depth}", !top.is_null() as u8, !low.is_null() as u8));
            true
        })
    }
    #[no_mangle]
    extern "C" fn gfx_group(group: u32, _: *const u8, _: u32, _: *const GfxEntry, n: u32) -> bool {
        say(format!("group {group}")) && n > 0
    }
    #[no_mangle]
    extern "C" fn gfx_room(len: u32) -> *mut u8 {
        say(format!("room {len}"));
        Box::leak(vec![0u8; 64].into_boxed_slice()).as_mut_ptr()
    }
    #[no_mangle]
    extern "C" fn gfx_no_room(_: *mut u8) {
        say("no room".into());
    }
    #[no_mangle]
    extern "C" fn gfx_ready(mem: *mut u8, len: u32, _: *const GfxEntry, n: u32) -> *mut c_void {
        say(format!("ready {len} {n}"));
        mem.cast()
    }
    #[no_mangle]
    extern "C" fn gfx_unready(_: *mut c_void) {
        say("unready".into());
    }
    #[no_mangle]
    extern "C" fn gfx_place(group: u32, _: *mut c_void) -> bool {
        say(format!("place {group}"))
    }
    #[no_mangle]
    extern "C" fn gfx_drop(group: u32) {
        say(format!("drop {group}"));
    }
    #[no_mangle]
    extern "C" fn gfx_letters(tex: u32, _: u32, _: u32, _: u32, _: u32, _: *const u8) -> bool {
        say(format!("letters {tex}"))
    }
    #[no_mangle]
    extern "C" fn gfx_cover(tex: u32, side: u32, _: *const u8) -> bool {
        say(format!("cover {tex} {side}"))
    }
    #[no_mangle]
    extern "C" fn gfx_swap(a: u32, b: u32) {
        say(format!("swap {a} {b}"));
    }
    #[no_mangle]
    extern "C" fn gfx_make(tex: u32, w: u32, h: u32, clear: bool, smooth: bool) -> bool {
        say(format!("make {tex} {w} {h} {} {}", clear as u8, smooth as u8))
    }
    #[no_mangle]
    extern "C" fn gfx_part(tex: u32, x: u32, y: u32, w: u32, h: u32, _: *const u8) -> bool {
        say(format!("part {tex} {x} {y} {w} {h}"))
    }
    #[no_mangle]
    extern "C" fn gfx_borrow(tex: u32, _: u32, _: u32, _: *const u16) -> bool {
        say(format!("borrow {tex}"))
    }
    #[no_mangle]
    extern "C" fn gfx_forget(tex: u32) {
        say(format!("forget {tex}"));
    }
    #[no_mangle]
    extern "C" fn gfx_end(_: *mut GfxTimes) {}
    #[no_mangle]
    unsafe extern "C" fn gfx_lost(what: *mut GfxLost) -> bool {
        let lost = FAKE.with_borrow_mut(|f| f.lost.pop());
        lost.inspect(|over| what.write(GfxLost { words: WORDS.as_ptr(), n: 3, over: *over })).is_some()
    }
    #[no_mangle]
    extern "C" fn gfx_busy() -> u32 {
        1 << 31
    }
    #[no_mangle]
    extern "C" fn gfx_back() -> bool {
        FAKE.with_borrow(|f| f.back)
    }
    #[no_mangle]
    unsafe extern "C" fn gfx_by_hand(top: *const GfxList, low: *const GfxList) {
        say(format!("by hand {} {}", (*top).n[1], (*low).n[1]));
    }
    #[no_mangle]
    extern "C" fn gfx_try_again() {
        say("try again".into());
    }
    #[no_mangle]
    extern "C" fn gfx_pretend(_: i32) {}
    static WORDS: [u32; 3] = [1, 2, 3];

    const NONE: Fresh = Fresh { top: false, bottom: false };
    fn cover(tex: Tex, side: usize) -> Upload {
        Upload { tex, what: Fill::Tiles(alloc::sync::Arc::new(vec![0; 2 * side * side])) }
    }
    fn letters(n: usize) -> Upload {
        Upload { tex: Tex::letters(0), what: Fill::Letters { x: 0, y: 0, w: 4, h: 4, rows: vec![0; n] } }
    }
    /// No test of the cameras runs beside it.
    struct Alone(Gfx, #[allow(dead_code)] std::sync::MutexGuard<'static, ()>);
    impl core::ops::Deref for Alone {
        type Target = Gfx;
        fn deref(&self) -> &Gfx {
            &self.0
        }
    }
    impl core::ops::DerefMut for Alone {
        fn deref_mut(&mut self) -> &mut Gfx {
            &mut self.0
        }
    }
    /// After the first frame, which draws everything
    fn started(l: &List) -> Alone {
        let alone = eye::tests::alone();
        let mut g = Gfx::open(0).unwrap();
        assert!(g.frame(l, l, NONE, 0.0).drawn);
        assert_eq!(said(), ["draw 1 1 0"]);
        Alone(g, alone)
    }
    #[test]
    fn only_what_changed_is_drawn() {
        let l = List::default();
        let mut g = started(&l);
        assert_eq!(g.frame(&l, &l, NONE, 0.0), Done::default());
        g.frame(&l, &l, Fresh { top: false, bottom: true }, 0.0);
        assert_eq!(said(), ["draw 0 1 0"]);
        // the slider: a hair above nothing is nothing, small steps are not worth a picture
        let steps = [(0.02, 0), (0.5, 1), (0.51, 0), (0.52, 1), (0.02, 1), (0.03, 0), (0.0, 1), (0.03, 0), (1.5, 1)];
        for (depth, n) in steps {
            g.frame(&l, &l, NONE, depth);
            assert_eq!(said().len(), n, "{depth}");
        }
        g.redraw();
        g.frame(&l, &l, NONE, 1.0);
        assert_eq!(said(), ["draw 1 1 1"]);
    }
    #[test]
    fn a_file_in_the_memory_of_the_chip_is_not_copied() {
        let l = List::default();
        let mut g = started(&l);
        let file = |ready: bool| {
            let mut c = Chips::new(5).unwrap();
            c.bytes_mut()[4] = 7;
            if ready {
                c.ready(&[]);
                assert!((c.bytes().len(), c.bytes_mut().len()) == (5, 0));
            }
            c
        };
        g.groups(vec![(2, Group { data: Box::new(file(true)), entries: vec![] })], vec![]);
        g.frame(&l, &l, NONE, 0.0);
        assert_eq!(said(), ["room 5", "ready 5 0", "draw 0 0 0", "place 2"]);
        // nobody has wanted them after all
        drop(file(true));
        drop(file(false));
        assert_eq!(said(), ["room 5", "ready 5 0", "unready", "room 5", "no room"]);
    }
    #[test]
    fn new_pictures_come_in_turns() {
        let mut l = List::default();
        for slot in 0..6 {
            l.stretch(&sprite(Tex::sleeve(slot)), Rect::new(0., 0., 50., 50.), Rgba::WHITE, 0.0);
        }
        let mut g = started(&l);
        g.uploads((0..6).map(|i| cover(Tex::sleeve(i), 128)).collect());
        // newer contents for the same place, and letters, which never wait
        g.uploads(vec![cover(Tex::sleeve(1), 128), letters(16), letters(15)]);
        g.groups(vec![(2, Group { data: Box::new(vec![]), entries: vec![] })], vec![7]);
        let done = g.frame(&l, &l, NONE, 0.0);
        assert_eq!((done.again, done.refused), (true, 2), "a group without entries and letters that are too few");
        let sent = [
            "draw 1 1 0",
            "drop 7",
            "group 2",
            "letters 1",
            "cover 32 128",
            "cover 34 128",
            "cover 35 128",
            "cover 36 128",
        ];
        assert_eq!(said(), sent);
        // the two that wait do not show what was there before
        let drawn = || FAKE.with_borrow(|f| f.orders[0].as_ref().unwrap().iter().map(|c| c.tex).collect::<Vec<_>>());
        assert_eq!(drawn(), [32, 34, 35, 36]);
        assert!(!g.frame(&l, &l, NONE, 0.0).again);
        assert_eq!(said(), ["draw 1 1 0", "cover 37 128", "cover 33 128"]);
        assert_eq!(drawn().len(), 6);
        assert!(!g.frame(&l, &l, NONE, 0.0).drawn);
        // letters for one screen are no news for the other, whose letters are on the same page
        l.stretch(&sprite(Tex::letters(0)), Rect::new(0., 0., 50., 50.), Rgba::WHITE, 0.0);
        g.uploads(vec![letters(16)]);
        g.frame(&l, &l, Fresh { top: false, bottom: true }, 0.0);
        assert_eq!(said(), ["draw 0 1 0", "letters 1"]);
    }
    #[test]
    fn nothing_is_lost_while_others_have_the_screen() {
        let l = List::default();
        let mut g = started(&l);
        g.uploads(vec![cover(Tex::COVER, 256)]);
        FAKE.with_borrow_mut(|f| f.busy = true);
        assert_eq!(g.frame(&l, &l, NONE, 0.0), Done { again: true, ..Done::default() });
        FAKE.with_borrow_mut(|f| f.busy = false);
        g.frame(&l, &l, NONE, 0.0);
        assert_eq!(said(), ["draw 0 0 0", "cover 16 256"], "no list shows it");
    }
    #[test]
    fn a_chip_that_stops_is_told_and_gets_nothing_more() {
        let mut l = List::default();
        l.rect(Rect::new(0., 0., 9., 9.), Rgba::WHITE, 0.0);
        let mut g = started(&l);
        assert!(g.lost().is_none());
        g.redraw();
        FAKE.with_borrow_mut(|f| (f.busy, f.lost) = (true, vec![true, false]));
        assert!(g.frame(&l, &l, NONE, 0.0).again, "nothing is forgotten");
        assert!(matches!(g.lost(), Some(Lost { words: &[1, 2, 3], over: false })));
        assert!(g.frame(&l, &l, NONE, 0.0).again, "one more try");
        assert!(g.lost().unwrap().over && g.lost().is_none());
        g.uploads(vec![letters(16)]);
        assert_eq!(g.frame(&l, &l, NONE, 0.0), Done::default());
        assert!(said().is_empty());
        g.by_hand(&l, &List::default());
        assert_eq!(said(), ["letters 1", "by hand 1 0"], "the chip is still away");
        // back from HOME, and it is still away
        g.try_again();
        FAKE.with_borrow_mut(|f| f.lost = vec![true]);
        assert!(g.frame(&l, &l, NONE, 0.0).again && g.lost().unwrap().over);
        assert_eq!(g.frame(&l, &l, NONE, 0.0), Done::default());
        assert_eq!(said(), ["try again"]);
        // minutes later it has come back by itself, and both screens are drawn anew
        FAKE.with_borrow_mut(|f| (f.busy, f.back) = (false, true));
        assert!(g.frame(&l, &l, NONE, 0.0).drawn);
        assert_eq!(said(), ["try again", "draw 1 1 0"]);
    }
    #[test]
    fn what_a_chip_stopped_at_is_left_out_the_next_time() {
        let _alone = eye::tests::alone();
        let both = Fresh { top: true, bottom: true };
        let square = Rect::new(0., 0., 50., 50.);
        let mut plain = List::default();
        plain.rect(square, Rgba::WHITE, 0.0);
        plain.stretch(&sprite(Tex::letters(7)), square, Rgba::WHITE, 0.0);
        let mut rich = List::default();
        rich.rect(square, Rgba::WHITE, 0.0);
        rich.stretch(&sprite(Tex::letters(7)), square, Rgba::WHITE, 0.0);
        rich.stretch(&sprite(Tex::COVER), square, Rgba::WHITE, 0.0);
        rich.stretch(&sprite(Tex(0x103)), square, Rgba::WHITE, 0.0);
        rich.cameras.push(Camera {
            view: Mat::moved(0.0, 0.0, 0.0),
            fov: 1.0,
            near: 1.0,
            far: 9.0,
            glass: 5.0,
            eyes: 0.1,
        });
        rich.cmds.push(Cmd::Camera(0));
        rich.cmds.push(Cmd::Mesh { mesh: Tex(0x102), part: 0, tex: Tex::NONE, look: 0, at: 0, tint: [255; 4] });
        let ops = |g: &mut Gfx, l: &List| {
            assert!(g.frame(l, l, both, 1.0).drawn);
            FAKE.with_borrow(|f| f.orders[0].as_ref().unwrap().iter().map(|c| (c.op, c.tex)).collect::<Vec<_>>())
        };
        let all = [(0, 0), (0, 8), (0, 16), (0, 0x103), (2, 0), (3, 0)];
        for (how, n, deep) in [(0, 6, 1), (FLAT, 4, 0), (BARE, 2, 0)] {
            let mut g = Gfx::open(how).unwrap();
            assert_eq!(ops(&mut g, &rich), all[..n]);
            assert_eq!(said(), [format!("draw 1 1 {deep}")]);
        }

        // at the first picture of all, plain or not
        let stops = |first: &[(&List, u32)], how: u8| {
            let mut g = Gfx::open(how).unwrap();
            for (l, n) in first {
                (0..*n).for_each(|_| assert!(g.frame(l, l, both, 0.0).drawn));
            }
            said();
            [false, true].map(|again| g.plainer(again))
        };
        assert_eq!(stops(&[(&plain, 1)], 0), [BARE, BARE]);
        assert_eq!(stops(&[(&rich, 1)], 0), [FLAT, FLAT]);
        assert_eq!(
            stops(&[(&plain, 1000), (&rich, 1)], 0),
            [FLAT, FLAT],
            "the first solid thing after an hour of lists"
        );
        assert_eq!(stops(&[(&rich, 1)], FLAT), [BARE, BARE], "it was not the solid things");
        assert_eq!(stops(&[(&rich, 1)], BARE), [BARE, BARE], "nothing is left to leave out");
        // after hours: once it is chance
        assert_eq!(stops(&[(&rich, 1000)], 0), [0, FLAT]);
        assert_eq!(stops(&[(&rich, 1000), (&plain, 1)], 0), [0, BARE]);
        assert_eq!(stops(&[(&rich, 1000)], FLAT), [FLAT, BARE]);
    }
    #[test]
    fn a_new_song_changes_the_cover_without_a_gap() {
        let mut l = List::default();
        l.stretch(&sprite(Tex::COVER), Rect::new(0., 0., 50., 50.), Rgba::WHITE, 0.0);
        let mut g = started(&l);
        let same = |tex, u: &Upload| {
            let Fill::Tiles(d) = &u.what else { panic!() };
            Upload { tex, what: Fill::Tiles(d.clone()) }
        };
        let [a, b, c] = [(); 3].map(|_| cover(Tex::COVER, 256));
        g.uploads(vec![same(Tex::COVER, &a)]);
        g.frame(&l, &List::default(), NONE, 0.0);
        assert_eq!(said(), ["draw 1 0 0", "cover 16 256"], "the lower screen does not show it");
        g.uploads(vec![same(Tex::COVER_OLD, &a), same(Tex::COVER, &b)]);
        let done = g.frame(&l, &l, NONE, 0.0);
        assert_eq!(said(), ["draw 1 1 0", "swap 16 17", "cover 16 256"]);
        assert!(!done.again && FAKE.with_borrow(|f| f.orders[0].as_ref().unwrap().len()) == 1);
        // alone it must not touch the present one; and what lies there has been another one since
        g.uploads(vec![same(Tex::COVER_OLD, &b)]);
        g.frame(&l, &l, NONE, 0.0);
        g.uploads(vec![same(Tex::COVER_OLD, &a), same(Tex::COVER, &c)]);
        assert!(g.frame(&l, &l, NONE, 0.0).again);
        assert_eq!(said(), ["draw 0 0 0", "cover 17 256", "draw 1 1 0", "cover 17 256"]);
    }
    #[test]
    fn what_a_page_paints() {
        let l = List::default();
        let mut g = started(&l);
        let make = |i| Upload { tex: Tex::page(i), what: Fill::Make { w: 64, h: 32, clear: true, smooth: false } };
        let part =
            |i, x, n: usize| Upload { tex: Tex::page(i), what: Fill::Part { x, y: 0, w: 8, h: 16, tiles: vec![0; n] } };
        let gone = |i| Upload { tex: Tex::page(i), what: Fill::Drop };
        g.uploads(vec![cover(Tex::page(1), 8), make(0), part(0, 0, 256), part(0, 8, 256), part(0, 8, 254), gone(1)]);
        g.uploads(vec![part(0, 16, 257)]);
        assert_eq!(g.frame(&l, &l, NONE, 0.0).refused, 2, "short or trailing byte");
        let sent = ["draw 0 0 0", "make 96 64 32 1 0", "part 96 0 0 8 16", "part 96 8 0 8 16", "forget 97"];
        assert_eq!(said(), sent, "and nothing for what is dropped");
        // nobody takes anything over: it does not pile up
        FAKE.with_borrow_mut(|f| f.busy = true);
        for _ in 0..100 {
            g.uploads(vec![part(0, 0, 256), part(0, 8, 256), letters(16)]);
            g.frame(&l, &l, NONE, 0.0);
        }
        assert_eq!(g.quick.len(), 3);
        g.uploads(vec![gone(0), make(0), part(0, 16, 256)]);
        FAKE.with_borrow_mut(|f| f.busy = false);
        g.frame(&l, &l, NONE, 0.0);
        assert_eq!(said(), ["draw 0 0 0", "letters 1", "make 96 64 32 1 0", "part 96 16 0 8 16"]);
    }
    fn sprite(tex: Tex) -> ft_draw::Sprite {
        ft_draw::Sprite { tex, x: 0, y: 0, w: 8, h: 8, scale: 1 }
    }
    #[test]
    fn orders_as_the_c_side_reads_them() {
        let mesh = Cmd::Mesh { mesh: Tex(0x102), part: 1, tex: Tex(0x103), look: 4, at: 5, tint: [6, 7, 8, 9] };
        let orders = [
            (Cmd::Tris { tex: Tex(3), blend: ft_draw::Blend::Multiply, first: 6, count: 9 }, (0, 3, 3, [6, 9, 0])),
            (Cmd::Clip(None), (1, 0, 0, [0, 240 << 16 | 400, 0])),
            (Cmd::Clip(Some(Rect::new(1., 2., 30., 40.))), (1, 0, 0, [2 << 16 | 1, 42 << 16 | 31, 0])),
            (Cmd::Camera(2), (2, 0, 0, [2, 0, 0])),
            (mesh, (3, 1, 0x103, [4 << 16 | 0x102, 5, 0x09080706])),
        ];
        for (c, want) in orders {
            let g = translate(&c, &[]).unwrap();
            assert_eq!((g.op, g.how, g.tex, g.rest), want);
        }
    }
    #[test]
    fn moving_the_light_reuses_the_table_allocation() {
        let mut l = List::default();
        let mut g = started(&l);
        l.looks.push(Look::PAINTED);
        g.work_out_looks(&[&l]);
        let first = core::ptr::from_ref(&*g.looks[0].chip);
        l.looks[0].key = [0.0, 1.0, 0.0];
        g.work_out_looks(&[&l]);
        assert_eq!(first, core::ptr::from_ref(&*g.looks[0].chip));
        l.looks.push(Look::PAINTED);
        g.work_out_looks(&[&l]);
        assert_eq!(g.looks.len(), 2);
        assert_eq!(g.looks[0].chip.tables, g.looks[1].chip.tables);
        for _ in 0..100 {
            g.work_out_looks(&[]);
        }
        l.looks.truncate(1);
        l.looks[0].power += 1.0;
        g.work_out_looks(&[&l]);
        assert_eq!(g.looks.len(), 1);
        assert_eq!(g.looks[0].chip.tables, l.looks[0].tables());
    }
    #[test]
    fn looks_are_kept() {
        let mut l = List::default();
        let mut g = started(&l);
        let mut show = |looks: &[Look]| {
            l.looks = looks.to_vec();
            g.frame(&l, &l, Fresh { top: true, bottom: false }, 0.0);
            FAKE.with_borrow(|f| f.looks.clone())
        };
        let dull = Look { shine: 0.1, power: 5.0, ..Look::PAINTED };
        let first = show(&[Look::PAINTED, dull]);
        assert_eq!(show(&[dull, Look::PAINTED]), [first[1], first[0]]);
        let turned = Look { key: [0.0, 0.0, 9.0], ..Look::PAINTED };
        assert_eq!(show(&[turned])[0].1[0], [0.0, 0.0, 1.0]);
        // its tables took the place of the old one's, so that nothing piles up while a light moves
        for i in 0..50 {
            show(&[Look { key: [i as f32, 1.0, 1.0], ..Look::PAINTED }]);
        }
        assert_eq!(g.looks.len(), 2);
        let chip = Look::PAINTED.chip();
        assert_eq!(known(&Look::PAINTED, Look::PAINTED.tables()).tables, [chip.highlight, chip.mirror]);
    }
}
