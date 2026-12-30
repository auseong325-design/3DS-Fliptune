// SPDX-License-Identifier: MIT
// Also applies to direct Cargo builds without a shell wrapper.
fn main() {
    println!("cargo:rerun-if-env-changed=FT_CODECS");
    println!("cargo:rustc-check-cfg=cfg(ft_all_codecs)");
    println!("cargo:rustc-check-cfg=cfg(ft_audio_codecs)");
    match std::env::var("FT_CODECS").as_deref() {
        Ok("free") | Err(std::env::VarError::NotPresent) => {}
        Ok("audio") => println!("cargo:rustc-cfg=ft_audio_codecs"),
        Ok("all") => {
            println!("cargo:rustc-cfg=ft_audio_codecs");
            println!("cargo:rustc-cfg=ft_all_codecs");
        }
        _ => panic!("FT_CODECS must be free, audio or all"),
    }
}
