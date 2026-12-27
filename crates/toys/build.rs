// SPDX-License-Identifier: MIT
use std::{env, path::PathBuf, process::Command};
fn run(cmd: &mut Command) {
    assert!(cmd.status().expect("C toolchain").success(), "{cmd:?}");
}
fn main() {
    println!("cargo:rerun-if-changed=c");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // tools/count runs the same instructions under Linux
    let ctr = env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("arm");
    let prefix = if ctr { "arm-none-eabi-" } else { "" };
    let mut ar = Command::new(format!("{prefix}ar"));
    ar.arg("crs").arg(out.join("libftphones.a"));
    for file in [
        "pocket/core/pocket",
        "pocket/games/plane",
        "pocket/skin/small",
        "phone_text",
        "phone_strap",
        "typing",
        "fold",
        "bridge",
        "lcd",
    ] {
        let obj = out.join(format!("{}.o", file.rsplit('/').next().unwrap()));
        let mut cc = Command::new(if ctr {
            "arm-none-eabi-gcc".to_owned()
        } else {
            env::var("CC").unwrap_or_else(|_| "cc".into())
        });
        cc.args(["-O2", "-std=c11", "-fwrapv", "-ffunction-sections", "-fdata-sections", "-Wall", "-Wextra"]);
        if ctr {
            cc.args(["-march=armv6k", "-mtune=mpcore", "-mfpu=vfp", "-mfloat-abi=hard", "-mtp=soft", "-marm"]);
        } else {
            cc.arg("-fPIC");
        }
        run(cc.arg("-c").arg(format!("c/{file}.c")).arg("-o").arg(&obj));
        ar.arg(obj);
    }
    run(&mut ar);
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=ftphones");
}
