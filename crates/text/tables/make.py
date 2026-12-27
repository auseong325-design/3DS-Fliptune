# SPDX-License-Identifier: MIT
"""Makes the tables of ft-text from Python's own Unicode data and codecs.   python3 crates/text/tables/make.py

  pairs.bin   letter, mark, both together (3 x u16), sorted; for the marks of `is_mark` in fold.rs
  plain.bin   letter (u16), comparing form (up to 3 bytes of UTF-8, filled up with zeros; nothing for a mark that is
              dropped), sorted;
              only what differs from "small letter, signs are blanks"
  cp949.bin, gbk.bin, cp932.bin, big5.bin   12 blocks of 16 per lead. Each block has a u16 word index:
              0 for empty, high bit for a base followed by 16 byte offsets (255 missing), otherwise 16 u16s.
  single.bin  0x80..0xff for each Windows page, u16 code point + u8 cost in bits
  The Unicode mappings are read through Python's standard codecs (Unicode data, licenses/Unicode.txt,
  https://www.unicode.org/Public/MAPPINGS/VENDORS/MICSFT/WINDOWS/ and .../OBSOLETE/EASTASIA/OTHER/BIG5.TXT).
  common.bin  letter (u16), how unlikely it is in names (u8, bits: Korean and Chinese low half, Japanese high half), sorted
All numbers with the low byte first.
"""
import struct
import unicodedata as ud
from pathlib import Path

HERE = Path(__file__).parent


def save(name, data):
    (HERE / name).write_bytes(data)
    print(name, len(data))


def pairs():
    out = []
    for c in map(chr, range(0x80, 0x10000)):
        parts = ud.decomposition(c).split()
        if len(parts) == 2 and parts[0][0] != "<" and ud.normalize("NFC", c) == c:
            base, mark = (int(p, 16) for p in parts)
            if 0x300 <= mark <= 0x36F or mark in (0x3099, 0x309A):
                out.append((base, mark, ord(c)))
    save("pairs.bin", b"".join(struct.pack("<3H", *p) for p in sorted(out)))


# Letters that Unicode does not take apart
SPECIAL = dict(zip("øđðłħŧıȺȾƒŋŀ", "oddlhtiatfnl")) | {"æ": "ae", "œ": "oe", "þ": "th", "ĳ": "ij", "ʻ": " ", "ʼ": " ", "ˈ": " ", "ə": "e"}
# Letters that are easily typed as others, because one keyboard has them and the next one has not
SPECIAL |= dict(zip("ґәғқңөұүһ", "гагкноуух")) | dict(zip("ةىیکەہھ", "هييكههه")) | dict(zip("ךםןףץ", "כמנפצ"))
# Letters with marks, small and raised ones, numbers in circles, ligatures
RANGES = [(0x80, 0x530), (0x1E00, 0x2000), (0x2070, 0x20A0), (0x2100, 0x2180), (0x2460, 0x2474), (0x24B6, 0x24EA), (0xFB00, 0xFB07),
          (0x5D0, 0x5EB), (0x621, 0x64B), (0x660, 0x66A), (0x671, 0x6D4), (0x6F0, 0x6FA), (0xE50, 0xE5A), (0xFB1D, 0xFB50), (0xFB50, 0xFDFC),
          (0xFE80, 0xFEFD)]


def dropped(c):
    """Marks that are left out of names as often as not: vowels and points of Hebrew and Arabic, tones of Thai, dots and joiners
    of the scripts of India; and the stroke that only makes an Arabic word longer."""
    if c == "ـ" or "\u0e47" <= c <= "\u0e4e":
        return True
    return ud.combining(c) > 0 and not (0x300 <= ord(c) < 0x370 or 0x20D0 <= ord(c) < 0x2100 or 0x3099 <= ord(c) <= 0x309A)


