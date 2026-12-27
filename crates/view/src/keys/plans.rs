// SPDX-License-Identifier: MIT
//! What is printed on the keys, language by language: the usual arrangement of each, in at most twelve columns. What finds
//! no place among the letters is on the other page of the same keyboard.
use ft_text::tongue::ALL;

/// One keyboard
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    /// Stands on the key that changes to it
    pub name: &'static str,
    /// The keys, one letter each, and the same with shift; `/` parts the rows, the fourth is beside the blank. Without a second page there is no shift.
    pub keys: [&'static str; 2],
    /// What a long press on the first row writes; a blank is nothing
    pub held: &'static str,
}
/// The keyboards of a language: its own, and the one that the key beside the blank changes to. With another script that is
/// always the Latin one, with a Latin one the page of its marks, digits and signs.
pub fn of(tongue: usize) -> [&'static Plan; 2] {
    let own = match ALL.get(tongue).map_or("", |t| t.code) {
        "ko" => &KOREAN,
        "ja" => &KANA,
        "zh-Hant" => &ZHUYIN,
        "ru" => &RUSSIAN,
        "uk" => &UKRAINIAN,
        "be" => &BELARUSIAN,
        "bg" => &BULGARIAN,
        "sr" => &SERBIAN,
        "mk" => &MACEDONIAN,
        "kk" => &KAZAKH,
        "mn" => &MONGOLIAN,
        "el" => &GREEK,
        "ka" => &GEORGIAN,
        "hy" => &ARMENIAN,
        "th" => &THAI,
        "he" => &HEBREW,
        "ar" => &ARABIC,
        "fa" => &PERSIAN,
        latin => return marks(latin),
    };
    [own, &LATIN]
}
fn marks(code: &str) -> [&'static Plan; 2] {
    match code {
        "de" => [&GERMAN, &GERMAN_MARKS],
        "fr" => [&FRENCH, &FRENCH_MARKS],
        "it" => [&LATIN, &ITALIAN_MARKS],
        "es" | "gl" | "eu" | "fil" => [&SPANISH, &SPANISH_MARKS],
        "nl" | "af" => [&LATIN, &DUTCH_MARKS],
        "pt-PT" | "pt-BR" => [&PORTUGUESE, &PORTUGUESE_MARKS],
        "ca" => [&CATALAN, &CATALAN_MARKS],
        "sv" | "fi" => [&SWEDISH, &SWEDISH_MARKS],
        "da" => [&DANISH, &DANISH_MARKS],
        "nb" => [&NORWEGIAN, &NORWEGIAN_MARKS],
        "is" => [&ICELANDIC, &ICELANDIC_MARKS],
        "pl" => [&LATIN, &POLISH_MARKS],
        "cs" => [&CZECH, &CZECH_MARKS],
        "sk" => [&SLOVAK, &SLOVAK_MARKS],
        "hu" => [&HUNGARIAN, &HUNGARIAN_MARKS],
        "ro" => [&ROMANIAN, &ROMANIAN_MARKS],
        "hr" => [&CROATIAN, &CROATIAN_MARKS],
        "sl" => [&SLOVENIAN, &SLOVENIAN_MARKS],
        "sq" => [&ALBANIAN, &ALBANIAN_MARKS],
        "tr" => [&TURKISH, &TURKISH_MARKS],
        "az" => [&AZERBAIJANI, &AZERBAIJANI_MARKS],
        "uz" => [&UZBEK, &UZBEK_MARKS],
        "et" => [&ESTONIAN, &ESTONIAN_MARKS],
        "lv" => [&LATIN, &LATVIAN_MARKS],
        "lt" => [&LATIN, &LITHUANIAN_MARKS],
        "eo" => [&ESPERANTO, &ESPERANTO_MARKS],
        "vi" => [&LATIN, &VIETNAMESE_MARKS],
        "ga" => [&LATIN, &IRISH_MARKS],
        "cy" => [&LATIN, &WELSH_MARKS],
        // English, Chinese by pinyin and whoever comes later
        _ => [&LATIN, &ENGLISH_MARKS],
    }
}

/// Japanese: the first row chooses a line of the table, the others show it. Two touches for a letter, and all of them in sight.
pub static KANA: Plan =
    Plan {
        name: "あいう", keys: ["あかさたなはまやらわ", "アカサタナハマヤラワ"], held: "1234567890"
    };
