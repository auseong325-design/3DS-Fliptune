// SPDX-License-Identifier: MIT
//! Optional Windows UI test. Only the encrypted transport uses the pipes.
extern crate std;
use super::{native::Tls, tests, *};
use std::{
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

unsafe extern "C" fn random(ptr: *mut u8, n: usize) -> i32 {
    // TLS owns this writable output buffer for the duration of the callback.
    let bytes = unsafe { core::slice::from_raw_parts_mut(ptr, n) };
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(bytes)).is_ok() {
        0
    } else {
        -1
    }
}

#[test]
#[ignore]
fn long_desktop() {
    let mut pc = Command::new("dotnet.exe")
        .arg(std::env::var("FT_DESKTOP").unwrap())
        .arg(std::env::var("FT_PICTURES").unwrap())
        .arg("--ctr")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut send = pc.stdin.take().unwrap();
    let mut recv = pc.stdout.take().unwrap();
    let mut len = [0; 4];
    recv.read_exact(&mut len).unwrap();
    let n = u32::from_le_bytes(len) as usize;
    assert!(n <= 1604);
    let mut data = alloc::vec![0;n];
    recv.read_exact(&mut data).unwrap();
    let card = tests::card();
    card.put(CTR_PAIR, data);
    let pair = Pairing::read(&card).unwrap();
    let (fd, mut stream) = UnixStream::pair().unwrap();
    let mut reverse = stream.try_clone().unwrap();
    let tx = thread::spawn(move || {
        let mut buf = [0; 16384];
        while let Ok(n) = stream.read(&mut buf) {
            if n == 0 || send.write_all(&buf[..n]).and_then(|_| send.flush()).is_err() {
                break;
            }
        }
    });
    let rx = thread::spawn(move || {
        let _ = std::io::copy(&mut recv, &mut reverse);
        let _ = reverse.shutdown(std::net::Shutdown::Write);
    });
    fd.set_nonblocking(true).unwrap();
    // The socket outlives the TLS context and belongs to this thread alone.
    let tls = unsafe { Tls::open(fd.as_raw_fd(), &pair, random) }.unwrap();
    let mut player = tests::Stub { new_model: true, ..Default::default() };
    let mut link = Link::new(tls, &card, &mut player, &pair, Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, 0).unwrap();
    let start = Instant::now();
    while link.view().end.is_none() && start.elapsed().as_secs() < 90 {
        if let Step::Wait(ms) = link.step(start.elapsed().as_millis() as u64) {
            thread::sleep(Duration::from_millis(ms as u64));
        }
    }
    drop(link);
    drop(fd);
    tx.join().unwrap();
    rx.join().unwrap();
    assert!(pc.wait().unwrap().success());
    assert!(player.calls > 0);
    assert_eq!(player.notes, 1);
    assert_ne!(player.received & 1, 0);
}
