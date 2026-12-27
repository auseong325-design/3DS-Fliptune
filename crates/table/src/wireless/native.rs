// SPDX-License-Identifier: GPL-3.0-only
//! UDS is owned by the worker. The APT thread only changes the interruption epoch.
use super::radio::{Device, Peer, Stop};
use ft_base::{Error, Res};
use ft_link::handoff::{Radio, FRAME};

extern "C" {
    fn near_open(host: bool, alias: *const u8) -> i32;
    fn near_poll() -> i32;
    fn near_send(p: *const u8, len: usize) -> i32;
    fn near_read(p: *mut u8) -> i32;
    fn near_close();
    fn sys_installed() -> bool;
    fn sys_tick() -> u64;
}

pub struct Uds(());
impl Uds {
    pub fn start(model: u8) -> (Self, Peer) {
        // Local monotonic clock. The id has no authentication purpose.
        let t = unsafe { sys_tick() };
        let id = ((t ^ (t >> 32)) as u32).wrapping_mul(0x9e3779b9).max(1);
        (Self(()), Peer { id, model: model.min(5) })
    }
}
fn status(rc: i32) -> Result<bool, Stop> {
    match rc {
        0 => Ok(false),
        1 => Ok(true),
        -2 => Err(Stop::Lost),
        -3 => Err(Stop::Third),
        -4 => Err(Stop::Memory),
        _ => Err(Stop::Wireless),
    }
}
impl Device for Uds {
    fn open(&mut self, host: bool, me: Peer) -> Result<(), Stop> {
        let mut name = me.name();
        name.push('\0');
        // The driver consumes this terminated name during the call.
        status(unsafe { near_open(host, name.as_ptr()) }).map(drop)
    }
    fn poll(&mut self) -> Result<bool, Stop> {
        // Called only after a successful open, on the same worker.
        status(unsafe { near_poll() })
    }
    fn close(&mut self) {
        // The worker calls this once before dropping the job.
        unsafe { near_close() }
    }
}
impl Radio for Uds {
    fn send(&mut self, b: &[u8]) -> Res<()> {
        // The driver copies exactly len bytes to aligned storage.
        let rc = unsafe { near_send(b.as_ptr(), b.len()) };
        if rc < 0 {
            Err(Error::Io(rc))
        } else {
            Ok(())
        }
    }
    fn receive(&mut self, b: &mut [u8; FRAME]) -> Res<usize> {
        // The driver checks the source node and caps copies at FRAME.
        let rc = unsafe { near_read(b.as_mut_ptr()) };
        usize::try_from(rc).map_err(|_| Error::Io(rc))
    }
}

pub(crate) fn homebrew() -> bool {
    // Local environment query. The instrument only replaces PC in the test 3dsx.
    unsafe { !sys_installed() }
}