/// The lines of the table: what is in the second row, and behind `/` in the third
pub const LINES: [[&str; 10]; 2] = [
    [
        "あいうえおぁぃぅぇぉゔ/っゃゅょー",
        "かきくけこがぎぐげご/っゃゅょー",
        "さしすせそざじずぜぞ/っゃゅょー",
        "たちつてとだぢづでど/っゃゅょー",
        "なにぬねの/っゃゅょー",
        "はひふへほばびぶべぼ/ぱぴぷぺぽっー",
        "まみむめも/っゃゅょー",
        "やゆよゃゅょ/っー",
        "らりるれろ/っゃゅょー",
        "わをん/っゃゅょー",
    ],
    [
        "アイウエオァィゥェォヴ/ッャュョー",
        "カキクケコガギグゲゴ/ッャュョー",
        "サシスセソザジズゼゾ/ッャュョー",
        "タチツテトダヂヅデド/ッャュョー",
        "ナニヌネノ/ッャュョー",
        "ハヒフヘホバビブベボ/パピプペポッー",
        "マミムメモ/ッャュョー",
        "ヤユヨャュョ/ッー",
        "ラリルレロ/ッャュョー",
        "ワヲン/ッャュョー",
    ],
];
pub static LATIN: Plan =
    Plan { name: "ABC", keys: ["qwertyuiop/asdfghjkl/zxcvbnm", "QWERTYUIOP/ASDFGHJKL/ZXCVBNM"], held: "1234567890" };
static ENGLISH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/áàâäãéèêëíñ/óöôúüç-'&.", "1234567890/ÁÀÂÄÃÉÈÊËÍÑ/ÓÖÔÚÜÇ-'&."], held: ""
    };
static GERMAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertzuiopü/asdfghjklöä/yxcvbnmß", "QWERTZUIOPÜ/ASDFGHJKLÖÄ/YXCVBNMẞ"],
    held: "1234567890",
};
static GERMAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/áàâéèêëíñóú/ç-'&.,!?", "1234567890/ÁÀÂÉÈÊËÍÑÓÚ/Ç-'&.,!?"], held: ""
    };
static FRENCH: Plan = Plan {
    name: "ABC",
    keys: ["azertyuiop/qsdfghjklm/wxcvbnéèàç", "AZERTYUIOP/QSDFGHJKLM/WXCVBNÉÈÀÇ"],
    held: "1234567890",
};
static FRENCH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/êëâîïôûùüÿœ/æ-'&.,!?", "1234567890/ÊËÂÎÏÔÛÙÜŸŒ/Æ-'&.,!?"], held: ""
    };
static ITALIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/àèéìòùíóúî/-'&.,!?", "1234567890/ÀÈÉÌÒÙÍÓÚÎ/-'&.,!?"], held: ""
    };
static SPANISH: Plan =
    Plan {
        name: "ABC", keys: ["qwertyuiop/asdfghjklñ/zxcvbnm", "QWERTYUIOP/ASDFGHJKLÑ/ZXCVBNM"], held: "1234567890"
    };
static SPANISH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/áéíóúüïçàè/-'&.,!?", "1234567890/ÁÉÍÓÚÜÏÇÀÈ/-'&.,!?"], held: ""
    };
static DUTCH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/éëïöüèêôûîá/óú-'&.,!?", "1234567890/ÉËÏÖÜÈÊÔÛÎÁ/ÓÚ-'&.,!?"], held: ""
    };
static PORTUGUESE: Plan =
    Plan {
        name: "ABC", keys: ["qwertyuiop/asdfghjklç/zxcvbnm", "QWERTYUIOP/ASDFGHJKLÇ/ZXCVBNM"], held: "1234567890"
    };
static PORTUGUESE_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/ãõáéíóúâêôà/ü-'&.,!?", "1234567890/ÃÕÁÉÍÓÚÂÊÔÀ/Ü-'&.,!?"], held: ""
    };
static CATALAN: Plan =
    Plan {
        name: "ABC", keys: ["qwertyuiop/asdfghjklç/zxcvbnm", "QWERTYUIOP/ASDFGHJKLÇ/ZXCVBNM"], held: "1234567890"
    };
static CATALAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/àéèíïóòúü·/-'&.,!?", "1234567890/ÀÉÈÍÏÓÒÚÜ·/-'&.,!?"], held: ""
    };
static SWEDISH: Plan = Plan {
    name: "ABC",
    keys: ["qwertyuiopå/asdfghjklöä/zxcvbnm", "QWERTYUIOPÅ/ASDFGHJKLÖÄ/ZXCVBNM"],
    held: "1234567890",
};
static SWEDISH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/éüáàèšžæøíó/-'&.,!?", "1234567890/ÉÜÁÀÈŠŽÆØÍÓ/-'&.,!?"], held: ""
    };
