// SPDX-License-Identifier: GPL-3.0-only
//! The pages that are not made yet, in shots/stub/:
//!     cargo run --release -p ft-table --example stub [ko|en|ko-large-left|en-large] [name]
mod common;

fn main() {
    common::looks("stub", |_, open| {
        let mut d = open(Box::new(ft_table::stub::Stub::new(ft_view::words::Pair("종이 공작", "Paper things"))));
        d.shot("still");
        let drawn = d.drawn;
        d.demo.state = ft_view::model::Playing::Paused;
        d.wait(1000);
        assert!(d.drawn <= drawn + 1, "nothing moves");
        d.hold(20.0, 222.0, 60);
        d.shot("back");
        d.wait(100);
        assert!(d.page.back());
    });
}