def plain():
    out = []
    ranged = {n for r in RANGES for n in range(*r)}
    for c in map(chr, range(0x80, 0x10000)):
        if dropped(c):
            out.append(struct.pack("<H3s", ord(c), b""))
            continue
        if c in "™℠" or ord(c) not in ranged:
            continue
        s = ud.normalize("NFKD", ud.normalize("NFKD", c).casefold())
        s = "".join(str(ud.decimal(x)) if x.isdecimal() else SPECIAL.get(x, x) for x in s if not ud.combining(x) and x != "ـ")
        if c in SPECIAL or c.lower() in SPECIAL:
            s = SPECIAL.get(c) or SPECIAL[c.lower()]
        usual = c.lower() if c.isalnum() else " "
        if s and s != usual and (s.isalnum() or s == " ") and len(s.encode()) <= min(3, len(c.encode())):
            out.append(struct.pack("<H3s", ord(c), s.encode()))
    save("plain.bin", b"".join(out))


def old_set(codec, leads):
    def letter(lead, trail):
        try:
            c = bytes((lead, trail)).decode(codec)
        except UnicodeDecodeError:
            return 0
        return ord(c) if len(c) == 1 and not 0xE000 <= ord(c) < 0xF900 else 0

    out = bytearray(24 * len(leads))
    for i, a in enumerate(leads):
        for j in range(12):
            row = [letter(a, 64 + j * 16 + k) for k in range(16)]
            if not any(row):
                continue
            at = len(out) // 2
            assert at < 0x8000
            base = min(filter(bool, row))
            if max(row) - base < 255:
                at |= 0x8000
                out += struct.pack("<H", base) + bytes(x - base if x else 255 for x in row)
            else:
                out += struct.pack("<16H", *row)
            struct.pack_into("<H", out, 24 * i + 2 * j, at)
    save(codec + ".bin", out)


# Approximate order in ordinary words, independent of the test vocabulary.
# The Latin pages compete with Western only where their accents are plausible.
PAGES = {
    "cp1251": "оеаинтсрвлкмдпуяызьгбчйхжшюцщэфъё",
    "cp1253": "αοτεινρσκπμληυγωάίέδςόχθφβύήώξζψϊϋΐΰ",
    "cp1255": "יוהלרתבמאשנכעדחקספגזטצםןךףץ",
    "cp1256": "اليمونرتبعهسفدكحقةجشصطخزأىءذضغثظآئإؤ",
    "cp874": "านรอกเงยลทวสตมดปคจบพชหขใแไะัิีุูำเโืึ่้็์ผถศซฎฝฟญฉณฤภษธฐฏฬฑฆฒฎฌฏ๋๊",
    "cp1254": "ıüşöçğâîû",
    "cp1257": "āēīšņūļžķģčąėęįųõäöü",
    "cp1250": "ąćęłńóśźżčďěňřšťůžáéíýúőűöüăşţâîđ",
}


def single():
    out = bytearray()
    for codec, order in PAGES.items():
        for b in range(128, 256):
            c = bytes([b]).decode(codec, "replace")
            rank = order.find(c.lower())
            if c == "�":
                bits = 32
            elif codec in ("cp1254", "cp1257", "cp1250"):
                bits = (7 if rank < 15 else 9) + 2 * c.isupper() if rank >= 0 else 16
            elif rank >= 0:
                bits = (4 if rank < 7 else 5 if rank < 18 else 6 if rank < 29 else 8) + 3 * c.isupper()
            elif codec == "cp874" and "ก" <= c <= "ฮ":
                bits = 9
            else:
                bits = 14
            out += struct.pack("<HB", ord(c), bits)
    save("single.bin", out)


