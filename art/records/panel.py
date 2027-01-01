# SPDX-License-Identifier: MIT
"""Four chassis sizes and individual finishes, compiled with each theme.
Axis lettering, sound, indicators and the scrolling time strip are live in the player."""
from shelf import *

# Chassis, trim, shadow, plated edge, field, grille, channel A, B, over, legends
PROFILES = {
 'canyon':     '0 204848 122F30 E9BC6A 143132 395950 90C9A0 FFB954 F37732 FFF0CB',
 'koi':        '1 EEECD5 3B6758 D5B979 FFF8E5 D4DFC3 137462 A03E2F C18026 143E3C',
 'catcher':    '0 BCB9F2 534875 FFF5FF F9F3FF C5C2EB 373BB1 C52D69 DC783F 3B335F',
 'seven':      '1 D9EEFC 42729E FFFFFF F5FBFF B5CFE6 245C92 03955D F0A732 143D63',
 'snowleo':    '0 2B2B34 090911 9898A9 101018 2E3444 62AEFF B99AF4 FFF8FA DFEFF9',
 'aero':       '0 103859 021532 A4E5FF 061A2F 164675 16C7ED 85DD42 FBCA4D E7FAFF',
 'leopard':    '1 C3CAD2 535C69 FFFFFF EAF0F9 BFCFDF 283E5A 1A72C9 D34539 21344A',
 'shop':       '0 C68C51 452511 FFE3AC 1E1714 463428 FCB344 F68C28 FAE7AE FFDA94',
 'lagoon':     '2 B5E3E7 16628C FFFFFB E3F9F9 B3DEDD 136A98 189389 F6903D 154D71',
 'book':       '2 E7DBC0 835941 FFFBE2 F9F0D8 DCCFAD 25686C AD4C35 E19B33 583C32',
 'wheel':      '1 D7DDE0 4B6176 FFFFFF F7F9FE D0DBE5 145097 147CB7 E55232 153754',
 'wheelblack': '1 253340 030812 8D9BAD 081321 1C3449 3B9ED9 82D6FF FFF8CF BEDBF4',
 'jukebox':    '0 B52D32 42162B FFF0B1 102D2A 23483A 77E0B5 FFB84D FFF0A4 F8DB99',
 'silver':     '3 BAC1C7 3F4751 F6FAF9 E4E8CD C8CDAB 334D31 1D5997 A23D24 2E4037',
 'amp':        '1 383752 050415 817F9B 050B0F 142922 9AEF35 FFC44E F76934 C0EE9B',
 'tape':       '0 E3CFA8 422E21 FFF8D2 10232A 28383A 87DDB1 FCB454 F56C39 F7DFAD',
 'matrix':     '3 366960 10372E E6ECD2 D7E39D AFC37F 274720 44643A A25B22 2B4320',
 'metro':      '2 352539 110F1E A6746A 1A1420 402935 FFBD69 EC7048 FCE2A8 FBC080',
 'studio':     '3 704027 1C120D D49F61 201912 372A1E F4AA3E FFE29F F47A36 F6DCA4',
 'luna':       '1 1D63D0 032D71 B7E8FF 051946 122C64 60C5FD 9DEB46 FFF457 E9F5FF',
 'arcade':     '0 115EB3 061346 63DCFF 081844 142E64 54D6FF FFD347 FFFBC0 FFF2B5',
 'folder':     '2 C1B4E4 362E5D F4F4FF 191839 363060 FDE39F B0A3FC F37F9B E6DEFB',
 'orbit':      '3 45192B 120C15 D89C76 1A0F1C 361F27 F45E57 FFBD78 FFF2CB F7C999',
 'berry':      '0 D34C72 7E1C44 FFE9BA FFF9EC EFD8C2 C3335F 18726A E5A628 701431',
 'soda':       '2 F3B452 724123 FFEEB2 DBF9EE A4DCD5 005068 008E8F DD461B 0E5962',
 'crystal':    '0 4093C5 13416E E2FDFF 072A50 174069 8ADBFC F4BC66 FFFFFF D2F6FF',
 'matte':      '1 29282A 101014 515154 111111 2D2520 FF8D2B F3BD89 FFE7CF F5DDD1',
 'pulse':      '1 323457 0B1025 756F9C 11152C 292543 66E3D2 BC8AED FFA0AE DBE1FF',
 'stride':     '1 156257 102833 FCEABB 0B2630 163846 21C59B F8B949 F85E34 F7E5C0',
 'ion':        '3 2A4258 071521 97BCC9 031B29 0C3540 7EE5EC FDC689 FDE2B3 ADE6DE',
 'pop':        '0 6BD3B8 185053 FFFECE F6FDF5 D6E9DD E62F5E 006B6A FFB431 044D53',
 'prism':      '0 D3BDEB 3F3972 FFFBFA FFEEFA E3D9EF 6B50BB 00859A FA6657 34276E',
 'tube':       '1 153232 010B11 48666C 031315 14302F 74FFDC F8B451 F44D3E C5FBE3',
 'clear':      '1 147665 112E30 D4F2DF 103130 245044 6EE7BE FDB54B FF7038 D3F5D8',
 'year2027':   '2 D4DBC8 205562 FCF5D8 FFF7D9 D7DDC0 185964 388E8A D74932 184B52',
 'year2027n':  '2 273256 0B142D EDB573 0D1D40 203052 9AD2FC FCD887 F09854 E3EBFF',
}
def profile(t):
    how,*cs=PROFILES[t].split()
    return int(how),[int(c,16) for c in cs]

