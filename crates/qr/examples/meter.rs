// SPDX-License-Identifier: MIT
//! Signs for tools/count/count.c
macro_rules! sign {
    ($name:ident,$id:literal) => {
        #[no_mangle]
        #[inline(never)]
        pub extern "C" fn $name() {
            std::hint::black_box($id);
        }
    };
}
sign!(count_worker, 5);
sign!(count_end, 6);
sign!(count_player, 7);
fn main() {
    let (w, h) = if std::env::args().nth(1).as_deref() == Some("big") { (640, 480) } else { (400, 240) };
    let s = "https://bird.invalid/postcard/봄";
    let q = ft_drawer::qr::make(s).unwrap();
    let d = h / (q.side + 8);
    let mut gray = vec![248; w * h];
    for y in 0..q.side * d {
        for x in 0..q.side * d {
            gray[(y + 4 * d) * w + 4 * d + x] = 248 - 240 * q.modules[y / d * q.side + x / d]
        }
    }
    count_player();
    count_worker();
    let mut scan = ft_qr::Reader::new(gray, w, h).unwrap();
    count_end();
    for _ in 0..4000 {
        count_worker();
        let r = scan.step();
        count_end();
        if let Some(t) = r.unwrap() {
            assert_eq!(t.text, s);
            break;
        }
    }
    count_worker();
    drop(scan);
    count_end();
}
