//! The words of a song
use super::*;
use crate::model::Line as Words;

fn sings(lines: &[(u32, &str)]) -> Rig {
    let mut r = rig();
    r.demo.lines = lines.iter().map(|&(ms, t)| Words { ms: Some(ms), text: t.into() }).collect();
    r.demo.ms = 0;
    r.tap_on(at::SMALL[2]);
    assert_eq!(r.view.screens.page, Page::Lyrics);
    r.wait(400);
    r.wishes();
    r
}
#[test]
fn two_languages_lie_under_each_other() {
    let mut r = sings(&[(0, "첫 줄\nThe first line"), (10_000, "둘째 줄\nThe second line"), (20_000, "셋째")]);
    assert_eq!(r.names("line"), ["첫 줄", "The first line", "둘째 줄", "The second line", "셋째"]);
    // both belong to what is sung, and a touch on either goes to it
    assert_eq!(r.on("line"), ["첫 줄", "The first line"]);
    r.tap_name("line", "The second line");
    assert_eq!(r.wishes(), [Intent::Seek(10_000)]);
    assert_eq!(r.on("line"), ["둘째 줄", "The second line"]);
    // above, the neighbours show one language, and nothing has a letter for the break
    let above = r.names("sung");
    assert_eq!(above, ["첫 줄", "둘째 줄\nThe second line", "셋째"]);
    let t = &r.view.letters;
    let (_, one, two) = crate::build::sung(t, 300.0, &above[1]);
    assert_eq!((one, &*two), ("둘째 줄", "The second line"));
}
#[test]
fn a_long_line_takes_two_rows() {
    let long = "아무도 없는 정류장에서 우리는 마지막 버스를 기다리며 오래된 노래를 부르고 있었네";
    let mut r = sings(&[(0, long), (10_000, "둘째")]);
    let lines = r.names("line");
    assert_eq!((lines.len(), lines[2].as_str()), (3, "둘째"));
    assert_eq!(lines[..2].iter().flat_map(|l| l.split(' ')).collect::<Vec<_>>(), long.split(' ').collect::<Vec<_>>());
    let (_, one, two) = crate::build::sung(&r.view.letters, 300.0, long);
    assert!(!two.is_empty() && long.starts_with(one) && long.ends_with(&*two));
    // other words of the same song, as many as before
    r.demo.lines = vec![Words { ms: Some(0), text: "하나".into() }, Words { ms: Some(9), text: "둘".into() }];
    r.wait(1100);
    assert_eq!(r.names("line"), ["하나", "둘"]);
}
#[test]
fn it_follows_until_a_finger_moves_it() {
    let all: Vec<_> = (0..60).map(|i| (i * 2000, "줄")).collect();
    let mut r = sings(&all);
    r.demo.ms = 60_000;
    r.demo.state = Playing::Yes;
    r.wait(1500);
    let there = r.view.screens.song.first();
    assert!((25..=30).contains(&there), "{there}");
    // the finger looks further ahead, and for some seconds it stays there
    r.drag((160.0, 180.0), (160.0, 60.0), 200);
    r.wait(1000);
    let ahead = r.view.screens.song.first();
    assert!(ahead > there + 3);
    r.wait(2000);
    assert_eq!((r.view.screens.song.first(), r.wishes()), (ahead, vec![]));
    r.wait(4000);
    // back with the song, which has gone on by some lines meanwhile
    let now = r.view.screens.song.first();
    assert!((there + 2..=there + 6).contains(&now), "{there} {now}");
}
