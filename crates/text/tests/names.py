# SPDX-License-Identifier: MIT
"""Synthetic names. No training data. Each album shares an artist and an album name."""
import random

WORDS = """
cp949 작은 좁은 길고 맑은 푸른 노란 하얀 고요한 늦은 따뜻한 바쁜 회색 오래된 먼 높은 새벽 겨울 낯선 여름 둥근 열린 깊은 젖은 가벼운
나무 학교 편지 유리 아침 그늘 하늘 노을 연못 개울 시계 길 모래 정원 기차 소풍 바다 바람 마을 달빛 골목 계단 깃털 구름
cp932 青い 遠い 白い 小さな 静かな 古い 真夏の 夕方の 冬の 黄色い 丸い 深い 空の 雨の 透明な 涼しい 雪の 赤い 眠る 北の 光る 最後の 長い 朝の
街 時計 列車 風船 窓 手紙 星 机 公園 海岸 山道 季節 川 かばん 足音 鉛筆 坂道 カフェ 小鳥 花束 砂 島 雲 空気
gbk 蓝色 远方 清晨 晚上 初夏 金色 安静 白色 小小 温暖 北方 明亮 古老 春天 城市 绿色 雨后 山间 秋日 透明 最后 陌生 温柔 月光
天空 花园 河流 湖水 大海 车站 松树 街道 小路 小船 书店 玻璃 楼梯 故事 城堡 岛屿 纸张 风筝 日记 信箱 地图 灯光 沙滩 影子
big5 藍色 遠方 清晨 晚上 初夏 金色 安靜 白色 小小 溫暖 北方 明亮 古老 春天 城市 綠色 雨後 山間 秋日 透明 最後 陌生 溫柔 月光
天空 花園 河流 湖水 大海 車站 松樹 街道 小路 小船 書店 玻璃 樓梯 故事 城堡 島嶼 紙張 風箏 日記 信箱 地圖 燈光 沙灘 影子
cp1252 Café Château Nuit Rivière Lumière Matin Étoile Forêt Pluie Vallée Pont École Rue Marché Journée Cœur Fenêtre Saison Été Chanson Forêt Terrasse Lune Océan
d’été du_nord du_passé de_Paris d’hiver des_fées du_sud de_l’île d’hier de_Mai de_l’aube du_café de_soie du_métro d’or de_verre de_rêve des_prés d’enfance de_pierre de_neige des_étoiles du_ciel de_l’eau
cp1251 Тихий Белый Летний Вечерний Синий Дальний Новый Зелёный Ясный Старый Тёплый Лунный Морской Ночной Золотой Маленький Первый Южный Северный Последний Тёмный Зимний Лёгкий Весенний
сад берег ветер город лес парк дождь свет дом мост трамвай край остров снег двор путь день цветок луч звук вокзал сон мир час
cp874 ถนน ต้นไม้ เสียง สวน ทะเล สายลม แสง ดอกไม้ แม่น้ำ หน้าต่าง เมือง ดาว เงา ท้องฟ้า บ้าน ฝน หัวใจ จดหมาย ภูเขา หมอก เกาะ ทางเดิน ป่า โลก
สีขาว แสนไกล ยามเช้า ยามเย็น สีทอง เงียบสงบ ของเรา ฤดูร้อน เมื่อวาน เล็ก ใหญ่ เก่า ใหม่ แรก ของเธอ ยามค่ำ สีฟ้า ในฝัน สุดท้าย ใต้แสงจันทร์ แห่งรัก ของฉัน วันนั้น กลางคืน
cp1253 Μικρό Λευκό Γλυκό Γαλάζιο Ήσυχο Χρυσό Παλιό Νέο Πράσινο Πρώτο Βαθύ Μεγάλο Κρύο Κόκκινο Ζεστό Άδειο Μακρινό Μυστικό Τελευταίο Φωτεινό Νυχτερινό Ξένο Ανοιχτό Καλοκαιρινό
σπίτι νερό νησί βουνό πρωί φεγγάρι όνειρο τραγούδι δέντρο πουλί καράβι καλοκαίρι βράδυ γράμμα λιμάνι φως παιδί κύμα ταξίδι σύννεφο αστέρι λουλούδι παράθυρο μονοπάτι
cp1254 Küçük Büyük Beyaz Mavi Yeşil Sıcak Güzel Eski Yeni Uzak Derin Son Kırmızı Yalnız Açık Sessiz Güneşli İlk Gümüş Uzun Soğuk Tatlı Geç Kalın
göl deniz düş ağaç orman şehir yıldız güneş şarkı bahçe rüzgâr yağmur yol ışık kuş köprü mektup kalp akşam gökyüzü kapı bulut çiçek gece
cp1255 בית אור ים חלום כוכב אורח נהר שיר גן יום חלון גשר סיפור הר עץ גשם אי לילה רחוב צל ענן קיץ חורף בוקר
קטן גדול רחוק שקט לבן ירוק חדש ישן עמוק כחול אדום קרוב חם אחרון ראשון יפה פתוח ארוך מתוק חופשי בהיר יקר זהוב קר
cp1256 بيت بحر قمر نهر جبل طريق حلم يوم ليل صباح صيف شتاء باب صوت ظل غيم جسر نور قلب شجر ربيع رمل مطر نجم
صغير كبير بعيد هادئ أبيض أخضر جديد قديم عميق أزرق أحمر قريب دافئ أخير أول جميل مفتوح طويل حلو حر مشرق عزيز ذهبي بارد
cp1257 Mazs Liels Zaļš Vecs Tāls Jauns Balts Tumšs Zils Kluss Labs Silts Viegls Vēls Agrs Pirmais Pēdējais Garš Skaists Dziļš Auksts Salds Svešs Brīvs
vējš krasts rīts ceļš mežs lietus tilts mēness sapnis dārzs ezers vakars zieds vilnis putns sniegs stāsts kalns skats brīdis akmens saulriets mākonis logs
cp1250 Mały Duży Biały Cichy Stary Nowy Daleki Żółty Zielony Czerwony Głęboki Jasny Zimny Ciepły Wiosenny Złoty Pierwszy Późny Długi Wysoki Piękny Młody Świeży Wolny
las dom most wiatr świat sen brzeg dzień księżyc poranek wieczór deszcz ptak ogród śnieg głos liść cień kwiat błękit pociąg znak dźwięk chłód
"""

rng = random.Random(7119)
rows = iter(WORDS.strip().splitlines())
for row in rows:
    codec, *first = row.split()
    second = next(rows).split()
    join = "" if codec in ("cp932", "gbk", "big5", "cp874") else " "

    def name():
        a, b = rng.choice(first), rng.choice(second)
        if rng.randrange(4) == 0:
            return b.replace("_", " ")
        return (a + join + b).replace("_", " ")

    for _ in range(300):
        album = [name() for _ in range(12)]
        print(codec, "\n".join(album).encode(codec).hex(), "\t".join(album), sep="\t")
