// SPDX-License-Identifier: MIT
use std::{env, f64::consts::PI, fs, path::PathBuf};

fn i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1., 1.);
    for k in 1..32 {
        term *= (x / (2. * k as f64)).powi(2);
        sum += term;
    }
    sum
}

fn prototype(t: f64, radius: f64) -> f64 {
    let x = PI * t;
    let sinc = if t == 0. { 1. } else { x.sin() / x };
    let w = (1. - (t / radius).powi(2)).max(0.).sqrt();
    sinc * i0(10.1 * w) / i0(10.1)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rustc-check-cfg=cfg(dsp_proof)");
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("arm") {
        use std::process::Command;
        println!("cargo:rerun-if-changed=arm/kernels.S");
        let obj = dir.join("kernels.o");
        let archive = dir.join("libftkernels.a");
        assert!(Command::new("arm-none-eabi-gcc")
            .args([
                "-c",
                "-march=armv6k",
                "-mtune=mpcore",
                "-mfpu=vfp",
                "-mfloat-abi=hard",
                "-mtp=soft",
                "-marm",
                "arm/kernels.S",
                "-o"
            ])
            .arg(&obj)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("arm-none-eabi-ar").arg("crs").arg(archive).arg(obj).status().unwrap().success());
        println!("cargo:rustc-link-search=native={}", dir.display());
        println!("cargo:rustc-link-lib=static=ftkernels");
    }
    // Piecewise cubics through four consecutive samples of the continuous kernel.
    let mut code = String::new();
    println!("cargo:rerun-if-changed=tools/weights.txt");
    let mut lines = include_str!("tools/weights.txt").lines();
    for radius in [24, 32, 36, 44, 52] {
        let weights: Vec<f64> = match radius {
            32 | 36 => lines.next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect(),
            _ => Vec::new(),
        };
        let sample = |t: f64| {
            if weights.is_empty() {
                prototype(t, radius as f64)
            } else {
                let x = PI * t / radius as f64;
                weights.iter().enumerate().map(|(i, a)| a * (i as f64 * x).cos()).sum()
            }
        };
        code.push_str(&format!("static FIR{radius}: &[[f32; 4]] = &[\n"));
        for i in 0..radius * 32 {
            let [a, b, c, d] = [-1, 0, 1, 2].map(|j| sample((i + j) as f64 / 32.));
            let row = [b, (6. * c - 3. * b - 2. * a - d) / 6., (a - 2. * b + c) / 2., (d - a + 3. * (b - c)) / 6.];
            code.push_str(&format!("{:?},\n", row.map(|x| x as f32)));
        }
        code.push_str("];\n");
    }
    fs::write(dir.join("fir.rs"), code).unwrap();
}
