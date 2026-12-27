// SPDX-License-Identifier: MIT
use std::{env, path::PathBuf, process::Command};
fn main() {
    let target = env::var("TARGET").unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // The bridge only needs memcpy/memset. Use the same ARMv6 objects for Linux user-mode tests.
    let arm11 = target.starts_with("armv6k-nintendo-3ds") || target == "arm-unknown-linux-musleabihf";
    let (cc, ar) = if arm11 {
        ("arm-none-eabi-gcc", "arm-none-eabi-ar")
    } else if target.starts_with("arm") && target.contains("linux") {
        ("arm-linux-gnueabihf-gcc", "arm-linux-gnueabihf-ar")
    } else {
        ("cc", "ar")
    };
    let mut c = Command::new(cc);
    if target.contains("linux") {
        c.arg("-fPIC");
    }
    if arm11 {
        c.args(["-march=armv6k", "-mtune=mpcore", "-mfloat-abi=hard", "-mfpu=vfp", "-mtp=soft"]);
    }
    assert!(c
        .args([
            "-std=c11",
            "-O2",
            "-fno-strict-aliasing",
            "-ffunction-sections",
            "-fdata-sections",
            "-c",
            "native/read.c",
            "-o"
        ])
        .arg(out.join("read.o"))
        .status()
        .unwrap()
        .success());
    assert!(Command::new(ar)
        .arg("rcs")
        .arg(out.join("libftphoto.a"))
        .arg(out.join("read.o"))
        .status()
        .unwrap()
        .success());
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=ftphoto");
}
