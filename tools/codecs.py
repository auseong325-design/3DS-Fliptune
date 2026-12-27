# SPDX-License-Identifier: GPL-3.0-only
"""Check the symbols that survived garbage collection in a public 3DS executable."""
import re
import subprocess
import sys

# AC-3 uses this options class and the default coupling bands. WMV1/2 use the
# Microsoft MPEG-4 VLCs. SVQ3 uses the H.264 tables, transform and predictors;
# RV30/40 and VP8 also use the pixel and prediction primitives.
shared = set("""
ac3_eac3_decoder_class ff_eac3_default_cpl_band_struct
ff_h264_add_pixels4_8_c ff_h264_add_pixels8_8_c
ftv_ff_msmp4_vc1_vlcs_init_once msmp4_vc1_vlcs_init
""".split())
shared.update("ftv_ff_h264" + suffix for suffix in """
_pred_init _pred_init_arm dsp_init dsp_init_arm chroma_init chroma_init_arm qpel_init qpel_init_arm
_check_intra4x4_pred_mode _check_intra_pred_mode _chroma_qp _quant_div6 _quant_rem6 _dequant4_coeff_init
_i_mb_type_info _chroma_dc_scan _golomb_to_inter_cbp _golomb_to_intra4x4_cbp _golomb_to_pict_type
_idct_add_8_c _idct8_add_8_c _idct_dc_add_8_c _idct8_dc_add_8_c _idct_add16_8_c _idct_add16intra_8_c
_idct8_add4_8_c _idct_add8_8_c _idct_add8_422_8_c _luma_dc_dequant_idct_8_c _chroma422_dc_dequant_idct_8_c
_chroma_dc_dequant_idct_8_c
""".split())

excluded = re.compile(
    r"wmapro|wmalossless|eac3|atrac9|xma[12]|(?:^|_)als_|fastaudio|mobiclip|wmv3|vc1|ff_h264|"
    r"aacps|(?:^|_)ps_|(?:^|_)sbr(?!k|ow)|aacsbr|aac_sbr|aac_eld|windowing_e?ld|decode_eld|"
    r"(?:swb_offset|tns_max_bands)_(?:480|512)|aac.*usac"
)


def check(elf):
    lines = subprocess.check_output(["arm-none-eabi-nm", "--defined-only", elf], text=True)
    names = {line.split()[-1] for line in lines.splitlines() if line.strip()}
    for name in sorted(names):
        if name.startswith("_R"):  # Rust container names, including XMA and H.264
            continue
        if excluded.search(name) and name.partition(".")[0] not in shared:
            sys.exit(f"{elf}: excluded codec symbol in free build: {name}")
    for name in ("ff_aac_decoder", "ff_ac3_decoder", "ftv_ff_mpeg4_decoder", "ftv_mvd_open"):
        if name not in names:
            sys.exit(f"{elf}: missing {name}, cannot verify this executable")
    print(f"free codecs: checked {len(names)} linked symbols, including AAC, AC-3, MPEG-4 and MVD")


if __name__ == "__main__":
    check(sys.argv[1])
