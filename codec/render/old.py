"""Original short test patterns. No ROM data. Run from the project root."""
from pathlib import Path
from struct import pack
import os
out = Path(os.environ["CARGO_TARGET_DIR"]) / "render/fixtures"
out.mkdir(parents=True, exist_ok=True)

def save(name, kind, data, side=None):
    extra = b""
    for file, content in (side or {}).items():
        extra += pack("<32sI", file.encode(), len(content)) + content
    (out / name).write_bytes(pack("<5I", kind, len(data), 32728, 0, len(side or {})) + data + extra)

from ad_fixtures import make as adlib
adlib(save)
from zx_fixtures import fixture
for name in ("pt1","pt2","stc","stp","asc","as0","psc","sqt","ftc","gtr"):
    save(name,4,fixture(name),{"song."+name:b""})

# A self-contained 68000 driver. No OS calls. One YM voice, VBL or
# MFP timer A. The ISR writes the low period byte and returns with RTE.
def atari(timer):
    data = bytearray(128)
    data[:12] = pack(">6H",0x6000,126,0x4e75,0,0x6000,246)
    header = b"SNDHTITLSteps\0COMMTest\0##02\0!V50\0TIME\0\6\0\7HDNS"
    data[12:12+len(header)] = header
    def move(addr,x):
        return pack(">3H",0x11fc,x,addr)
    def ymwrite(reg,x):
        return move(0x8800,reg)+move(0x8802,x)
    data += ymwrite(0,0x40)+ymwrite(1,1)+ymwrite(7,62)+ymwrite(8,14)
    if timer:
        data += pack(">HIH",0x21fc,0x10120,0x134)
        data += move(0xfa07,32)+move(0xfa13,32)+move(0xfa1f,192)+move(0xfa19,7)
    data += b"\x4e\x75"
    data = data.ljust(256,b"\0")
    if timer:
        data += b"\x4e\x75"+bytes(30)
    data += move(0x8800,0)+pack(">6H",0x5238,0x0600,0x11f8,0x0600,0x8802,0x4e73 if timer else 0x4e75)
    return data
save("sndh",4,atari(False))
save("mfp",4,atari(True))
def sc(tag,b=b""):
    b += bytes(len(b)%2)
    return b"SC"+tag+pack("<I",len(b))+b
chunks = sc(b"FN",b"Example\0")+sc(b"MU")+sc(b"MN",b"One\0")+sc(b"FR",pack("<I",300))+sc(b"DA",atari(False))
chunks += sc(b"MU")+sc(b"MN",b"Two\0")+sc(b"FR",pack("<I",350))+sc(b"EF")
save("sc68",4,b"SC68 M2\0SC68"+pack("<I",len(chunks)+8)+chunks)

periods = [291, 257, 333, 215, 233, 291, 371, 327]
# A single pattern, plus a second chip playing a different interval.
def module(root):
    m = bytearray(209)
    m[:99] = b"ProTracker 3.7 compilation of ".ljust(30)+b"Step".ljust(32)+b" by "+b"Test".ljust(33)
    m[99:105] = pack("<BBBBH",0,6,1,0,203)
    m[202] = 255
    for slot, data in [(107,bytes([0,1,1,0x8d,0,0])), (169,bytes([0,1,0])),
                       (203,bytes([0xd1,0xb1,2]+[80+root+x for x in (0,4,1,6,2,9,3,5)]+[0])),
                       (205,bytes([0xb1,16,0xc0,0])), (207,bytes([0xb1,16,0xc0,0]))]:
        m[slot:slot+2] = pack("<H",len(m))
        m += data
    return m
a, b = module(41), module(29)
save("pt3",4,a)
b[100] = 4  # second chip reaches its own loop first
save("ts",4,a+b+pack("<4sH4sH4s",b"PT3!",len(a),b"PT3!",len(b),b"02TS"))
save("psg",4,b"PSG\x1a"+bytes(12)+b"".join(bytes([255,0,x&255,1,x>>8,7,62,8,13,254,4]) for x in periods)+b"\xfd")

dump = bytearray([0,7,0x3e,0,8,13])
for a in periods:
    dump += bytes([0,0,a&255,0,1,a>>8,0xfe,248,1])
