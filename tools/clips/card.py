"""Generate a fictional library in a fresh directory. No device or input library."""
import argparse
from io import BytesIO
from pathlib import Path
import random
import tempfile

from PIL import Image, ImageDraw, ImageFont

from formats import id3
from make import ROOT, lame, source

ARTISTS = '가로등 노을 달빛 라일락 모래 바다 사월 오후 자작나무 초록빛 코발트 토요일 파랑 하늘'.split()
BANDS = '측량소 우편국 정류장 연구회 사진부 비행단'.split()
TIMES = '새벽의 여름의 골목의 구름의 바람의 저녁의 달빛의 첫눈의 강가의 섬의 유리창의 정원의 봄날의'.split()
PLACES = '편지 기차 바다 산책 정류장 노트 그림자 엽서 우편함 창가 사진관 자전거 종이배 수평선 약속 다락방 달력 우산 빗소리 반딧불'.split()
MOMENTS = ('첫차를 기다리며|두 정거장 전|한 뼘의 햇살|우산은 없지만|초록빛 가로등|창밖의 바다|소나기가 그친 뒤|'
           '비밀 지도|종이비행기 한 장|금요일의 자전거|오래된 의자|아직 남은 밤|너에게 가는 길|불 켜진 창문|'
           '발걸음 소리|마지막 정거장|반대편 승강장|첫눈이 올 무렵|내일을 접어 두고|노란 대문').split('|')