# How unlikely a letter is among the letters of names, in bits: a number, then the letters it is true for.
# Counted in 40,000 names of singers, songs and albums in Wikidata (CC0) that the old set of the language can write,
# with common words added by hand. Rarer letters are left to `cost_of` in charset.rs.
KOREAN = """
5
스이
6
김나라리아정지진
7
가니다드로미민박비서성세소수시연영오우원유윤은인주준트하한현희
8
강경고기남노더도동디레루마모문바보브블빈사상석선송승신안어에예요용의일임자장재전제조즈최카코크키타태티파프피해혜호화훈
9
거건걸광구국권규그네는단대데들랑래러린림메명무방배백버베손애야양엔엘여온와욱운울위종차찬창채철치케쿠클터테토투퍼포플허혁형홍환황
10
게공과관근금길날내너녀년누달덕두락란람랙류르름만매맨반밴범별병봉부빅빛산새샤설섭션솔숙순쉬슈슬식심쓰씨악알앤언엑열옥올완웅워웨을음저중천청체초추츠친커
킹틴페필핑학함향헌효후휘히
11
각간감개계곡곤골곽군균글까꽃난뉴늘닉닝담던독돌든랄랜런럼럽렉렌려령록를릭릴립릿링말망맥머멜몬몽물뮤밀발밤벨변복봄분불븐빌살생센쇼실싸써썸얼엄업엠엽왕월
윗율익있작잔적젝젤좋직집처춘캐콘쿨큐킴탁탑택텐텔톤틱패펀편평폴표푸합행헤홀회
12
갱검것겨결겸교궁귀꼬꿈끼냐넘넬눈당돈듀득딘딩따떼램랩량럭렛련론롤롬롱룡룸른맹먼면목못번벤벽본볼봐북붐뷰빠빨삐삭섬셀셔속솜술숨싶앙앞약얄억없옐왜웃윈윙육
으잇잉잠잭쟁쟈존죠줄쥬즐질짜짝째총칠칼캔컨컬콜콩콰퀸큰킨탄탈턴통튼틀판팝팬펄풍퓨픽핀할핫항헬협혼활휴
13
갈갑같객겐견곁곳굿극급깨꺼께꾸끈낯넌넛넥넷녕녹논농느능닐닛닥댄댓델돼된둘둠둥등딕딜딴딸땅때떠또뜨랍랭렐력렬롯료룬룰룹륨륵막멘몰믹밍뱅벌벳붉빔빗빵삼색샵
샷섯셋슨습싱쌀썬쎄쏘씬씽않았액앨얀엇었역염옹왔외윌응잊잎잡잼절점젬져죽짓징쩌쭉참책첫쳐촌충츄침칸캉캠켄켓콤쾌쿤쿵킥탱템톡틸팀팅팍팔팩펑펜펠폭풀풋핸홈홉
흐흔흠흥힐힙
14
갓갤겁겟겠굴긍긱깊껌꾼끌낌낙낮낸널넨념높놓닷댐덤덥덴되될듣듬딱땐떡떤뚜렁렝롭륜률릉맑멀멋멤묘묻밖받뱀벚벼붕뷔븨빡빼뻔뽐뿐쁜샌샘샴셈셜솝숀숭숲쉽싫쌍쌔쌩
썩암앗앰얘엌였옛옷왈왼움웬웰입잘젯족졸좀좌죄즌즘증짐짙짠쪼쪽찌찾챔첼촘축출춤취측캣컴컷켠쿡퀘킬탐탕턱텀텍텟톱특팟팽펙푼픈햄험헝혈혹힘
15
갔갖갠걱걷겔격겼곰곱괜괴굳궈궤긋긴깃깅깜깡깽껏꼭꽉꿀꿔꿨끄끔끝낀낡납낫낱냄냈냉냥넋넣넵녁놀놈놋놔뇨뇽눌늑늙늦늪늬닌님닦닫닭닮답닿댁덧덩덮뎁돋돕됐둑뒤뒷
듯딤딧딪땀땜땡떨떻똑뚝뛰뜬뜻띠랐랗랫럴렀렇룩륙륭릇릎많맘맛맞맡맴맺먹멈멍멧며멸몸묵묶뭐뭔뭘뮈므믄믿밋밌및밑밝밟밥밭뱃벅법벗벙볕뵈붓붙빙빽뺨뻐뻗뻤뻥뼈뽀
뽑뿌쁘삶샀샛샨샹섀섞섹셉셸솟쇠숫쉘슌슐슘슴슷십싯싼쌓썹썼쏜쏟쏠쓴쓸씀씌씩씰씹앉앓압앧앵얇얗얹얻엉엎엡엣엮엿옆옌옮옳옴왁왑왠욕욘웩웹웻융읽잃잣잰젊접젓젠
졌좁죵줌줍쥐쥴즉즛짧쨌쩍쫓찍찐찢착찰찻챈챙챤척첨첩첵첸촉촛쵸춥춰층칙칫칭칵캇캘캬컵컹켜켰콕콧쾅쿱쿼퀜퀴큅큼킵킷탓탠털텅톨퇴툴툽퉁튀튜튠틈팎팡팻펌펍펩펫
펭펴폐폰폼푹품핌핏핵햇했혔확획횻훅훌훔훗훨훼휼흑흘흙흩흰힌힛
"""
CHINESE = """
5
的
6
你我
7
一不之人天心李爱王
8
上中光刘周在夏夜大女好子小张情日明星是有林歌生美色花要陈黄
9
下世为丽了以们何依信再到前力去友可向吧吴和喜嘉回国如孩宇安家少就山年徐思恋想手拉文方无时春晓曲曾最月来杨梦欢流海火琪男界白相真眼神空罗自舞行见许说谢走
赵路道郭里金阳雨雪青风飞马高
10
丁万三与东个么乐事二于云亚亮亲什今代仪任伊会伤伦佳使俊倩做停像儿克全公兰关冬冯冰凡分利别加动十千华卓单南发口只叶吉名后君吻告命哲啊啦地城士声多太失奇妮
姚姜娜婷孙学完定宝对尔峰左已巴布希平幸开强彩待後德志快念怡恩意感慧成戴所抱放敏斯新旅易晚晨晴更朋望木未朱杰果样格梁梅樱次欣正步每比毛气水永江汪没泪活浩
浪清游潘热然熊物狂独玉玲珍球琳瑞甜田由直看着知石碎福秋程立笑等紫红给羽者胡能艺苏若英范菲著蓝蔡蕾虹街袁西角言让诗话豪起超跳辰达过这远迷那郑都重野钟间阿
雅雷霖静韩音香魔黎黑龙
11
七丘丞两丹主乌乔也书予些亦京仁从他伟传住体余佩侯倒假健傅元入六兴军冠冷凤凯出切列初刻勇包化北半博卡卢印原又双变古叫合同吗含听呼哈哪哭唇唐唯唱喔四因圣坚
基堂塔境外头奕她妈妍妙妹姐威娘娟婧媛字存孟季孤宁宋宏宗宫害容寂密寞尹尽展岁岛崔己市帝带常幻庆康建弹归当形彤彭影往征很律得微忆忘怎性怪恒息悲惠慢戏战打承
拥指接摇故敢数旋早昊晗景晶智暗曹曼服期本机杜柏柔柯桑桥梓棒森楚楠止此死民求汉沈沉河油法泡波泽洁洋洛洪涵淇淑深温满漫灯灵炎点烈烧照熙燃燕父爽片牛特猫玛玫
现玻珊珠理琦琴璃用电痛百盛眠睡破祖祥祭离秀种科秦站童第米糖紧约纪纯线绝维绿群翅翔翰翼耀老而肖背膀舒船良艳艾节芳茵草荣莉莫莲莹萧萱落董蒋蓉蔚薇蜜血被觉解
记语请诺谎谭象贝贤越跑跟身车轩辉辛辣边迎运还进迪追逃逆逢逸邓邱郁酒醒鑫钱铭银长闪队阪陆限险难雯需霞露面顾颖颜飘馨鬼魂魏鱼鸟麟麻
12
业临乃久义乎乖九习乡乱五井亡仔付仙令仲价伍伯似佐佑作侠俞候倪值偶兄共其典内冒写冲凉凌凝刀刚制刺剑剧努区升午卫即受叛另台史右号各吕吟启吸吹呀呢咏哀品响唤
啾喊嘴嘿图圈坏坤堡墙壁处夕夫央奔奶妖姆姑娃娅娴婉婕孔孝它守宙宛宜实宣宪宵富寒将尚尼居屋岚岩川州工巧帆干广应店度庭廖廷弟弦弱彦彼必忧怀怕急恶悄悦愁愿慈懂
或才扎托扬找把拍拜掉排控摆收改教散於族旗旭昕映昨昱暴朝朵杀权杉村杯板查柳树桃桦楼横欧歉残段母毒毕汐汽沁沙泉泓泣注泰派浚涂消润港渴源溪滑滚滨滴漠潮灰烟烦
焰熟爆爸狼猎玮环珂瑜瑰瑶璇璐瓣甄画畅留疯痕登目睛礼祈祝禁秉秒秘称穆突章笛答管粉精糕素索累级纳终经结继绽羊羞翁翊耳耶肉肥育胜脸腾臣至致航般芒芬芮芯芷芸苦
茜莎萌萍葛葬葵蒂蔷蕊蕙薛薪虎蛋蝶融表袋裸詹认论诉试诞该谁谷贞贵贺赖赤足踏转轮轻迅近连迹送选通逝遇遗遥邵部酷醉量钧钰铁锋错镇镜闭问陌降陪陶陷隆随雄集零震
霍霏靖非革鞋韵须题首骑骨鲁鸣鸥鹏麦默鼓齐
13
且丝丢严争交亭仇仍仰件伏伐众伞伴伶但位低佛佬佰侃侧侵便修倍倘倾偷偿傲傻充兆先八兮兵兹农几击副劲勒勤勾匡卉协卞占危却卿厅历厌及反取吊吓吞否吵吾员呦味呸咒
咖咪咬哆哔哟哥哦啡啸善喧喻嗨嗯嘎器噪团园困围圆场坂均坐坠型埋墨壮复夸奈奋奏奖奥妃妞妤始姬婚媚嫁嫣嫩孜宅客室宥宸宽宿察寰寻射尊尝尤屁屑属屠屹岐岭岳岸崇崖
巫帕帜幕幼幽庄床序底庞座庾延异式引弘彗彷徒循忌忍忐忑忻忽怒怨总恨恬恰恺悉悔悠悬惊惑惜愉慕憾懦懿戈戒戚房扉抓投抖抗折护拂担拒招择拯拿持挡振捎掌探推措掰提
握搞摩撒撕播攀救敖敦敬整斌斐斑斗断施旁既旦旧昌昏昶晏晟普暮曦朔朗末术朴束松枚枝枫某染校栩根桂案梯棋棠棱榴模樾橘橙欠欲歆武殷殿毅毓毫氏汁汝池汤汶沛沫治泳
泷洞津浴涛淋淡混渝渡湖湘湾滩漂潇澄澈澎激瀚灭炫烛烤烨焦煌熹牌牧牵狐狠狡狮狸猛猩猪献猴猾玟玩珈珏琛琢琼瑕瑚瑛瑾璀璨瓜瓦瓶甩甫甲申町痴皆皇皓盈盐盗眉眨睫睿
瞬瞳矜矢短码砂砰碧磊礁祁祷禹移窗窦端竹笙笠符笨筠筱简算箭篮类粒粤糊糟繁纲纷纹组绊绍续绮绵缘缠网羁羚羲羿翟翠考耿聂联聪肯胎胸脉脚脱腹舌芊芝芹苑苓茉茶茹莓
莱菁菊菜蒙蒲蓓蔓薄藉藏虑虚虞虫虽虾蜂蜃蝴袭裂装裕裙裤观视触誓警讨议证误调谈谣豆财败贱费贾赞赫距蹈软轶输迈返迟逐途造遍避邪邰邻郎郝酸采释钢钻铜锐锡门闵闻
阮阱附除隔雀雁雾霄霆霈靓靠靳韫顶顺顿颂领频颠食馥骁验骏骗鸡鸽鸿鹅鹤鹿麒黛鼠鼻龚
14
丈丑专丛丰串丸举乍买乾产享亿仅介仝份仿伎优伙伸佘佟佼例侣侨促俐俘保俩俪俱俾倚借偎偏僖儒允兔兜兽冉冕决冼净凋凛凶则创刨刮刹剃剪劝办务劭劳势募勿卖厕厚厮县
叠句叹吃呆呈呐呜咆咔咫咿哄哇哑哨哮唷商啥啪喂喘喝嗒嘶嘻噌嚯嚷固土圳坡坦垒垠垫埃埕域培堪堵塞增壬壹够夷夺奎契奚奢奴妆妒妻姓姝姿娄娆娣娶婆婊婵嫉嫒孓宾寅寓
寨寸寺导寿尉尘尧尺尾局屈屎屏履岑岗岬岷峻崎崛崭崴嵩巍巨巷币帅师帖帘帽幂庇库庙庚府废廉廓弄弋弓弥彬彰役彻径徉徊徘徜御徨怜怦怯恍恭恼悖悟悸惟惧惯愚愧慎戮执
扭扼抄抚抛抢报披抵抽拓拙拭拾挑挣挥挽捉捞换捷描插援搪摧摸撇撞撼擂擅操攻政敌料斜旎旨旷昀昔昧昼显晋晔晕晰暂暄暖暧曙曜朕朦杂条杭极枕枪架枷枸柒柘柠柴标栎核
桐桓桢梨械棉棕植椒楔楣榛榜槐樊檀檄檎檐欺歇殒毁毯氓汗沂沌沧沪泥泻洒洲浅浠浣涕涩液淘淦淳渊渚渣渤渲湄湫溃溜滋滢演漾潆潜潭潼澍澳瀑灏灿炜炮炯炸炼炽烁烊烽焉
焕焯煎煜熔熠熬爷版牙犬犯状狄狗玄率玺珞班琥琬琰琵琶瑟瓷甘甚甸畏番疆疑疵疾病症痒癖皂皮盆盒盖盘盲盼盾眷睁瞑瞿矛矣矩砸硕硝碍碑碰磁磅磨示祉票祺禄私租稻穗穷
窒窝竭笔笼筒筝签箍簧粟粥粪系綦纠纬纵纶纽绅细织绕绣绪编缚缴罂罄罪翎翻聋职聿肇肋股肤肩肺胆胤胧脆脐脑腥膏臧臻舟舰芙芦芽苇苍苔苗苡苹茂茨荃荒荔荡荷获莺菡萄
营萨葆葡葫葳蓁蓬蔼蕉藤虏蚀蛮蜉蜓蜡蜻蝇蝉蝙蝠蝣蟀蟋蠢衍衣补衰裁裘裳裾襟覆规觅计讯识词诚诱诸谅谊谜谧豚豫貌貘责贯贼赏赚赛赝赠赢趴跨踩躁轲辑辗辞辱辽迁迫述
逅逊速邂邑邢邦邮邹郡配釜钊钒铃铎铮链锁锟锤锦键锶闫闳闹闺闽阔阶阻际陋隐隶隽霁霓霜霸靡鞠韦韬韶顽预颈颗颤飙餐饥饭饰饿馆驰驻骅骆骇骋骐髦魁魅鲜鲤鹂鹭鹰麝龄
龛
"""
JAPANESE = """
5
イン・ー
6
いのアスットラリル
7
かしたとなにりィウオキクグシジタドフブマレロ子田
8
あうがきくこさってではまみもよらるれをんェエカサザズダチテデナニハバビプミムメャュユワヴ山川愛美藤
9
えおけじすだちつひめやゆろわァゥォガケコゴセソツノパヒピベホボモョ一三上中井人原君大奈小恋日木本村松真花里野香高
10
ずせそどねばふへゃギゲネペポヤヨ下世久二代伊佐僕優光内加千口吉和夏夜夢天太女宮岡島崎平幸恵明星春月未来林森樹橋歌水永沢海理生由石空紀葉西見谷郎鈴陽青音
風麻
11
ぎぐげごびぶべほぼむょゼヘ乃之也亜今会佳保倉健元出前北南友史名咲唄地坂城場夫好宇安実尾希年広度彩後心志想成手新方旅時晴智有朝東桜梨正気江沙河洋浩涙清渡
澤瀬男界白目直矢知神福私秋竹純紗結綾織舞良色英菜華行衣裕言貴輝辺道達遠部金長間雄雅雨魔黒
12
ざぜづぬぱぽゅ七万丸五京仁介仲伝佑何使俊信八分初利勇勝十博古司合向吹吾命哀哉哲喜国園土圭堀塚士声夕多央奥娘孝季守宏宙家富寺少居屋岩岸嶋市帰弘弥彦彼待忘
思悪悲情我戦戸所抱持文早昌曲最朗望杉杏束果枝柳根桃楽横次武歩池治泉法波泣津流浅浜浦涼火無熱片物玲瑠町番百相眠瞳砂祐秀穂立竜笑節終絵緒義羽翔翼者聖自若草
莉菅萌街詩話誰賀赤越路近逢進運那都重関隆雪静順顔願飛馬鳥龍
13
ぁぞぴぷゾヌヲ丈不丘主乙乱亀事亮伸作依修先入全公典冬切別剛力動反取可台号味呼啓嘉四回垣基堂塩増変奇奏始姫孤学宗宝室密寛寿将尚峰嵐工帆師常幻康弓強形影微
徳徹恭息悠惑感慎慶憲才拓政敏散敦敬数斉斗昇昭晃景暁曜曽朋服朱条柴栄栗栞桐桑條椎様橘櫻欲止歳残比泰深淳渕渚満滝炎熊牧狂独猫玉王球琴瑞璃甘畑留登瞬礼祈祭秘
稲章笠笹米精約紅納紙素細絶線羊聞聡脇船芳芽苗茉荒菊蒼藍蘭虹角記誓語誠説諸豊負賢走起跡踊車輔輪迷追通遊遥郁郷酒門阪阿降限険集離雲電霊響須頭飯髙魚鳴鶴麗
14
ぃぇ丹乗九予交以仮件任伽住体來供俺倍側傷克児六兵円再冒冨冷凌凛列則功助包化午半卓危去及叫右叶同呂告唇唐唯嘘団図國失如妃妖妙妹妻婚嫌宅完定宵対届嶺巡左己
巻布幹幾座庭廣延引弾彌彰征律忍忠念怜急性悟悦愁意憂憶戻房扉折指捧探描援揺摩撃放救教敵斎断旋族映晶暗暮暴書期末李板染柚桂梅梓梶植椿楓業楼榎樋樫機死殺毅母
毎民氷求汰沖沼浪浮消渋港湯源潤潮澄濱灯点然焼照燃爪父犬珠瑛環畠痛的眞着睦研碧磨祥秦種突窓童端笛第等筒篠糸紘紫絆絢続綺緑繁罪置羅耕耶聴育胸能至舟航茂茜茶
萩落葵蓮蔵蕾薇薔薫薬衛袋裏裸規覚観計証誘論謙謝議讃豆贈超足転辰辻込辿逆透途速連週過邦鉄銀錦鍵鎌鏡鐘開闇隅霧靖面頃颯食首駅騒髪鬱鬼魂鹿黄
15
ぅぺヶ丁両並争云亭付仙伍休伯例侍侑倖倫傘働像億兄充冴凜処凪刻剣割創勢匠区印厚又双吸吻周呪唱善嗣嘆圧在坪埜壁壊壱外奪奴姿威嫁嬉嬢宜宣容寂寄寝寧射尋屑展岐
岳崇州巳帝幡底庫廉式張当彡彪御応快怒怖怪恐恒悔惠慈或承押招拳接握操支昧昼暉暑曖朔杜杯枯架柊柏楠榊槇槻模檎欣歓殿毛氏汐決洸派淑淡混渉湖溝溢溶滅漠澪激瀧灼
烈焦燦爽牛特状猛獄玄玖現琉琢琳用甲画異疋発益盛省破磯禁禎科秒秩稔穴窪答範築籠粒系組経統綿総編老考耳肇背脈脳腕臓臣艶芙芝芦芹苅茅荻菓萬虫蝶螺血術要覇親解
詞誇誕読調譲護象豪貝貫責賊賛賞蹟身軍軽迎返逃造逸違遼還邊邪針銃鎮院陸隊際隣隼雀雛革鞠頂領題顕類館駿験鳩鷲鷹黎鼓
"""


def common():
    level = {}
    for words, shift in ((KOREAN, 0), (CHINESE, 0), (JAPANESE, 4)):
        bits = 0
        for word in words.split():
            bits = int(word) if word.isascii() else bits
            for c in "" if word.isascii() else word:
                level[c] = level.get(c, 0) | bits << shift
    save("common.bin", b"".join(struct.pack("<HB", ord(c), n) for c, n in sorted(level.items())))


pairs()
plain()
single()
old_set("big5", range(0xA1, 0xFA))
old_set("cp949", range(0x81, 0xFF))
old_set("gbk", range(0x81, 0xFF))
old_set("cp932", [*range(0x81, 0xA0), *range(0xE0, 0xFD)])
common()
