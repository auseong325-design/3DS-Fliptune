#[test]
fn shared_maker() {
    for v in 1..=40 {
        let l = ft_qr::layout(v, 0).unwrap();
        let s = "t".repeat(l.bytes - l.count * l.check - if v >= 10 { 3 } else { 2 });
        let q = ft_drawer::qr::make_full(&s).unwrap();
        assert_eq!(q.side, 17 + v * 4);
        assert_eq!(ft_qr::decode(q.side, &q.modules).unwrap().text, s);
    }
    for len in [1, 17, 32, 53, 78, 106, 134, 154, 192, 230, 271] {
        let text = "x".repeat(len);
        let q = ft_drawer::qr::make(&text).unwrap();
        assert_eq!(ft_qr::decode(q.side, &q.modules).unwrap().text, text)
    }
}
