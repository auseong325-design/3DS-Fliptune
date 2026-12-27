// SPDX-License-Identifier: GPL-3.0-only
//! Instrument states, no real service and no fixture writes.
mod common;
use ft_link::handoff::State::*;
use ft_table::wireless::{
    check::fixture,
    radio::{Peer, Stop, View},
};
fn main() {
    common::looks("wireless", |_, make| {
        let me = Peer { id: 64, model: 0 };
        let other = Some(Peer { id: 43, model: 4 });
        let mut v = View { me, other: None, sending: Empty, taking: Empty, incoming: None, stop: None };
        let mut d = make(fixture(Some(View { other, ..v })));
        d.page = fixture(None);
        d.shot("00-ready");
        d.page = fixture(Some(v));
        d.shot("01-find");
        v.other = other;
        for (name, sending, taking) in [
            ("02-link", Empty, Empty),
            ("03-offer", Empty, Offered),
            ("04-both", Moving(40, 64), Moving(39, 64)),
            ("05-saving", Moving(64, 64), Saving),
            ("06-done", Done, Done),
            ("07-refused", Refused, Refused),
        ] {
            v.sending = sending;
            v.taking = taking;
            d.page = fixture(Some(v));
            d.shot(name);
        }
        for (name, sending, taking) in [("one-way", Done, Empty), ("sd", Failed, Failed)] {
            d.page = fixture(Some(View { sending, taking, ..v }));
            d.shot(name);
        }
        v.sending = Stopped;
        v.taking = Stopped;
        for why in [
            Stop::Lid,
            Stop::Sleep,
            Stop::Home,
            Stop::Wireless,
            Stop::Lost,
            Stop::Third,
            Stop::Closed,
            Stop::Timeout,
            Stop::File,
            Stop::Memory,
        ] {
            v.stop = Some(why);
            d.page = fixture(Some(v));
            d.shot(&format!("08-{why:?}"));
        }
    })
}
