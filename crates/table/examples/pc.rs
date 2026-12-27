// SPDX-License-Identifier: GPL-3.0-only
mod common;
use ft_link::{End, Phase::*, Status};
use ft_table::pc::{self, port::*};
use ft_view::Keys;

fn main() {
    common::looks("pc", |_, make| {
        let mut d = make(pc::new());
        d.wait(300);
        d.shot("01-register");
        d.press(Keys::A);
        d.wait(700);
        d.shot("01-checked");
        if std::env::args().nth(2).as_deref() == Some("01-checked") {
            return;
        }
        d.press(Keys::Y);
        d.wait(180);
        d.shot("01b-after-pairing");
        d.tap(79., 174.);
        assert!(!d.page.back());
        let (ui, mut w) = cable();
        d.page = pc::with_desk(ui);
        let mut state =
            State { phase: Discovery, local: [127, 0, 0, 2].into(), stop: Stop::Waiting, ..State::default() };
        *w.cable.state.get().unwrap() = state.clone();
        d.wait(220);
        d.shot("02-search");
        d.press(Keys::Y);
        d.wait(180);
        d.shot("03-address");
        d.press(Keys::UP);
        d.press(Keys::A);
        assert_eq!(w.cable.address.get().unwrap().take().as_deref(), Some("127.0.0.2"));
        w.cable.state.get().unwrap().stop = Stop::Address;
        d.wait(160);
        d.shot("03b-correct");
        d.press(Keys::B);
        state.manual = true;
        *w.cable.state.get().unwrap() = state.clone();
        d.wait(160);
        d.shot("03c-manual");
        state.manual = false;
        state.peer = [127, 0, 0, 1].into();
        for (phase, name) in
            [(Connecting, "04-call"), (Handshake, "05-tls"), (SignIn, "06-login"), (Connected, "07-joined")]
        {
            state.phase = phase;
            *w.cable.state.get().unwrap() = state.clone();
            d.wait(340);
            d.shot(name)
        }
        d.press(Keys::X);
        d.wait(220);
        d.shot("07b-no-song");
        d.press(Keys::B);
        for n in [
            News::Hello("Jaemin".into()),
            News::Play(1, 255, 7, 69750, 224500),
            News::Song(7, "버스 정류장에서".into(), "Marin".into(), "At the corner".into()),
            News::Lyrics(vec![
                (0, "Six stops north".into()),
                (54000, "늘 앉던 의자에".into()),
                (66000, "드리운 나무 그늘".into()),
                (89000, "Une rue déserte".into()),
            ]),
            News::Resume(Resume { title: "강 너머".into(), path: "music/song.mp3".into(), at: 71123, when: 1 }),
        ] {
            w.news.put(n).ok();
        }
        d.wait(220);
        d.shot("08-resume");
        d.press(Keys::X);
        d.wait(220);
        d.shot("09-remote");
        for _ in 0..60 {
            d.tap(49., 126.);
            assert!(w.keys.take().is_some());
        }
        assert!(w.keys.take().is_none());
        w.news
            .put(News::Cover(ft_draw::tiled(96, 96, |x, y| {
                if (x as i32 - 58).pow(2) + (y as i32 - 29).pow(2) < 211 {
                    0xfe03
                } else if y > 70 - x / 4 {
                    0x1b8d
                } else if y > 38 + x / 5 {
                    0x65d0
                } else {
                    0x344d
                }
            })))
            .ok();
        d.wait(160);
        d.shot("09b-cover");
        d.tap(155., 80.);
        assert!(w.keys.take().is_some());
        d.tap(202., 34.);
        assert!(w.keys.take().is_some());
        d.press(Keys::Y);
        d.wait(220);
        d.shot("10-words");
        d.press(Keys::B);
        state.file = "music/Marin/정류장에서 긴 제목 - صباح النور - 07.flac".into();
        state.total = 53000123;
        state.done = 27900432;
        state.speed = 332212;
        for (phase, name) in [(Listing, "11-files"), (Receiving, "12-in"), (Sending, "13-out"), (Matching, "14-sync")] {
            state.phase = phase;
            *w.cable.state.get().unwrap() = state.clone();
            d.wait(280);
            d.shot(name);
            if phase == Receiving {
                d.eyes("flight");
                d.strip("moving", 6, 90)
            }
        }
        d.press(Keys::A);
        assert!(w.cable.cancel.load(std::sync::atomic::Ordering::Acquire));
        d.wait(200);
        d.shot("14b-cancelling");
        state.phase = Connected;
        for (last, name) in [(Status::Stop, "15-cancel"), (Status::Space, "16-full"), (Status::OkStatus, "17-ok")] {
            state.last = Some(last);
            *w.cable.state.get().unwrap() = state.clone();
            d.wait(220);
            d.shot(name)
        }
        state.recent = vec![state.file.clone(), "books/The walk.txt".into(), "photo/Clouds.jpg".into()];
        *w.cable.state.get().unwrap() = state.clone();
        w.news.put(News::Resume(Resume::default())).ok();
        d.wait(240);
        d.shot("17b-history");
        w.news.put(News::Note("우편함에 열쇠 둘게".into(), true)).ok();
        d.wait(230);
        d.shot("18-note");
        state.phase = Receiving;
        *w.cable.state.get().unwrap() = state.clone();
        d.wait(220);
        d.shot("18a-note-waits");
        state.phase = Connected;
        *w.cable.state.get().unwrap() = state.clone();
        d.wait(220);
        d.press(Keys::A);
        d.demo.state = ft_view::model::Playing::Paused;
        d.wait(1400);
        let n = d.drawn;
        d.wait(1100);
        assert_eq!(d.drawn, n);
        state.phase = Receiving;
        *w.cable.state.get().unwrap() = state.clone();
        d.wait(220);
        w.cable.finish(Stop::End(End::Network));
        d.wait(250);
        d.shot("18b-interrupted");
        state.phase = Connected;
        for (stop, name) in [
            (Stop::End(End::Lid), "19-lid"),
            (Stop::Home, "20-home"),
            (Stop::End(End::Network), "21-lost"),
            (Stop::End(End::Auth), "22-wrong"),
            (Stop::End(End::Tls), "22b-check"),
            (Stop::Card, "23-card"),
            (Stop::Full, "23b-full"),
            (Stop::End(End::Timeout), "24-asleep"),
            (Stop::End(End::Memory), "25-memory"),
            (Stop::Damaged, "26-damaged"),
            (Stop::Ready, "27-ready"),
            (Stop::End(End::Closed), "28-closed"),
            (Stop::End(End::Protocol), "29-error"),
        ] {
            let (ui, z) = cable();
            if matches!(stop, Stop::End(End::Network | End::Timeout | End::Tls | End::Auth | End::Lid) | Stop::Home) {
                *z.cable.state.get().unwrap() = State { local: state.local, peer: state.peer, ..State::default() };
            }
            z.cable.finish(stop);
            d.page = pc::with_desk(ui);
            d.wait(330);
            d.shot(name)
        }
        let (ui, mut w) = cable();
        d.page = pc::with_desk(ui);
        for (ip, name) in [
            (1, "Jaemin"),
            (3, "Studio"),
            (4, "Kitchen"),
            (5, "정류장 옆 음악 작업실의 컴퓨터 이름이 아주 긴 경우"),
            (6, "Studio at the very end of the road"),
            (7, "Living room"),
        ] {
            state.peer = [127, 0, 0, ip].into();
            *w.cable.state.get().unwrap() = state.clone();
            w.news.put(News::Hello(name.into())).ok();
            d.wait(120);
        }
        w.cable.finish(Stop::End(End::Closed));
        d.wait(180);
        d.press(Keys::X);
        d.wait(460);
        d.shot("30-pcs");
        d.press(Keys::B);
        d.wait(230);
        let (ui, w) = cable();
        w.cable.finish(Stop::Waiting);
        d.page = pc::with_desk(ui);
        d.wait(160);
        d.shot("31-starting");
        d.tap(233., 175.);
        assert!(w.cable.stop.load(std::sync::atomic::Ordering::Acquire));
        d.shot("32-search-cancelled");
        d.page = pc::new();
        d.may = (false, false);
        d.wait(200);
        d.shot("33-reading");
        d.may = (true, true);
        d.wait(340);
        d.shot("34-back-to-setup");
        let (ui, w) = cable();
        state.phase = Receiving;
        *w.cable.state.get().unwrap() = state;
        d.page = pc::with_desk(ui);
        for (model, name) in ["3ds", "3ds-xl", "new-3ds", "2ds", "new-3ds-xl", "new-2ds-xl"].into_iter().enumerate() {
            d.demo.status.model = model as u8;
            d.wait(200);
            d.shot(&format!("{}-{name}", 35 + model));
        }
    })
}
