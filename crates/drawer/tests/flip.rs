use ft_drawer::flip::*;
#[test]
fn interop() {
    let mut book = Book { looping: true, speed: 120, frames: vec![] };
    for i in 0..4 {
        let mut f = Frame { look: 8, bits: vec![0; 12288] };
        for (k, item) in f.bits.iter_mut().enumerate().take(i * 1100) {
            *item = ((k * 63) ^ (k / 5)) as u8;
        }
        f.bits[0] = 1;
        f.bits[6144] = 3;
        book.frames.push(f)
    }
    let mut b = vec![];
    book.write(|p| {
        b.extend(p);
        Ok(())
    })
    .unwrap();
    assert_eq!(read(&b).unwrap(), book);
    if let Ok(dir) = std::env::var("FT_EXCHANGE") {
        std::fs::write(format!("{dir}/ctr.gif"), &b).unwrap();
        for name in ["flip/film00", "flip/film03", "flip/film06", "flip/film09", "studio/flip"] {
            let f = std::fs::read(format!("{dir}/{name}.gif")).unwrap();
            let q = read(&f).unwrap();
            assert!(!q.frames.is_empty());
            if name == "flip/film06" {
                assert_eq!((q.speed, q.frames.len()), (120, 18))
            }
        }
    }
    let n = b.len();
    b[n - 4] ^= 1;
    let q = read(&b).unwrap();
    assert_eq!(q.frames.len(), 4);
    assert_eq!(q.frames[0].bits[6144], 2);
}

#[test]
fn ppm() {
    use ft_drawer::memo::Memo;
    let mut b = vec![0u8; 0x6a8 + 4 + 97 + 36];
    b[..4].copy_from_slice(b"PARA");
    b[4] = 109;
    b[0x6a0] = 4;
    b[0x6ac] = 0x81;
    let m = Memo::read(&b).unwrap();
    let mut v = vec![1; 12288];
    assert_eq!(m.seek(0, &mut v).unwrap(), 0x81);
    assert_eq!(v, vec![0; 12288]);
    assert!(m.seek(1, &mut v).is_err());
    if let Ok(dir) = std::env::var("FT_EXCHANGE") {
        let f = std::fs::read(format!("{dir}/memos/draw.ppm")).unwrap();
        let raw = std::fs::read(format!("{dir}/memos/draw.ref")).unwrap();
        let m = Memo::read(&f).unwrap();
        assert_eq!(m.frames(), 24);
        assert_eq!(m.speed, 1200);
        assert!(!m.damaged);
        for i in (0..24).rev() {
            m.seek(i, &mut v).unwrap();
            let at = 12 + i * 12292;
            assert_eq!(v, raw[at..at + 12288]);
        }
    }
}
