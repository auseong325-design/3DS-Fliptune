// SPDX-License-Identifier: MIT
use std::{env, path::PathBuf, process::Command};
fn main() {
    let target = env::var("TARGET").unwrap();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let arm = target.starts_with("armv6k-nintendo-3ds") || target == "arm-unknown-linux-musleabihf";
    let prefix = if arm {
        "arm-none-eabi-"
    } else if target.starts_with("arm") && target.contains("linux") {
        "arm-linux-gnueabihf-"
    } else {
        ""
    };
    let mut ar = Command::new(format!("{prefix}ar"));
    ar.arg("rcs").arg(out.join("libftpictures.a"));
    let parts = "bio cio dwt event function_list ht_dec image invert j2k jp2 mct mqc openjpeg pi sparse_array t1 t2 tcd tgt thread still";
    let av = env::var_os("CARGO_FEATURE_AVIF").is_some();
    let mut units: Vec<_> = parts.split_whitespace().map(|part| (part, 0)).collect();
    let xl = env::var_os("CARGO_FEATURE_JXL").is_some();
    if av || xl {
        units.push(("room", 0))
    }
    if xl {
        units.push(("jxl", 0))
    }
    let high = env::var_os("CARGO_FEATURE_AVIF_HIGH").is_some();
    if av {
        units.push(("avif", 0));
        let source = "cdf ctx data decode dequant_tables getbits intra_edge itx_1d lf_mask lib mem msac obu pal picture qm ref scan tables cdef_apply_tmpl cdef_tmpl ipred_prepare_tmpl ipred_tmpl itx_tmpl lf_apply_tmpl loopfilter_tmpl looprestoration_tmpl lr_apply_tmpl mc_tmpl recon_tmpl";
        units.extend(source.split_whitespace().map(|part| (part, 8)));
        if high {
            units.extend(source.split_whitespace().filter(|part| part.ends_with("_tmpl")).map(|part| (part, 16)));
        }
    }
    for (part, depth) in units {
        let obj = out.join(format!("photo_{part}_{depth}.o"));
        let mut c = Command::new(format!("{prefix}gcc"));
        c.args([
            "-std=gnu11",
            "-Os",
            "-DNDEBUG",
            "-fno-strict-aliasing",
            "-fwrapv",
            "-ffunction-sections",
            "-fdata-sections",
        ]);
        if arm {
            c.args([
                "-march=armv6k",
                "-mtune=mpcore",
                "-mfloat-abi=hard",
                "-mfpu=vfp",
                "-mtp=soft",
                "-mno-unaligned-access",
            ]);
        } else {
            c.arg("-fPIC");
        }
        let dir = if depth > 0 || part == "avif" {
            c.args(["-Inative/dav1d", "-Inative/dav1d/include"]);
            if high {
                c.arg("-DCONFIG_16BPC=1");
            }
            if part.ends_with("_tmpl") {
                c.arg(format!("-DBITDEPTH={depth}"));
            }
            if depth > 0 {
                "native/dav1d/src"
            } else {
                "native"
            }
        } else if matches!(part, "room" | "jxl") {
            "native"
        } else {
            c.args(["-Inative/openjp2", "-include", "native/quiet.h"]);
            if part == "still" {
                "native"
            } else {
                "native/openjp2"
            }
        };
        assert!(c.arg("-c").arg(format!("{dir}/{part}.c")).arg("-o").arg(&obj).status().unwrap().success());
        ar.arg(obj);
    }
    assert!(ar.status().unwrap().success());
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=ftpictures");
}
