# Ittiam MPEG-H 3D Audio LC decoder for local testing

The C sources and their headers were selected from the upstream [decoder tree](https://github.com/ittiam-systems/libmpegh/tree/f7ff0ac78d4d83f0b853bf2dff2ef075c92724f8/decoder) at commit `f7ff0ac78d4d83f0b853bf2dff2ef075c92724f8`. Retain the original [README](README.md), [LICENSE](LICENSE) and [LICENSE2](LICENSE2) together. The upstream copyright notices and disclaimers apply. No third-party patent rights are granted. Check whether the required patent licenses cover an intended use before making this available. Contributor names cannot be used to imply endorsement.

FlipTune uses only the standard C decoder in the personal full build. The encoder, reference test programs, test media and MP4 reader are excluded. The public source and binary release profiles do not select this component.

## Local changes

- `ia_core_coder_create.h`, `ia_core_coder_create.c`, `ia_core_coder_decode_main.c` and `impeghd_api.c` omit unused scene, object, HOA, external rendering, binaural, earcon, preroll and DRC state and processing. Speaker conversion and the peak limiter remain enabled.
- `ia_core_coder_init_config.c` and `impeghd_mhas_parse.c` restrict decoding to a checked channel-based stream sharing one configuration. Unsupported layouts and extensions return errors. The application only supplies the initial configuration and complete frames.
- `impeghd_api.c` also adds a caller-owned allocation path, aligns pointer-bearing data on 64-bit hosts and avoids a duplicate clear of the decoder data. The original entry point remains available.
- `ia_core_coder_ext_ch_ele.c` and `impeghd_error_codes.h` reject time-domain core frames before the unused LPD paths. `ia_core_coder_process.c` clears the active sample planes and the stereo destination only.
- `ia_core_coder_arith_dec.c` checks the arithmetic interval and uses an equivalent scaled integer comparison during the cumulative frequency search. This avoids division on ARM11.
- `ia_core_coder_igf_dec.c` checks the tile count before copying tile records.
- `impeghd_format_conv_init.c` reports a conversion failure to the caller instead of terminating the process.
- FlipTune supplies the independent pool and unpacks 24-bit output in [mpegh.c](../mpegh.c). The native library includes no application files, songs or externally supplied rendering filters.