static DANISH: Plan = Plan {
    name: "ABC",
    keys: ["qwertyuiopå/asdfghjklæø/zxcvbnm", "QWERTYUIOPÅ/ASDFGHJKLÆØ/ZXCVBNM"],
    held: "1234567890",
};
static DANISH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/éóáöäüèíúý/-'&.,!?", "1234567890/ÉÓÁÖÄÜÈÍÚÝ/-'&.,!?"], held: ""
    };
static NORWEGIAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertyuiopå/asdfghjkløæ/zxcvbnm", "QWERTYUIOPÅ/ASDFGHJKLØÆ/ZXCVBNM"],
    held: "1234567890",
};
static NORWEGIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/éèêóòôàäöü/-'&.,!?", "1234567890/ÉÈÊÓÒÔÀÄÖÜ/-'&.,!?"], held: ""
    };
static ICELANDIC: Plan = Plan {
    name: "ABC",
    keys: ["qwertyuiopð/asdfghjklæö/zxcvbnmþ", "QWERTYUIOPÐ/ASDFGHJKLÆÖ/ZXCVBNMÞ"],
    held: "1234567890",
};
static ICELANDIC_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/áéíóúýäåøü/-'&.,!?", "1234567890/ÁÉÍÓÚÝÄÅØÜ/-'&.,!?"], held: ""
    };
static POLISH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/ąćęłńóśźżéö/ü-'&.,!?", "1234567890/ĄĆĘŁŃÓŚŹŻÉÖ/Ü-'&.,!?"], held: ""
    };
static CZECH: Plan = Plan {
    name: "ABC",
    keys: ["qwertzuiopú/asdfghjklů/yxcvbnm", "QWERTZUIOPÚ/ASDFGHJKLŮ/YXCVBNM"],
    held: "1234567890",
};
static CZECH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/ěščřžýáíéóď/ťň-'&.,!?", "1234567890/ĚŠČŘŽÝÁÍÉÓĎ/ŤŇ-'&.,!?"], held: ""
    };
static SLOVAK: Plan = Plan {
    name: "ABC",
    keys: ["qwertzuiopú/asdfghjklô/yxcvbnm", "QWERTZUIOPÚ/ASDFGHJKLÔ/YXCVBNM"],
    held: "1234567890",
};
static SLOVAK_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/ľščťžýáíéäň/ďóĺŕ-'&.,!", "1234567890/ĽŠČŤŽÝÁÍÉÄŇ/ĎÓĹŔ-'&.,!"], held: ""
    };
static HUNGARIAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertzuiopőú/asdfghjkléáű/yxcvbnmöüó", "QWERTZUIOPŐÚ/ASDFGHJKLÉÁŰ/YXCVBNMÖÜÓ"],
    held: "1234567890",
};
static HUNGARIAN_MARKS: Plan =
    Plan { name: "1 é", keys: ["1234567890/íäëßçñ/-'&.,!?", "1234567890/ÍÄËẞÇÑ/-'&.,!?"], held: "" };
static ROMANIAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertyuiopăî/asdfghjklșț/zxcvbnmâ", "QWERTYUIOPĂÎ/ASDFGHJKLȘȚ/ZXCVBNMÂ"],
    held: "1234567890",
};
static ROMANIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/áéíóöüşţçñ/-'&.,!?", "1234567890/ÁÉÍÓÖÜŞŢÇÑ/-'&.,!?"], held: ""
    };
static CROATIAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertzuiopšđ/asdfghjklčćž/yxcvbnm", "QWERTZUIOPŠĐ/ASDFGHJKLČĆŽ/YXCVBNM"],
    held: "1234567890",
};
static CROATIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/áéíóöüäçñ/-'&.,!?", "1234567890/ÁÉÍÓÖÜÄÇÑ/-'&.,!?"], held: ""
    };
static SLOVENIAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertzuiopš/asdfghjklčž/yxcvbnm", "QWERTZUIOPŠ/ASDFGHJKLČŽ/YXCVBNM"],
    held: "1234567890",
};
static SLOVENIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/ćđáéíóöüäêô/-'&.,!?", "1234567890/ĆĐÁÉÍÓÖÜÄÊÔ/-'&.,!?"], held: ""
    };
static ALBANIAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertzuiopç/asdfghjklë/yxcvbnm", "QWERTZUIOPÇ/ASDFGHJKLË/YXCVBNM"],
    held: "1234567890",
};
static ALBANIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/âáéíóöüäñ/-'&.,!?", "1234567890/ÂÁÉÍÓÖÜÄÑ/-'&.,!?"], held: ""
    };
