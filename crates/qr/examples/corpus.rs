use std::{
    collections::BTreeMap,
    io::{self, Read},
};
fn main() {
    let mut input = io::stdin().lock();
    let mut tally = BTreeMap::new();
    let mut header = [0; 25];
    while input.read_exact(&mut header).is_ok() {
        let key = String::from_utf8_lossy(&header[..16]).trim_end_matches('\0').to_string();
        let expected = std::str::from_utf8(&header[16..21]).unwrap();
        let w = u16::from_le_bytes([header[21], header[22]]) as usize;
        let h = u16::from_le_bytes([header[23], header[24]]) as usize;
        let mut buf = vec![0; w * h];
        input.read_exact(&mut buf).unwrap();
        let result = if key == "symbols" {
            for c in &mut buf {
                *c = u8::from(*c == 0)
            }
            ft_qr::decode(w, &buf).ok()
        } else {
            let mut scan = ft_qr::Reader::new(buf, w, h).unwrap();
            let mut answer = None;
            for i in 0..4000 {
                match scan.step() {
                    Ok(None) => assert!(i < 3999),
                    Ok(Some(r)) => {
                        answer = Some(r);
                        break;
                    }
                    Err(_) => break,
                }
            }
            answer
        };
        let row = tally.entry(key.clone()).or_insert((0, 0, 0));
        row.1 += 1;
        if result.as_ref().is_some_and(|r| r.text == expected) {
            row.0 += 1
        } else {
            if result.is_some() {
                row.2 += 1
            }
            eprintln!("{key} {expected}");
        }
    }
    for (key, (good, count, bad)) in tally {
        println!("{key} {good}/{count} wrong {bad}")
    }
}
