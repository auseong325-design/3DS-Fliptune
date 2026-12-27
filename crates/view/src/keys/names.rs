// SPDX-License-Identifier: GPL-3.0-only
//! Singers and songs of every language, typed as people do: small letters, half of the name, no marks.
use super::*;
use ft_text::{
    fold::fold,
    han::{Han, Kana},
    tongue::{by_code, ALL},
    Query, Sounds,
};
use std::sync::Arc;

/// Language: what is typed, and the name that is looked for
const NAMES: &[(&str, &str)] = &[
    ("ko", "ㅇㅇㅇ=아이유|밤편=밤편지|ㅂㅌ=방탄소년단|벚꽃엔딩=벚꽃 엔딩|조용피=조용필|잔나비=잔나비|ㅅㅌㅈㅇㅇㅇㄷ=서태지와 아이들|이문세=이문세|거북=거북이|블랙핑ㅋ=블랙핑크"),
    ("en", "beatl=The Beatles|dont stop=Don't Stop Believin'|acdc=AC/DC|beyonce=Beyoncé|queen=Queen|radiohead=Radiohead|wonderwall=Wonderwall|bowie=David Bowie|guns n=Guns N' Roses|simon garf=Simon & Garfunkel"),
    ("ja", "よねず=米津玄師|うただ=宇多田ヒカル|さくら=桜坂|さかなくしょん=サカナクション|よるにかける=夜に駆ける|すぴっつ=スピッツ|なつ=夏祭り|らいおん=シャイなライオン|ほし=星野源|かぜ=風になる"),
    ("fr", "edith=Édith Piaf|francois=Françoise Hardy|celine dion=Céline Dion|coeur=Cœur de pirate|garcon=Où sont les garçons|helas=Hélas|zaz=Zaz|stromae=Stromae|eleve=L'élève|noel=Petit Papa Noël"),
    ("de", "gronemeyer=Herbert Grönemeyer|arzte=Die Ärzte|strasse=Straßenbahn|strassenb=Straßenbahn|uber den=Über den Wolken|rammst=Rammstein|muller=Ina Müller|kraftwerk=Kraftwerk|marz=März|nena=Nena"),
    ("it", "perche=Perché no|citta=Città vuota|mina=Mina|mengoni=Marco Mengoni|laura=Laura Pausini|cosi=Così celeste|battisti=Lucio Battisti|volare=Volare|piu=Più bella cosa|felicita=Felicità"),
    ("es", "corazon=Corazón partío|nino=El niño|manana=Mañana|rosalia=Rosalía|despac=Despacito|julio=Julio Iglesias|heroes=Héroes del Silencio|que sera=¿Qué será?|mecano=Mecano|cancion=La canción"),
    ("nl", "een=Eén|ruud=Ruud Janssen|blof=BLØF|doe maar=Doe Maar|andre=André Hazes|geer=Geer & Goor|ideeen=Ideeën|coor=Coördinaten|marco=Marco Borsato|zij=Zij"),
    ("pt-PT", "amalia=Amália Rodrigues|coracao=Coração|saudade=Saudade|mariza=Mariza|cancao=Canção do mar|irmaos=Irmãos|tres=Três|voce=Você|avo=Avó|lisboa=Lisboa menina e moça"),
    ("pt-BR", "garota=Garota de Ipanema|joao=João Gilberto|anitta=Anitta|caetano=Caetano Veloso|legiao=Legião Urbana|aguas=Águas de Março|tom jobim=Tom Jobim|voce nao=Você não me ensinou|maranhao=Maranhão|elis=Elis Regina"),
    ("ru", "кино=Кино|пугач=Алла Пугачёва|елка=Ёлка|земфира=Земфира|звезда по=Звезда по имени Солнце|чиж=Чиж & Co|би 2=Би-2|март=Март|соловей=Соловей мой|юта=Юта"),
    ("zh-Hans", "zhoujielun=周杰伦|zjl=周杰伦|wangfei=王菲|denglijun=邓丽君|yueliang=月亮代表我的心|cyx=陈奕迅|linjunjie=林俊杰|qhc=青花瓷|nvren=女人花|lvse=绿色"),
    ("zh-Hant", "ㄓㄡㄐㄧㄝ=周杰倫|ㄓㄐㄌ=周杰倫|ㄉㄥㄌㄧ=鄧麗君|ㄨㄤ=王菲|ㄩㄝ=月亮代表我的心|ㄇㄟ=張惠妹|ㄨㄩ=五月天|zhoujielun=周杰倫|ㄉㄠㄒ=稻香|ㄏㄠ=告白氣球好聽"),
    ("sv", "hakan=Håkan Hellström|robyn=Robyn|alska=Älska mig|nar=När vi två|abba=ABBA|carola=Carola Häggkvist|oppna=Öppna landskap|kent=Kent|sa=Så länge skutan|ted=Ted Gärdestad"),
    ("da", "kaerlighed=Kærlighed|ol=Øl|aqua=Aqua|smukke=Smukke Sang|rodgrod=Rødgrød|arhus=Århus|anne=Anne Linnet|volbeat=Volbeat|sebastian=Sebastian|lukas=Lukas Graham"),
    ("nb", "a-ha=a-ha|aurora=AURORA|bjorn=Bjørn Eidsvåg|kygo=Kygo|roy=Röyksopp|sma=Små ord|hjerte=Hjerteknuser|kaizers=Kaizers Orchestra|vaer=Vær så snill|lillebjorn=Lillebjørn Nilsen"),
    ("fi", "nightw=Nightwish|haloo=Haloo Helsinki!|paivan=Päivänsäde|aiti=Äiti|sinin=Sininen ja valkoinen|leevi=Leevi and the Leavings|juice=Juice Leskinen|yo=Yö|hama=Hämähäkki|him=HIM"),
    ("is", "bjork=Björk|sigur=Sigur Rós|asgeir=Ásgeir|thu=Þú|aedi=Æði|kaleo=KALEO|dadi=Daði Freyr|olafur=Ólafur Arnalds|haust=Haustið|solstafir=Sólstafir"),
    ("pl", "lady pank=Lady Pank|zolw=Żółw|dzem=Dżem|swiat=Świat|milosc=Miłość|laki=Łąki|gorniak=Edyta Górniak|wodecki=Zbigniew Wodecki|myslo=Myslovitz|cma=Ćma"),
    ("cs", "gott=Karel Gott|cechomor=Čechomor|chinaski=Chinaski|reka=Řeka|zofie=Žofie|kun=Kůň|vecer=Večer|kabat=Kabát|usmev=Úsměv|nohavica=Jaromír Nohavica"),
    ("sk", "elan=Elán|cest=Česť|vlado=Vlado Müller|laska=Láska|zena=Žena|habera=Pavol Habera|desmod=Desmod|dazd=Dážď|kona=Koňa|im t=I.M.T. Smile"),
    ("hu", "omega=Omega|gyongy=Gyöngyhajú lány|bikini=Bikini|oszi=Őszi|tuz=Tűz|szerelem=Szerelem|quimby=Quimby|halasz=Halász Judit|edda=Edda Művek|szel=Szél"),
    ("ro", "holograf=Holograf|dragoste=Dragostea din tei|tara=Țara mea|si=Și|inna=INNA|inger=Înger|smiley=Smiley|stefan=Ștefan Bănică|phoenix=Phoenix|apa=Apă"),
    ("hr", "oliver=Oliver Dragojević|dorde=Đorđe Balašević|zivot=Život|gibonni=Gibonni|thompson=Thompson|cesarica=Cesarica|skoro=Miroslav Škoro|cvijet=Cvijet čežnje|severina=Severina|parni=Parni valjak"),
    ("sl", "siddharta=Siddharta|zemlja=Zemlja pleše|srce=Srce|cas=Čas|laibach=Laibach|zene=Žene|magnifico=Magnifico|sou=Šou|dan d=Dan D|pesem=Pesem"),
    ("sr", "балаш=Ђорђе Балашевић|цеца=Цеца|бајага=Бајага|љубав=Љубав|рибља=Рибља чорба|звонко=Звонко Богдан|ноћ=Ноћ|шабан=Шабан Шаулић|џез=Џез|bajaga=Bajaga i instruktori"),
    ("bg", "щурц=Щурците|лили=Лили Иванова|моя=Моя страна|любов=Любов|азис=Азис|сигнал=Сигнал|ъгъл=Ъгъл|б т р=Б.Т.Р.|йод=Йод|хубава=Хубава си"),
    ("mk", "тоше=Тоше Проески|ѕвезда=Ѕвезда|македон=Македонија|ќерка=Ќерка|љубов=Љубов|мизар=Мизар|леб=Леб и сол|џез=Џез вечер|ѓорги=Ѓорѓи|зајди=Зајди, зајди"),
    ("uk", "океан=Океан Ельзи|червона=Червона рута|їхав=Їхав козак|єдина=Єдина|вакарчук=Святослав Вакарчук|ґанок=Ґанок|іво=Іво Бобул|джамала=Джамала|скрябін=Скрябін|kalush=Kalush Orchestra"),
    ("be", "песняры=Песняры|ляпіс=Ляпіс Трубяцкой|мроя=Мроя|ўра=Ўра|зорка=Зорка Венера|купал=Купалінка|касцёл=Касцёл|іду=Іду|сябры=Сябры|дождж=Дождж"),
    ("el", "αννα=Άννα Βίσση|χατζηδ=Μάνος Χατζιδάκις Χατζηδάκις|θεοδ=Μίκης Θεοδωράκης|ερως=Έρως|νυχτα=Νύχτα|σακης=Σάκης Ρουβάς|ηλιος=Ήλιος|μαριζα=Μαρίζα Κωχ|ονειρο=Όνειρο|αγαπη=Αγάπη"),
    ("tr", "tarkan=Tarkan|sezen=Sezen Aksu|simarik=Şımarık|baris=Barış Manço|ask=Aşk|isik=Işık|istanbul=İstanbul|gul=Gül|cay=Çay|mor ve=Mor ve Ötesi"),
    ("et", "part=Arvo Pärt|oo=Öö|metsatoll=Metsatöll|uhte=Ühte laulu|armas=Armastus|zanna=Žanna|curly=Curly Strings|ivo=Ivo Linna|jaaaar=Jäääär|vaike=Väike"),
    ("lv", "prata=Prāta Vētra|jumpr=Jumprava|zeme=Zeme|musu=Mūsu dziesma|pauls=Raimonds Pauls|ziema=Ziema|sapni=Sapņi|laima=Laima Vaikule|gaisma=Gaisma|cels=Ceļš"),
    ("lt", "mamontovas=Andrius Mamontovas|foje=Foje|zeme=Žemė|jazzu=Jazzu|meile=Meilė|siaur=Šiaurės|leon=Leon Somov|sirdis=Širdis|zas=G&G Sindikatas Žąsys|gele=Gėlė"),
    ("sq", "dua=Dua Lipa|rita=Rita Ora|era=Era Istrefi|zemer=Zemër|nene=Nënë|dashuri=Dashuri|ciljeta=Çiljeta|elhaida=Elhaida Dani|kenge=Këngë|vace=Vaçe Zela"),
    ("ca", "els pets=Els Pets|llach=Lluís Llach|cancons=Cançons|obrint=Obrint Pas|paraules=Paraules d'amor|sopa=Sopa de Cabra|collegi=Col·legi|txarango=Txarango|nit=La nit|anima=Ànima"),
    ("gl", "luz=Luz Casal|rianxeira=A Rianxeira|muineira=Muiñeira|carlos=Carlos Núñez|nina=Niña|milladoiro=Milladoiro|mar=Mar|cancion=Canción|siniestro=Siniestro Total|corazon=Corazón"),
    ("eu", "mikel=Mikel Laboa|txoria=Txoria txori|berri=Berri Txarrak|itoiz=Itoiz|ken zaz=Ken Zazpi|maite=Maite zaitut|benito=Benito Lertxundi|sutagar=Su Ta Gar|gernika=Gernika|kortatu=Kortatu"),
    ("id", "raisa=Raisa|sheila=Sheila on 7|bengawan=Bengawan Solo|noah=NOAH|dewa=Dewa 19|slank=Slank|cinta=Cinta|tulus=Tulus|padi=Padi|iwan=Iwan Fals"),
    ("ms", "siti=Siti Nurhaliza|yuna=Yuna|ramlee=P. Ramlee|search=Search|isabella=Isabella|rindu=Rindu|cindai=Cindai|wings=Wings|bunga=Bunga|hujan=Hujan"),
    ("fil", "sarah=Sarah Geronimo|anak=Anak|eraser=Eraserheads|bebot=Bebot|bayan=Bayan Ko|ben&ben=Ben&Ben|nino=Niño|ngayon=Ngayon at Kailanman|regine=Regine Velasquez|pusong=Pusong bato"),
    ("vi", "trinh=Trịnh Công Sơn|son tung=Sơn Tùng M-TP|my tam=Mỹ Tâm|ha noi=Hà Nội mùa thu|dem=Đêm|pho=Phố|em=Em của ngày hôm qua|yeu=Yêu|den vau=Đen Vâu|nguoi=Người ơi"),
    ("af", "koos=Koos Kombuis|karen=Karen Zoid|die ant=Die Antwoord|more=Môre|se=Sê|bok=Bok van Blerk|sarie=Sarie Marais|laurika=Laurika Rauch|reen=Reën|kaptein=Kaptein"),
    ("sw", "malaika=Malaika|diamond=Diamond Platnumz|jambo=Jambo Bwana|sauti=Sauti Sol|nyota=Nyota|ali kiba=Ali Kiba|safari=Safari|upendo=Upendo|nandy=Nandy|bi kidude=Bi Kidude"),
    ("ga", "clannad=Clannad|oro=Óró sé do bheatha|enya=Enya|si bhe=Sí Bheag|gra=Grá|altan=Altan|eireann=Éireann|sean nos=Sean-nós|cead=Céad míle fáilte|ur=Úr"),
    ("cy", "calon=Calon Lân|gorkys=Gorky's Zygotic Mynci|super=Super Furry Animals|ty=Tŷ|hen wlad=Hen Wlad Fy Nhadau|gwenno=Gwenno|dafydd=Dafydd Iwan|dwr=Dŵr|mor=Môr|llan=Llanfair"),
    ("eo", "la esp=La Espero|cu=Ĉu vi scias|dolch=Dolchamar|kajto=Kajto|sinjoro=Sinjoro|suno=Suno|gis=Ĝis revido|persone=Persone|amo=Amo|hodiau=Hodiaŭ"),
    ("kk", "димаш=Димаш Құдайберген|қайрат=Қайрат Нұртас|кайрат=Қайрат Нұртас|дос=Дос-Мұқасан|әже=Әже|үміт=Үміт|көзімнің=Көзімнің қарасы|ақку=Аққу|жүрек=Жүрек|алматы=Алматы түні"),
    ("mn", "ху=The Hu Ху|хонгор=Хонгор минь|өнөр=Өнөр бүл|болор=Болор|монгол=Монгол|ээж=Ээж|үүл=Үүл|чоно=Чоно|талын=Талын салхи|морин=Морин хуур"),
    ("uz", "shahzoda=Shahzoda|yulduz=Yulduz Usmonova|sevgi=Sevgi|ozodbek=Ozodbek Nazarbekov|gozal=Goʻzal|oʻzbek=Oʻzbekiston|yalla=Yalla|bahor=Bahor|lola=Lola|toshkent=Toshkent"),
    ("az", "muslum=Müslüm Maqomayev|ay lacin=Ay Laçın|sari gelin=Sarı gəlin|aygun=Aygün Kazımova|roya=Röya|qarabag=Qarabağ|sevgi=Sevgi|ilham=İlham|gozel=Gözəl|emin=Emin"),
    ("ka", "ბუბა=ბუბა კიკაბიძე|სულიკო=სულიკო|ნინო=ნინო ქათამაძე|მგზავ=მგზავრები|თბილ=თბილისო|ვახტ=ვახტანგ კიკაბიძე|ჰაერი=ჰაერი|შენ=შენ ხარ ვენახი|ჩემი=ჩემი|მზე=მზე შინა"),
    ("hy", "արամ=Արամ Խաչատրյան|կոմիտաս=Կոմիտաս|սիրուշո=Սիրուշո|երևան=Երևան|երև=Երևանի|գարուն=Գարուն ա|շուշան=Շուշան Պետրոսյան|հայ=Հայաստան|սեր=Սեր|ծով=Ծովի"),
    ("th", "คาราบาว=คาราบาว|บอดี=บอดี้สแลม|เบิร์ด=เบิร์ด ธงไชย|เพลง=เพลงรัก|เสก=เสก โลโซ|รัก=รักเธอ|พลอย=พลอย|ลาบานูน=ลาบานูน|ไม้=ไม้เมือง|หมอ=หมอลำ"),
    ("he", "עידן=עידן רייכל|כוורת=כוורת|אריק=אריק איינשטיין|שלום=שלום עליכם|ירושלים=ירושלים של זהב|עומר=עומר אדם|הדג=הדג נחש|אהבה=אהבה|נועה=נעה קירל נועה|מלכ=מלך"),
    ("ar", "فيروز=فيروز|ام كلثوم=أم كلثوم|عمرو=عمرو دياب|محمد=محمّد عبده|انت عمري=أنت عمري|نانسي=نانسي عجرم|مدرسه=مدرسة|هوي=هوى|كاظم=كاظم الساهر|قلبي=قَلْبِي"),
    ("fa", "گوگوش=گوگوش|شجریان=محمدرضا شجريان|یگانه=محسن یگانه|ابی=ابی|داریوش=داریوش|مرغ=مرغ سحر|ای ایران=ای ایران|چاوشی=محسن چاوشی|پل=پل|عشق=عشق"),
];