static TURKISH: Plan = Plan {
    name: "ABC",
    keys: ["qwertyuıopğü/asdfghjklşi/zxcvbnmöç", "QWERTYUIOPĞÜ/ASDFGHJKLŞİ/ZXCVBNMÖÇ"],
    held: "1234567890",
};
static TURKISH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/âîûéáóäñ/-'&.,!?", "1234567890/ÂÎÛÉÁÓÄÑ/-'&.,!?"], held: ""
    };
static AZERBAIJANI: Plan = Plan {
    name: "ABC",
    keys: ["qüertyuiopöğ/asdfghjklıə/zxcvbnmçş", "QÜERTYUİOPÖĞ/ASDFGHJKLIƏ/ZXCVBNMÇŞ"],
    held: "1234567890",
};
static AZERBAIJANI_MARKS: Plan =
    Plan { name: "1 é", keys: ["1234567890/wâéáóäñ/-'&.,!?", "1234567890/WÂÉÁÓÄÑ/-'&.,!?"], held: "" };
static UZBEK: Plan =
    Plan {
        name: "ABC", keys: ["qwertyuiopʻ/asdfghjkl/zxcvbnm", "QWERTYUIOPʻ/ASDFGHJKL/ZXCVBNM"], held: "1234567890"
    };
static UZBEK_MARKS: Plan =
    Plan { name: "1 é", keys: ["1234567890/ʼéáóöüñ/-'&.,!?", "1234567890/ʼÉÁÓÖÜÑ/-'&.,!?"], held: "" };
static ESTONIAN: Plan = Plan {
    name: "ABC",
    keys: ["qwertyuiopüõ/asdfghjklöä/zxcvbnm", "QWERTYUIOPÜÕ/ASDFGHJKLÖÄ/ZXCVBNM"],
    held: "1234567890",
};
static ESTONIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/šžåéáóæø/-'&.,!?", "1234567890/ŠŽÅÉÁÓÆØ/-'&.,!?"], held: ""
    };
static LATVIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/āčēģīķļņšūž/õŗ-'&.,!?", "1234567890/ĀČĒĢĪĶĻŅŠŪŽ/ÕŖ-'&.,!?"], held: ""
    };
static LITHUANIAN_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/ąčęėįšųūžéö/ü-'&.,!?", "1234567890/ĄČĘĖĮŠŲŪŽÉÖ/Ü-'&.,!?"], held: ""
    };
static ESPERANTO: Plan = Plan {
    name: "ABC",
    keys: ["ŝĝertŭuiopĵĥ/asdfghjkl/zĉcvbnm", "ŜĜERTŬUIOPĴĤ/ASDFGHJKL/ZĈCVBNM"],
    held: "1234567890",
};
static ESPERANTO_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/qwxyáéíóöü/-'&.,!?", "1234567890/QWXYÁÉÍÓÖÜ/-'&.,!?"], held: ""
    };
pub static VIETNAMESE_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/ăâđêôơư/àáảãạ-'&.!", "1234567890/ĂÂĐÊÔƠƯ/ÀÁẢÃẠ-'&.!"], held: ""
    };
static IRISH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/áéíóúḃċḋḟġṁ/-'&.,!?", "1234567890/ÁÉÍÓÚḂĊḊḞĠṀ/-'&.,!?"], held: ""
    };
static WELSH_MARKS: Plan =
    Plan {
        name: "1 é", keys: ["1234567890/âêîôûŵŷáéíó/öï-'&.,!?", "1234567890/ÂÊÎÔÛŴŶÁÉÍÓ/ÖÏ-'&.,!?"], held: ""
    };
