// SPDX-License-Identifier: GPL-3.0-only
//! The whole player on the PC, in made-up time. See README.md.
#![feature(alloc_error_hook)]
mod bare;
mod books;
mod card;
mod codecs;
mod cost;
mod every;
mod hand;
mod made;
mod marks;
mod mem;
mod monkey;
mod real;
mod report;
mod runs;
mod senses;
mod shelf;
mod sim;
mod trace;
mod world;

use report::Report;
use runs::Options;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[global_allocator]
static MEMORY: mem::Counting = mem::Counting;

const HELP: &str = "\
desk play SCRIPT             does what the script says (see src/hand.rs)
desk monkey                  random hands, until a law is broken; then the script is kept for `play` and `shorten`
desk six-hours               six hours as an owner may spend them, on a card with every kind of song if --coded is given
desk start                   what happens in the first seconds of a start, line by line
desk memory SCRIPT           what every line of it needs of the ordinary memory, in KB, and what stays
desk pictures                every page in every theme as PNG
desk library                 what the player makes of the card of --card: tables of songs, albums and covers in --out
desk every KIND SCRIPT       the script once for each thing the card is asked, and there it goes wrong: stall, errors, gone;
                             or cuts: the power goes at every write; or memory: refused once at every place that asks for much
desk shorten SCRIPT LAW      looks for the shortest script that still breaks this law

  --old, --new               which console (old)
  --seed 1                   another number, another run
  --songs 60, --least 20     made-up songs on the card, and seconds of the shortest
  --odd                      names from everywhere in the world, long ones, and files without tags
  --empty-drawer             leave out the two years of notes and drawings
  --coded FOLDER             the songs of tools/desk/songs.py instead: real files of every kind
  --card FOLDER              a folder of this PC as the card; it is only read
  --over FOLDER              the files of this one lie on it, too: what `--leave FOLDER` kept of the player at every end
  --bare                     engine and rules without screens and library
  --no-plug                  nothing in the socket at the start
  --hours 1, --runs 1        how long the monkey plays, and with how many seeds one after the other
  --rough, --cuts            the monkey: faults of the card too, power cuts too
  --apart                    pictures as three files each, for `tools/emu/emu.py compare`
  --storm                    the monkey is in a hurry: all pages, themes, settings, the clock, less memory
  --part 0/4                 `every`: only a part of them
  --out FOLDER               where reports, scripts and pictures go (shots/desk)
";

struct Args {
    options: Options,
    words: Vec<String>,
    hours: f64,
    runs: u32,
    rough: bool,
    cuts: bool,
    storm: bool,
    /// Of `every`: this one, and then each one after so many others
    part: (u32, u32),
    out: PathBuf,
    apart: bool,
}
impl Args {
    fn setup(&self) -> Result<world::Setup, String> {
        Ok(world::Setup { apart: self.apart, ..self.options.setup()? })
    }
}
fn args() -> Result<Args, String> {
    let mut words = std::env::args().skip(1);
    let mut a = Args {
        options: Options::default(),
        words: vec![],
        hours: 1.0,
        runs: 1,
        rough: false,
        cuts: false,
        storm: false,
        part: (0, 1),
        out: "shots/desk".into(),
        apart: false,
    };
    while let Some(w) = words.next() {
        let mut value = || words.next().ok_or(format!("{w} what?"));
        match &w[..] {
            "--hours" => a.hours = value()?.parse().map_err(|_| "--hours how many?")?,
            "--runs" => a.runs = value()?.parse().map_err(|_| "--runs how many?")?,
            "--rough" => a.rough = true,
            "--cuts" => a.cuts = true,
            "--apart" => a.apart = true,
            "--storm" => a.storm = true,
            "--part" => {
                let v = value()?;
                let part = v.split_once('/').and_then(|(i, n)| Some((i.parse().ok()?, n.parse().ok()?)));
                a.part = part.filter(|p| p.0 < p.1).ok_or("--part 0/4?")?;
            }
            "--out" => a.out = value()?.into(),
            _ if w.starts_with("--") => {
                if !a.options.take(&w, &mut words)? {
                    return Err(format!("{w}?"));
                }
            }
            // the options a script was made with come from the script
            _ if a.words.len() == 1 && ["play", "shorten", "memory"].contains(&&a.words[0][..]) => {
                a.options = Options::from_line(read(&w)?.lines().next().unwrap_or(""))?;
                a.words.push(w);
            }
            _ => a.words.push(w),
        }
    }
    Ok(a)
}
fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}
fn write(path: &Path, text: &str) -> Result<(), String> {
    let r = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    r.and_then(|_| std::fs::write(path, text)).map_err(|e| format!("{}: {e}", path.display()))
}
/// Prints it and keeps it as JSON. True if every law was kept.
fn show(all: &[Report], a: &Args, name: &str) -> Result<bool, String> {
    for (i, r) in all.iter().enumerate() {
        if i + 1 == all.len() || !r.good() {
            println!("{}", r.text());
        }
        if !r.good() {
            println!("the last things that happened:\n  {}\n", r.history.join("\n  "));
        }
    }
    let json: Vec<_> = all.iter().map(Report::json).collect();
    write(&a.out.join(format!("{name}.json")), &format!("[{}]\n", json.join(",")))?;
    Ok(all.iter().all(Report::good))
}

