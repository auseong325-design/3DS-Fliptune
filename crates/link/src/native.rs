// SPDX-License-Identifier: MIT
//! The fd belongs to the network page, including during handshake and shutdown.
use super::{Error, Pairing, Res, Wire};
use core::{ffi::c_void, ptr::NonNull};

pub type Random = unsafe extern "C" fn(*mut u8, usize) -> i32;
unsafe extern "C" {
    fn ft_tls_open(fd: i32, der: *const u8, n: usize, random: Random) -> *mut c_void;
    fn ft_tls_free(p: *mut c_void);
    fn ft_tls_step(p: *mut c_void) -> i32;
    fn ft_tls_send(p: *mut c_void, data: *const u8, n: usize) -> i32;
    fn ft_tls_recv(p: *mut c_void, data: *mut u8, n: usize) -> i32;
}
pub struct Tls(NonNull<c_void>);
fn count(rc: i32) -> Res<usize> {
    usize::try_from(rc).map_err(|_| Error::Io(rc))
}
impl Tls {
    /// # Safety
    /// Keep fd exclusively open and nonblocking until drop. The callback must
    /// fill the entire request from a system CSPRNG, returning zero on success.
    pub unsafe fn open(fd: i32, pair: &Pairing, random: Random) -> Res<Self> {
        // SAFETY: same socket and RNG lifetime as the caller promises.
        unsafe { Self::pinned(fd, pair.certificate(), random) }
    }
    /// The enrollment transport checks the complete presented certificate
    /// using the identical mbed TLS policy as an existing registration.
    /// # Safety
    /// As for open, the nonblocking socket and CSPRNG outlive this object.
    pub unsafe fn pinned(fd: i32, der: &[u8], random: Random) -> Res<Self> {
        // The library takes its own copy and retains only fd and callback.
        let t = unsafe { ft_tls_open(fd, der.as_ptr(), der.len(), random) };
        NonNull::new(t).map(Self).ok_or(Error::Bad("TLS setup"))
    }
}
impl Drop for Tls {
    fn drop(&mut self) {
        // Exclusive allocation returned by ft_tls_open.
        unsafe { ft_tls_free(self.0.as_ptr()) }
    }
}
impl Wire for Tls {
    fn handshake(&mut self) -> Res<bool> {
        // Non-null until drop, with exclusive access throughout.
        count(unsafe { ft_tls_step(self.0.as_ptr()) }).map(|n| n == 1)
    }
    fn send(&mut self, data: &[u8]) -> Res<usize> {
        // The call borrows the slice only until it returns.
        count(unsafe { ft_tls_send(self.0.as_ptr(), data.as_ptr(), data.len()) })
    }
    fn recv(&mut self, data: &mut [u8]) -> Res<usize> {
        // The call writes at most the supplied size.
        count(unsafe { ft_tls_recv(self.0.as_ptr(), data.as_mut_ptr(), data.len()) })
    }
}
#[cfg(target_os = "horizon")]
mod ctr;
#[cfg(target_os = "horizon")]
pub use ctr::{Page, SetupPage};
