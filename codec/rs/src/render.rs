// SPDX-License-Identifier: GPL-3.0-only
//! Computed music: `codec/render` behind the engine's `Decoder`.
use super::*;
#[cfg(ft_render)]
use ft_media::render::Whole;
pub const AVAILABLE: bool = cfg!(ft_render);

#[cfg(not(ft_render))]
pub(super) fn decoder(_: &Stream) -> Res<Box<dyn Decoder>> {
    Err(Error::Unsupported("built without computed music"))
}
#[cfg(ft_render)]
pub(super) fn decoder(s: &Stream) -> Res<Box<dyn Decoder>> {
    Ok(Box::new(linked::Render::open(s)?))
}

#[cfg(ft_render)]
mod linked {
    use super::*;
    use alloc::{sync::Arc, vec::Vec};
    use core::alloc::Layout;
    use core::ffi::{c_char, c_int, c_void, CStr};
    use core::ptr::{null_mut, NonNull};
    use core::sync::atomic::{AtomicBool, Ordering};
    use ft_base::{room, Source};
    use ft_media::render::{names, Beside};

    #[repr(C)]
    struct Info {
        frames: u64,
        songs: u32,
        loops: u32,
        tags: [[u8; 96]; 3],
    }
    #[repr(C)]
    struct Options {
        user: *mut c_void,
        name: *const c_char,
        open: Option<unsafe extern "C" fn(*mut c_void, *const c_char, *mut u32) -> c_int>,
        read: Option<unsafe extern "C" fn(*mut c_void, c_int, u32, *mut c_void, u32) -> c_int>,
        resize: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, usize, usize) -> *mut c_void>,
        budget: usize,
        why: *mut c_int,
        cancelled: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
        cancel_user: *mut c_void,
    }
    extern "C" {
        fn rnd_open_with(kind: c_int, p: *const u8, len: usize, song: u32, rate: u32, o: *const Options)
            -> *mut c_void;
        fn rnd_info(r: *const c_void) -> *const Info;
        fn rnd_approach(r: *mut c_void, at: u64, work: c_int) -> c_int;
        fn rnd_place(r: *const c_void) -> u64;
        fn rnd_read(r: *mut c_void, out: *mut i32, n: c_int) -> c_int;
        fn rnd_close(r: *mut c_void);
    }

    /// What is taken in small pieces is not asked for one by one (see `room::ask`): so much has to be free besides.
    const SMALL: usize = 512 << 10;
    /// Pieces of work in one step on the way to a place: about a second of music, some tenths of a second of the slow core
    const WORK: c_int = 16;

    // The library remembers whose turn it is. On the console Cook is the only one who calls, tests run side by side.
    fn serial<T>(call: impl FnOnce() -> T) -> T {
        static BUSY: AtomicBool = AtomicBool::new(false);
        while BUSY.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
            core::hint::spin_loop();
        }
        let x = call();
        BUSY.store(false, Ordering::Release);
        x
    }

    /// The files beside a song while it is opened
    struct Files {
        beside: Option<Arc<dyn Beside>>,
        open: Vec<Box<dyn Source>>,
        /// The card said no, which is not the fault of the song
        failed: Option<Error>,
    }
    unsafe extern "C" fn cancelled(user: *mut c_void) -> c_int {
        // The immutable Arc allocation stays alive through rnd_close, including failed seeks.
        let whole = &*user.cast::<Whole>();
        whole.beside.as_deref().is_some_and(Beside::cancelled) as c_int
    }
    // Both get the `Files` of the call of `rnd_open_with` that is going on, and names and places of the library.
    unsafe extern "C" fn open(user: *mut c_void, name: *const c_char, size: *mut u32) -> c_int {
        let files = &mut *user.cast::<Files>();
        let Some(beside) = &files.beside else { return -1 };
        let mut found = Err(Error::Missing);
        for name in names(CStr::from_ptr(name).to_bytes()) {
            found = beside.open(&name);
            if !matches!(found, Err(Error::Missing)) {
                break;
            }
        }
        match found {
            Ok(src) if files.open.len() < 64 && files.open.try_reserve(1).is_ok() => {
                let Ok(len) = u32::try_from(src.len()) else { return -1 };
                *size = len;
                files.open.push(src);
                files.open.len() as c_int - 1
            }
            Ok(_) | Err(Error::Missing) => -1,
            Err(e) => {
                files.failed = Some(e);
                -1
            }
        }
    }
    unsafe extern "C" fn read(user: *mut c_void, file: c_int, at: u32, to: *mut c_void, n: u32) -> c_int {
        let files = &mut *user.cast::<Files>();
        let Some(src) = files.open.get_mut(file as usize) else { return -1 };
        // the library does not read what it is given here before it was written
        core::ptr::write_bytes(to.cast::<u8>(), 0, n as usize);
        match src.read_full(at as u64, core::slice::from_raw_parts_mut(to.cast(), n as usize)) {
            Ok(()) => 0,
            Err(e) => {
                files.failed = Some(e);
                -1
            }
        }
    }
    /// The memory of the whole player: large pieces have a place of their own there and leave something for the others.
    unsafe extern "C" fn resize(_: *mut c_void, p: *mut c_void, old: usize, n: usize) -> *mut c_void {
        let layout = |n| Layout::from_size_align(n, 8);
        let (Ok(before), Ok(after)) = (layout(old), layout(n)) else { return null_mut() };
        match (p.is_null(), n) {
            (true, 0) => null_mut(),
            (true, _) => alloc::alloc::alloc(after).cast(),
            (false, 0) => {
                alloc::alloc::dealloc(p.cast(), before);
                null_mut()
            }
            (false, _) => alloc::alloc::realloc(p.cast(), before, n).cast(),
        }
    }

    pub struct Render {
        song: NonNull<c_void>,
        /// The song reads its bytes as long as it lives.
        _whole: Arc<Whole>,
        rate: u32,
        pos: u64,
        frames: u64,
    }
    // One owner, no ties to a thread, all calls are serialized.
    unsafe impl Send for Render {}
    impl Drop for Render {
        fn drop(&mut self) {
            // the only owner, and its bytes are still there
            serial(|| unsafe { rnd_close(self.song.as_ptr()) });
        }
    }
    impl Render {
        pub fn open(s: &Stream) -> Res<Self> {
            let whole = s.whole.clone().ok_or(Error::Bad("computed music"))?;
            let fast = ft_media::render::new_kind(whole.kind);
            if fast && !whole.beside.as_deref().is_some_and(Beside::new_console) {
                return Err(Error::TooHeavy);
            }
            room::ask(SMALL)?;
            let mut name = Vec::new();
            name.try_reserve_exact(whole.name.len() + 1).map_err(|_| Error::NoMemory)?;
            name.extend(whole.name.bytes().filter(|&c| c != 0));
            name.push(0);
            let mut files = Files { beside: whole.beside.clone(), open: Vec::new(), failed: None };
            let mut why = 0;
            let options = Options {
                user: (&raw mut files).cast(),
                name: name.as_ptr().cast(),
                open: Some(open),
                read: Some(read),
                resize: Some(resize),
                budget: 0,
                why: &mut why,
                cancelled: if fast { Some(cancelled) } else { None },
                cancel_user: Arc::as_ptr(&whole).cast_mut().cast(),
            };
            let bytes = if whole.bytes.is_empty() { core::ptr::null() } else { whole.bytes.as_ptr() };
            // `whole` lives as long as the song. The name, the file handles and `why` are only used during this call.
            let song = serial(|| unsafe {
                rnd_open_with(whole.kind.into(), bytes, whole.bytes.len(), whole.song.into(), s.rate, &options)
            });
            let Some(song) = NonNull::new(song) else {
                if fast && files.beside.as_deref().is_some_and(Beside::cancelled) {
                    return Err(Error::Stopped);
                }
                return Err(files.failed.take().unwrap_or(match why {
                    1 => Error::NoMemory,
                    2 => Error::Missing,
                    3 => Error::Unsupported("computed music"),
                    _ => Error::Bad("computed music"),
                }));
            };
            // lives as long as the song
            let frames = unsafe { (*rnd_info(song.as_ptr())).frames };
            let frames = if frames > 0 { frames } else { s.rate as u64 * 86400 };
            Ok(Self { song, _whole: whole, rate: s.rate, pos: 0, frames })
        }
    }
    /// The place that a packet names, and its frames
    fn place(p: &[u8]) -> Res<(u64, u32)> {
        let (at, n) = p.split_first_chunk().ok_or(Error::Short)?;
        Ok((u64::from_le_bytes(*at), u32::from_le_bytes(n.try_into().map_err(|_| Error::Short)?)))
    }
    impl Decoder for Render {
        fn ready(&mut self, packet: &[u8]) -> Res<bool> {
            let (at, _) = place(packet)?;
            if at == self.pos || at >= self.frames {
                return Ok(true);
            }
            // a song that nobody else has
            match serial(|| unsafe { rnd_approach(self.song.as_ptr(), at, WORK) }) {
                0 => {
                    // not where it was any more: the next wish may be to go back there
                    self.pos = unsafe { rnd_place(self.song.as_ptr()) };
                    Ok(false)
                }
                1 => {
                    self.pos = at;
                    Ok(true)
                }
                _ => Err(Error::Bad("computed music")),
            }
        }
        fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
            let (at, n) = place(packet)?;
            if at >= self.frames {
                return Ok(0);
            }
            while !self.ready(packet)? {}
            let n = (n as usize).min(out.len());
            // `out` has room for n pairs
            let got = serial(|| unsafe { rnd_read(self.song.as_ptr(), out.as_mut_ptr().cast(), n as c_int) });
            let got = usize::try_from(got).ok().filter(|&got| got <= n).ok_or(Error::Bad("computed music"))?;
            self.pos = at + got as u64;
            if (got as u64) < (n as u64).min(self.frames - at) {
                self.frames = self.pos; // silent for so long that it is over
            }
            Ok(got)
        }
        fn reached(&self) -> u64 {
            self.pos
        }
        fn rate(&self) -> u32 {
            self.rate
        }
        fn frames(&self) -> Option<u64> {
            Some(self.frames)
        }
        fn flush(&mut self) {} // every packet names its place
    }
}
