# SPDX-License-Identifier: GPL-3.0-only
"""Prepare a private source overlay for the pinned FFmpeg 9.1 audio build."""
from pathlib import Path
import re
import sys

source, target = map(Path, sys.argv[1:3])
edition = sys.argv[3] if len(sys.argv) == 4 else "free"
if len(sys.argv) not in (3, 4) or edition not in ("free", "audio"):
    raise SystemExit("free.py SOURCE TARGET [free|audio]")
keep_he = edition == "audio"


def overlay(folder=""):
    here = target / folder
    here.mkdir(exist_ok=True)
    for item in (source / folder).iterdir():
        dest = here / item.name
        if item.relative_to(source).as_posix() in {"libavcodec", "libavcodec/aac", "libavcodec/arm"}:
            overlay(item.relative_to(source))
        elif not dest.exists():
            dest.symlink_to(item)


def change(name, *edits):
    path = Path("libavcodec") / name
    text = (source / path).read_text()
    for pattern, replacement in edits:
        text, n = re.subn(pattern, replacement, text, flags=re.M)
        if not n:
            raise ValueError(f"{path}: expected {pattern} in FFmpeg 9.1")
    mark = "Modified by Fliptune, 2026-12-28. See codec/free.py."
    note = f"# {mark}" if path.name == "Makefile" else f"/* {mark} */"
    # Replace the link itself. Never write through to the original.
    tmp = (target / path).with_suffix(".new")
    tmp.write_text(note + "\n" + text)
    tmp.replace(target / path)


# Only free cuts the SBR/PS decoder. Both overlays still remove LD/ELD,
# USAC and the enhanced AC-3 path from the shared decoder sources.
def core_change(name, *edits):
    if not keep_he:
        change(name, *edits)


def core_edits(*edits):
    return () if keep_he else edits


overlay()
core_change("Makefile", (r"aacsbr.o aacps_common.o aacps_float.o ", ""),
       (r"sbrdsp.o aacpsdsp_float.o ", ""))
core_change("arm/Makefile", (r"^.*CONFIG_AAC_DECODER.*\n.*sbrdsp.*\n", ""))
change("aac/Makefile", (r"aac/aacdec_float.o [\s\S]*?aac/aacdec_usac_mps212.o", "aac/aacdec_float.o"))
# The Main predictor belongs to the two core channels. Normally SBR owns their allocation.
core_change("aac/aacdec_float.c", (r"    ff_aac_sbr_init\(\);", ""),
       (r"^av_cold int ff_aac_decode_init_float", """#include "libavutil/mem.h"
int ft_aac_channels(ChannelElement **out);
int ft_aac_channels(ChannelElement **out)
{
    struct Core {
        ChannelElement channels;
        PredictorState state[2][MAX_PREDICTORS];
    } *core = av_mallocz(sizeof(*core));
    if (!core)
        return AVERROR(ENOMEM);
    for (int i = 0; i < 2; i++)
        core->channels.ch[i].predictor_state = core->state[i];
    *out = &core->channels;
    return 0;
}

av_cold int ff_aac_decode_init_float"""))
core_change("aac/aacdec_proc_template.c", (r"^    SET\(sbr_.*\n", ""))
change("aac/aacdec_dsp_template.c",
       (r"^static void AAC_RENAME\(imdct_and_windowing_ld\)[\s\S]*?(?=^static void AAC_RENAME\(clip_output)", ""),
       (r"^    SET\(imdct_and_windowing_e?ld\);\n", ""))
core_change("aac/aacdec_tab.c", (r"^/// Huffman tables for SBR[\s\S]*?^}\n", ""),
       (r"^    ff_ps_init_common\(\);\n", ""),
       (r"^    init_sbr_tables\(\);\n", ""))
