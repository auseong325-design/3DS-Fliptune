# SPDX-License-Identifier: MIT
"""Makes the tables for finding and sorting Chinese characters out of the Unicode Han Database (Unihan 16.0,
https://www.unicode.org/Public/16.0.0/ucd/Unihan.zip, licenses/Unicode.txt).

  python3 crates/text/tables/han.py <folder with Unihan_*.txt> <folder of the assets>

  han.bin      number of syllables (u16), number of further readings (u16); each syllable: pinyin (6 bytes, `v` for ü, zeros
               behind it) and zhuyin (3 bytes, 1 is U+3105), in the order of the alphabet; for each character from U+4E00 to
               U+9FFF its reading: syllable + 1024 * tone, 0x8000 if there are further ones, 0xFFFF none; the further ones:
               character, syllable, sorted
  strokes.bin  for each character from U+4E00 to U+9FFF the number of its strokes
  kana.bin     number of characters (u16), and how many of the places below are smaller than 65,536 (u16); the characters
               of JIS X 0208 in its order; the same sorted; for each of those where its readings begin (the lower half, in
               the bytes behind); the readings: 1 is U+3041, a 0 behind each
All numbers with the low byte first.
"""
import re
import struct
import sys
import unicodedata as ud
from pathlib import Path

FIRST, LAST = 0x4E00, 0x9FFF
TONES = {"\u0304": 1, "\u0301": 2, "\u030c": 3, "\u0300": 4}
INITIALS = dict(zip("b p m f d t n l g k h j q x zh ch sh r z c s".split(), "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙ"))
FINALS = dict(zip(
    "a o e ê ai ei ao ou an en ang eng er i ia io ie iai iao iu ian in iang ing u ua uo uai ui uan un uang ong v ve van vn iong".split(),
    "ㄚ ㄛ ㄜ ㄝ ㄞ ㄟ ㄠ ㄡ ㄢ ㄣ ㄤ ㄥ ㄦ ㄧ ㄧㄚ ㄧㄛ ㄧㄝ ㄧㄞ ㄧㄠ ㄧㄡ ㄧㄢ ㄧㄣ ㄧㄤ ㄧㄥ ㄨ ㄨㄚ ㄨㄛ ㄨㄞ ㄨㄟ ㄨㄢ ㄨㄣ ㄨㄤ ㄨㄥ ㄩ ㄩㄝ ㄩㄢ ㄩㄣ ㄩㄥ".split()))


# How characters are read in names of people, places and songs, where Unihan has only the readings of the dictionary. Written
# down by hand: each reading, and the characters that have it.
IN_NAMES = """
あ 安阿亜|あき 明昭彰章晃秋朗彬|あつ 淳敦篤厚|あさ 麻朝|い 衣井|え 恵慧絵江衛依|お 雄夫男生央|おさむ 治修理|おと 音|かず 和一数|かつ 勝克|かみ 神上|かん 神|
き 希輝来樹紀貴生|きよ 清|きよし 清潔|くら 蔵倉|くわ 桑|けい 佳恵景圭慶啓|けし 景|けん 健賢謙|こう 倖光幸宏孝弘浩晃康|こと 琴|ご 吾護|さ 沙紗佐咲早|さい 斉斎齋|さき 咲崎|
し 椎司師志|しい 椎|しげ 茂重繁成滋|じゅん 淳順純潤|じょう 譲丈城|すけ 祐介佑輔助亮|すすむ 進|すみ 純澄|ず 津|たか 孝隆貴崇敬高尚|たく 拓卓|たけ 武健岳|たけし 剛武健猛|たつ 達辰龍竜|ただ 忠|ただし 正忠匡|たみ 民|だい 大|ち 千智知|つかさ 司|つとむ 勉努|つね 恒常|つよし 剛毅強|てつ 哲徹鉄|てる 輝照|と 人斗翔登|とう 任|とおる 徹透|
とし 俊敏利寿年|とも 智知朋友朝倫|な 奈菜那名|なお 尚直|なだ 涙|なり 成也|ね 音|の 野乃|のぞみ 望希|のぶ 信伸宣延|のり 典則紀徳憲範教法|は 葉羽|はじめ 元一|はる 治春晴陽遥悠玄|はるか 遥悠|
はた 秦畑|ひこ 彦|ひさ 久寿尚|ひで 英秀|ひと 仁人|ひとし 仁均|ひとみ 瞳|ひろ 弘浩宏博裕寛洋広大紘|ひろし 浩弘博寛宏洋|ふさ 房|ふち 渕|ほ 穂帆|ほむら 炎|ま 真麻茉舞|まこと 誠真|まさ 雅正昌政将真|まさる 勝優|
まな 愛|まなぶ 学|まもる 守|み 美未実海来來|みき 幹|みち 道通路|みつ 光満充|みどり 緑翠|みなみ 南|みのる 実稔|むつみ 睦|むろ 室|め 愛芽|も 萌|もえ 萌|もと 元基素本|もも 百桃|や 也哉弥谷|
やす 康泰靖保安恭|ゆ 由結優佑悠|ゆう 優裕悠佑祐結|ゆき 幸行之雪|ゆたか 豊|よう 陽洋葉|よし 義良吉芳佳慶嘉好|り 理里莉梨璃|りつ 律|りゅう 龍竜|りょう 亮涼良遼|りん 凛鈴倫|る 瑠留|るい 塁類|れい 玲麗|
れん 蓮恋|ろう 郎朗浪|わたる 渡亘|ぞう 蔵造三|たに 谷|がい 凱|かなで 奏|そう 奏颯|そら 空|ゆめ 夢
"""


