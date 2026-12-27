use ft_drawer::page::{read, Page};
fn sample(w: usize, h: usize) -> Vec<u8> {
    let mut p = Page {
        w,
        h,
        flat: vec![0xffff; w * h],
        layers: vec![0; w * h * 2],
        active: 1,
        paper: 2,
        mark: 5,
        trail: b"fake trail".to_vec(),
        ..Page::default()
    };
    p.flat[0] = 0x83e0;
    p.layers[w * h] = 0x83e0;
    p.thumb = p.thumbnail().unwrap();
    let mut b = vec![];
    p.write(|part| {
        assert!(part.len() <= 16384);
        b.extend(part);
        Ok(())
    })
    .unwrap();
    assert_eq!(ft_drawer::page::preview(&mut b.as_slice()).unwrap(), p.thumb);
    assert_eq!(read(&b).unwrap(), p);
    for n in [0, 7, 24, 111, 4096, b.len() - 1] {
        assert!(read(&b[..n]).is_err());
    }
    b
}
#[test]
fn sizes() {
    for (w, h) in [(256, 192), (256, 384), (320, 240), (400, 240)] {
        sample(w, h);
    }
}
#[test]
fn dsi() {
    let Ok(dir) = std::env::var("FT_EXCHANGE") else { return };
    for name in ["paper0", "paper1", "paper2", "paper3", "paper4", "paper5", "paper6", "paper7", "shapes", "photo"] {
        let b = std::fs::read(format!("{dir}/studio/{name}.png")).unwrap();
        let p = read(&b).unwrap();
        assert_eq!(p.thumb.len(), 1728);
        assert!(!p.layers.is_empty());
    }
    std::fs::write(format!("{dir}/ctr.png"), sample(400, 240)).unwrap();
}
