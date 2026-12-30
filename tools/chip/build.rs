// SPDX-License-Identifier: GPL-3.0-only
//! Builds app/csrc/gfx.c, probe/csrc/gpu.c and the libraries under them for this PC. The sources of the libraries: libctru in
//! $CTR_LIBCTRU, citro3d in $CTR_CITRO3D.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn run(c: &mut Command) {
    let good = c.status().unwrap_or_else(|e| panic!("{c:?}: {e}")).success();
    assert!(good, "{c:?}");
}
fn from_env(name: &str, usual: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={name}");
    env::var_os(name).map_or_else(|| PathBuf::from(env::var("HOME").unwrap()).join(usual), PathBuf::from)
}
fn files(dir: &Path, wanted: &[&str]) -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().collect();
    all.sort_by_key(|f| f.file_name());
    let paths = all.into_iter().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "c"));
    paths.filter(|p| wanted.is_empty() || wanted.contains(&p.file_name().unwrap().to_str().unwrap())).collect()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let kit = PathBuf::from(env::var("DEVKITPRO").unwrap_or("/opt/devkitpro".into()));
    let (ctru, citro) = (from_env("CTR_LIBCTRU", "ctr/libctru/libctru"), from_env("CTR_CITRO3D", "ctr/ref/citro3d"));
    for f in ["app/csrc", "app/shaders", "probe/csrc/gpu.c", "probe/shaders", "tools/chip/csrc", "tools/chip/build.rs"]
    {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }

    // the programs of the chip, as symbols like those of bin2s
    let programs = [
        ("gfx", vec!["app/shaders/flat.v.pica", "app/shaders/solid.v.pica"]),
        ("scene", vec!["probe/shaders/scene.v.pica"]),
    ];
    let mut bytes = String::from("\t.section .rodata\n");
    for (name, from) in &programs {
        let bin = out.join(format!("{name}.shbin"));
        run(Command::new(kit.join("tools/bin/picasso")).arg("-o").arg(&bin).args(from.iter().map(|f| root.join(f))));
        run(Command::new("python3").arg(root.join("app/shaders/check.py")).arg(&bin));
        let n = fs::metadata(&bin).unwrap().len();
        bytes += &format!("\t.balign 8\n\t.globl {name}_shbin, {name}_shbin_size\n{name}_shbin: .incbin \"{}\"\n\t.balign 4\n{name}_shbin_size: .long {n}\n", bin.display());
        let head =
            format!("#include <3ds/types.h>\nextern const u8 {name}_shbin[];\nextern const u32 {name}_shbin_size;\n");
        fs::write(out.join(format!("{name}_shbin.h")), head).unwrap();
    }
    bytes += "\t.section .note.GNU-stack,\"\",@progbits\n";
    fs::write(out.join("programs.s"), bytes).unwrap();
    for name in ["atlas", "desk", "room", "shade"] {
        let head = format!("#include <3ds/types.h>\nextern u8 {name}_t3x[];\nextern u32 {name}_t3x_size;\n");
        fs::write(out.join(format!("{name}_t3x.h")), head).unwrap();
    }

    let mut sources = vec![root.join("app/csrc/gfx.c"), root.join("probe/csrc/gpu.c"), out.join("programs.s")];
    sources.extend(files(&root.join("tools/chip/csrc"), &[]));
    sources.extend(files(&ctru.join("source/gpu"), &["gpu.c", "gx.c", "shaderProgram.c", "shbin.c"]));
    let lcd = ctru.join("source/gfx.c");
    let black = out.join("first_black.c");
    println!("cargo:rerun-if-changed={}", lcd.display());
    run(Command::new("patch")
        .args(["-s", "-F0", "-o"])
        .arg(&black)
        .arg(lcd)
        .arg(root.join("app/csrc/first-black.patch")));
    sources.push(black);
    sources.extend(files(&ctru.join("source/util/decompress"), &["decompress.c"]));
    sources.extend(files(&citro.join("source"), &[]));
    sources.extend(files(&citro.join("source/maths"), &[]));
    let mut objects = vec![];
    for (i, s) in sources.iter().enumerate() {
        let o = out.join(format!("{i}.o"));
        let mut c = Command::new("gcc");
        if s.ends_with("shaderProgram.c") {
            c.arg("-Dmalloc=chip_shader_alloc");
        }
        c.args(["-std=gnu11", "-O1", "-g", "-w", "-D__3DS__", "-D_GNU_SOURCE", "-ffunction-sections"]);
        // the numbers of the registers are 32 bits wide there and here; addresses lie below 4 GB
        c.args(["-Wno-int-to-pointer-cast", "-Wno-pointer-to-int-cast"]);
        c.arg("-I").arg(root.join("tools/chip/csrc")).arg("-I").arg(&out).arg("-I").arg(root.join("app/csrc"));
        c.arg("-I")
            .arg(root.join("probe/csrc"))
            .arg("-I")
            .arg(kit.join("libctru/include"))
            .arg("-I")
            .arg(ctru.join("source"));
        // as the app is handed out
        c.arg("-DNDEBUG");
        run(c.arg("-c").arg(s).arg("-o").arg(&o));
        objects.push(o);
    }
    let lib = out.join("libchip_c.a");
    _ = fs::remove_file(&lib);
    run(Command::new("ar").arg("crs").arg(&lib).args(&objects));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=chip_c");
    println!("cargo:rustc-link-lib=m");

    // what the registers are called
    let text = fs::read_to_string(kit.join("libctru/include/3ds/gpu/registers.h")).unwrap();
    let mut names = String::from("&[\n");
    for l in text.lines() {
        let mut w = l.split_whitespace();
        let (Some("#define"), Some(name), Some(n)) = (w.next(), w.next(), w.next()) else { continue };
        let (Some(name), Some(n)) = (name.strip_prefix("GPUREG_"), n.strip_prefix("0x")) else { continue };
        if u32::from_str_radix(name, 16).is_err() {
            names += &format!("    (0x{n}, \"{name}\"),\n");
        }
    }
    fs::write(out.join("names.rs"), names + "]\n").unwrap();
}
