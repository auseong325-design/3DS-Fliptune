// SPDX-License-Identifier: GPL-3.0-only
//! Separate process so no live Console shares the failing allocator.
extern "C" {
    fn chip_fail_shader(n: i32);
    fn chip_black_screens() -> u32;
    fn gfx_open() -> bool;
    fn gfx_close();
}

#[test]
fn no_memory_for_either_program_or_its_constants() {
    ft_chip::probe();
    // SAFETY: the only user of the C renderer in this process. Each failed open cleans itself up.
    unsafe {
        for n in 1..=4 {
            chip_fail_shader(n);
            assert!(!gfx_open(), "allocation {n}");
        }
        chip_fail_shader(0);
        assert!(gfx_open());
        assert_eq!(chip_black_screens(), 3);
        assert!(!gfx_open());
        gfx_close();
    }
}
