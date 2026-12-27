use ft_drawer::voice::*;
#[test]
fn files() {
    let data: Vec<i16> = (0..17678).map(|i| ((i * 223) ^ (i * 17)) as i16).collect();
    for rate in [8000, 16000, 16364, 32728, 44100, 48000] {
        for format in [Format::Ima, Format::Pcm] {
            let mut b = Vec::new();
            write(rate, format, &data, |p| {
                b.extend_from_slice(p);
                Ok(())
            })
            .unwrap();
            let w = Wav::read(&b).unwrap();
            assert_eq!((w.rate, w.frames, w.format), (rate, data.len(), format));
            let mut x = vec![0; data.len()];
            assert_eq!(w.samples(0, &mut x), data.len());
            if format == Format::Pcm {
                assert_eq!(data, x)
            }
            for i in [0, 1, 504, 505, 1008, 16904, 17677, 17678, usize::MAX] {
                let mut part = [0; 623];
                let len = w.samples(i, &mut part);
                let p = i.min(x.len());
                assert_eq!(part[..len], x[p..p + len]);
            }
            if let Ok(d) = std::env::var("FT_EXCHANGE") {
                if rate == 32728 && format == Format::Ima {
                    std::fs::write(format!("{d}/ctr.wav"), &b).unwrap();
                    std::fs::write(format!("{d}/ctr.raw"), x.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>())
                        .unwrap();
                }
                for name in ["ours", "theirs"] {
                    let f = std::fs::read(format!("{d}/voice/{name}.wav")).unwrap();
                    let q = Wav::read(&f).unwrap();
                    assert_eq!(q.rate, 16000);
                    assert_eq!(q.samples(0, &mut x[..100]), 100);
                }
            }
        }
    }
}
