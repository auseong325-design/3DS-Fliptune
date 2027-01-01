// SPDX-License-Identifier: GPL-3.0-only
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

/// The decoders for the present state of `codec/`, built if nobody has done so yet.
fn built(kind: &str) -> Option<PathBuf> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for file in std::fs::read_dir(&here).unwrap().flatten().filter(|f| f.path().is_file()) {
        println!("cargo:rerun-if-changed={}", file.path().display());
    }
    println!("cargo:rerun-if-changed={}", here.join("extras").display());
    let sources = PathBuf::from(env::var_os("HOME")?).join("ctr/codec/ffmpeg-9.1");
    if !cfg!(target_os = "linux") || !sources.is_dir() {
        return None;
    }
    let out = Command::new("bash").arg(here.join("build.sh")).arg(kind).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    Some(PathBuf::from(String::from_utf8(out.stdout).unwrap().trim()).join("lib"))
}

fn main() {
    println!("cargo:rerun-if-env-changed=FT_CODECS");
    println!("cargo:rustc-check-cfg=cfg(ft_render)");
    println!("cargo:rerun-if-env-changed=FT_RENDER_LIB");
    // codec/render/build.sh makes it: build-app.sh for the console, `share` for all copies on a PC
    let ctr = env::var("TARGET").unwrap().starts_with("armv6k-nintendo-3ds");
    let shared = || {
        let dir = PathBuf::from(env::var_os("HOME")?).join("ctr/codec/host/render-127-v2");
        println!("cargo:rerun-if-changed={}", dir.join("librender.a").display());
        (cfg!(target_os = "linux") && env::var("TARGET") == env::var("HOST") && dir.join("librender.a").is_file())
            .then_some(dir)
    };
    if let Some(path) = env::var_os("FT_RENDER_LIB").map(PathBuf::from).or_else(shared) {
        println!("cargo:rerun-if-changed={}", path.join("librender.a").display());
        println!("cargo:rustc-link-search=native={}", path.display());
        println!("cargo:rustc-link-lib=static=render");
        if ctr {
            println!("cargo:rustc-link-search=native=/opt/devkitpro/portlibs/3ds/lib");
        }
        println!("cargo:rustc-link-lib=z");
        println!("cargo:rustc-cfg=ft_render");
    }
    println!("cargo:rustc-check-cfg=cfg(ft_native)");
    println!("cargo:rustc-check-cfg=cfg(ft_extra)");
    println!("cargo:rerun-if-env-changed=FT_CODEC_LIB");
    let given = env::var_os("FT_CODEC_LIB").map(PathBuf::from);
    let Some(dir) = given.or_else(|| match ctr {
        true => built("arm"),
        false if env::var("TARGET") == env::var("HOST") => built("host"),
        false => None,
    }) else {
        return;
    };
    let choice = env::var("FT_CODECS").unwrap_or_else(|_| "free".into());
    let stamp = dir.join("ft-codecs");
    println!("cargo:rerun-if-changed={}", stamp.display());
    assert_eq!(std::fs::read_to_string(stamp).expect("missing codec choice").trim(), choice, "wrong FT_CODECS");
    let libs = ["dec", "avcodec", "avutil", "opus"];
    for lib in libs {
        let file = dir.join(format!("lib{lib}.a"));
        println!("cargo:rerun-if-changed={}", file.display());
        if !file.is_file() {
            return;
        }
    }
    println!("cargo:rustc-link-search=native={}", dir.display());
    for lib in libs {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    if choice == "all" {
        let extra = dir.join("libextra.a");
        assert!(extra.is_file(), "rebuild the full native library including libextra.a");
        println!("cargo:rerun-if-changed={}", extra.display());
        println!("cargo:rustc-link-lib=static=extra");
        let xaac = dir.join("libxaac.a");
        assert!(xaac.is_file(), "rebuild the personal audio library with libxaac");
        println!("cargo:rerun-if-changed={}", xaac.display());
        println!("cargo:rustc-link-lib=static=xaac");
        let mpegh = dir.join("libmpegh.a");
        assert!(mpegh.is_file(), "rebuild the personal audio library with libmpegh");
        println!("cargo:rerun-if-changed={}", mpegh.display());
        println!("cargo:rustc-link-lib=static=mpegh");
        println!("cargo:rustc-cfg=ft_extra");
    }
    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-cfg=ft_native");
}