fn run() -> Result<bool, String> {
    // tools/count takes the app as it is built for the console, and does not mind that it ends with a crash
    if cfg!(all(panic = "abort", not(target_arch = "arm"))) {
        return Err("a console is switched off by unwinding its threads: cargo run --profile desk -p ft-desk".into());
    }
    let a = args()?;
    let words: Vec<&str> = a.words.iter().map(|w| &w[..]).collect();
    match words[..] {
        ["play", script] => {
            let all = runs::play(a.setup()?, &runs::read_all(&read(script)?)?, a.out.clone());
            let name = Path::new(script).file_stem().unwrap_or_default().to_string_lossy().into_owned();
            show(&all, &a, &name)
        }
        ["monkey"] => {
            let (mut good, mut pages) = (true, report::Pages::new());
            for i in 0..a.runs {
                let options = Options { seed: a.options.seed.wrapping_add(i), ..a.options.clone() };
                let (all, done) = runs::monkey(options.setup()?, a.hours, (a.rough, a.cuts, a.storm));
                all.iter().for_each(|r| report::add(&mut pages, &r.pages));
                let name = format!("monkey-{}-{}", if options.new { "new" } else { "old" }, options.seed);
                if !show(&all, &a, &name)? {
                    good = false;
                    let lines: Vec<_> = done.iter().map(|d| format!("{d}\n")).collect();
                    let path = a.out.join(format!("{name}.txt"));
                    write(&path, &format!("{}\n{}", options.line(), lines.concat()))?;
                    println!("again: desk play {}\n", path.display());
                }
            }
            println!("{}", report::pages(&pages));
            Ok(good)
        }
        ["six-hours"] => {
            let all = runs::play(a.setup()?, &runs::six_hours(), a.out.clone());
            show(&all, &a, "six-hours")
        }
        ["start"] => {
            let setup = world::Setup { keep: usize::MAX, ..a.options.setup()? };
            let all = runs::play(setup, &runs::read_all(include_str!("../scripts/start.txt"))?, a.out.clone());
            all.last().iter().flat_map(|r| &r.history).for_each(|l| println!("{l}"));
            show(&all, &a, "start")
        }
        ["memory", script] => {
            let all = runs::memory(a.options.setup()?, &runs::read_all(&read(script)?)?, &mut |l| println!("{l}"));
            show(&all, &a, "memory")
        }
        ["pictures"] => {
            let script = runs::read_all(include_str!("../scripts/pictures.txt"))?;
            show(&runs::play(a.setup()?, &script, a.out.clone()), &a, "pictures")
        }
        ["library"] => {
            let setup = a.options.setup()?;
            books::write(setup.shelf, setup.costs, setup.seed, &a.out).map(|()| true)
        }
        ["every", kind, script] => {
            let options = Options::from_line(read(script)?.lines().next().unwrap_or(""))?;
            let script = runs::read_all(&read(script)?)?;
            let setup = world::Setup { keep: 10_000, ..options.setup()? };
            let wrong = every::run(&setup, &script, kind, a.part)?;
            for (what, w) in &wrong {
                let name = format!("every-{kind}-{:08x}.txt", ft_base::crc32(0, what.as_bytes()));
                let lines: String = w.script.iter().map(|d| format!("{d}\n")).collect();
                write(&a.out.join(&name), &format!("{}\n{lines}", options.line()))?;
                write(&a.out.join(name.replace(".txt", ".log")), &format!("{}\n", w.history.join("\n")))?;
                println!(
                    "{} times, first at {}: {}: {}\n  {name}",
                    w.times,
                    w.first,
                    what.split(':').next().unwrap_or(""),
                    w.said
                );
            }
            Ok(wrong.is_empty())
        }
        ["shorten", script, law] => {
            let all = runs::read_all(&read(script)?)?;
            let law = trace::Law::ALL.into_iter().find(|l| l.to_string() == law).ok_or(format!("{law}?"))?;
            let less = runs::shorten(&a.options, all, law)?;
            println!("{}", a.options.line());
            less.iter().for_each(|d| println!("{d}"));
            Ok(true)
        }
        _ => Err(HELP.into()),
    }
}
fn main() -> ExitCode {
    // a request that must not fail and does: the thread ends like by any other panic
    std::alloc::set_alloc_error_hook(|l| {
        let _desk = mem::count_for(None);
        panic!("no memory for {} bytes", l.size())
    });
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