change("aactab.c", (r"^(?:static )?const .*?(?:swb_|tns_max_bands_|aac_eld_window_)(?:offset_)?(?:480|512).*?=[^;]*;", ""))
change("aac/aacdec.c",
       *core_edits((r"int ret = ac->proc.sbr_ctx_alloc_init.*", """extern int ft_aac_channels(ChannelElement **);
            int ret = ft_aac_channels(&ac->che[type][id]);"""),
       (r"^ +ac->proc.sbr_ctx_close.*\n", "")),
       (r"^static int decode_eld_specific_config[\s\S]*?^}\n", ""),
       (r"^    if \(m4ac->object_type == AOT_ER_AAC_LD &&[\s\S]*?^    }", "" if keep_he else "    m4ac->sbr = m4ac->ps = 0;"),
       (r"^    case AOT_AAC_SSR:\n", ""),
       (r"^    case AOT_AAC_LTP:\n    case AOT_ER_AAC_LC:\n    case AOT_ER_AAC_LD:", "    case AOT_AAC_LTP:"),
       (r"^    case AOT_ER_AAC_ELD:\n        if \(\(ret = decode_eld[\s\S]*?^#endif\n", ""),
       *core_edits((r"^    int crc_flag = 0;\n", ""),
       (r"^    case EXT_SBR_DATA_CRC:[\s\S]*?(?=^    case EXT_DYNAMIC_RANGE:)", ""),
       (r"^ +if \(ac->oc\[1\].m4ac.sbr > 0\) \{[\s\S]*?^                    }\n", "")),
       (r"^    case AOT_ER_AAC_LD:\n        imdct_and_window[\s\S]*?(?=^    default:)", ""),
       (r"^    MDCT_INIT\(ac->mdct(480|512),.*\n", ""),
       (r"^        if \(aot == AOT_ER_AAC_LD \|\| aot == AOT_ER_AAC_ELD\) \{[\s\S]*?^        } else \{", "        {"),
       (r"^static int aac_decode_er_frame[\s\S]*?^}\n", ""),
       (r"^    case AOT_ER_AAC_LC:\n    case AOT_ER_AAC_LTP:\n    case AOT_ER_AAC_LD:\n    case AOT_ER_AAC_ELD:[\s\S]*?^        break;\n", ""),
       (r"^    ff_aac_usac_reset_state.*\n", ""),
       (r"^    if \(ac->oc\[1\].m4ac.object_type == AOT_USAC\) \{[\s\S]*?^    } else \{", "    {"),
       (r"^    int frames = 1 \+ \(m4ac->sbr == 1\);[\s\S]*?^    return \(frame \* frames\) << upsampled;",
        """    int frames = 1 + (m4ac->sbr == 1);
    int upsampled = m4ac->sbr == 1 && m4ac->ext_sample_rate > m4ac->sample_rate;
    return (frame * frames) << upsampled;""" if keep_he else "    return frame;"),
       (r"^ +case AOT_ER_AAC_LD:\n", ""),
       (r"^        if \(aot == AOT_ER_AAC_LD &&[\s\S]*?^        }", ""),
       (r"^                if \(aot == AOT_ER_AAC_LD\) \{[\s\S]*?^                }", ""),
       (r"aot != AOT_ER_AAC_ELD", "1"),
       (r"ac->oc\[1\].m4ac.object_type == AOT_ER_AAC_E?LD", "0"),
       (r"^    if \(size > 0\) \{\n        if \(!ac->warned_num", """    if (size > 0) {
        if (hdr_info.object_type == AOT_AAC_SSR)
            return AVERROR_INVALIDDATA;
        if (!ac->warned_num"""))
# Reject enhanced frames in the shared parser, including inside an AC-3 stream.
change("ac3_parser.c", (r"^static int eac3_parse_header[\s\S]*?^}\n", ""),
       (r"^        /\* Enhanced AC-3 \*/[\s\S]*?(?=^    })", "        return AC3_PARSE_ERROR_BSID;\n"))
change("ac3dec.c", (r"^ +s->eac3 += [01];\n", ""), (r"s->eac3\b", "0"),
       (r"s->channel_uses_aht\[ch\] \?\n +ff_eac3_hebap_tab : ", ""),
       (r"if \(s->frame_type == EAC3_FRAME_TYPE_DEPENDENT\)", "if (0)"),
       (r"if \(s->lfe_mix_level_exists\)", "if (0)"))
