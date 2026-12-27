// SPDX-License-Identifier: MIT
//! Names as they stand in the old tags of real files. `names.py` makes its names out of words; here are known ones, many with a
//! single letter beyond ASCII, which is all there is to go by.
use ft_text::charset::{console_language, decode, guess, Charset};
use std::collections::HashMap;

const KOREAN: &[&str] = &[
    "비",
    "쿨",
    "샾",
    "핑클",
    "이소라",
    "아이유",
    "신해철",
    "김광석",
    "가을방학",
    "언니네 이발관",
    "델리스파이스",
    "봄날은 간다",
    "서른 즈음에",
    "벚꽃 엔딩",
    "너에게 난, 나에게 넌",
    "사랑했지만",
    "난 알아요",
    "애인 있어요",
    "뷁",
    "똠방각하",
    "Tears (소찬휘)",
    "거북이 - 비행기",
    "S.E.S. - 너를 사랑해",
    "god - 길",
    "10cm - 봄이 좋냐??",
    "Epik High(에픽하이) - Fly",
    "비와 당신",
    "촛불하나",
];
const JAPANESE: &[&str] = &[
    "嵐",
    "ゆず",
    "スピッツ",
    "椎名林檎",
    "宇多田ヒカル",
    "坂本龍一",
    "米津玄師",
    "中島みゆき",
    "松任谷由実",
    "X JAPAN - 紅",
    "ﾌﾟﾘﾝｾｽ",
    "ワンルーム・ディスコ",
    "残酷な天使のテーゼ",
    "First Love (初恋)",
    "千本桜",
    "夜に駆ける",
    "小さな恋のうた",
    "君が代",
    "久石譲",
    "Summer 夏",
];
const WESTERN: &[&str] = &[
    "Beyoncé",
    "Björk",
    "Motörhead",
    "Mötley Crüe",
    "Queensrÿche",
    "Sigur Rós",
    "Café Tacvba",
    "Mägo de Oz",
    "Ólafur Arnalds",
    "Jóhann Jóhannsson",
    "Édith Piaf",
    "Françoise Hardy",
    "Mylène Farmer",
    "Noir Désir",
    "Céline Dion",
    "Cœur de pirate",
    "Ça plane pour moi",
    "Voilà",
    "Déjà vu",
    "À la claire fontaine",
    "La Bohème",
    "João Gilberto",
    "Você é linda",
    "Águas de março",
    "Construção",
    "Coração",
    "Não",
    "São Paulo",
    "Antônio Carlos Jobim",
    "Rosalía",
    "El Niño",
    "Señorita",
    "Corazón partío",
    "Los Ángeles Azules",
    "Tú me dejaste de querer",
    "Die Ärzte",
    "Blümchen",
    "Für Elise",
    "Herbert Grönemeyer",
    "Götterdämmerung",
    "Die Zauberflöte",
    "Großstadtgeflüster",
    "Röyksopp",
    "Håkan Hellström",
    "Ásgeir",
    "Smørrebrød",
    "Blå",
    "Mikä se oli",
    "Ääniä",
    "Così fan tutte",
    "Perché no",
    "È la mia vita",
    "Più bella cosa",
    "Libertà",
    "Sinéad O’Connor",
    "Don’t Stop Me Now",
    "“Heroes”",
    "Kraftwerk – Autobahn",
    "Rock ’n’ Roll",
    "Zoë",
    "Maxïmo Park",
    "Hüsker Dü",
    "Blue Öyster Cult",
    "Michael Bublé",
    "Sergio Mendes – Mas que nada",
    "Exposé",
    "Rene & Angela – I’ll Be Good",
    "Live at the Café ½",
    "Nº 1",
];
const RUSSIAN: &[&str] = &[
    "Кино",
    "ДДТ",
    "Виктор Цой",
    "Группа крови",
    "Земфира",
    "Алла Пугачёва",
    "Нас не догонят",
    "Мумий Тролль",
    "Калинка",
    "Подмосковные вечера",
];
const TURKISH: &[&str] = &[
    "Barış Manço",
    "Şarkı söylemek lazım",
    "Tarkan - Şımarık",
    "Müzeyyen Senar",
    "Gülpembe",
    "Ağır Roman",
    "Kış güneşi",
];
const CENTRAL: &[&str] = &[
    "Czesław Niemen",
    "Antonín Dvořák",
    "Karel Gott - Včelka Mája",
    "Gyöngyhajú lány",
    "Dziwny jest ten świat",
    "Lubomír Pánek",
    "Małgośka",
];
const GREEK: &[&str] = &["Γιώργος Νταλάρας", "Χάρις Αλεξίου", "Τα παιδιά του Πειραιά", "Ζορμπάς"];
const TRADITIONAL: &[&str] = &["鄧麗君", "月亮代表我的心", "周杰倫", "七里香", "五月天", "張惠妹", "陳奕迅 - 十年"];
const SIMPLE: &[&str] = &["王菲", "周杰伦", "邓丽君", "甜蜜蜜", "陈奕迅 - 十年", "月亮代表我的心"];

/// The bytes of a letter in an old code page, by asking for every byte and every pair what it is
fn table(of: Charset, wide: bool) -> HashMap<char, Vec<u8>> {
    let mut all = HashMap::new();
    let mut put = |b: Vec<u8>| {
        let s = decode(&b, of);
        let mut c = s.chars();
        if let (Some(one), None) = (c.next(), c.next()) {
            if one != '\u{FFFD}' && one as u32 >= 0x80 {
                all.entry(one).or_insert(b);
            }
        }
    };
    (0x80..=0xFFu8).for_each(|a| put(vec![a]));
    if wide {
        for a in 0x81..=0xFEu8 {
            (0x40..=0xFEu8).for_each(|b| put(vec![a, b]));
        }
    }
    all
}
#[test]
fn known_names() {
    // the number: so many may be wrong, each by itself without the rest of its album
    let sets: [(&str, Charset, bool, &[&str], usize); 9] = [
        ("korean", Charset::Cp949, true, KOREAN, 2),
        ("japanese", Charset::Cp932, true, JAPANESE, 0),
        ("western", Charset::Cp1252, false, WESTERN, 0),
        ("russian", Charset::Cp1251, false, RUSSIAN, 1),
        ("turkish", Charset::Cp1254, false, TURKISH, 0),
        ("central", Charset::Cp1250, false, CENTRAL, 1),
        ("greek", Charset::Cp1253, false, GREEK, 0),
        ("traditional", Charset::Big5, true, TRADITIONAL, 0),
        ("simple", Charset::Gbk, true, SIMPLE, 0),
    ];
    for (name, set, wide, names, may) in sets {
        let table = table(set, wide);
        for language in [7, 1, 0] {
            console_language(language);
            let mut wrong = vec![];
            for n in names {
                let bytes: Vec<u8> =
                    n.chars().flat_map(|c| if c.is_ascii() { vec![c as u8] } else { table[&c].clone() }).collect();
                let got = decode(&bytes, guess(&bytes));
                if got != *n {
                    wrong.push(format!("{n} > {got}"));
                }
            }
            assert!(wrong.len() <= may, "{name}, console {language}: {wrong:?}");
        }
    }
}
