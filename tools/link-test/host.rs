// SPDX-License-Identifier: MIT
extern crate std;
use crate::{
    native::Tls,
    tests::{card, Stub},
    *,
};
use std::{
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
unsafe extern "C" fn random(p: *mut u8, n: usize) -> i32 {
    // mbedTLS owns a writable n-byte output buffer for this callback.
    let bytes = unsafe { core::slice::from_raw_parts_mut(p, n) };
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(bytes)).is_ok() {
        0
    } else {
        -1
    }
}
#[test]
#[ignore]
fn long_schannel() {
    let c = card();
    let mut player = Stub::default();
    let fixture = std::fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap();
    for phase in ["other", "cut", "resume"] {
        let mut server = Command::new("dotnet.exe")
            .current_dir("../../tools/link-test")
            .arg(std::env::var("LINK_TEST").unwrap())
            .arg(phase)
            .arg(fixture.trim())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = server.stdin.take().unwrap();
        let mut output = server.stdout.take().unwrap();
        let mut len = [0; 4];
        output.read_exact(&mut len).unwrap();
        let n = word(&len) as usize;
        assert!(n <= 1604);
        let mut data = alloc::vec![0;n];
        output.read_exact(&mut data).unwrap();
        let pair = Pairing::parse(data).unwrap();
        let mut b = [0; 40];
        output.read_exact(&mut b).unwrap();
        let lan = Lan { ip: Ipv4Addr::new(192, 168, 1, 2), mask: Ipv4Addr::new(255, 255, 255, 0) };
        assert_eq!(pair.beacon(lan, Ipv4Addr::new(192, 168, 1, 3), &b), phase != "other");
        let (client, mut relay) = UnixStream::pair().unwrap();
        let mut reverse = relay.try_clone().unwrap();
        let tx = thread::spawn(move || {
            let mut buf = [0; 16384];
            while let Ok(n) = relay.read(&mut buf) {
                if n == 0 {
                    break;
                }
                input.write_all(&buf[..n]).unwrap();
                input.flush().unwrap();
            }
        });
        let rx = thread::spawn(move || {
            let mut buf = [0; 16384];
            while let Ok(n) = output.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if reverse.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
            let _ = reverse.shutdown(std::net::Shutdown::Write);
        });
        client.set_nonblocking(true).unwrap();
        // Dedicated socket, held open while the TLS context borrows the fd.
        let tls = unsafe { Tls::open(client.as_raw_fd(), &pair, random) }.unwrap();
        let mut l = Link::new(tls, &c, &mut player, &pair, Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, 0).unwrap();
        let begin = Instant::now();
        while l.view().end.is_none() && begin.elapsed().as_secs() < 40 {
            if let Step::Wait(ms) = l.step(begin.elapsed().as_millis() as u64) {
                thread::sleep(Duration::from_millis(ms as u64))
            }
        }
        let reason = l.view.end;
        let last = l.view.last;
        drop(l);
        drop(client);
        tx.join().unwrap();
        rx.join().unwrap();
        assert!(server.wait().unwrap().success(), "end {reason:?}, last {last:?}");
        if phase == "other" {
            assert_eq!(reason, Some(End::Tls));
            assert!(last.is_none());
            continue;
        }
        assert_eq!(reason, Some(End::Network));
        assert_eq!(last, Some((if phase == "cut" { 6 } else { 23 }, Status::OkStatus)));
    }
    assert_eq!(player.received, 255);
    assert_eq!(player.notes, 2);
    assert_eq!(player.calls, 5);
}
