// SPDX-License-Identifier: MIT
//! Takes the still of each film as the page of films does, with the real decoder, and writes it as OUT/name.ppm:
//!     film-stills OUT [old] FILE...
use ft_base::{Date, Error, Mem, Res};
use ft_view::work::{Bench, Go, Lens, Shot};
use std::ffi::{c_int, c_void};
use std::io::Write;

#[repr(C)]
struct Planes {
    plane: [*const u8; 3],
    stride: [c_int; 3],
    size: [c_int; 2],
    full: c_int,
    bt709: c_int,
    pts: i64,
}
#[link(name = "ftvideo", kind = "static")]
extern "C" {
    fn ftv_open(codec: u32, w: c_int, h: c_int, extra: *const u8, len: c_int) -> *mut c_void;
    fn ftv_send(v: *mut c_void, data: *const u8, len: c_int, pts: i64) -> c_int;
    fn ftv_receive(v: *mut c_void, to: *mut Planes) -> c_int;
    fn ftv_flush(v: *mut c_void);
    fn ftv_close(v: *mut c_void);
}
struct Eye(*mut c_void, Planes);
unsafe impl Send for Eye {}
impl Lens for Eye {
    fn open(&mut self, kind: u32, w: u16, h: u16, extra: &[u8]) -> Res<()> {
        self.0 = unsafe { ftv_open(kind, w as c_int, h as c_int, extra.as_ptr(), extra.len() as c_int) };
        if self.0.is_null() { Err(Error::NoMemory) } else { Ok(()) }
    }
    fn send(&mut self, data: &[u8]) -> Res<()> {
        let p = if data.is_empty() { std::ptr::null() } else { data.as_ptr() };
        if unsafe { ftv_send(self.0, p, data.len() as c_int, 0) } > 0 { Ok(()) } else { Err(Error::Bad("packet")) }
    }
    fn next(&mut self) -> Res<Option<Shot>> {
        match unsafe { ftv_receive(self.0, &mut self.1) } {
            1 => Ok(Some(Shot {
                w: self.1.size[0] as u16,
                h: self.1.size[1] as u16,
                full: self.1.full != 0,
                bt709: self.1.bt709 != 0,
            })),
            0 => Ok(None),
            _ => Err(Error::Bad("picture")),
        }
    }
    fn row(&self, plane: usize, y: usize) -> &[u8] {
        let half = (plane > 0) as usize;
        let [w, h] = self.1.size.map(|n| (n as usize + half) >> half);
        assert!(y < h);
        unsafe {
            let at = self.1.plane[plane].offset(y as isize * self.1.stride[plane] as isize);
            std::slice::from_raw_parts(at, w)
        }
    }
    fn flush(&mut self) {
        unsafe { ftv_flush(self.0) }
    }
}
impl Drop for Eye {
    fn drop(&mut self) {
        unsafe { ftv_close(self.0) }
    }
}
fn main() {
    let mut args = std::env::args().skip(1).peekable();
    let out = args.next().unwrap();
    let old = args.next_if(|a| a == "old").is_some();
    for file in args {
        let name = file.rsplit('/').next().unwrap().to_string();
        let disk = Mem::new();
        disk.put(&file, std::fs::read(&file).unwrap());
        let (work, answer) = ft_table::film::still(&file, !old);
        let lens = || Some(Box::new(Eye(std::ptr::null_mut(), unsafe { std::mem::zeroed() })) as Box<dyn Lens>);
        let (mut steps, mut most, begin) = (0, 0, std::time::Instant::now());
        loop {
            let b = Bench::new(&disk, (true, false), Date::default(), 0, false).lending(&lens);
            let since = std::time::Instant::now();
            let go = work.step(&b);
            (steps, most) = (steps + 1, most.max(since.elapsed().as_micros()));
            if go == Go::Over {
                break;
            }
        }
        let time = begin.elapsed().as_micros();
        match answer() {
            Some((w, h, points)) => {
                println!("{name}: {w}x{h}, {steps} steps, {time} us, the longest {most} us");
                let mut f = std::fs::File::create(format!("{out}/{name}.ppm")).unwrap();
                let rgb = |p: u16| [(p >> 11 << 3) as u8, (p >> 5 << 2) as u8, (p << 3) as u8];
                write!(f, "P6 {w} {h} 255\n").unwrap();
                f.write_all(&points.into_iter().flat_map(rgb).collect::<Vec<u8>>()).unwrap();
            }
            None => println!("{name}: none, {steps} steps, {time} us"),
        }
    }
}
