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

fn relay(
    mut send: std::process::ChildStdin,
    mut recv: std::process::ChildStdout,
) -> (UnixStream, thread::JoinHandle<()>, thread::JoinHandle<()>) {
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
    (fd, tx, rx)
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
    let send = pc.stdin.take().unwrap();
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
    let (fd, tx, rx) = relay(send, recv);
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

#[test]
#[ignore]
fn long_wireless_first_pair() {
    use alloc::format;
    for (mode, named) in [("search", false), ("qr", false), ("search", true), ("qr", true)] {
        let expected = named.then_some("별빛 작업실");
        let mut pc = Command::new("dotnet.exe")
            .arg(std::env::var("FT_DESKTOP").unwrap())
            .args([if named { "--enroll-named" } else { "--enroll" }, mode])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut recv = pc.stdout.take().unwrap();
        let mut block = |limit: usize| {
            let mut n = [0; 4];
            recv.read_exact(&mut n).unwrap();
            let len = u32::from_le_bytes(n) as usize;
            assert!((1..=limit).contains(&len));
            let mut buf = alloc::vec![0; len];
            recv.read_exact(&mut buf).unwrap();
            buf
        };
        let packet = block(MAX_OFFER);
        let mut raw = block(119);
        let qr = Invitation::parse(&raw).unwrap();
        raw.fill(0);
        let ip = qr.ip();
        let lan = Lan { ip: Ipv4Addr::new(192, 168, 123, 2), mask: Ipv4Addr::new(255, 255, 255, 0) };
        let request = if mode == "qr" { SetupRequest::Qr(qr) } else { SetupRequest::Search };
        let mut invites = Invitations::new(lan, request).unwrap();
        invites.see(ip, &packet, 0).unwrap();
        assert_eq!(invites.view.nickname(ip), expected);
        let offer = invites.choose((mode == "search").then_some(ip), 1).unwrap();
        assert_eq!(invites.view.nickname(ip), expected);
        let (fd, tx, rx) = relay(pc.stdin.take().unwrap(), recv);
        let mut nonce = [0; 16];
        // The nonce is a writable buffer. The socket outlives all session steps.
        assert_eq!(unsafe { random(nonce.as_mut_ptr(), nonce.len()) }, 0);
        let tls = unsafe { Tls::pinned(fd.as_raw_fd(), offer.certificate(), random) }.unwrap();
        let mut session = invites.start(tls, offer, nonce, 1).unwrap();
        let start = Instant::now();
        let mut approval = None;
        let mut compared = false;
        loop {
            match session.phase() {
                SetupPhase::Compare(code) => {
                    assert_eq!(mode, "search");
                    assert!(session.confirm(code));
                    compared = true;
                }
                SetupPhase::Approval(code) => approval = Some(code),
                SetupPhase::Saving => break,
                _ => {}
            }
            if let Step::Wait(delay) = session.step(start.elapsed().as_millis() as u64).unwrap() {
                thread::sleep(Duration::from_millis(delay.into()));
            }
        }
        assert_eq!(compared, mode == "search");
        let mut first = FirstPair::new(session.finish().unwrap());
        drop(fd);
        let card = tests::card();
        card.make_dir("/3ds/Fliptune/link").unwrap();
        while !first.step(&card).unwrap() {}
        let pair = Pairing::read(&card).unwrap();
        assert_eq!(pair.origin(), first.finish().unwrap().origin());
        let start_der = expected.map_or(8, |name| 9 + name.len());
        assert_eq!(pair.certificate(), &packet[start_der..]);
        let sum: String =
            hash::digest(&card.read(CTR_PAIR, 1604).unwrap()).iter().map(|b| format!("{b:02x}")).collect();
        tx.join().unwrap();
        rx.join().unwrap();
        let output = pc.wait_with_output().unwrap();
        assert!(output.status.success());
        let report = core::str::from_utf8(&output.stderr).unwrap();
        assert!(report.lines().any(|l| l == format!("CODE {:06}", approval.unwrap())));
        assert!(report.lines().any(|l| l == format!("SHA256 {sum}")));
        std::println!("{mode} (named={named}): name, TLS, comparison code and registration bytes agree with Windows");
    }
}
