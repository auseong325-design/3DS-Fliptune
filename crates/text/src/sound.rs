// SPDX-License-Identifier: MIT
//! Finding Chinese characters by what they sound like, for nobody can type them here: Mandarin in Latin letters or in zhuyin
//! (`zhoujielun`, `zjl`, `ㄓㄡㄐㄧㄝ`), Japanese in kana (`なつ` finds `夏`) or in Latin letters, see `roman`.
//!
//! A longer question fits no name that a shorter one of the same beginning does not fit, as in `search`.
use crate::{
    han::{Han, Kana},
    roman::{begins, Roman},
};
use alloc::{sync::Arc, vec::Vec};
use core::ops::Range;

/// The first place in a name that fits, and its rank
fn place(
    name: &str,
    aside: bool,
    may: impl Fn(char) -> bool,
    fit: impl Fn(usize) -> Option<usize>,
) -> Option<(u8, Range<usize>)> {
    let mut before = ' ';
    for (at, c) in name.char_indices() {
        if c != ' ' && may(c) {
            if let Some(left) = fit(at) {
                let rank = match (at, left, before) {
                    _ if aside => 8,
                    (0, 0, _) => 2,
                    (0, ..) => 3,
                    (.., ' ') => 5,
                    _ => 7,
                };
                return Some((rank, at..name.len() - left));
            }
        }
        before = c;
    }
    None
}
/// So many places in a name are tried for one beginning, so that a name of nothing but rare characters does not take long.
const TURNS: u32 = 300;
/// The end of a verb, and of the noun that is written with the same character: `話` is `はなす` and `はなし`
const NOUNS: &str = "ういくきぐぎすしつちぬにぶびむみるり";
/// These become `っ` before another character: `学校` is `がっこう`.
pub(crate) const CUT: [char; 4] = ['く', 'き', 'つ', 'ち'];

