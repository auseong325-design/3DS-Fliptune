// SPDX-License-Identifier: MIT
//! What the disposable camera writes is shown with depth.
use ft_image::write::{pair, Writer};
use ft_photo::inspect;

#[test]
fn two_pictures_in_one_file_are_seen_as_one_with_depth() {
    let one = |c: u16| {
        let mut j = Writer::new(64, 48).unwrap();
        while !j.step(&[c; 64 * 48], 64, 3).unwrap() {}
        j.done()
    };
    let (left, right) = (one(0xF800), one(0x001F));
    let both = pair(&left, &right).unwrap();
    let info = inspect(&mut &both[..], false).unwrap();
    let r = info.right.unwrap();
    assert_eq!((r.start as usize, r.length as usize), (both.len() - right.len(), right.len()));
    assert!(inspect(&mut &left[..], false).unwrap().right.is_none());
}