def cover(index, font):
    # Portable versions of the 160px drawings in th_crate.covers.
    k = index % 14
    im = Image.new('RGB', (160, 160), '#eee2c8')
    d = ImageDraw.Draw(im)
    ink, cream = '#282830', '#faf4e6'
    text = ['퇴근길', '파도', '방', '', '산책', 'NIGHT', '셋', '', '비', '소풍', '겨울', '', '길', '봄밤'][k]
    if k in (0, 4, 10):
        sky, hill, far = [('#ecad76', '#a85154', '#854366'), ('#78bee2', '#5ea05c', '#3e7c54'),
                          ('#b0dee8', '#eef4fa', '#c4d6e6')][(0, 4, 10).index(k)]
        d.rectangle(im.getbbox(), sky)
        d.ellipse((100, 20, 129, 50), cream)
        d.ellipse((-34, 83, 117, 217), hill)
        d.ellipse((58, 100, 217, 233), far)
        d.rectangle((38, 73, 63, 94), '#e25c46')
        d.polygon([(33, 74), (50, 58), (67, 74)], '#783c3c')
    elif k == 1:
        for i in range(5):
            for x in range(-40, 161, 40):
                d.arc((x, 60+i*20, x+40, 100+i*20), 180, 360, ('#1e5a82', '#2e80a0')[i%2], 8)
        d.ellipse((100, 20, 136, 56), '#e26042')
    elif k == 2:
        d.rectangle(im.getbbox(), '#789682')
        d.rectangle((44, 30, 116, 110), '#fad2aa')
        d.line((80, 30, 80, 110), '#5a4638', 5)
        d.line((44, 70, 116, 70), '#5a4638', 4)
        d.rectangle((0, 124, 160, 160), '#50645c')
    elif k == 3:
        d.rectangle(im.getbbox(), '#eec446')
        for i in range(16):
            x, y = 14+i%4*36, 14+i//4*36
            d.ellipse((x, y, x+24, y+24), ink if i%5 else '#dc3c32')
    elif k in (5, 13):
        d.rectangle(im.getbbox(), '#1a1e3e' if k == 5 else '#563c6e')
        d.ellipse((44, 34, 116, 106), '#faf0ce')
        if k == 5:
            d.ellipse((66, 26, 130, 92), '#1a1e3e')
        else:
            for x, y in [(20, 50), (128, 24), (30, 112), (134, 88), (18, 72)]:
                d.ellipse((x, y, x+9, y+9), '#fac8be')
    elif k == 6:
        for i, (h, c) in enumerate(zip([60, 110, 80, 120, 50], ['#d2463c','#ec963c','#468c82','#5a4696','#785082'])):
            d.rectangle((32*i, 160-h, 32*i+26, 160), c)
    elif k == 7:
        d.rectangle(im.getbbox(), '#c4463c')
        for r, c in [(66, ink), (26, '#f0dcb4'), (5, '#c4463c')]:
            d.ellipse((80-r, 80-r, 80+r, 80+r), c)
    elif k == 8:
        d.rectangle(im.getbbox(), '#6e869c')
        rand = random.Random(index)
        for _ in range(34):
            x, y = rand.randrange(160), rand.randrange(160)
            d.line((x, y, x-8, y+26), '#d6e2ec', 3)
        d.pieslice((46, 50, 114, 118), 180, 360, '#e6b43c')
        d.line((80, 84, 80, 126), ink, 4)
    elif k == 9:
        for i in range(64):
            x, y = i%8*20, i//8*20
            if (i+i//8)%2:
                d.rectangle((x, y, x+19, y+19), '#d25050')
        d.rectangle((40, 60, 120, 100), cream)
    elif k == 11:
        d.rectangle(im.getbbox(), '#3c7878')
        d.polygon([(20,130), (80,30), (140,130)], cream)
        d.polygon([(80,30), (140,130), (96,130)], '#d87846')
    else:
        d.rectangle(im.getbbox(), '#e6965a')
        d.rectangle((0, 80, 160, 160), '#5a4650')
        d.polygon([(74,80), (86,80), (140,160), (20,160)], ink)
        for i in range(3):
            d.rectangle((79-i, 92+i*22, 81+i, 100+i*24), '#f0dcA0')
    if font and text:
        d.fontmode = '1'
        d.text((65, 72) if k == 9 else (10, 8), text, font=font,
               fill=cream if k in (2, 5, 8, 13) else ink)
    # Hue rotation in HSV preserves the contrast of the lettering.
    h, s, v = im.convert('HSV').split()
    h = h.point([(i+index//14*13)%256 for i in range(256)])
    buf = BytesIO()
    Image.merge('HSV', (h, s, v)).convert('RGB').save(buf, 'JPEG', quality=90)
    return buf.getvalue()


def band(i):
    return ARTISTS[i%14]+BANDS[i//14%6]


def build(out, tiny):
    font_path = Path(__file__).resolve().parents[4]/'fonts/Galmuri14.ttf'
    font = ImageFont.truetype(str(font_path), 15) if font_path.exists() else None
    # Reuse the audio, never the metadata. These are short diagnostic signals.
    audio = []
    for i in range(2 if tiny else 10):
        rate = 16000 if tiny else 32000
        frames = 4300+i*700 if tiny else 5*rate+i*9019
        x, _ = source(rate, 1, frames, 'sweep')
        audio.append(lame(x*.2, rate, '40' if tiny else '48')[0])
    count, albums = (20000, 1000) if tiny else (3000, 260)
    songs, lists, pics = 0, [], set()
    for i in range(albums):
        n = 20 if tiny else 11+int((i*17)%260 < 140)
        album = TIMES[i%13]+' '+PLACES[i//13%20]
        if tiny:
            album += f' {i//260+1}집'
        compilation = i%17 == 3
        artist = '여러 가수' if compilation else band(i*5)
        folder = out/'Music'/artist/album
        folder.mkdir(parents=True)
        picture = cover(i, font)
        pics.add(picture)
        embedded = i%4 == 1 and not tiny
        if not embedded:
            (folder/['cover.jpg', 'folder.jpg', '표지.jpg'][i%3]).write_bytes(picture)
        for j in range(n):
            two = i%13 == 5
            disc = 2 if two and j >= n//2 else 1
            track = j-(n//2 if disc == 2 else 0)+1
            total = n if not two else n//2 if disc == 1 else n-n//2
            title = MOMENTS[(i*7+j)%20]
            if j%3:
                title += ' · '+PLACES[(j*3+i)%20]
            singer = band(i+j) if compilation else artist
            tags = dict(title=title, album=album, album_artist=artist, artist=singer,
                        track=f'{track}/{total}', disc=f'{disc}/{2 if two else 1}',
                        date=str(1997+i%28), genre=['포크', '팝', '인디', '재즈'][i%4])
            if compilation:
                tags['compilation'] = '1'
            path = folder
            if two:
                path = folder / f'CD {disc}'
                path.mkdir(exist_ok=True)
            path = path/f'{track:02} {title}.mp3'
            data = id3(tags, cover=picture if embedded and not j else None)+audio[songs%len(audio)]
            path.write_bytes(data)
            if j == 0:
                lists.append(path.relative_to(out).as_posix())
            songs += 1
    (out/'첫 곡 모음.m3u8').write_text('#EXTM3U\n'+'\n'.join(lists)+'\n', encoding='utf-8', newline='\n')
    size = sum(p.stat().st_size for p in out.rglob('*') if p.is_file())
    assert songs == count and len(lists) == albums and size < 150_000_000
    print(f'{songs} songs, {albums} albums, {len(pics)} distinct covers, {size} bytes')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--tiny', action='store_true', help='20,000 short songs')
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    dest = args.out or ROOT.parent/('card20k' if args.tiny else 'card')
    if dest.exists():
        parser.error(f'{dest} exists, choose a new --out folder')
    dest.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        folder = Path(tmp)/'card'
        build(folder, args.tiny)
        folder.rename(dest)
    print(dest)
