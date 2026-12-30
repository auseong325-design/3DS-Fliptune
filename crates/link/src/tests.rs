// SPDX-License-Identifier: MIT
use super::*;
use alloc::{format, vec};
use ft_base::{Mem, Mortal};
use hash::digest;
use Status::*;

#[derive(Default)]
pub(super) struct Stub {
    pub book: String,
    pub received: u32,
    pub notes: u32,
    pub key: Option<Key>,
    pub calls: u32,
    pub unsafe_write: bool,
    pub new_model: bool,
    pub at: u32,
    pub db: i8,
}
impl Player for Stub {
    fn now(&self) -> Now<'_> {
        Now {
            state: 1,
            title: "노래",
            artist: "Test",
            path: "music/track.mp3",
            ms: self.at,
            length_ms: 123000,
            db: self.db,
            ..Now::default()
        }
    }
    fn control(&mut self, c: Control) -> Reply<()> {
        self.calls += 1;
        match c {
            Control::Seek(ms) => self.at = ms,
            Control::Volume(db) => self.db = db,
            _ => {}
        }
        Ok(())
    }
    fn track(&mut self, path: &str, _play: bool) -> Reply<()> {
        assert!(path.starts_with(ROOT));
        self.calls += 1;
        Ok(())
    }
    fn theme(&mut self, _set: Option<&str>) -> Reply<&str> {
        Ok("soda")
    }
    fn is_new(&self) -> bool {
        self.new_model
    }
    fn info(&self) -> CardInfo {
        CardInfo { id: 42, counts: true, minutes: 12 }
    }
    fn record(&mut self, r: Record<'_>) -> Reply<()> {
        match r {
            Record::Owners(v) => self.book = String::from(v),
            Record::Notes(n) => self.notes += n.count() as u32,
            Record::Heard(_) => self.received |= 1,
            Record::Resume(r) => {
                self.at = r.at;
                self.received |= 2
            }
            Record::TrashPage(_) => return Err(Disk),
            Record::RecoverDrawer(_) => {}
        }
        Ok(())
    }
    fn owners(&self) -> &str {
        &self.book
    }
    fn pc(&mut self, msg: Pc<'_>) -> Receipt {
        match msg {
            Pc::Hello { .. } => self.received |= 4,
            Pc::State { .. } => self.received |= 8,
            Pc::Song { title, .. } => {
                self.received |= 16;
                if title == "노래" {
                    self.key = Some(Key::Seek(8765))
                }
            }
            Pc::Cover(bytes) => {
                if bytes.len() == 18432 {
                    self.received |= 32
                }
            }
            Pc::Lyrics(lines) => {
                if lines.count() > 0 {
                    self.received |= 64
                }
            }
            Pc::Note { .. } => {
                self.notes += 1;
                self.received |= 128
            }
            Pc::Bye => {}
        }
        Receipt::Saved
    }
    fn keeps_notes(&self) -> bool {
        true
    }
    fn key(&mut self) -> Option<Key> {
        self.key.take()
    }
    fn safe_to_write(&self) -> bool {
        !self.unsafe_write
    }
    fn modified(&self, _: &str) -> u32 {
        1234
    }
}
#[derive(Default)]
struct Pipe {
    input: Vec<u8>,
    at: usize,
    output: Vec<u8>,
    limit: usize,
    cut: bool,
    send_left: Option<usize>,
}
impl Wire for Pipe {
    fn send(&mut self, p: &[u8]) -> Res<usize> {
        let mut n = p.len().min(self.limit);
        if let Some(left) = &mut self.send_left {
            if *left == 0 {
                return Err(Error::Stopped);
            }
            n = n.min(*left);
            *left -= n;
        }
        self.output.extend_from_slice(&p[..n]);
        Ok(n)
    }
    fn recv(&mut self, p: &mut [u8]) -> Res<usize> {
        let n = p.len().min(self.limit).min(self.input.len() - self.at);
        if n == 0 && self.cut {
            return Err(Error::Stopped);
        }
        p[..n].copy_from_slice(&self.input[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}
pub(super) fn card() -> Mem {
    let c = Mem::new();
    for path in FOLDERS {
        c.make_dir(path).unwrap()
    }
    c
}
fn pair() -> Pairing {
    let mut data = vec![0; 69];
    data[..4].copy_from_slice(b"DMW1");
    let sum = digest(&data[..37]);
    data[37..].copy_from_slice(&sum);
    Pairing::parse(data).unwrap()
}
fn frame(op: u8, p: &[u8]) -> Vec<u8> {
    let mut d = vec![op, 0, p.len() as u8, (p.len() >> 8) as u8];
    d.extend(p);
    d
}
fn start<'a>(c: &'a dyn Files, p: &'a mut Stub) -> Link<'a, Pipe> {
    let w = Pipe { input: b"LINK".to_vec(), limit: 73, ..Pipe::default() };
    let mut link = Link::new(w, c, p, &pair(), Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, 0).unwrap();
    for _ in 0..3 {
        link.step(0);
    }
    assert_eq!(link.wire.output, pair().login());
    link
}
fn request(l: &mut Link<'_, Pipe>, op: u8, p: &[u8]) -> (Status, Vec<u8>) {
    l.wire.output.clear();
    l.wire.input = frame(op, p);
    l.wire.at = 0;
    for _ in 0..2000 {
        l.step(1);
        if l.state == State::Header && l.at == 0 && !l.wire.output.is_empty() {
            let (o, status) = l.view.last.unwrap();
            assert_eq!(o, op);
            let b = &l.wire.output;
            assert_eq!(b[0], op);
            assert_eq!(b[1], status as u8);
            assert_eq!(u16::from_le_bytes([b[2], b[3]]) as usize, b.len() - 4);
            return (status, b[4..].to_vec());
        }
    }
    panic!("stuck on {op}")
}
fn call(l: &mut Link<'_, Pipe>, op: u8, p: &[u8]) -> Vec<u8> {
    let (status, data) = request(l, op, p);
    assert_eq!(status, OkStatus, "op {op}");
    data
}
fn open(data: &[u8], flags: u8, path: &str) -> Vec<u8> {
    let mut p = (data.len() as u32).to_le_bytes().to_vec();
    p.push(flags);
    p.extend(digest(data));
    p.extend(path.as_bytes());
    p
}
fn begin(l: &mut Link<'_, Pipe>, p: &[u8]) -> u32 {
    let mut r = request(l, 17, p);
    for _ in 0..100 {
        if r.0 != Again {
            assert_eq!(r.0, OkStatus);
            return word(&r.1);
        }
        assert_eq!(r.1.len(), 4);
        r = request(l, 3, &[])
    }
    panic!("too many pages")
}
#[test]
fn all_requests() {
    let c = card();
    let mut player = Stub::default();
    let mut l = start(&c, &mut player);
    let data = b"abcdef";
    let path = b"music/track.mp3";
    let put = [&6u32.to_le_bytes()[..], path].concat();
    call(&mut l, 5, &put);
    call(&mut l, 6, data);
    call(&mut l, 7, &digest(data));
    assert_eq!(request(&mut l, 5, &put).0, Exists);
    assert_eq!(word(&call(&mut l, 8, path)), 6);
    assert_eq!(call(&mut l, 9, &[]), data);
    assert_eq!(call(&mut l, 10, &[]), digest(data));
    call(&mut l, 8, path);
    call(&mut l, 11, &[]);
    assert_eq!(request(&mut l, 9, &[]).0, Invalid);
    for op in [12, 13] {
        call(&mut l, op, path);
    }
    for n in 1..=10 {
        call(&mut l, 4, &[n]);
    }
    call(&mut l, 4, &[11, 7, 0, 0, 0]);
    call(&mut l, 4, &[12, 215, 255, 255, 255]);
    let info = call(&mut l, 1, &[]);
    assert_eq!(info[3], 215);
    assert_eq!(word(&info[4..]), 7);
    assert_eq!(call(&mut l, 14, b"soda"), b"soda");
    assert_eq!(call(&mut l, 14, b""), b"soda");
    assert_eq!(word(&call(&mut l, 15, &[1])[4..]), 42);
    for op in [2, 16] {
        assert!(call(&mut l, op, b"music").ends_with(b"track.mp3"))
    }
    call(&mut l, 20, b"resume=1\nat=7\nsong=music/track.mp3\n");
    assert_eq!(word(&call(&mut l, 20, b"")), 7);
    call(&mut l, 21, b"#heard 1 2026-12\ngone\t00000001\n");
    let mut note = vec![0; 16];
    note.extend(b"2026-12/1.txt\0\0\0\0");
    call(&mut l, 22, &note);
    let book = b"#sync 1\n00000022\tTest\n";
    call(&mut l, 24, book);
    assert_eq!(call(&mut l, 24, &[]), book);
    let mut hello = [0; 63];
    hello[..9].copy_from_slice(&[1, 1, 2, 0, 0, 0, 2, 1, 3]);
    assert_eq!(&call(&mut l, 23, &hello)[..4], &[1, 1, 1, 1]);
    let mut msg = [0; 63];
    msg[..10].copy_from_slice(&[6, 1, 3, 0, 0, 0, 3, 1, 0, b'a']);
    for _ in 0..2 {
        assert_eq!(&call(&mut l, 23, &msg)[..3], &[6, 1, 0])
    }
    let sum = call(&mut l, 19, path);
    assert_eq!(&sum[4..], &digest(&[&6u32.to_le_bytes()[..], data].concat()));
    call(&mut l, 18, path);
    assert_eq!(request(&mut l, 8, path).0, Disk);
    drop(l);
    assert_eq!(player.notes, 2);
    assert_eq!(player.calls, 14);
}
#[test]
fn listing() {
    let c = card();
    for i in 0..2000 {
        c.put(&format!("{ROOT}/music/{i:04}.mp3"), vec![0; 2])
    }
    c.put(&format!("{ROOT}/music/.bad"), vec![]);
    let mut p = Stub::default();
    let mut l = start(&c, &mut p);
    for op in [2, 16] {
        let mut r = request(&mut l, op, b"music");
        let mut total = 0;
        loop {
            for row in r.1.chunks(if op == 2 { 15 } else { 19 }) {
                assert_eq!(&row[row.len() - 8..], format!("{total:04}.mp3").as_bytes());
                total += 1
            }
            if r.0 != Again {
                assert_eq!(r.0, OkStatus);
                break;
            }
            r = request(&mut l, 3, &[])
        }
        assert_eq!(total, 2000)
    }
}
#[test]
fn matching() {
    let c = card();
    let mut p = Stub::default();
    let path = "music/a/file";
    let data: Vec<u8> = (0..260001).map(|i| (i / 1023) as u8).collect();
    let open = open(&data, 0, path);
    for at in [0, 2 * CHUNK] {
        let mut l = start(&c, &mut p);
        assert_eq!(begin(&mut l, &open), at as u32);
        for b in data[at..if at == 0 { CHUNK * 2 } else { data.len() }].chunks(CHUNK) {
            call(&mut l, 6, b);
        }
        if at == 0 {
            continue;
        }
        assert_eq!(word(&call(&mut l, 7, &[])), 1234);
        let mut expected = (data.len() as u32).to_le_bytes().to_vec();
        for pos in [0, (data.len() / 2 - 32768) & !511, data.len() - 65536] {
            expected.extend(&data[pos..pos + 65536])
        }
        assert_eq!(&call(&mut l, 19, path.as_bytes())[4..], digest(&expected));
        assert_eq!(request(&mut l, 17, &open).0, Exists);
    }
    assert_eq!(c.read(&format!("{ROOT}/{path}"), data.len()).unwrap(), data)
}
#[test]
fn mortal_and_bad_digest() {
    let data = b"abcdefgh";
    let path = "music/file";
    let full = format!("{ROOT}/{path}");
    for budget in 0..20 {
        let c = card();
        c.put(&full, b"old".to_vec());
        let disk = Mortal::new(c, budget);
        let mut p = Stub::default();
        let mut l = start(&disk, &mut p);
        let mut r = request(&mut l, 17, &open(data, 3, path));
        while r.0 == Again {
            r = request(&mut l, 3, &[])
        }
        if r.0 == OkStatus && request(&mut l, 6, data).0 == OkStatus {
            request(&mut l, 7, &[]);
        }
        drop(l);
        let c = &disk.card;
        assert!(c.paths().iter().any(|name| c.read(name, 12).is_ok_and(|b| b == b"old")));
        if let Ok(b) = c.read(&full, 12) {
            assert!(b == b"old" || b == data)
        }
        let mut retry = start(c, &mut p);
        let from = begin(&mut retry, &open(data, 3, path)) as usize;
        if from < data.len() {
            call(&mut retry, 6, &data[from..]);
        }
        call(&mut retry, 7, &[]);
        assert_eq!(c.read(&full, 12).unwrap(), data);
        begin(&mut retry, &open(b"123", 1, path));
        call(&mut retry, 6, b"456");
        assert_eq!(request(&mut retry, 7, &[]).0, Mismatch);
        assert_eq!(c.read(&full, 12).unwrap(), data)
    }
}
#[test]
fn every_cut() {
    let bytes = [
        b"LINK".to_vec(),
        frame(5, b"\x03\0\0\0music/a"),
        frame(6, b"abc"),
        frame(7, &digest(b"abc")),
        frame(8, b"music/a"),
        frame(9, b""),
        frame(10, b""),
    ]
    .concat();
    for cut in 0..=bytes.len() {
        let c = card();
        let mut p = Stub::default();
        let w = Pipe { input: bytes[..cut].to_vec(), limit: 1, cut: true, ..Pipe::default() };
        let mut l = Link::new(w, &c, &mut p, &pair(), Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, 0).unwrap();
        for _ in 0..500 {
            l.step(0);
            if l.view.end.is_some() {
                break;
            }
        }
        assert!(l.view.end.is_some());
        if let Ok(data) = c.read(&format!("{ROOT}/music/a"), 20) {
            assert_eq!(data, b"abc")
        }
    }
}
#[test]
fn malformed() {
    let c = card();
    let mut p = Stub::default();
    let mut l = start(&c, &mut p);
    let mut seed = 42u32;
    for op in 0..=255 {
        for len in [0, 1, 2, 3, 4, 5, 63, 74, CHUNK] {
            let mut data = vec![0; len];
            for v in &mut data {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *v = (seed >> 24) as u8
            }
            let (s, _) = request(&mut l, op, &data);
            if op > 24 || op == 0 || len == CHUNK {
                assert!(!matches!(s, Again | OkStatus))
            }
            call(&mut l, 11, &[]);
        }
    }
    for (op, b) in [
        (4, &[11, 255, 255, 255, 255][..]),
        (4, &[12, 1, 0, 0, 0]),
        (8, b"music/../x"),
        (21, b"#heard 1 2000-99"),
        (20, b"resume=1\nsong=../hi"),
        (24, b"#sync 1\n12\t.."),
        (22, &[0; 30]),
        (23, &[255; 63]),
    ] {
        assert!(!matches!(request(&mut l, op, b).0, Again | OkStatus))
    }
    for header in [[1, 1, 0, 0], [3, 0, 0, 255]] {
        drop(l);
        l = start(&c, &mut p);
        l.wire.input = header.to_vec();
        l.wire.at = 0;
        l.step(1);
        assert_eq!(l.view.end, Some(End::Protocol))
    }
}

#[test]
fn framing_every_op() {
    let c = card();
    for op in 1..=24 {
        for header in [[op, 0, 1, 0], [op, 0, 1, 62], [op, 1, 0, 0]] {
            let mut p = Stub::default();
            let mut l = start(&c, &mut p);
            l.wire.input = header.to_vec();
            l.wire.at = 0;
            l.wire.cut = true;
            l.step(1);
            l.step(2);
            assert_eq!(l.view.end, Some(if header[2] == 1 && header[3] == 0 { End::Network } else { End::Protocol }));
            assert!(l.view.last.is_none());
        }
    }
    let mut p = Stub::default();
    let mut l = start(&c, &mut p);
    l.wire.input = frame(1, &[]);
    l.wire.at = 0;
    l.wire.limit = 0;
    assert!(matches!(l.step(3), Step::Wait(_)));
    l.wire.limit = 1;
    l.step(4);
    l.step(25004);
    assert_eq!(l.view.end, Some(End::Timeout));
}
#[test]
fn slow_card_and_cancel() {
    let c = card();
    let mut p = Stub { unsafe_write: true, ..Stub::default() };
    let mut l = start(&c, &mut p);
    l.wire.output.clear();
    l.wire.input = frame(5, b"\x03\0\0\0music/x");
    l.wire.at = 0;
    for t in [0, 1, 2, 3, 5000, 10000, 15000, 20000, 20001] {
        l.step(t);
    }
    assert_eq!(l.wire.output, [5, 7, 0, 0]);
    drop(l);
    p.unsafe_write = false;
    let mut l = start(&c, &mut p);
    let init = open(b"abc", 0, "music/long/path/a");
    assert_eq!(request(&mut l, 17, &init).0, Again);
    assert_eq!(request(&mut l, 6, b"x").0, Invalid);
    begin(&mut l, &init);
    l.cancel();
    assert_eq!(request(&mut l, 6, b"abc").0, Stop);
    assert!(c.size(&format!("{ROOT}/music/long/path/a")).is_err());
    let mut bad = init.clone();
    bad[4] = 4;
    assert_eq!(request(&mut l, 17, &bad).0, Rejected);
    let mut r = request(&mut l, 17, &init);
    while r.0 == Again {
        r = request(&mut l, 3, &[])
    }
    assert_eq!(r.0, OkStatus);
    l.wire.output.clear();
    l.wire.input = frame(6, b"abc");
    l.wire.at = 0;
    for t in [0, 1, 2, 5002] {
        l.step(t);
    }
    assert_eq!(l.wire.output, [6, 0, 0, 0]);
    call(&mut l, 7, b"");
    assert_eq!(c.read(&format!("{ROOT}/music/long/path/a"), 3).unwrap(), b"abc");
}
#[test]
fn pairing_corruption() {
    let c = pair();
    let mut raw = c.login().to_vec();
    raw.extend(c.certificate());
    raw.extend(digest(&raw));
    for i in 0..raw.len() {
        let mut b = raw.clone();
        b[i] ^= 1;
        assert!(Pairing::parse(b).is_err());
        assert!(Pairing::parse(raw[..i].to_vec()).is_err())
    }
    assert!(Pairing::parse(vec![0; 1605]).is_err());
    let c = card();
    const PAIR: &str = "/_dsimusic/wifi/pairing.dat";
    c.put(PAIR, raw.clone());
    assert!(matches!(Pairing::read(&c), Err(ft_base::Error::Missing)));
    c.put(CTR_PAIR, vec![0; 69]);
    assert!(Pairing::read(&c).is_err());
    let mut newer = raw[..raw.len() - 32].to_vec();
    newer[4] ^= 1;
    newer.extend(digest(&newer));
    c.put(CTR_PAIR, newer.clone());
    assert_eq!(Pairing::read(&c).unwrap().login(), &newer[..36]);
    assert_eq!(c.read(PAIR, 1604).unwrap(), raw);
}
#[test]
fn pc_retry_bad_lengths_and_cut() {
    let c = card();
    let mut p = Stub::default();
    let mut l = start(&c, &mut p);
    let mut b = [0; 63];
    b[..8].copy_from_slice(&[3, 2, 4, 0, 2, 0, 1, 0]);
    assert_eq!(&call(&mut l, 23, &b)[..6], &[2, 2, 3, 0, 0, 0]);
    for kind in 1..=7 {
        for (len, at, n) in [(65535u16, 0u16, 56u8), (1, 2, 1), (1, 0, 57), (5, 0, 0)] {
            b[0] = kind;
            b[2..4].copy_from_slice(&len.to_le_bytes());
            b[4..6].copy_from_slice(&at.to_le_bytes());
            b[6] = n;
            assert_eq!(request(&mut l, 23, &b).0, Invalid)
        }
    }
    for (kind, data) in [(3, &b"bad"[..]), (4, b"bad"), (5, &[0, 0, 0, 0, 99]), (6, &[6, 0, b'x'])] {
        b.fill(0);
        b[0] = kind;
        b[1] = 42;
        b[2] = data.len() as u8;
        b[6] = b[2];
        b[7..7 + data.len()].copy_from_slice(data);
        assert_eq!(request(&mut l, 23, &b).0, Rejected)
    }
    let mut many = vec![];
    for _ in 0..CHUNK / 63 {
        b[..9].copy_from_slice(&[1, 1, 2, 0, 0, 0, 2, 1, 0]);
        many.extend(b)
    }
    assert_eq!(call(&mut l, 23, &many).len(), CHUNK / 63 * 15);
    l.step(12001);
    assert!(call(&mut l, 23, b"").is_empty());
}

#[test]
fn every_reply_cut() {
    let bytes = [
        b"LINK".to_vec(),
        frame(5, b"\x03\0\0\0music/a"),
        frame(6, b"abc"),
        frame(7, &digest(b"abc")),
        frame(8, b"music/a"),
        frame(9, b""),
        frame(10, b""),
    ]
    .concat();
    let total = 36 + 6 * 4 + 4 + 3 + 32;
    for limit in 0..=total {
        let c = card();
        let mut p = Stub::default();
        let w = Pipe { input: bytes.clone(), limit: 1, cut: true, send_left: Some(limit), ..Pipe::default() };
        let mut l = Link::new(w, &c, &mut p, &pair(), Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST, 0).unwrap();
        for _ in 0..500 {
            l.step(0);
            if l.view.end.is_some() {
                break;
            }
        }
        assert_eq!(l.view.end, Some(End::Network));
        assert_eq!(l.wire.output.len(), limit);
        if let Ok(data) = c.read(&format!("{ROOT}/music/a"), 20) {
            assert_eq!(data, b"abc")
        }
    }
}
#[test]
fn zero_bytes_and_retention() {
    let c = card();
    let mut p = Stub::default();
    let mut l = start(&c, &mut p);
    call(&mut l, 5, b"\0\0\0\0music/empty");
    call(&mut l, 7, &digest(b""));
    call(&mut l, 8, b"music/empty");
    assert_eq!(call(&mut l, 10, &[]), digest(b""));
    assert_eq!(request(&mut l, 5, b"\0\0\0\0music/empty").0, Exists);
    call(&mut l, 1, b"");
    assert_eq!(l.view.last_transfer, Some(Exists));
    for i in 0..12 {
        begin(&mut l, &open(&[i, 0], 0, "music/file"));
        call(&mut l, 6, &[i]);
        call(&mut l, 11, &[]);
    }
    assert_eq!(c.paths().iter().filter(|p| p.ends_with(".part")).count(), 8);
    assert_eq!(l.view.last_transfer, Some(Stop));
}

#[test]
fn model_in_reserved_bytes() {
    for new_model in [false, true] {
        let c = card();
        let mut p = Stub { new_model, ..Stub::default() };
        let mut l = start(&c, &mut p);
        let response = call(&mut l, 15, &[1]);
        assert_eq!(response.len(), 16);
        assert_eq!(response[..4], [1, 1, b'3', if new_model { 2 } else { 1 }]);
        assert_eq!(word(&response[4..]), 42);
    }
}

#[test]
fn sleep_and_lid_during_sync() {
    let c = card();
    let mut player = Stub::default();
    let mut old = start(&c, &mut player);
    call(&mut old, 15, &[1]);
    old.step(60000);
    assert_eq!(old.view.end, None);
    drop(old);

    let data = vec![7; CHUNK + 1];
    let path = "music/sleep.mp3";
    let request = open(&data, 0, path);
    for end in [End::Lid, End::Timeout] {
        let mut l = start(&c, &mut player);
        call(&mut l, 15, &[1, 1]);
        call(&mut l, 15, &[1]);
        let at = begin(&mut l, &request);
        if at == 0 {
            call(&mut l, 6, &data[..CHUNK]);
        }
        if end == End::Lid {
            l.close(end);
        } else {
            l.step(45000);
            assert_eq!(l.view.end, None);
            l.step(45001);
        }
        assert_eq!(l.view.end, Some(end));
        assert_eq!(l.view.phase, Phase::Ended);
        assert!(c.size(&format!("{ROOT}/{path}")).is_err());
    }
    let mut l = start(&c, &mut player);
    assert_eq!(begin(&mut l, &request), CHUNK as u32);
    call(&mut l, 6, &data[CHUNK..]);
    call(&mut l, 7, &[]);
    assert_eq!(c.read(&format!("{ROOT}/{path}"), data.len()).unwrap(), data);
}

#[test]
fn full_card_preserves_the_old_song_and_connection() {
    use alloc::boxed::Box;
    use ft_base::{Entry, Source};
    struct Full(Mem);
    impl Files for Full {
        fn open(&self, p: &str) -> Res<Box<dyn Source>> {
            self.0.open(p)
        }
        fn list(&self, p: &str, f: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
            self.0.list(p, f)
        }
        fn size(&self, p: &str) -> Res<u64> {
            self.0.size(p)
        }
        fn write(&self, _: &str, _: &[u8]) -> Res<()> {
            Err(Error::Full)
        }
        fn write_at(&self, _: &str, _: u64, _: &[u8]) -> Res<()> {
            Err(Error::Full)
        }
        fn remove(&self, p: &str) -> Res<()> {
            self.0.remove(p)
        }
        fn rename(&self, p: &str, z: &str) -> Res<()> {
            self.0.rename(p, z)
        }
        fn make_dir(&self, p: &str) -> Res<()> {
            self.0.make_dir(p)
        }
        fn free(&self) -> Res<u64> {
            Ok(0)
        }
    }
    let disk = Full(card());
    let path = "music/keep.flac";
    let file = format!("{ROOT}/{path}");
    disk.0.put(&file, b"before".to_vec());
    let mut p = Stub::default();
    let mut link = start(&disk, &mut p);
    let mut result = request(&mut link, 17, &open(b"after", 3, path));
    for _ in 0..32 {
        if result.0 != Again {
            break;
        }
        result = request(&mut link, 3, &[])
    }
    assert_eq!(result.0, Space);
    assert_eq!(link.view().last_transfer, Some(Space));
    assert_eq!(link.view().phase, Phase::Connected);
    assert_eq!(disk.read(&file, 64).unwrap(), b"before");
    assert_eq!(call(&mut link, 15, &[1]).len(), 16);
    assert_eq!(link.view().last_transfer, Some(Space));
}