fn asset(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../..{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
#[test]
fn typed_as_people_do() {
    let sounds = Sounds {
        han: Han::new(asset(Han::FILE)).map(Arc::new),
        kana: Kana::new(asset(Kana::FILE)).map(Arc::new),
        ..Sounds::default()
    };
    let all: Vec<Vec<(&str, &str)>> =
        NAMES.iter().map(|n| n.1.split('|').map(|p| p.split_once('=').unwrap()).collect()).collect();
    let pool: Vec<String> = all.iter().flatten().map(|p| fold(p.1)).collect();
    assert!(ALL.iter().all(|t| NAMES.iter().any(|n| n.0 == t.code)) && all.iter().all(|n| n.len() == 10));
    let mut wrong = vec![];
    for ((code, _), names) in NAMES.iter().zip(&all) {
        let t = by_code(code).unwrap();
        // every letter is on a key of this language, held or not
        let keys: Vec<String> = (0..40)
            .map(|n| face(t, n & 1 != 0, n & 2 != 0, n / 4))
            .flat_map(|f| {
                let one = |(k, _)| match k {
                    Key::Letter(i) => [Some(f.letter(i)), f.held(k)],
                    k => [None, f.held(k)],
                };
                f.places().flat_map(one).flatten().map(String::from).collect::<Vec<_>>()
            })
            .collect();
        for &(typed, name) in names {
            let strokes = ft_text::hangul::keys(typed);
            let other: String =
                strokes.iter().filter(|c| **c != ' ' && !keys.iter().any(|k| k.contains(**c))).collect();
            let sounds = Sounds { chinese: code.starts_with("zh"), japanese: *code == "ja", ..sounds.clone() };
            let q = Query::new(typed).with(&sounds);
            let better = |rank| pool.iter().filter(|n| q.rank(n).is_some_and(|r| r < rank)).count();
            match q.rank(&fold(name)) {
                Some(rank) if better(rank) < 5 && other.is_empty() => {}
                rank => wrong.push(format!("{code} {typed} {name}: {rank:?}, no key for {other:?}")),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
