# SPDX-License-Identifier: GPL-3.0-only
# Source before selecting caches. Empty and misspelled options are errors.
export FT_CODECS=${FT_CODECS-free}
case $FT_CODECS in
  free|audio|all) ;;
  *) echo "FT_CODECS must be free, audio or all" >&2; exit 2 ;;
esac
if [[ ${FT_RELEASE:-0} == 1 && $FT_CODECS != free ]]; then
  echo "Releases require FT_CODECS=free" >&2; exit 2
fi