dump += b'\xfd'
save("s98", 4, pack("<4s11I", b"S983",1,1000,0,len(dump)+48,48,0,1,2,4000000,0,0) +
     dump + b"[S98]\xef\xbb\xbftitle=Steps\nartist=Fliptune\ngame=Test\n\0")

end = b"\xf1\0"
voice = bytes([0,7,15]+[1]*4+[16]*4+[31]*4+[0]*8+[15]*4)
def sharp(name, fm, pcm, bank=b""):
    offsets = [20+len(fm)+2+len(pcm),20]+[20+len(fm)]*7+[22+len(fm)]
    data = b"Stairs\r\n\x1a"+(b"Pulse" if bank else b"")+b"\0"+pack(">10H",*offsets)+fm+end+pcm+voice
    save(name,4,data,{"Pulse.PDX":bank} if bank else {})
sharp("mdx",b"\xfd\0\xff\xc8"+b"".join(bytes([128+k,19]) for k in (43,40,45,52,42,41,49,38))+end,end)
wave = bytes([0x11]*4+[0x99]*4)*250
sharp("pdx",end,b"\x80\x1f"*5+end,pack(">II",768,len(wave))+bytes(760)+wave)

frames = [bytes([a&255,a>>8,0,0,0,0,0,0x3e,13,0,0,0,0,255,0,0]) for a in periods for _ in range(15)]
save("ym",4,pack(">12sIIHIHIH",b"YM6!LeOnArD!",len(frames),0,0,2000000,50,0,0)+
     b"Test\0Fliptune\0\0"+b"".join(frames)+b"End!")
columns = bytes(f[r] for r in range(14) for f in frames)
save("ym3",4,b"YM3!"+columns)
save("vtx",4,pack("<2sBHIBHI",b"ay",1,0,1773400,50,2026,len(columns))+b"Stairs\0Test\0\0\0\0"+columns)