def instrument(t):
    kind,(body,dark,rim,field,grid,a,b,hi,ink)=profile(t)
    p=Print(sum(ord(x)*(i+2) for i,x in enumerate(t))+216)
    p.grad(-8,0,416,240,[dark,tint(body,rim,.34),body,tint(body,dark,.14),body,tint(body,dark,.37)])
    metal=t in ('leopard','silver','studio','ion','wheel','wheelblack','matrix','tape','amp')
    clean=t in ('canyon','koi','catcher','aero','leopard','seven','snowleo','wheel','wheelblack','matte','luna')
    grain=(1.5,1.75 if metal else 0,0)
    accent=tint(dark,rim,.48)
    def groove(x,y,w,h,r=3):
        p.slot(x-2,y-2,w+4,h+4,field,dark,rim,r)
        if clean:return
        p.rect(x,y,w,1,(*rgb(grid),151))
        p.rect(x,y,1,h,(*rgb(grid),113))
        p.rect(x+2,y+h-1,w-2,.75,(*rgb(ink),69))
    def trace(x,y,w,h):
        p.rect(x,y,w,h,field)
        for i in range(1,10):p.rect(x+i*w*.1,y,.6,h,(*rgb(ink),52))
        p.rect(x,y+h/2,w,.65,(*rgb(ink),91))
        for i in range(1,50):
            p.rect(x+i*w/50,y+h/2-1.2,.6,2.4,(*rgb(ink),86))
    def pins(x,y,w,h):
        for j,(u,v) in enumerate([(0,0),(w,0),(0,h),(w,h)]):
            p.screw(x+u,y+v,2.35,dark,rim,.86 if j%2 else -.36)
    def divider(y):
        p.seam(y,dark,rim,.8,16,384)
    if kind==2:
        SETS[t](p)
        if t=='book':
            p.rect(4,64,392,166,0xAA6540,4)
            p.rect(7,65,386,163,0xFFF7E1,4)
            p.thread(7,66,386,0xB96A41)
            p.thread(7,225,386,0xB96A41)
        elif t=='year2027':
            p.rect(3,65,394,161,body)
            for x in range(7,398,6):
                p.dot(x,65,2,0x234F59)
            for j in range(-8,410,12):
                p.poly([(j,229),(j+5,229),(j,237),(j-5,237)],0xAE2425 if (j+8)%24 else 0x214B60)
        elif t=='year2027n':
            p.edge(6,65,388,163,dark,body,rim,7)
            p.stars(28,229,239,0xFFE2A9)
            for x in [13,387]:p.star(x,215,5,0xFFD992)
        elif t=='metro':
            p.rail(61,[0x110D19,0x745047,0xB6846A,0x50332E,0x160F18],7)
            p.rect(-8,67,416,173,0x24202B)
            for x in range(24,381,8):
                p.rect(x,226,1,5 if x%40 else 9,0xE29664)
            p.rect(99,225,3,11,0xFF9C53)
        elif t=='folder':
            p.edge(3,63,394,161,dark,body,rim,11)
            p.rail(224,[0x574C78,0xE5E0F2,0xFEFEFF,0x8582A5,0x2B304D],16)
            p.slot(159,228,82,8,0x9889C2,dark,rim)
            p.rect(173,230,54,1.3,0xDED8FF)
        elif t=='soda':
            p.rect(6,67,388,162,body,8)
            p.rect(8,68,384,159,0xFFE09F,8)
            p.rect(9,69,382,157,0xE89531,7)
            p.rect(18,227,363,2,0xFFE9A7)
        else:
            for x,y,r in [(6,55,5),(372,37,7),(313,49,3),(201,30,4),(95,57,3),(32,227,5)]:
                p.dot(x,y,r,(255,255,255,51))
                p.arc(x,y,r,r,130,333,0xF2FFFF,1.3)
                p.arc(x,y,r,r,10,72,0x9EE3FC,.9)
            p.edge(6,65,388,160,dark,body,rim,9)
            p.rect(8,66,384,158,body,8)
        groove(18,73,365,110,5)
        for x in [18,204]:
            groove(x,189,179,28,4)
            trace(x+20,191,155,24)
        return p.grain(1.4,0,0,1 if t in ('book','year2027') else 0)
    if t in ('wheel','wheelblack'):
        p.grad(-8,24,416,216,[accent,body,rim,body,accent],True)
        p.edge(9,29,382,200,dark,accent,rim,6)
        p.rect(13,32,374,195,field,4)
        p.rail(233,[accent,body,rim],7)
    elif t=='canyon':
        p.edge(7,26,386,202,dark,body,rim,9)
        pins(13,33,373,187)
        for j in range(18):
            x=28+j*20
            p.poly([(x,154),(x+5,158),(x,162),(x-5,158)],0xBC844C)
        p.rail(231,[dark,0xBE5D31,0xF3AB51,dark],9)
    elif t=='koi':
        p.grad(-8,23,416,217,[0x155859,0x268F7E,0x11434B])
        p.edge(9,27,382,196,dark,body,rim,11)
        p.seam(95,0xC3B487,rim)
        for x in range(4,421,37):
            p.arc(x,237,17,6,190,342,0x79B594,1)
            p.arc(x+4,237,24,9,182,351,0x7ED4AE,.7)
    elif t=='catcher':
        p.grad(-8,23,416,217,[0x8773CD,0xAF8BE0,0x955CCD])
        p.edge(7,26,386,199,dark,body,rim,13)
        p.seam(157,0x927CBD,0xEDDBFF)
        for i in range(25):
            x=7+i*16
            p.dot(x,232,4,0x554079)
            p.dot(x,232,3,[0xFFFF99,0xFF91BD,0x72F6FE][i%3])
    elif t=='seven':
        p.grad(-8,24,416,216,[0xA8D9FD,0x8DC3E5,0x649FCE,0x2367A7])
        p.edge(8,27,384,194,0x325F8D,0xF2F9FF,0xD4F5FF,7)
        p.seam(95,0xC2D5E8,rim)
        p.rail(223,[0xD7E8F7,0x639DCF,0x326C9C,0x12548B],17)
        for i in range(4):
            x=30+19*i
            p.rect(x,224,17,15,0x8BB4CD,2)
            p.dot(x+8,231,5,[0x05A8F3,0xFCD75A,0xF18921,0x294D91][i])
        p.dot(14,231,7,0x0E5192)
        p.light(14,234,6,0x7AE3FD,230)
    elif t=='snowleo':
        p.fill(0x140C2C,0x603872,0x28215D)
        p.stars(124,25,238,0xF2F0FF)
        p.edge(6,26,388,198,dark,body,rim,10)
        p.seam(156,dark,rim)
        for x,col in [(23,0xFF4232),(33,0xFFBC21),(43,0x79C641)]:
            p.dot(x,156,3.9,0x101016)
            p.dot(x,156,3.3,col)
            p.dot(x,155,1.5,0xF8F4FF)
    elif t=='aero':
        p.fill(0x114B62,0x4AAB97,0x082E56)
        p.edge(6,26,388,197,dark,body,rim,7)
        p.rail(152,[0x081C2F,0x9FDDF8,0x317DAE,0x174267,0x061E37],10)
        p.rail(225,[0x627E8B,0x243849,0x04172B,0x213849],15)
        for x in (29,64,99):
            p.rect(x,227,30,11,0x46759A,2)
            p.rect(x+1,228,28,4,0x88C6DA,1)
        p.dot(12,231,9,0x194375)
        p.light(12,235,6,0x2BD5F2,150)
    elif t=='leopard':
        p.grad(-8,23,416,217,[0xCCCACD,0xAAAEB5,0xE8EBED,0xA6A7AD,0x93969B])
        p.edge(9,29,382,193,0x585C64,0xD2D5DA,0xF6FAFF,5)
        p.seam(95,dark,rim)
        for x,col in [(16,0xEE4536),(29,0xFFBD26),(42,0x65BE45)]:
            p.dot(x,231,5,0x48474D)
            p.dot(x,231,4.3,col)
            p.dot(x,229,2.1,0xFFF0DF)
        p.slot(310,228,75,6,0x7B8392,dark,rim,3)
        p.rect(311,229,50,3,0x3B93F6,1)
        p.dot(361,231,4,0xF4F8FF)
    elif t=='jukebox':
        SETS[t](p)
        p.rect(4,31,392,199,0x561D27,9)
        p.rect(6,33,388,194,0xF6C65E,8)
        p.rect(7,34,386,191,0x6F2026,7)
        for x in (9,384):
            p.grad(x,38,7,179,[0x693931,0xFFC86A,0xFFFAC2,0xDD9F42,0x713123],True)
        p.seam(152,0xCAA362,0x4A1D25)
        for x in range(35,380,15):p.led(x,157,0xFFDC59,0x9D4627,1.6)
        p.rail(222,[0x401514,0x6D3A26,0xFEE6BD,0xB46A43,0x3F2D37],7)
    elif t=='shop':
        p.fill(0x744021,0xD59C57,0x95542B,0x7C4426)
        p.edge(7,27,386,202,0x39251C,body,0xFCE5AE,6)
        p.rect(9,30,382,195,0xB7874E,4)
        pins(13,34,374,186)
        p.rail(154,[0x482B1D,0xCFA35F,0xECD495,0x5F3822],5)
        grain=(2.25,0,2.1)
    elif t=='tape':
        p.fill(0xEEDBBD,0xEAD2A3,0xC29D6F)
        p.rail(24,[0xFAECCA,0xF8EECA,0xECD5AD],216)
        for j,c in enumerate([0xC95328,0xECA126,0x225451]):
            p.rect(-8,153+j*3,416,3,c)
        pins(8,32,384,199)
        for x in (27,233):p.vent(x,225,23,6,9,0x594332,0xF8DFBC)
        p.rect(179,227,42,5,0x523C2C,2)
        p.rect(189,227,22,3,0xDD8832,1)
    elif t=='arcade':
        p.rect(-8,24,416,216,0x071449)
        for y in (26,229):
            for x in range(-4,412,12):
                p.rect(x,y,11,8,0x943248)
                p.rect(x+2,y,9,4,0xFF8B1A)
                p.rect(x+2,y,8,1,0xFCEA65)
        for x in (4,389):
            p.rect(x,34,7,194,0x0C479C)
            p.rect(x+1,34,2,194,0x40C0F6)
        for x in range(22,386,18):
            c=0xD5942D if x<200 else 0x459AE1
            p.poly([(x,154),(x+9,154),(x+5,158),(x+9,162),(x,162),(x-4,158)],c)
        grain=(0,0,0)
    elif t in ('prism','berry','pop','clear','amp','pulse','stride'):
        SETS[t](p)
        xy0=32 if kind==0 else 30
        p.rect(9,xy0,382,190,body,5)
        if t=='berry':
            for j in range(75):
                x=16+j*5
                p.dot(x,157+sin(j/6)*3,2.46,0x923843)
                p.dot(x,156.4+sin(j/6)*3,2.18,0xF9DA87 if j%2 else 0xFAECD2)
            p.thread(14,222,371,0xFFF0C8)
        if t=='prism':
            for k,c in enumerate([0xDB4F74,0xF28A42,0xF8C542,0x73C498,0x62AFDE,0x9579E2]):
                p.poly([(16+61*k,154),(78+61*k,154),(50+61*k,160)],c)
        if t=='pop':
            for x in range(20,387,14):
                p.dot(x,157,3.2,0x1C4C50)
                p.dot(x,156.7,2.7,0xF33852 if (x//14)%2 else 0xFFE137)
                p.dot(x-1,155.8,.95,0xFFFFEC)
        if t=='stride':
            for x in range(18,382,8):p.rect(x,224,5,3,0xFBCA5C)
            p.rect(-8,232,416,4,0xD55427)
        if t=='pulse':p.seam(92,0x0E1526,0x8B7EE6,1.5)
        if t=='clear':pins(12,35,376,181)
    elif t=='crystal':
        SETS[t](p)
        p.edge(9,27,382,198,dark,body,rim,7)
        p.rect(10,29,380,192,0x3679A5,7)
        p.rail(153,[0x793C18,0xEEB763,0xFFF4B3,0xD38837,0x613723],8)
        for x in [43,109,201,292,356]:p.screw(x,157,2,0x713B22,0xFFE7A3)
    elif t=='luna':
        sky(p,False)
        p.rect(7,26,386,199,0x053A9A,7)
        p.rect(8,27,383,196,0x2082F8,6)
        p.rect(11,30,378,191,0x124FBF,4)
        for x in (358,369,380):
            p.rect(x,29,6,4,0xACD5FA,1)
    elif t=='tube':
        p.fill(0x091113,0x1B3739,0x0C1719)
        p.rail(222,[0x041013,0x446161,0x021115],18)
        for x in range(4,400,8):p.rect(x,224,3,14,accent)
        p.rect(5,26,390,198,0x4A635F,10)
        p.rect(6,27,388,196,0x0A201F,10)
        for x in (10,390):p.screw(x,126,3.1,dark,rim)
    elif t=='matte':
        p.fill(0x212120,0x292929,0x141415)
        p.rect(8,29,384,194,0x0E0F10,3)
        p.rect(122,229,156,2,0x865948)
        p.rect(182,229,36,2,0xFFA550)
    elif t in ('silver','matrix','studio','orbit','ion'):
        SETS[t](p)
        if t=='silver':
            p.grad(-8,24,416,216,[accent,body,0xECEFED,body,0x98A7B1],True)
            for x in [34,287]:p.vent(x,218,19,4,10,dark,rim)
        if t=='matrix':
            p.grad(-8,24,416,216,[0xCEE3DA,0xA5B7B2,0xE4ECE4,0x707C78])
            for i,c in enumerate([0xE05527,0xF5BD44,0x227E66]):p.rect(9,221+i*3,382,3,c)
            for x in (85,326):
                p.slot(x,219,51,11,0x253731,dark,rim)
                p.rect(x+3,220,21,8,0xED6C38,2)
        if t=='studio':
            p.fill(0x5A311E,0x804124,0x552C1A)
            p.rect(6,29,388,202,0x2D1C15,4)
            p.rect(8,31,384,198,0x82633C,3)
            p.rect(10,33,380,194,0x362821,2)
            p.vent(143,214,23,5,9,0x0F0C09,0x87674B)
            grain=(1.8,0,2.85)
        if t=='orbit':
            p.fill(0x2F1221,0x1C121D,0x301321)
            p.stars(65,25,236,0xF8BF93)
            p.arc(191,140,242,103,0,360,0x935444,.65)
            p.arc(206,196,210,37,0,180,0xD77545,.6)
            for x,y,r in [(90,33,3),(155,32,4),(337,34,3),(302,230,4)]:
                p.dot(x,y,r,0xA94431)
                p.arc(x,y,r,r,181,312,0xFBCD8B,1.2)
                p.light(x,y,9,0xFF7733,66)
        if t=='ion':
            p.grad(-8,24,416,216,[0x1D3042,0x425667,0x20344A,0x182533])
            p.vent(132,218,24,5.5,11,0x091825,0x6C8492)
        if t!='orbit':pins(15,33,370,191)
        p.slot(15,41,230,167,field,dark,rim,6)
        p.rect(17,43,226,162,field,4)
        for j in [0,1]:
            y=41+88*j
            groove(258,y+2,120,73,6)
            trace(265,y+13,106,40)
            if t in ('ion','orbit'):p.rule(266,y+5,104,26,grid,1.5)
        return p.grain(*grain)
    else:raise ValueError(t)
    if kind==0:
        groove(19,37,362,111,4 if clean else 6)
        for x in (19,205):
            groove(x,167,176,48,6)
            trace(x+20,171,153,40)
    if kind==1:
        for k in range(2):
            y=37+k*28
            groove(20,y,360,22,3)
            trace(40,y+1,279,20)
        if not clean:divider(94)
        groove(19,103,362,110,5)
    return p.grain(*grain)
