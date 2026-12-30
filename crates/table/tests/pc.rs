// SPDX-License-Identifier: MIT
//! Headless Windows loopback against the console adapter. See tools/link-test/page.sh.
#![cfg(all(target_os = "linux", feature = "pc-test"))]
extern crate std;
use ft_base::{Date, Files, Mem};
use ft_link::{native::Tls, *};
use ft_table::pc::{
    disk::{Book, Disk},
    player::Device,
    port::*,
};
use std::net::Ipv4Addr;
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
fn real_adapter() {
    let mut pc = Command::new("dotnet.exe")
        .arg(std::env::var("LINK_TEST").unwrap())
        .arg("page")
        .arg(std::fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap().trim())
        .arg("controls")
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
    let mut data = vec![0; n];
    recv.read_exact(&mut data).unwrap();
    let card = Mem::new();
    for dir in FOLDERS {
        card.make_dir(dir).unwrap();
    }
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
    let (mut desk, w) = cable();
    let clock = || Date { year: 2026, month: 12, day: 24, ..Date::default() };
    desk.cable.local.get().unwrap().title = "Fliptune".into();
    let disk = Disk { card: &card, id: pair.origin(), allowed: &|| true };
    let mut player = Device::open(w, &disk, true, clock, |_| 1234).unwrap();
    let mut link = Link::new(tls, &disk, &mut player, &pair, Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, 0).unwrap();
    let (mut changed, mut played, mut cover, mut words, mut note) = (false, false, false, false, false);
    let mut controls = 0;
    let start = Instant::now();
    while link.view().end.is_none() && start.elapsed().as_secs() < 60 {
        while let Some(n) = desk.news.take() {
            match n {
                News::Changed => changed = true,
                News::Track(path, true) => played = path == "/3ds/Fliptune/music/page.flac",
                News::Play(state, can, _, _, length, output) if controls < 8 => {
                    let key = match (controls, state, can, length, output) {
                        (0, 0, 0, 0, 31) => Key::Volume(1),
                        (1, 0, 0, 0, 34) => Key::Mute,
                        (2, 0, 0, 0, 162) => Key::Volume(-1),
                        (3, 3, 14, 0, 31) => Key::Play,
                        (4, 1, 15, 122000, 31) => Key::Pause,
                        (5, 2, 15, 122000, 31) => Key::Seek(8000),
                        (6, 2, 15, 120000, 31) => Key::Next,
                        (7, 1, 15, 121000, 31) => Key::Previous,
                        other => panic!("unexpected PC response: {other:?}"),
                    };
                    assert!(desk.keys.put(key).is_ok());
                    controls += 1;
                }
                News::Song(_, _, _, _) | News::Lyrics(_) | News::Cover(_) if controls < 8 => {
                    panic!("received unrequested PC metadata")
                }
                News::Song(_, title, _, _) => {
                    assert_eq!(title,"노래");
                    assert!(desk.keys.put(Key::Seek(8765)).is_ok());
                }
                News::Cover(b) => cover = b.len() == 96 * 96 * 2,
                News::Lyrics(lines) => words = lines.len() == 2,
                News::Note(_, saved) => note = saved,
                _ => {}
            }
        }
        if let Step::Wait(ms) = link.step(start.elapsed().as_millis() as u64) {
            thread::sleep(Duration::from_millis(ms as u64));
        }
    }
    drop(link);
    drop(fd);
    if start.elapsed().as_secs() >= 60 {
        let _ = pc.kill();
    }
    tx.join().unwrap();
    rx.join().unwrap();
    assert!(pc.wait().unwrap().success());
    assert_eq!(controls, 8);
    assert!(changed && played && cover && words && note, "{changed} {played} {cover} {words} {note}");
    assert_eq!(Book::load(&card, clock()).unwrap().resume.unwrap().at, 6789);
}