/// The tables that a question needs
#[derive(Clone, Debug, Default)]
pub struct Sounds {
    pub han: Option<Arc<Han>>,
    pub kana: Option<Arc<Kana>>,
    /// The screens speak Chinese or Japanese: then Latin letters are often meant as its sounds. Otherwise names that only
    /// sound like them are worth less than all others: `so` is rather the middle of an English word.
    pub chinese: bool,
    pub japanese: bool,
}
/// Which characters from U+4E00 on may be the first ones that a word of the question means, a bit for each: nearly all that is
/// in a name is none of them, and finding that out must not take long.
#[derive(Clone, Debug, Default)]
pub(crate) struct Begin(Vec<u32>);
impl Begin {
    fn put(&mut self, c: char) {
        let i = (c as usize).wrapping_sub(0x4E00);
        self.0.get_mut(i / 32).into_iter().for_each(|w| *w |= 1 << (i % 32));
    }
    fn has(&self, c: char) -> bool {
        let i = (c as usize).wrapping_sub(0x4E00);
        self.0.get(i / 32).is_some_and(|w| w >> (i % 32) & 1 != 0)
    }
}
impl Sounds {
    /// The files of the app that this folded question needs to look for Chinese characters: `Han::FILE`, `Kana::FILE`
    pub fn files(text: &str) -> [Option<&'static str>; 2] {
        let any = |f: fn(char) -> bool| text.chars().any(f);
        [any(is_mandarin).then_some(Han::FILE), any(|c| is_kana(c) || is_latin(c)).then_some(Kana::FILE)]
    }
    /// Can this folded question be meant as sounds?
    pub(crate) fn may(text: &str) -> bool {
        text.chars().any(|c| is_mandarin(c) || is_kana(c))
    }
    /// Without what this folded question does not need, and the characters that it may begin with: those of its own kana or
    /// of Mandarin, and those of Japanese in Latin letters
    pub(crate) fn only(mut self, text: &str) -> (Sounds, [Begin; 2]) {
        let [han, kana] = Sounds::files(text);
        self.han.take_if(|_| han.is_none());
        self.kana.take_if(|_| kana.is_none());
        let mut all = [Begin::default(), Begin::default()];
        if self.han.is_none() && self.kana.is_none() {
            return (self, all);
        }
        let [begin, roman] = &mut all;
        for b in [&mut *begin, &mut *roman] {
            b.0.resize((0x9FFF - 0x4E00) / 32 + 1, 0);
        }
        let mut done = Vec::new();
        for c in text.split(' ').filter_map(|w| w.chars().next()) {
            if done.contains(&c) {
                continue;
            }
            done.push(c);
            if let Some(han) = self.han.as_ref().filter(|_| is_mandarin(c)) {
                han.beginning(c, |c| begin.put(c));
            }
            if let Some(kana) = self.kana.as_ref().filter(|_| is_kana(c)) {
                kana.beginning(|k| k == c, |c| begin.put(c));
            }
            if let Some(kana) = self.kana.as_ref().filter(|_| is_latin(c)) {
                kana.beginning(|k| begins(c, k), |c| roman.put(c));
            }
        }
        (self, all)
    }
    /// The best place for these letters in a folded name, and its rank, see `Query::rank`.
    pub(crate) fn find(&self, begin: &[Begin; 2], typed: &[char], name: &str) -> Option<(u8, Range<usize>)> {
        // all characters from U+4000 to U+9FFF begin with one of these bytes, and kana with 0xE3
        let first = *typed.first()?;
        let (mut han, mut kana) = (false, false);
        if name.is_ascii() || {
            name.bytes().for_each(|b| (han |= matches!(b, 0xE4..=0xE9), kana |= b == 0xE3).1);
            !han && !kana
        } {
            return None;
        }
        let latin = is_latin(first);
        let mut best = None;
        if han || !latin && (typed.contains(&'ー') || name.contains('ー')) {
            let aside = latin && !self.chinese;
            let fit = |at| self.fit(typed, &name[at..], '\0', &mut { TURNS });
            best = place(name, aside, |c| c == first || begin[0].has(c), fit);
        }
        if latin && best.as_ref().is_none_or(|b| b.0 > 2) {
            let fit = |at| Roman { kana: self.kana.as_deref(), turns: TURNS }.fit(typed, &name[at..]);
            let other = place(name, !self.japanese, |c| begin[1].has(c) || is_kana(c) && begins(first, c), fit);
            best = match (best, other) {
                (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
                (a, b) => a.or(b),
            };
        }
        best
    }
    /// How many bytes of the name are left behind these letters. `before`: the character before this place
    fn fit(&self, typed: &[char], name: &str, before: char, turns: &mut u32) -> Option<usize> {
        let Some(&first) = typed.first() else { return Some(name.len()) };
        *turns = turns.checked_sub(1)?;
        // long or not: people write it either way
        if first == 'ー' {
            return self.fit(&typed[1..], name, before, turns);
        }
        let mut c = name.chars().next()?;
        let rest = &name[c.len_utf8()..];
        if matches!(c, ' ' | 'ー') {
            return self.fit(typed, rest, before, turns);
        }
        if first == c {
            if let Some(left) = self.fit(&typed[1..], rest, c, turns) {
                return Some(left);
            }
        }
        // `井上` is いのうえ, though nobody writes the の
        if first == 'の' && is_han(before) && is_han(c) {
            if let Some(left) = self.fit(&typed[1..], name, '\0', turns) {
                return Some(left);
            }
        }
        // the one before it once more
        if c == '々' {
            c = before;
        }
        if !is_han(c) {
            return None;
        }
        let mut go = |n: usize| self.fit(&typed[n..], rest, c, turns);
        if let Some(han) = self.han.as_ref().filter(|_| is_mandarin(first)) {
            let latin = first.is_ascii();
            for s in han.readings(c) {
                let name = if latin { han.pinyin(s) } else { han.zhuyin(s) };
                let letter = |b: u8| if latin { b as char } else { char::from_u32(0x3104 + b as u32).unwrap_or(' ') };
                let same =
                    name.iter().zip(typed).take_while(|&(&b, &t)| letter(b) == t || b == b'v' && t == 'u').count();
                // the last one need not be finished
                if same == typed.len() {
                    return Some(rest.len());
                }
                let two = latin && matches!(name, [b'z' | b'c' | b's', b'h', ..]);
                for n in [name.len(), 2, 1] {
                    if n <= same && (n != 2 || two || name.len() == 2) {
                        if let Some(left) = go(n) {
                            return Some(left);
                        }
                    }
                }
            }
        }
        if let Some(kana) = self.kana.as_ref().filter(|_| is_kana(first)) {
            let next = rest.chars().next().filter(|&c| is_kana(c));
            for r in kana.readings(c) {
                let letter = |i: usize| char::from_u32(0x3040 + r[i] as u32).unwrap_or(' ');
                let last = r.len() - 1;
                let fits = |(i, &t): (usize, &char)| {
                    let c = letter(i);
                    c == t
                        // が instead of か inside of a word
                        || i == 0 && before != '\0' && softer(c, t)
                        || i == last && i > 0 && t == 'っ' && CUT.contains(&c)
                        || i == last && i > 0 && noun(c) == Some(t)
                };
                let same = typed[..typed.len().min(r.len())].iter().enumerate().take_while(|&x| fits(x)).count();
                for n in (1..=same.min(last)).rev() {
                    if cut(r, n, next) {
                        if let Some(left) = go(n) {
                            return Some(left);
                        }
                    }
                }
                if same == typed.len() {
                    return Some(rest.len());
                }
                if same == r.len() {
                    if let Some(left) = go(same) {
                        return Some(left);
                    }
                }
            }
        }
        None
    }
}
/// Can only `n` letters of a reading belong to its character? `食べる` has the end written out, `歩いて` another one; in names
/// it is left out: `高橋`, `長渕`, `久石`, `打上`. `next`: the kana behind the character
pub(crate) fn cut(reading: &[u8], n: usize, next: Option<char>) -> bool {
    let letter = |i: usize| reading.get(i).and_then(|&b| char::from_u32(0x3040 + b as u32)).unwrap_or(' ');
    let last = reading.len() - 1;
    match (next, letter(last)) {
        (Some(c), end) => c == letter(n) || n == last && (end == 'い' || noun(end).is_some()),
        (_, 'い' | 'る') => n == last || n + 1 == last && letter(n) == 'し',
        _ => false,
    }
}
/// The noun beside a verb with this end
pub(crate) fn noun(end: char) -> Option<char> {
    NOUNS.find(end).filter(|at| at % 6 == 0).and_then(|at| NOUNS[at + 3..].chars().next())
}
fn is_latin(c: char) -> bool {
    c.is_ascii_lowercase()
}
pub(crate) fn is_han(c: char) -> bool {
    matches!(c, '\u{4e00}'..='\u{9fff}')
}
fn is_mandarin(c: char) -> bool {
    matches!(c, 'a'..='z' | 'ㄅ'..='ㄩ')
}
pub(crate) fn is_kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ー')
}
/// か and が, は and ば or ぱ; づ and ぢ are written ず and じ nearly always
pub(crate) fn softer(c: char, t: char) -> bool {
    if matches!((c, t), ('つ', 'ず') | ('ち', 'じ')) {
        return true;
    }
    let by = (t as u32).wrapping_sub(c as u32);
    by == 1 && matches!(c, 'か'..='ど' | 'は'..='ほ') || by == 2 && matches!(c, 'は'..='ほ')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::han::tests::{han, kana};
    use crate::{fold::fold, Query};
    use ft_base::Rng;

    fn all() -> Sounds {
        Sounds { han: Some(han()), kana: Some(kana()), chinese: true, japanese: true }
    }
    #[test]
    fn found() {
        for (typed, name, rank) in [
            ("zhoujielun", "周杰伦", Some(2)),
            ("zjl", "周杰伦", Some(2)),
            ("zhjl", "周杰倫", Some(2)),
            ("zhoujl", "周杰倫 精選", Some(3)),
            ("zhou jie lun", "周杰伦", Some(2)),
            ("jielun", "周杰伦", Some(7)),
            ("zho", "周杰伦", Some(3)),
            ("zhu", "周杰伦", None),
            ("lyy", "绿洋鱼", Some(2)),
            ("lüyang", "绿洋", Some(2)),
            ("lvyang", "绿洋", Some(2)),
            ("nv", "女孩", Some(3)),
            ("yinyue", "音乐", Some(2)),
            ("kuaile", "快乐", Some(2)),
            ("shmily", "刘德华", None),
            ("s.h.e", "S.H.E", Some(0)),
            ("wo ai ni", "我爱你", Some(2)),
            ("ni", "我爱你", Some(7)),
            ("baibabubai", "白爸不百", Some(2)),
            ("ㄓㄡㄐㄧㄝ", "周杰倫", Some(3)),
            ("ㄓㄐㄌ", "周杰倫", Some(2)),
            ("ㄉㄥㄌㄧㄐㄩㄣ", "鄧麗君", Some(2)),
            ("なつ", "夏", Some(2)),
            ("なつ", "真夏の夜", Some(7)),
            ("まなつのよる", "真夏の夜", Some(2)),
            ("うただ", "宇多田ヒカル", Some(3)),
            ("うただひかる", "宇多田ヒカル", Some(2)),
            ("たべもの", "食べ物", Some(2)),
            ("たべる", "食べる", Some(2)),
            ("あるいて", "歩いて帰ろう", Some(3)),
            ("はなし", "話", Some(2)),
            ("がっこう", "学校", Some(2)),
            ("ささき", "佐々木", Some(2)),
            ("よねずけんし", "米津玄師", Some(2)),
            ("てがみ", "手紙", Some(2)),
            ("すーぱー", "スーパー", Some(0)),
            ("すぱ", "スーパー", Some(3)),
            ("すーぱーー", "スーパ", Some(2)),
            ("ほし", "星", Some(2)),
            ("ほし", "夜空", None),
        ] {
            let q = Query::new(typed).with(&all());
            assert_eq!(q.rank(&fold(name)), rank, "{typed} {name}");
        }
        let aside = Sounds { chinese: false, japanese: false, ..all() };
        assert_eq!(Query::new("ai").with(&aside).rank("爱"), Some(8));
        assert_eq!(Query::new("ai").with(&aside).rank("wait"), Some(6));
        assert_eq!(Query::new("ai").rank("爱"), None);
        assert_eq!(Query::new("なつ").with(&aside).rank("夏祭り"), Some(3));
        assert_eq!(Query::new("natsu").with(&aside).rank("夏祭り"), Some(8));
    }
    /// Well-known names with their real readings: typed in full, a name is found at its beginning.
    #[test]
    fn real_readings() {
        let mut missed = Vec::new();
        let mut look = |typed: &str, name: &str| {
            let rank = Query::new(typed).with(&all()).rank(&fold(name));
            if rank.is_none_or(|r| r > 3) {
                missed.push(format!("{typed} {name} {rank:?}"));
            }
        };
        for (typed, name) in PINYIN.split('|').filter_map(|p| p.split_once('=')) {
            look(typed, name);
        }
        for p in JAPANESE.split('|') {
            let mut p = p.split('=');
            let (kana, latin, name) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap());
            look(kana, name);
            look(latin, name);
        }
        assert!(missed.is_empty(), "{} {missed:#?}", missed.len());
    }
    const PINYIN: &str = "zengyike=曾轶可|shanyichun=单依纯|yueliang=月亮|yinyue=音乐|kuaile=快乐|zhangzhenyue=张震岳|zhangchu=张楚|puyi=朴溢|\
        renxianqi=任贤齐|wuyuetian=五月天|xuezhiqian=薛之谦|huachenyu=华晨宇|zhaolei=赵雷|chengdu=成都|qilixiang=七里香|daoxiang=稻香|\
        juhuatai=菊花台|qingtian=晴天|gaobaiqiqiu=告白气球|shuohaobuku=说好不哭|bunengshuodemimi=不能说的秘密|yequ=夜曲|\
        faruxue=发如雪|xiaoqingge=小情歌|pingfanzhilu=平凡之路|houlai=后来|chongerfei=虫儿飞|haikuotiankong=海阔天空|\
        guanghuisuiyue=光辉岁月|nanshannan=南山南|xiaopingguo=小苹果|zuixuanminzufeng=最炫民族风|shinian=十年|hongdou=红豆|\
        chuanqi=传奇|tonghua=童话|yongqi=勇气|ningxia=宁夏|chenglibudaoshenme=成立不到什么|weishenme=为什么|changcheng=长城|\
        zhangda=长大|chongqing=重庆|yinhang=银行|xingzou=行走|huanzhugege=还珠格格|haishi=还是|jiaose=角色|shuijiao=睡觉|\
        juede=觉得|daodi=到底|diaoling=凋零|tanchang=弹唱|gequ=歌曲|quzhong=曲终|lvse=绿色|nvhai=女孩|chanyuan=禅院|naxienian=那些年|\
        neige=那个|sheide=谁的|zheige=这个|jiqing=激情|diqiu=地球|liaojie=了解|zhaoji=着急";
    const JAPANESE: &str = "なつまつり=natsumatsuri=夏祭り|よるにかける=yoru ni kakeru=夜に駆ける|ぐれんげ=gurenge=紅蓮華|ほむら=homura=炎|\
        せんぼんざくら=senbonzakura=千本桜|かいかいきたん=kaikaikitan=廻廻奇譚|あらし=arashi=嵐|しいなりんご=shiina ringo=椎名林檎|\
        なかじまみゆき=nakajima miyuki=中島みゆき|やましたたつろう=yamashita tatsuro=山下達郎|よねづけんし=yonezu kenshi=米津玄師|\
        ほしのげん=hoshino gen=星野源|ふじいかぜ=fujii kaze=藤井風|うただひかる=utada hikaru=宇多田ヒカル|とうきょうじへん=tokyo jihen=東京事変|\
        まつとうやゆみ=matsutoya yumi=松任谷由実|ふくやままさはる=fukuyama masaharu=福山雅治|くわたけいすけ=kuwata keisuke=桑田佳祐|\
        こい=koi=恋|ゆきのはな=yuki no hana=雪の華|なだそうそう=nada sousou=涙そうそう|ひとみをとじて=hitomi wo tojite=瞳をとじて|\
        せかいにひとつだけのはな=sekai ni hitotsu dake no hana=世界に一つだけの花|てんたいかんそく=tentai kansoku=天体観測|\
        うえをむいてあるこう=ue wo muite arukou=上を向いて歩こう|あいうた=aiuta=愛唄|こなゆき=konayuki=粉雪|ぜんぜんぜんせ=zenzenzense=前前前世|\
        うちあげはなび=uchiage hanabi=打上花火|かいじゅうのはなうた=kaiju no hanauta=怪獣の花唄|ぐんじょう=gunjou=群青|\
        まるのうちさでぃすてぃっく=marunouchi sadisutikku=丸の内サディスティック|つがるかいきょうふゆげしき=tsugaru kaikyo fuyugeshiki=津軽海峡冬景色|\
        かわのながれのように=kawa no nagare no you ni=川の流れのように|すばる=subaru=昴|おくることば=okuru kotoba=贈る言葉|かんぱい=kanpai=乾杯|\
        しょうねんじだい=shonen jidai=少年時代|なついろ=natsuiro=夏色|みかづき=mikazuki=三日月|ひらいけん=hirai ken=平井堅|\
        おだかずまさ=oda kazumasa=小田和正|いのうえようすい=inoue yosui=井上陽水|ひさいしじょう=hisaishi jo=久石譲|\
        さかもとりゅういち=sakamoto ryuichi=坂本龍一|みずきなな=mizuki nana=水樹奈々|はつねみく=hatsune miku=初音ミク|\
        こうだくみ=koda kumi=倖田來未|おおつかあい=otsuka ai=大塚愛|しばさきこう=shibasaki kou=柴咲コウ|はたもとひろ=hata motohiro=秦基博|\
        さいとうかずよし=saito kazuyoshi=斉藤和義|おくだたみお=okuda tamio=奥田民生|まよなかのどあ=mayonaka no doa=真夜中のドア|\
        がっこう=gakkou=学校|てつどう=tetsudou=鉄道|きってください=kitte kudasai=切って下さい|たかはしようこ=takahashi yoko=高橋洋子|ながぶちつよし=nagabuchi tsuyoshi=長渕剛|はまさきあゆみ=hamasaki ayumi=浜崎あゆみ|\
        あむろなみえ=amuro namie=安室奈美恵|うけつけ=uketsuke=受付|まっちゃ=matcha=抹茶|さかなくしょん=sakanakushon=サカナクション|\
        きゃりーぱみゅぱみゅ=kyari pamyu pamyu=きゃりーぱみゅぱみゅ|ぱふゅーむ=pafyuumu=パフューム|ふぁんたじー=fantaji=ファンタジー|うぃっち=wicchi=ウィッチ";
    #[test]
    fn longer_questions_find_less() {
        let (names, sounds) = (["周杰伦", "音乐会", "宇多田の歌", "食べ物ー学", "佐々木夏", "a 女", "行 长"], all());
        let letters: Vec<char> =
            "zhoujielunvyaegwxtdkmsbrらかがっうたひはるべものさきなつーㄓㄡㄐㄧㄝ".chars().collect();
        let mut r = Rng::new(3);
        let mut hits = 0;
        for i in 0..40_000 {
            let name = fold(names[i % names.len()]);
            let (mut typed, mut fitted) = (String::new(), true);
            for _ in 0..4 {
                typed.push(letters[r.below(letters.len() as u32) as usize]);
                let q = Query::new(&typed).with(&sounds);
                if q.is_empty() {
                    continue;
                }
                let fits = q.rank(&name).is_some();
                assert!(fitted || !fits, "{typed:?} in {name:?}");
                hits += fits as u32;
                fitted = fits;
            }
        }
        assert!(hits > 5_000, "{hits}");
    }
}