def plain(syllable):
    """Pinyin without its tone, `v` for ü, and the tone."""
    tone, out = 0, ""
    for c in ud.normalize("NFD", syllable.strip().lower()):
        if c in TONES:
            tone = TONES[c]
        elif c == "\u0308":
            out = out[:-1] + "v"
        elif c == "\u0302":
            pass
        elif "a" <= c <= "z":
            out += c
    return out, tone


def zhuyin(s):
    whole = {"m": "ㄇ", "n": "ㄣ", "ng": "ㄥ", "hm": "ㄏㄇ", "hng": "ㄏㄥ", "e": "ㄜ", "r": "ㄦ"}
    if s in whole:
        return whole[s]
    if s[0] in "yw":
        # the letters y and w only hide i, u and ü
        s = {"yu": "v", "yue": "ve", "yuan": "van", "yun": "vn", "yong": "iong", "you": "iu", "yi": "i", "yin": "in", "ying": "ing",
             "wu": "u", "wei": "ui", "wen": "un", "weng": "ong"}.get(s) or {"y": "i", "w": "u"}[s[0]] + s[1:]
        return FINALS[s]
    n = 2 if s[:2] in INITIALS else 1 if s[0] in INITIALS else 0
    first, rest = s[:n], s[n:]
    if first in ("zh", "ch", "sh", "r", "z", "c", "s") and rest == "i":
        return INITIALS[first]
    if first in ("j", "q", "x") and rest[0] == "u":
        rest = "v" + rest[1:]
    return INITIALS.get(first, "") + FINALS[rest]


def strokes_of(data, c):
    """As they are counted in Taiwan, where three radicals of four and two of three strokes are written in full."""
    total = int(data["kTotalStrokes"].get(c, "0").split()[-1])
    radical, rest = data["kRSUnicode"][c].split()[0].split(".")
    full = {"140": 4, "162": 4, "163": 3, "170": 3}.get(radical, 0)
    return max(total, full + int(rest)) if int(rest) > 0 and full else total


def main(source, target):
    data = {}
    for name in ("Readings", "Variants", "IRGSources", "OtherMappings"):
        for line in (source / f"Unihan_{name}.txt").read_text(encoding="utf-8").splitlines():
            if line.startswith("U+"):
                code, key, value = line.split("\t")
                data.setdefault(key, {})[int(code[2:], 16)] = value

    def readings(c):
        """The usual one first. A second one of kMandarin is that of Taiwan; kHanyuPinlu counts words of modern Chinese."""
        all = data["kMandarin"].get(c, "").split() + re.findall(r"([^\s(]+)\(", data["kHanyuPinlu"].get(c, ""))
        # a small dictionary for the characters that are read in several ways
        if len(all) > 0 and c in data["kHanyuPinlu"]:
            all += [r for part in data["kXHC1983"].get(c, "").split() for r in part.split(":")[1].split(",")]
        out = []
        for r in map(plain, all):
            if r[0] and all and r[0] not in [o[0] for o in out]:
                out.append(r)
        return out

    all = {c: readings(c) for c in range(FIRST, LAST + 1)}
    # lü stands behind lu and before luan, as in the dictionaries
    names = sorted({r[0] for rs in all.values() for r in rs}, key=lambda s: (s.replace("v", "u"), s))
    number = {s: i for i, s in enumerate(names)}
    assert len(names) < 1024 and max(map(len, names)) <= 6
    out, more = [], []
    for c, rs in all.items():
        out.append(number[rs[0][0]] | rs[0][1] << 10 | (len(rs) > 1) << 15 if rs else 0xFFFF)
        more += [(c, number[s]) for s, _ in rs[1:]]
    head = b"".join(s.encode().ljust(6, b"\0") + bytes(ord(z) - 0x3104 for z in zhuyin(s)).ljust(3, b"\0") for s in names)
    han = struct.pack("<2H", len(names), len(more)) + head + struct.pack(f"<{len(out)}H", *out) + b"".join(struct.pack("<2H", *m) for m in more)
    strokes = bytes(strokes_of(data, c) for c in range(FIRST, LAST + 1))

    jis = []
    for a in range(0x30, 0x75):
        for b in range(0x21, 0x7F):
            try:
                jis.append(ord(bytes((a | 0x80, b | 0x80)).decode("euc_jp")))
            except UnicodeDecodeError:
                pass
    in_names = {}
    for reading, characters in (row.split() for row in IN_NAMES.replace("\n", "").split("|")):
        for c in characters:
            in_names.setdefault(ord(c), []).append(reading)
    texts, starts = bytearray(), []
    for c in sorted(jis):
        starts.append(len(texts))
        seen = set()
        for r in data["kJapanese"].get(c, "").split() + in_names.get(c, []):
            r = "".join(chr(ord(x) - 0x60) if "ァ" <= x <= "ヶ" else x for x in r)
            if r not in seen and not re.search("[^ぁ-ゖ]", r):
                seen.add(r)
                texts += bytes(ord(x) - 0x3040 for x in r) + b"\0"
    starts.append(len(texts))
    print("readings", len(texts), "syllables", len(names), "further", len(more), "jis", len(jis))
    assert len(texts) < 0x20000
    wrap = sum(s < 0x10000 for s in starts)
    starts = [s & 0xFFFF for s in starts]
    kana = struct.pack("<2H", len(jis), wrap) + struct.pack(f"<{len(jis)}H", *jis) + struct.pack(f"<{len(jis)}H", *sorted(jis))
    kana += struct.pack(f"<{len(starts)}H", *starts) + texts
    for name, b in (("han", han), ("strokes", strokes), ("kana", kana)):
        (target / f"{name}.bin").write_bytes(b)
        print(name, len(b))


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
