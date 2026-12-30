# SPDX-License-Identifier: MIT
"""Bit Arcade. Drawn directly on the button and monitor grids, no ray sampling."""
import sys
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools'), str(ROOT / 'tools/art')]
import pack
from parts import crate_mesh, spot
from signs import starter, tint

N, K, B, C, W, Y, O = '102454', '071435', '1365c9', '65e5ff', 'f4ffff', 'ffe345', 'f58117'
ICE = [N, '225094', '5388bf', '94c0de', 'd8f1f1', W]
SUN = ['541e3e', 'bf430e', O, 'ffbe12', Y, 'fff99f']
SEA = [K, '0c2874', '1043aa', '1356c6', '1764d7', '599afa']


def page(w, h, c=None):
    return Image.new('RGBA', (w, h), '#' + c if c else None)


def rect(im, x, y, w, h, c, cut=0):
    if min(w, h) <= 0:
        return
    cut = min(cut, (w-1)//2, (h-1)//2)
    d = ImageDraw.Draw(im)
    d.rectangle((x, y+cut, x+w-1, y+h-cut-1), '#'+c)
    for j in range(cut):
        k = cut-j
        for v in (y+j, y+h-1-j):
            d.line((x+k, v, x+w-k-1, v), '#'+c)


def stamp(im, x, y, rows, colors, size=1):
    for j, row in enumerate(rows):
        for i, ch in enumerate(row):
            if ch in colors:
                rect(im, x+i*size, y+j*size, size, size, colors[ch])


def shine(im, x, y, n=3):
    rect(im, x-1, y-n-2, 3, n*2+5, O)
    rect(im, x-n, y-1, 2*n+1, 3, Y)
    rect(im, x, y-n-1, 1, 2*n+3, W)
    rect(im, x-n+1, y, 2*n-1, 1, W)


def screw(im, x, y):
    for i, c in enumerate((W, N, '6486b3', 'aacbe5')):
        rect(im, x-4+i, y-3+i-(i>0), 9-2*i, 9-2*i, c, max(2-i//2, 1))
    for i in range(4):
        rect(im, x-2+i, y+1-i, 2, 1, N)


def cap(w, h, pal, down=False, large=False, low=False):
    im = page(w, h)
    a,b,c,d,e,f = pal
    k = w//8 if large else min(4, h//5)
    u = 2 if large else 1
    travel = (6 if large else 1 if low else 2) if down else 0
    rect(im, 0, 0, w, h, K, k)
    rect(im, u, u, w-2*u, h-2*u, b, k-u)
    rect(im, u, u, w-2*u, h-3*u, a, k-u)
    x, y = u, u+travel
    w, h = w-2*u, h-2*u-travel
    depth = (0 if low else u) if down else (4*u if large else 1 if low else 3)
    rect(im, x, y, w, h, b, k-u)
    rect(im, x+u, y, w-2*u, h-u, c, k-u)
    rect(im, x+k, y+h-depth, w-2*k, depth-u, b, 0)
    rect(im, x, y, w, h-depth, f, k-u)
    rect(im, x+u, y+u, w-u, h-depth-u, d, k-u)
    rect(im, x+u, y+u, w-3*u, h-depth-2*u, e, k-u)
    if large:
        rect(im, x+3*u, y+3*u, w-6*u, h-depth-6*u, d, k-u)
        rect(im, x+3*u, y+3*u, w-6*u, (h-depth)//2-3*u, e, k-u)
        for i in range(3):
            rect(im, x+w//2-13, y+h-depth-8+i*2, 26, 1, c if i==1 else e)
        if not down:
            for side in (-1,1):
                rect(im, x+w//2+side*(w//2-11), y+h-depth, 2, depth-1, a)
        rect(im, x+4*u, y+4*u, 4*u, 2*u, W, 1)
        rect(im, x+5*u, y+4*u-1, 5*u, 2, W)
        rect(im, x+w-6*u, y+h-depth-6*u, 2*u, 2*u, e, 1)
        rect(im, x+k+3, y+h-depth+1, w-2*k-6, 1, d)
    return im


def lcd(im, x, y, w, h, face='efffff'):
    for i, c in enumerate((W, N, '5a99d8', face)):
        rect(im, x+i, y+i-(i>0), w-i*2, h-i*2, c, 5-i)


def deck(which):
    im = page(320, 240, 'bbebff')
    for y in range(0, 240, 8):
        rect(im, 0, y, 320, 1, 'a2d6f8')
    for x in range(0, 320, 8):
        rect(im, x, 0, 1, 240, 'a2d6f8')
    rect(im, 0, 0, 320, 28, N)
    if which == 'PLAY':
        lcd(im, 7, 30, 306, 46)
        rect(im, 0, 78, 320, 117, N)
        for y in range(2, 114, 2):
            for x in range(0, 320, 2):
                v = (x+y//2-2*(y//12))%66
                col = ('204993','255ca9','2765b0','3573bd','4688cf')[min(4, v//15)]
                rect(im, x, 78+y, 2, 2, col)
        for x, y, n in ((92,108,3),(104,158,4),(217,123,4),(303,96,3)):
            shine(im, x, y, n)
        for x,w in ((56,66),(160,92),(264,66)):
            for i,c in enumerate(('6cdcff','203776',K,'2b59a7')):
                rect(im,x-w//2-5+i,134-w//2-3+i,w+10-2*i,w+10-2*i,c,w//8+3-i)
        for x in (7,312):
            for y in (86,186):
                screw(im,x,y)
    elif which == 'LIST':
        lcd(im, 5, 28, 310, 174)
        rect(im, 9, 31, 302, 22, 'c1ebff', 2)
        rect(im, 9, 53, 302, 1, '79bdee')
        lcd(im, 5, 202, 310, 36, 'd5f6ff')
    else:
        lcd(im, 4, 28, 312, 211, '7caef0')
    return im


def robot(sleep=False):
    im = page(32, 24)
    for x,y,w,h,c,k in [(4,4,24,16,K,5),(5,5,22,14,'93cfff',4),(6,5,19,11,W,4),
                        (3,8,26,12,N,3),(5,8,22,11,B,3),(6,9,20,9,K,2),
                        (10,2,12,3,K,1),(11,1,10,3,O,1),(12,1,7,2,Y,1),(13,1,3,1,W,0)]:
        rect(im,x,y,w,h,c,k)
    for x in (1,25):
        rect(im,x,10,6,9,K,2)
        rect(im,x+1,11,4,7,O,1)
        rect(im,x+1,11,3,5,Y,1)
        rect(im,x+2,12,1,2,W)
    for x in (11,20):
        rect(im,x,14 if sleep else 12,3,1 if sleep else 4,C)
    rect(im,15,16,4,1,C)
    rect(im,8,15,2,1,'fc6c97')
    rect(im,23,15,2,1,'fc6c97')
    rect(im,9,10,4,1,'40578e')
    rect(im,9,20,14,2,N)
    rect(im,11,20,9,1,C)
    return im


def portrait():
    # Pixel postcard from the far end of the pier, after the last ferry.
    im = page(48,48,'242861')
    for y,c in ((9,'364383'), (15,'6f5b9c'), (20,'c27790'), (25,'ffac6a'), (30,'ffe69e'), (33,'235496')):
        rect(im,0,y,48,48-y,c)
    for x,y,w in ((-2,15,15),(18,20,7),(40,22,10)):
        rect(im,x,y,w,1,'ffca99')
        rect(im,x+2,y-1,w-5,1,'e79793')
    for x,y in ((8,5),(20,9),(40,6)):
        shine(im,x,y,1)
    for x,y in ((12,11),(33,8),(47,13),(15,7),(2,8),(27,4)):
        rect(im,x,y,1,1,W)
    rect(im,9,22,13,12,'ffeda5',5)
    for y in (27,29,31):
        rect(im,9,y,13,1,'ffb064')
    for x,y,w in ((0,30,3),(4,28,6),(9,31,8),(20,29,6),(23,28,6),(40,30,8)):
        rect(im,x,y,w,33-y,'685587')
    for i in range(45):
        rect(im,i*23%48,34+i*5%14,1+i%4,1,('4687c1','548fcb','3075b6')[i%3])
    for y in range(34,48,2):
        rect(im,10+(y%3),y,8-(y-34)//3,1,'ffb671')
    for i in range(6):
        rect(im,16+i*5,38-i,32,12,N)
    rect(im,32,13,8,21,'fff7da')
    rect(im,37,13,3,21,'b8a4c5')
    for y in (17,25):
        rect(im,32,y,8,4,'e25545')
        rect(im,37,y,3,4,'b13d61')
    rect(im,30,13,12,2,K)
    rect(im,32,8,8,5,K)
    rect(im,33,9,6,4,Y)
    rect(im,31,6,10,3,'f7594c',1)
    rect(im,35,4,2,3,W)
    for x in range(24,48,5):
        rect(im,x,35,1,6,K)
    rect(im,24,36,24,1,'fa9664')
    return im


def buttons(g):
    for key,w,pal in [('BIG',92,SUN),('SIDE',66,ICE),('ROUND',28,SUN)]:
        for down in (False,True):
            g.sprite(key+('_DOWN' if down else ''),cap(w,w,pal,down,w>30),**PIX)
    for key,pal in [('TAB_ON',SEA),('TAB',ICE),('TAB_DOWN',SUN)]:
        im=cap(64,28,pal,key=='TAB_DOWN')
        if pal is SEA:
            rect(im,19,23,26,2,Y)
        g.sprite(key,im,**PIX)
    for key,pal in [('KEY',ICE),('KEY_DOWN',SUN),('DARK',SEA),('GOLD',SUN)]:
        g.nine(key,cap(26,22,pal,key=='KEY_DOWN'),(6,5,6,6),**PIX)
        low='LOW'+key[3:] if key[:3]=='KEY' else 'LOW_'+key
        g.nine(low,cap(26,18,pal,key=='KEY_DOWN',low=True),(6,5,6,5),**PIX)
    for key,face in [('PLATE','efffff'),('SLOT','ffffff'),('SLIP','d4f6ff'),('CURSOR','ffeb75')]:
        im=page(30,22)
        lcd(im,0,0,30,22,face)
        if key=='CURSOR':
            rect(im,2,1,26,18,O,3)
            rect(im,3,2,24,16,face,2)
        g.nine(key,im,(6,5,6,6),**PIX)
    g.sprite('KNOB',cap(14,16,SUN),**PIX)
    g.sprite('GRABBED',cap(16,16,SUN,True),**PIX)
    # Enamelled label holders, with the rivets and corners kept together.
    im=page(36,26)
    lcd(im,0,0,36,26)
    for x in (1,30):
        rect(im,x,3,5,6,N,1)
        rect(im,x+1,3,3,5,Y)
        rect(im,x+1,4,2,2,W)
    g.nine('TICKET',im,(7,10,7,6),**PIX)
    im=page(12,5)
    rect(im,0,0,12,5,'ffffff',1)
    rect(im,1,1,10,1,'eeeeff')
    rect(im,2,2,8,2,'bbccdd')
    rect(im,2,2,1,2,'7788bb')
    rect(im,9,2,1,2,'7788bb')
    g.sprite('CARGO',im,**PIX)
    g.sprite('FADER',cap(22,16,SUN),**PIX)
    coin=page(16,16)
    for i,c in enumerate((N,O,Y,'fff9ae',O,Y)):
        rect(coin,i,i,16-2*i,16-2*i,c,max(5-i,1))
    rect(coin,7,5,2,6,O)
    rect(coin,3,3,3,2,W)
    g.sprite('COIN',coin,**PIX)
    im=page(26,22)
    rect(im,0,0,26,22,K,3)
    rect(im,1,1,24,20,C,2)
    rect(im,2,2,22,18,N,2)
    g.nine('DISPLAY',im,(4,4,4,4),**PIX)
    g.sprite('BOT',robot().resize((20,15),Image.Resampling.NEAREST),**PIX)
    g.sprite('BLANK',page(4,4,'ffffff'),**PIX)
    for key,mask in starter().items():
        if key in ('S_PLAY','S_PAUSE','S_PREV','S_NEXT','STAR','STAR_ROW','STAR_OFF','DOT','PLAYS'):
            play=['#.......','###.....','#####...','#######.','########','#######.','#####...','###.....','#.......']
            star=['....#....','...###...','...###...','#########','.#######.','..#####..','..##.##..','.##...##.']
            note=['...#####','...#####','...#...#','...#...#','...#.###','.###.###','.###....']
            skip=['#....#.....##','##...##....##','####.####..##','##########.##',
                  '####.####..##','##...##....##','#....#.....##']
            rows,size={'S_PLAY':(play,4),'S_PAUSE':(['###..###']*9,4),'S_PREV':([v[::-1] for v in skip],3),
                       'S_NEXT':(skip,3),'STAR':(star,2),'STAR_OFF':(star,2),'STAR_ROW':(star,1),
                       'DOT':(note,1),'PLAYS':(play,1)}[key]
            im=page(len(rows[0])*size,len(rows)*size)
            stamp(im,0,0,rows,{'#':'ffffff'},size)
            if key=='STAR_OFF':
                stamp(im,4,6,['..x..','xxxxx','.xxx.'],{'x':'00000000'},2)
            mask=im
        # Put the signs with the row and key faces. A switch between atlas
        # pages for each sign costs more than a few extra texels.
        rgba=pack.rgba(mask)
        if rgba[...,3].min()>=1:
            rgba=tint(rgba[...,0],(255,255,255))
        g.sprite(key,rgba,**PIX)


PIX=dict(fmt='rgba4',smooth=False,dither=False)


def draw():
    g=pack.Group('arcade')
    buttons(g)
    for key in ('PLAY','KEYS','LIST'):
        g.sprite('G_'+key,deck(key),fmt='etc1')
    g.sprite('SLEEVE',portrait(),**PIX)
    g.sprite('SPOT',tint(spot(), (9,18,48)),**PIX)
    g.mesh('BOX',*crate_mesh())
    world(g)
    g.save()


def harbour():
    # One art pixel is two display points. Keep the status strip clear.
    im=page(208,120,N)
    for y,c in ((0,'24498f'),(2,'173578'),(11,B),(12,K),(13,'771e44'),(19,K),(20,'245ed9'),
                (44,'337cca'),(58,'549fdb'),(67,'8cd4ec'),(78,'ffefc2'),(86,'389ad8'),(97,N)):
        rect(im,0,y,208,120-y,c)
    for x,y,w in ((10,42,14),(92,48,21),(149,65,29),(172,32,24),(25,62,34),(65,57,25),(114,29,21)):
        rect(im,x,y,w,3,'adffff',1)
        rect(im,x+3,y-2,w-6,4,W,2)
        rect(im,x+w//3,y-5,8,6,W,2)
        rect(im,x+w+2,y+1,3,1,W)
    for i in range(38):
        x=(87*i+11)%204
        y=86-(i*7%12)
        rect(im,x,y,7,86-y,'599cec')
        rect(im,x+1,y-1,4,1,'7dbafa')
        rect(im,x+1,y+2,2,2,'98ddff')
    for i in range(72):
        rect(im,i*43%200,86+i*7%11,2+i%6,1,('8af4ff','3985df','feffd1')[i%3])
    # Red beacon on a distant breakwater.
    for x in (27,174):
        rect(im,x-4,86,17,2,B,1)
        rect(im,x,67,8,19,W,1)
        for y in (70,78):
            rect(im,x,y,8,4,'ed514b')
        rect(im,x+6,67,2,19,'ba7c9b')
        rect(im,x-2,65,12,2,N)
        rect(im,x,60,8,5,N)
        rect(im,x+1,61,6,4,Y)
        rect(im,x-1,57,10,4,'db3b34',2)
        rect(im,x+4,54,1,4,N)
    for x,y in ((17,35),(80,39),(148,25),(133,46),(165,50),(44,28),(100,23)):
        shine(im,x,y,2)
    # A near pier with wooden piles, moored skiffs and signal flags.
    for x,y in ((76,91),(144,90),(186,94)):
        rect(im,x,y,10,2,'bd3952',1)
        rect(im,x+1,y+2,8,1,N)
        rect(im,x+5,y-6,1,6,N)
        for j in range(4):
            rect(im,x+4-j,y-5+j,1+j,1,W)
        rect(im,x+2,y+4,8,1,W)
    for x in range(9,198,14):
        rect(im,x,94,3,6,N)
        rect(im,x,94,1,6,'5271b4')
        rect(im,x,94,3,1,'b4ecff')
        rect(im,x+3,96,5,1,'364885')
        rect(im,x+8,97,5,1,'364885')
        rect(im,x+13,96,1,1,'364885')
    # Printed cabinet sides, curved black gasket, paired bulb rows.
    for x in (0,199):
        rect(im,x,12,9,108,'154394')
        for y in range(23,111,13):
            for j in range(4):
                rect(im,x,y+j,9,1,('48caff','2a91ff',B,B)[j])
    for y in (13,16):
        for x in range(11,196,6):
            rect(im,x,y,5,3,K,1)
            rect(im,x+1,y,3,2,O if (x+y)%5 else 'a33738')
            rect(im,x+1,y,2,1,'fff793' if (x+y)%5 else 'e78137')
    for j,d in enumerate((8,5,3,2,1,1)):
        for x in (9,199-d):
            rect(im,x,20+j,d,1,K)
            rect(im,x,112-j,d,1,K)
    for x,c in enumerate(('55efff',N,K)):
        for u in (6+x,201-x):
            rect(im,u,18,1,96,c)
    for y,c in enumerate((K,N,'395aaf','70d6ff','2354c4','103275',K)):
        rect(im,0,113+y,208,1,c)
    for x in (5,202):
        for y in (15,116):
            screw(im,x,y)
    # Worn diagonal corner print and short glints along the curved glass.
    for j in range(6):
        rect(im,10+j,30-j,1,4,'8dd4ff')
        rect(im,10+j,36-j,1,1,'56b7ff')
        rect(im,195-j,109+j//2,1,1,'77aaff')
    for j in range(4):
        for i in range(4):
            rect(im,144+j*5-i,116+i,3,1,(Y,O,O,N)[i])
    for x,y in ((40,117),(43,117),(44,116),(165,116)):
        rect(im,x,y,2,1,'a5d4ed')
    return im


def prize():
    # Suspended prize and the enamelled departure board are on one girder.
    im=page(180,72)
    rect(im,2,0,176,3,N)
    rect(im,3,0,174,1,C)
    for x in (8,56,79,163):
        rect(im,x,0,4,9,K)
        rect(im,x+1,0,1,8,'90d8ff')
    for i,c in enumerate((K,O,Y,N,'09206b')):
        rect(im,i,4+i,68-i*2,68-i*2,c,4-i)
        rect(im,70+i,4+i,110-i*2,38-i*2,c if i!=1 else B,4-i)
    for x in (4,60,75,171):
        rect(im,x,3,5,5,N,1)
        rect(im,x+1,3,3,4,'76ceff')
        rect(im,x+1,3,2,1,W)
    # Cross-bracing on the far end, and the two steel angle plates.
    for x in (1,65):
        for y in range(9,66,7):
            rect(im,x,y,2,2,'fff78d')
    for j in range(5):
        rect(im,73+j,38-j,1,2,B)
        rect(im,176-j,38-j,1,2,B)
    for x in (2,62):
        rect(im,x,68,4,3,O,1)
        rect(im,x,68,3,1,W)
    return im


def lyric_board():
    im=prize()
    rect(im,0,4,68,68,'00000000')
    for i,c in enumerate((K,O,Y,N)):
        rect(im,8+i,1+i,52-2*i,52-2*i,c,4-i)
    return im.crop((0,0,180,54))


def running(frame):
    im=page(36,32)
    # Opposite arm and foot lead; both boots tuck under the body in the air.
    for j in range(2):
        k=(frame+4*j)%8
        x=15+(4*j)+(-6,-4,-1,3,6,4,0,-4)[k]
        y=27-(0,0,0,0,0,2,3,2)[k]
        if frame==8:
            x,y=8+13*j,24-j
        rect(im,x,y-3,5,6,N,1)
        rect(im,x,y,8,5,K,1)
        rect(im,x+1,y+1,6,2,O)
        rect(im,x+3,y+1,3,1,Y)
    rect(im,11,18,14,9,N,2)
    rect(im,12,19,12,6,B,1)
    rect(im,15,21,5,3,Y)
    for x,y in ((5,20),(24,20)):
        rect(im,x,y,7,6,K,1)
        rect(im,x+1,y,5,4,W,1)
    im.alpha_composite(robot(),(2,-1 if frame%4==2 else 0))
    if frame==8:
        for x in (1,30):
            rect(im,x,18,5,5,K,1)
            rect(im,x+1,19,3,3,W)
        rect(im,14,28,9,2,O,1)
        rect(im,16,30,5,2,Y,1)
    return im


def dock():
    im=page(80,34)
    # Service cradle with a coil on either side of the sleeping head.
    for x in (5,61):
        rect(im,x,13,14,19,K,3)
        rect(im,x+1,14,12,16,B,2)
        rect(im,x+2,15,8,15,C,2)
        for y in range(19,30,3):
            rect(im,x+3,y,6,2,N)
        rect(im,x+4,12,6,6,N,1)
        rect(im,x+5,13,4,4,O,1)
        rect(im,x+5,13,3,2,Y)
    im.alpha_composite(robot(True).resize((48,36),Image.Resampling.NEAREST),(16,-1))
    rect(im,1,28,78,6,K,2)
    rect(im,2,29,76,3,B,1)
    rect(im,3,29,73,1,C)
    for x in range(21,60,5):
        rect(im,x,31,3,2,Y)
    return im


def rails():
    im=page(32,13,K)
    for y,c in enumerate((W,C,'2277c5',N)):
        rect(im,0,y,32,1,c)
    for x in (0,16):
        rect(im,x,4,15,9,N)
        rect(im,x,4,15,1,'558be3')
        rect(im,x,5,2,8,'2060ae')
        rect(im,x+2,5,11,6,'091d4b',1)
        for j in range(5):
            rect(im,x+3+j,5+j,2,1,B)
            rect(im,x+10-j,5+j,2,1,'5596e8')
        rect(im,x+12,5,2,2,Y)
        rect(im,x+4,1,5,1,'83a3ed')
    return im


def freight():
    im=page(256,128,'153789')
    for y,c,h in [(0,'64eaff',4),(4,B,5),(9,'11318c',40),(50,'2179e2',13),(54,C,3),(61,N,3),(64,B,64)]:
        rect(im,0,y,256,h,c)
    for x in range(4,255,18):
        rect(im,x,12,14,35,B,2)
        rect(im,x+1,13,10,31,'3ea9eb',2)
        rect(im,x+3,14,7,26,'2679db')
        rect(im,x,67,14,60,N,3)
        rect(im,x+3,69,11,58,'185194',2)
    for x in (39,191):
        rect(im,x,7,24,42,K,2)
        rect(im,x+2,7,20,42,O,1)
        rect(im,x+5,7,15,42,Y)
        rect(im,x+6,16,13,13,N,2)
        rect(im,x+7,18,10,7,'90aafa',1)
    rect(im,90,13,76,27,K,4)
    rect(im,94,16,68,21,C,2)
    for x in (99,113,127,141):
        for j in range(13):
            rect(im,x+abs(6-j),20+j,6,1,N)
    return im


def world(g):
    im=harbour()
    g.sprite('WALL',im,**PIX)
    g.sprite('PRIZE',prize(),**PIX)
    g.sprite('LYRIC',lyric_board(),**PIX)
    g.sprite('RAIL',rails(),**PIX)
    g.sprite('DOCK',dock(),**PIX)
    for frame in range(9):
        g.sprite('RUN'+str(frame),running(frame),**PIX)
    # Use a full-size wall for the shared record carousel.
    rect(im,9,99,190,14,'1765cb')
    for j in range(3):
        rect(im,9,99+5*j,190,1,'428fe7')
    g.sprite('ROOM',im.resize((416,240),Image.Resampling.NEAREST),fmt='etc1')
    g.texture('BOX_SIDE',freight(),fmt='etc1',mips=True)



if __name__=='__main__':
    draw()