save("sapr", 3, b'SAP\r\nNAME "Counter"\r\nTYPE R\r\n\xff\xff' +
     b''.join(bytes([v//3, 0xab]) + bytes(7) for v in periods for _ in range(14)))
program = bytes.fromhex("a9 ab 8d 01 d2 a9 14 85 45 ad 7b b0 18 69 46 8d 00 d2 4c 09 20")
save("saps", 3, b'SAP\r\nNAME "Counter"\r\nTYPE S\r\nINIT 2000\r\nTIME 0:02\r\n\xff\xff' +
     pack("<HH", 0x2000, 0x1fff+len(program)) + program)
def port(reg, x):
    return bytes((0xa9,x,0x8d,reg,0x18))
program = port(13,128)+port(8,0)+port(9,0)+port(13,3)
program += bytes.fromhex("a2 00") + port(10,0x11)*4 + port(10,0x99)*4 + bytes.fromhex("ca d0 d5")
program += port(8,1)+port(13,8)+port(8,255)+port(9,7)+port(13,16)+port(14,0)+port(13,64)+b"\x60"
save("hescd",3,pack("<4sBBH8B4sIII",b"HESM",0,0,0x4000,255,248,0,1,2,3,4,5,b"DATA",len(program),0,0) +
     program, {"song.m3u":b"song.hes::HES,1,Counter,0:02,0,0\n"})

init = [(0x20,1),(0x23,1),(0x40,26),(0x43,2),(0x60,0xf1),(0x63,0xf2),(0x80,7),(0x83,7),(0xc0,1)]
notes = [(a,b,0) for a,b in init]
for f in periods:
    notes += [(0xa0,f&255,0),(0xb0,0x30+(f>>8),200),(0xb0,0x10,0)]
keys = list(dict.fromkeys(a for a,b,t in notes))
pairs = b"".join(bytes([keys.index(a),b])+(bytes([125,t-1]) if t else b"") for a,b,t in notes)
save("dro",4,pack("<8sIII6B",b"DBRAWOPL",2,len(pairs)//2,1600,0,0,0,125,126,len(keys))+bytes(keys)+pairs)
save("imf",1,pack("<H",len(notes)*4)+b"".join(pack("<BBH",a,b,t*56//100) for a,b,t in notes))
save("wlf",4,pack("<H",len(notes)*4)+b"".join(pack("<BBH",a,b,t*7//10) for a,b,t in notes),{"song.wlf":b""})

def chunk(name, data):
    return pack(">4sI",name,len(data))+data+bytes(len(data)%2)
notes = [52,55,60,64,62,54,59,57]
seq = b"".join(bytes([0x90,k,100,29,30]) for k in notes)+b"\xff\x2f\0"
save("xmi",2,chunk(b"FORM",b"XMID"+chunk(b"EVNT",seq)))
score = b"".join(bytes([0x90,k|128,98,34,0x80,k,1]) for k in notes)+b"\x60"
save("mus",2,pack("<4s6H",b"MUS\x1a",len(score),16,1,0,0,0)+score)
hmi = bytearray(374+91)
hmi[:18] = b"HMI-MIDISONG061595"
hmi[212] = 120
hmi[228] = 1
hmi[370:374] = pack("<I",374)
hmi[374:387] = b"HMI-MIDITRACK"
hmi[461:] = pack("<I",91)
save("hmi",2,hmi+b"\0"+seq)
hmp = bytearray(776)
hmp[:8] = b"HMIMIDIP"
hmp[48:60] = pack("<III",1,60,120)
ev = b"".join(bytes([128,0x90,k,100,158,0x80,k,0]) for k in notes)+b"\x80\xff\x2f\0"
hmp += pack("<III",0,len(ev)+12,0)+ev
hmp[32:36] = pack("<I",len(hmp))
save("hmp",2,hmp)

for hvl in [True,False]:
    tracks = b"".join(bytes([k-30,1,0,0,0] if hvl else [(k-30)*4,16,0]) for k in notes)
    voice = bytes([55,5,2,64,2,50,30,2,0,0,0,0,1,0,0,0,1,63,0,63,1,1])
    voice += bytes([0,2,1,0,0] if hvl else [1,1,0,0])
    head = bytearray((b"HVL\0" if hvl else b"THX\1")+b"\0\0\x80\1\0\0\x08\1\1\0")
    if hvl:
        head.extend([100,2])
    head += bytes([1])+bytes(7)+tracks+voice
    head[4:6] = pack(">H",len(head))
    save("hvl" if hvl else "ahx",1,head+b"Riser\0Saw\0")

# A looping pulse sample in a single pattern, the same notes in three trackers.
pulse = bytes([58]*16+[198]*16)*8

# MO3 XM. A run of zeroes uses a back-reference. Delta and prediction
# encode the same PCM as the literal sample.
def mo3(kind, version, encoded=None):
    music = bytearray(b"Pulse\0\0")
    music += pack("<B6HBBI3B",4,1,0,1,1,1,1,6,125,0x20201,64,128,0)+bytes([64]*64+[128]*64)+bytes(272)
    track = b"".join(bytes([0x12,1,n-12,2,0,0x70]) for n in notes)+b"\0"
    music += pack("<B5HI",0,0,65535,65535,65535,64,len(track))+track
    name = b"Pulse\0"+bytes(version==5)
    music += name+bytes(826)+name
    data = encoded or pulse
    if kind in (2,4):
        bits = ""
        width, prev, pred = 4, 0, 0
        for v in pulse:
            s = (v+128)%256-128
            delta = (s-pred+128)%256-128
            pred = s if kind==2 else max(-128,min(127,s*2+(delta>>1)-prev))
            prev = s
            u = delta*2+1 if delta>=0 else -2*(delta+1)
            bits += "".join(c+"1" for c in bin(u>>width)[2:])[:-1]+"0"+format(u%(1<<width),f"0{width}b")
            width = (width+max(1,u.bit_length()-1))//2
        data = bytes(int((bits[i:i+8]+"0000000")[:8],2) for i in range(0,len(bits),8))
    music += pack("<IBBHIIIH5BIIIH",128,0,60,128,256,0,256,16+(kind<<12)+int(encoded is not None),0,0,0,0,1,0,0,len(data) if kind else 0,2210 if kind==1 else 0)
    buf = bytearray(music[:1])
    left = 0
    def control(bits):
        nonlocal left, at
        for bit in bits:
            if not left:
                at = len(buf)
                buf.append(0)
                left = 8
            left -= 1
            buf[at] |= int(bit)<<left
    pos, at = 1, 0
    while pos < len(music):
        end = pos
        if not music[pos-1]:
            while end < len(music) and not music[end]:
                end += 1
        if end-pos >= 8:
            control("110")
            buf.append(0)
            control("00"+"".join(c+"1" for c in bin(end-pos-3)[3:])[:-1]+"0")
            pos = end
        else:
            control("0")
            buf.append(music[pos])
            pos += 1
    return b"MO3"+pack("<BI",version,len(music))+(pack("<I",len(buf)) if version==5 else b"")+buf+data
save("mo3",1,mo3(0,5))
save("mo3d",1,mo3(2,4))
save("mo3p",1,mo3(4,5))
if os.environ.get("PACKED_SAMPLES"):
    import subprocess as sp
    for kind,fmt,codec in [(1,"mp3","libmp3lame"),(3,"ogg","libvorbis")]:
        data = sp.run(["ffmpeg","-v","error","-f","s8","-ar","44100","-ac","1","-i","-",
                      "-c:a",codec,"-write_xing","0","-id3v2_version","0","-f",fmt,"-"],
                      input=pulse*16,capture_output=True,check=True).stdout
        save("mo3"+fmt,1,mo3(kind,5,data))
    # Same instrument offered as a Vorbis bank and as plain reference PCM.
    def riff(tag, body):
        return tag+pack("<I",len(body))+body+bytes(len(body)%2)
    def soundfont(wave, compressed):
        phdr = pack("<20s3HIII",b"Pulse",0,0,0,0,0,0)+pack("<20s3HIII",b"EOP",0,0,1,0,0,0)
        inst = pack("<20sH20sH",b"Pulse",0,b"EOI",1)
        shdr = pack("<20s5IBbHH",b"Pulse",0,len(wave) if compressed else 4096,64,4032,
                    44100,60,0,0,17 if compressed else 1)+bytes(46)
        pdta = b"pdta"+riff(b"phdr",phdr)+riff(b"pbag",pack("<4H",0,0,1,0))+riff(b"pmod",bytes(10))
        pdta += riff(b"pgen",pack("<4H",41,0,0,0))+riff(b"inst",inst)+riff(b"ibag",pack("<4H",0,0,2,0))
        pdta += riff(b"imod",bytes(10))+riff(b"igen",pack("<6H",54,1,53,0,0,0))+riff(b"shdr",shdr)
        info = b"INFO"+riff(b"ifil",pack("<HH",3 if compressed else 2,1))+riff(b"INAM",b"Pulse\0")
        return riff(b"RIFF",b"sfbk"+riff(b"LIST",info)+riff(b"LIST",b"sdta"+riff(b"smpl",wave))+riff(b"LIST",pdta))
    mid = b"MThd"+pack(">IHHH",6,0,1,96)
    messages = b"\0\x90\x3c\x64\x83\0\x80\x3c\0\0\xff\x2f\0"
    mid += b"MTrk"+pack(">I",len(messages))+messages
    assert data.startswith(b"OggS")
    save("sf3",2,mid,{"song.mid":b"","song.sf3":soundfont(data,True)})
    save("sf3card",2,mid,{"song.mid":b"","soundfont.sf3":soundfont(data,True)})
    decoded = sp.run(["ffmpeg","-v","error","-i","-","-f","s16le","-"],input=data,capture_output=True,check=True).stdout
    save("sf3ref",2,mid,{"song.mid":b"","song.sf2":soundfont(decoded[:8192].ljust(8192,b"\0"),False)})




# PLM places clips by row and channel. Two clips cross a 64-row boundary.
unsigned = bytes(x^128 for x in pulse)
plm = pack("<4sBB48s6B32sBBH",b"PLM\x1a",96,16,b"Pulse",4,0,64,64,125,6,bytes([8]*32),1,1,2)
clip = bytearray(pack("<IBBB25s",32+40*5,40,1,0,b"Step")+b"\0\0\xff\0\0"*40)
for i,n in enumerate(notes[:5]):
    clip[32+i*40:35+i*40] = bytes([((n-12)//12<<4)|(n%12),1,64])
pls = pack("<4sBB32s12sBBBH4sIII",b"PLS\x1a",71,16,b"Pulse",b"",255,64,0,8363,b"",0,256,256)
save("plm",1,plm+pack("<HBBHBBII",0,0,0,37,1,0,112,112+len(clip))+clip+pls+unsigned)
c67 = bytearray(1954)
c67[0]=6
c67[2:7]=b"Pulse"
c67[422:434]=pack("<III",256,0,256)
c67[1699:]=bytes([255]*255)
pattern = b"".join(bytes([0,((n-36)//12<<4)|(n%12),15,0x40,8]) for n in notes)+b"\x60"
save("c67",1,c67+bytes(512)+pack("<I",len(pattern))*128+pattern+unsigned)


# X-Tracker. Use a different generated square wave for the two-leaf
# compression tree. Its delta codes 0 / 79 / ~79 mean hold, rise and fall.
def dmf(packed):
    def block(kind, b):
        return kind+pack("<I",len(b))+b
    song = pack("<4sB8s30s20s3B",b"DDMF",8,b"XTRACKER",b"Pulse",b"Test",1,2,98)
    pattern = b"".join(bytes([0x80,7,0xf0,7,1,n-23,245]) for n in notes)
    song += block(b"SEQU",bytes(6))+block(b"PATT",pack("<HBBBH I",1,1,1,64,64,len(pattern))+pattern)
    song += block(b"SMPI",b"\1\5Pulse"+pack("<IIIHBB",256,0,256,8363,255,1+4*packed)+bytes(14))
    body = pulse
    if packed:
        stream = 384 | 0 << 9 | 79 << 18
        for i in range(256):
            if not i%16:
                stream |= (2+(i//16)%2) << (27+i*2)
        body = stream.to_bytes(68,"little")
    return song+block(b"SMPD",pack("<I",len(body))+body)+b"ENDE"
save("dmf",1,dmf(0))
save("dmfh",1,dmf(1))

# Extreme's Tracker, with raw and packed signed sample data.
def extreme(packed):
    head = b"Extreme"+pack("<BBBBHHBH",1,1,3,1,1,1,0,0)
    head += pack("<IIIBHBB",256,0,256,128,8363,127,packed)
    pat = b"".join(bytes([128,n-12,1])+bytes([255]*7) for n in notes)
    head += b"\5Pulse\5Pulse"+bytes(9)+pack("<I",len(pat))+pat
    if not packed:
        return head+pulse
    planes = bytearray(256)
    prev = 0
    for i,s in enumerate(pulse):
        v = (prev-s+128)%256-128
        prev = s
        delta = v if v>=0 else 128-v
        for k in range(8):
            if delta & (128>>k):
                planes[k*32+i//8] |= 128>>((k+i)%8)
    data = bytearray()
    for b in planes:
        data += bytes([1,0]) if b==1 else bytes([b])
    return head+pack("<IIB",256,len(data),1)+data
save("ams",1,extreme(0))
save("amsp",1,extreme(1))


# GT2 v5, one SAMP and a single 64-row PATD chunk.
def gt_chunk(tag, data):
    return tag+pack(">I",8+len(data))+data
gt = pack(">3sBI32s160sBBH24s4H",b"GT2",5,236,b"Pulse",b"",1,1,1999,b"Test",6,125,4095,0)
gt += gt_chunk(b"PATS",pack(">H",4))+gt_chunk(b"SONG",pack(">HHH",1,0,0))
rows = bytearray(64*4*5)
for i,n in enumerate(notes):
    rows[160*i:160*i+2]=bytes([n,1])
gt += gt_chunk(b"PATD",pack(">H16sHHH",0,b"Step",0,64,4)+rows)
gt += gt_chunk(b"SAMP",pack(">H28s4HIII3H",1,b"Pulse",0,2048,8,8363,256,0,256,255,0,0)+pulse)
save("gt2",1,gt+gt_chunk(b"ENDC",b""))


# J2B deflates Galaxy AM and AMFF. Also test unwrapped RIFF so mutations
# reach the inner loader without first having to pass CRC.
def galaxy(new):
    import zlib
    def chunk(tag, data):
        return tag+pack("<I",len(data))+data+bytes(new and (len(data)&1))
    header = pack("<64s4BHHB",b"Pulse",0,4,6,125,1,32767,128)+bytes([64 if new else 32]*4)
    body = (b"AM  " if new else b"AMFF")+chunk(b"INIT" if new else b"MAIN",header)+chunk(b"ORDR",b"\0\0")
    cells = bytes([63])+b"".join(bytes([64,1,n+1])+bytes(8) for n in notes)
    body += chunk(b"PATT",pack("<BI",0,len(cells))+cells)
    if new:
        inst = pack("<IBB32s286sH",322,0,0,b"Pulse",b"",1)
        sample = pack("<I32sHHHH4I",56,b"Pulse",16384,32767,136,0,256,0,256,8363)+pulse
        body += chunk(b"RIFF",b"AI  "+chunk(b"INST",inst)+chunk(b"RIFF",b"AS  "+chunk(b"SAMP",sample)))
    else:
        inst = pack("<BB28sB194s",0,0,b"Pulse",1,b"")
        sample = pack("<4sI28sBBH6I",b"SAMP",312,b"Pulse",32,64,136,256,0,256,8363,0,0)+pulse
        body += chunk(b"INST",inst+sample)
    module = chunk(b"RIFF",body)
    data = zlib.compress(module)
    save("galaxy"+str(new),1,module)
    save("j2b"+str(new),1,pack("<4s5I",b"MUSE",0xafbeadde if new else 0xbebaadde,len(data)+24,
                                zlib.crc32(data),len(data),len(module))+data)
galaxy(0)
galaxy(1)


def symmod(packed, repeats=16):
    def data(tag, b):
        return pack(">iI",-tag,len(b))+b
    def encode(b):
        return b"PACK\xff\xff"+pack(">I",len(b))+b"".join(bytes([0,len(b[i:i+240])])+b[i:i+240] for i in range(0,len(b),240))+b"\xff"
    song = b"SymM"+pack(">I8i",1,-1,4,-2,64,-5,4,-6,100)
    voice = bytearray(256)
    voice[:5] = b"Pulse"
    voice[128:135] = bytes([4,0,100,0,0,0,100])
    song += data(14,voice)
    wave = pulse * repeats
    if packed:
        song += data(17,encode(bytes((v-(wave[i-1] if i else 0))&255 for i,v in enumerate(wave))))
    else:
        song += data(11,wave)
    song += data(15,pack(">5H6x",0,1,1,0,0))
    song += data(10,pack(">4x8H12x",1,0,0,0,64,6,0,1))
    events = bytearray(b"\0\xff\0\0"*256)
    for i,n in enumerate(notes):
        events[i*128:i*128+4] = bytes([0,n-36,100,0])
    song += data(13,encode(events) if packed else events)
    return song
save("symshort",1,symmod(False,1))
save("symmod",1,symmod(False))
save("sympack",1,symmod(True))


# Two-note tables shared between the 4-channel FC/Hippel formats.
# One TFMX pattern per track step, two songs and one looping sample.
mdat = bytearray(2080)
mdat[:10] = b"TFMX-SONG "
mdat[16:24] = b"Test bar"
mdat[258:260] = mdat[322:324] = pack(">H",1)
mdat[384:388] = pack(">2H",5,4)
mdat[2048:] = (bytes([0,0])+bytes([255,0])*7)*2
mdat[1024:1028] = pack(">I",len(mdat))
mdat += b"".join(bytes([128+n,0,192,3]) for n in [24,28,31,20,26,28,17,22])+bytes([240,0,0,0])
mdat[1536:1540] = pack(">I",len(mdat))
mdat += pack(">7I",0,2<<24,3<<24|128,14<<24|48,1<<24,8<<24,7<<24)
save("mdat",1,mdat,{"song.mdat":b"","song.smpl":pulse})
save("tfx",1,pack(">4sIBBII",b"TFHD",18,2,0,len(mdat),len(pulse))+mdat+pulse)
save("tfmod",1,pack("<8sI8x",b"TFMX-MOD",20+len(mdat))+mdat+pulse)

def hippel(name):
    freq = bytes([226,0,0,225]).ljust(64,b"\xe1")
    env = bytes([1,0,0,0,0,56,225]).ljust(64,b"\xe1")
    pat = bytearray(64)
    for i,n in enumerate([24,29,21,28,26,31,23,27]):
        pat[i*8] = n
    order = bytes([0,0,0]+[1,0,0]*3)
    blank = bytes(64)
    if name.startswith("fc"):
        new = name=="fc14"
        h = 180 if new else 100
        return pack(">4s9I3H",b"FC14" if new else b"SMOD",13,h+13,128,h+141,64,h+205,64,h+269,
                    h+527 if new else 256,128,0,128).ljust(h,b"\0")+order+b"\4"+pat+blank+freq+env+pulse+bytes(2)
    coso = name=="hipc"
    head = pack(">4s8H",b"TFMX",0,0,1,3,64,0,2,1).ljust(32,b"\0")
    songs = pack(">9H",0,1,4,2,3,5,0,0,0)
    if not coso:
        return head+freq+env+pat+blank+order*4+songs+pack(">18sIHIH",b"Pulse",0,128,0,128)+pulse
    # Absolute offsets of the three pointer tables and four data areas.
    # COSO note zero sounds. Hold each note for four rows.
    blank = b"\xfd\x1f\xff".ljust(64,b"\xff")
    pat = (b"\xfe\3"+b"".join(bytes([n,0]) for n in pat[::8])).ljust(64,b"\xff")
    seq = pack(">4s7I",b"COSO",64,66,68,328,376,394,404)
    return seq+head+pack(">4H",72,136,200,264)+freq+env+pat[:62]+b"\xff\0"+blank[:62]+b"\xff\0"+order*4+songs+pack(">I3H",0,128,0,128)+pulse
for name in ("fc13","fc14","hip","hipc"):
    save(name,1,hippel(name))

ims = bytearray(1084)
ims[:5] = b"Pulse"
ims[42:50] = pack(">HBBHH",128,0,60,0,128)
ims[950] = 1
ims[1080:] = pack(">I",1852)
pat = bytearray([63,0,0]*256)
for i,n in enumerate(notes):
    pat[i*96:i*96+3] = bytes([n-36,16,0])
save("ims",1,ims+pat+pulse)
pat = bytearray(1024)
for i,period in enumerate((428,360,285,226,254,381,302,320)):
    pat[i*128:i*128+4] = pack(">HH",period,4096)
digi = bytearray(1572)
digi[:19] = b"DIGI Booster module"
digi[20:26] = b"V1.7\x17\4"
digi[176:180] = digi[424:428] = pack(">I",256)
digi[548] = 60
digi[610:615] = b"Pulse"
by_channel = b"".join(pat[j:j+4] for ch in range(4) for j in range(4*ch,1024,16))
save("digi",1,digi+by_channel+pulse)
ins = pack(">HII2BII",1,0,256,0,60,0,256)+bytes(28)+pack(">I",8363)
save("dtm",1,chunk(b"D.T.",pack(">5HI",0,0,0,6,125,8363)+b"Pulse\0")+
    chunk(b"S.Q.",pack(">HHI",1,0,0)+bytes(128))+
    chunk(b"PATT",pack(">HHI",4,1,0))+chunk(b"INST",ins)+
    chunk(b"DAPT",pack(">IHH",0xffffffff,0,64)+pat)+chunk(b"DAIT",bytes(2)+pulse))
cmf = pack("<4s8H",b"CTMF",257,48,64,60,120,40,0,0)+bytes([1])+bytes(15)+pack("<HH",1,120)
cmf += b"Steps\0\0\0"+bytes([1,1,29,2,241,242,118,118,0,0,0])+bytes(5)
cmf += b"\0\xc0\0"+b"".join(bytes([0,144,k,92,29,k,0]) for k in notes)+b"\x01\xff\x2f\0"
save("cmf",4,cmf)
# IT-compatible MPTM, without tuning and extended sequence objects.
m = bytearray(256)
m[:9] = b"IMPMPulse"
m[32:54] = pack("<8H6B",2,0,1,1,0x889,0x214,9,0,128,48,6,125,128,0)
m[64:128] = bytes([32])+bytes([255])*63
m[128:192] = bytes([64])*64
m[192:202] = pack("<BBII",0,255,256,336)
pat = b"".join(bytes([129,3,k,1])+bytes(8) for k in notes)
ins = bytearray(80)
ins[:4] = b"IMPS"
ins[17:20] = bytes([64,17,61])
ins[46:48] = bytes([1,32])
ins[48:76] = pack("<7I",256,0,256,8363,0,0,344+len(pat))
m += ins+pack("<HHI",len(pat),64,0)+pat+pulse
save("mptm",1,m+b"228"+pack("<I",len(m)))
drums = b"\0\xb0\x67\1"+b"".join(bytes([0,0x90|ch,48,110,20,48,0]) for ch in [11,12,13,14,15]*3)
save("rhythm",4,cmf[:64]+drums+b"\x01\xff\x2f\0")