static KOREAN: Plan = Plan {
    name: "한글",
    keys: [
        "ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔ/ㅁㄴㅇㄹㅎㅗㅓㅏㅣ/ㅋㅌㅊㅍㅠㅜㅡ",
        "ㅃㅉㄸㄲㅆㅛㅕㅑㅒㅖ/ㅁㄴㅇㄹㅎㅗㅓㅏㅣ/ㅋㅌㅊㅍㅠㅜㅡ",
    ],
    held: "1234567890",
};
static RUSSIAN: Plan = Plan {
    name: "АБВ",
    keys: ["йцукенгшщзхъ/фывапролджэ/ячсмитьбю", "ЙЦУКЕНГШЩЗХЪ/ФЫВАПРОЛДЖЭ/ЯЧСМИТЬБЮ"],
    held: "1234567890 ё",
};
static UKRAINIAN: Plan = Plan {
    name: "АБВ",
    keys: ["йцукенгшщзхї/фівапролджє/ячсмитьбю", "ЙЦУКЕНГШЩЗХЇ/ФІВАПРОЛДЖЄ/ЯЧСМИТЬБЮ"],
    held: "1234567890'ґ",
};
static BELARUSIAN: Plan = Plan {
    name: "АБВ",
    keys: ["йцукенгшўзх'/фывапролджэ/ячсмітьбю", "ЙЦУКЕНГШЎЗХ'/ФЫВАПРОЛДЖЭ/ЯЧСМІТЬБЮ"],
    held: "1234567890 ё",
};
static BULGARIAN: Plan = Plan {
    name: "АБВ",
    keys: ["явертъуиопшщ/асдфгхйклю/зьцжбнмч", "ЯВЕРТЪУИОПШЩ/АСДФГХЙКЛЮ/ЗЬЦЖБНМЧ"],
    held: "1234567890",
};
static SERBIAN: Plan = Plan {
    name: "АБВ",
    keys: ["љњертзуиопшђ/асдфгхјклчћж/ѕџцвбнм", "ЉЊЕРТЗУИОПШЂ/АСДФГХЈКЛЧЋЖ/ЅЏЦВБНМ"],
    held: "1234567890",
};
static MACEDONIAN: Plan = Plan {
    name: "АБВ",
    keys: ["љњертѕуиопшѓ/асдфгхјклчќж/зџцвбнм", "ЉЊЕРТЅУИОПШЃ/АСДФГХЈКЛЧЌЖ/ЗЏЦВБНМ"],
    held: "1234567890",
};
static KAZAKH: Plan = Plan {
    name: "ӘБВ",
    keys: ["йцукенгшщзхъ/фывапролджэ/ячсмитьбю", "ЙЦУКЕНГШЩЗХЪ/ФЫВАПРОЛДЖЭ/ЯЧСМИТЬБЮ"],
    held: "әіңғүұқөһ  ё",
};
static MONGOLIAN: Plan = Plan {
    name: "АБВ",
    keys: ["фцужэнгшүзкъ/йыбөахролдп/ячёсмитьвю", "ФЦУЖЭНГШҮЗКЪ/ЙЫБӨАХРОЛДП/ЯЧЁСМИТЬВЮ"],
    held: "1234567890ещ",
};
static GREEK: Plan =
    Plan {
        name: "ΑΒΓ", keys: ["ςερτυθιοπ΄/ασδφγηξκλ/ζχψωβνμ", "ΣΕΡΤΥΘΙΟΠ΄/ΑΣΔΦΓΗΞΚΛ/ΖΧΨΩΒΝΜ"], held: "1234567890"
    };
static GEORGIAN: Plan =
    Plan {
        name: "აბგ", keys: ["ქწერტყუიოპ/ასდფგჰჯკლ/ზხცვბნმ", "ქჭეღთყუიოპ/აშდფგჰჟკლ/ძხჩვბნმ"], held: "1234567890"
    };
static ARMENIAN: Plan = Plan {
    name: "ԱԲԳ",
    keys: ["քոեռտըւիօպրթ/ասդֆգհյկլխչջ/զղցվբնմշէծ", "ՔՈԵՌՏԸՒԻՕՊՐԹ/ԱՍԴՖԳՀՅԿԼԽՉՋ/ԶՂՑՎԲՆՄՇԷԾ"],
    held: "փձճժև",
};
static THAI: Plan =
    Plan {
        name: "กขค", keys: ["ไำพะัีรนยบลต/ฟหกดเ้่าสวงค/ผปแอิืทมใจ", "ๆ๐ภถุึูฎฑธณฯ/ฃขชซโ็๋ศษฐฉญ/ฌฒ์๊ฬฮฤฝฆฏ"], held: "1234567890"
    };
static HEBREW: Plan = Plan {
    name: "אבג", keys: ["-'קראטוןםפ/שדגכעיחלךף/זסבהנמצתץ", ""], held: "1234567890"
};
static ARABIC: Plan =
    Plan {
        name: "ابج", keys: ["ضصثقفغعهخحجد/شسيبلاتنمكط/ئءؤرىةوزظذ", "١٢٣٤٥٦٧٨٩٠/أإآٱـ/،؛؟.-"], held: "1234567890"
    };
static PERSIAN: Plan = Plan {
    name: "ابج",
    keys: ["ضصثقفغعهخحجچ/شسیبلاتنمکگ/ظطزرذدپوئژ", "۱۲۳۴۵۶۷۸۹۰/آأإؤءةيكۀ/،؛؟.-"],
    held: "1234567890",
};
static ZHUYIN: Plan = Plan {
    name: "ㄅㄆㄇ",
    keys: ["ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐ/ㄑㄒㄓㄔㄕㄖㄗㄘㄙㄧㄨㄩ/ㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤ/ㄥㄦ", ""],
    held: "1234567890",
};
