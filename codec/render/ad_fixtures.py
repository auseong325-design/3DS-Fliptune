"""Short sequencer programs made from scratch. All use an audible two-operator patch."""
from struct import pack

def rad(two):
    song = b"RAD by REALiTY!!" + bytes([33 if two else 16,3])
    if two:
        song += b"Steps\0" + bytes([1,0,0,0,0,64]) + bytes([1,24,241,7,0,1,2,242,7,0])*2
    else:
        song += bytes([1,1,1,24,2,241,242,7,7,1,0,0])
    song += bytes([0,1,0])
    track = bytearray()
    for row,k in enumerate([0x41,0x44,0x47,0x43,0x45,0x42,0x48,0x4f]):
        track += bytes([8*row+(128 if row==7 else 0),224 if two else 128,k])
        track += bytes([1 if two else 16])
    if two:
        return song + bytes([0]) + pack("<H",len(track)) + track + bytes([255,255])
    return song + pack("<H",len(song)+64)+bytes(62)+track

def hsc():
    song = bytearray(2739)
    song[:12] = bytes([1,1,2,24,242,241,7,7,1,0,0,0])
    song[1537:1587] = bytes([255]*50)
    for i,note in enumerate([45,49,44,51,40,43,41,127]):
        at = 1587+i*18
        song[at] = note
        song[at+1] = [0,0x60,0x12,0xa3,0x22,0xb2,0xc2,1][i]
    return song

def lds():
    song = pack("<BHBB10xH",0,17045,6,16,1)
    song += bytes([1,36,242,7,0,1,61,242,7,0,1,5])+bytes(34)
    song += pack("<H",1)+bytes(3)+pack("<HB",32,0)*8+bytes(2)
    return song + pack("<17H",*[n<<8 for n in [49,0,51,0,47,0,50,0,53,0,48,0,46,0,45,252]],0x801f)

def edlib(old):
    head = bytes([1,50,2]) if old else b"JCH\x26\x02\x66"+bytes([0,4,50,2,0])+b"Steps".ljust(32,b"\0")+b"Tester".ljust(64,b"\0")
    t = len(head)+12
    song = head+pack("<6H",t,t+76,t+80,t+96,t+96,65535)
    song += pack("<H30xH30x",t+64,t+70)
    for seq in range(2):
        song += pack("<3H",1 if old else 128,seq,65534)
    song += pack("<HH",t+104,t+126)
    song += bytes([242,7,2,1,0,241,7,26,1,0,1])+bytes(13)
    for shift in (0,4):
        notes = [0x700+k+shift for k in [39,41,36,44,38,37,42,40]]
        song += pack("<11H",0xc000,*notes,0,65535)
    return song

def rix(shift):
    song = pack("<H6xH2xH2x",0x55aa,16,80)
    for level in (26,2):
        song += pack("<13H",0,1,1,15,2,1,2,7,level,0,0,0,1)
    song += bytes(12)+bytes([0,144,115,176])
    for k in [49,52,48,43,51,54,45,47]:
        song += bytes([k+shift,192,210,0,0,192,70,0])
    return song+bytes([0,128])

def make(save):
    for i in (1,2,3):
        save("xad"+str(i),4,xad(i),{"song.xad":b""})
    one,two = rix(0),rix(4)
    save("rix",4,one,{"song.rix":b""})
    save("mkf",4,pack("<IIII",16,16,16+len(one),16+len(one)+len(two))+one+two,{"song.mkf":b""})
    bank = (bytes(20)+bytes([1,2,242,7,0,1,26,241,7,0,1,0,0]))*256
    for drums in (0,1):
        song = bytes(16)+bytes([48])*16+bytes([6 if drums else 9])+bytes(10)+bytes([drums])*5+bytes(16)+bytes([58])*16
        events = []
        for j,k in enumerate([26,35,30,33,24,27,29,31]):
            events.append(((5+60*j)<<12)+64+k)
            if drums:
                events.append(((15+60*j)<<12)+256*(11+j%5)+64+k)
            events.append(((55+60*j)<<12)+k)
        song += pack("<H",len(events))+b"".join(pack("<I",e) for e in events)
        save("ksm2" if drums else "ksm",4,song,{"song.ksm":b"","insts.dat":bank})
    jam = pack("<6sfH8H2H",b"MKJamz",1.0,1,1,2,242,7,1,26,241,7,16,1)
    jam += pack("<32H",253,16,254,4,68,17,69,66,70,18,71,15,251,*([0]*19))
    save("mkj",4,jam,{"song.mkj":b""})
    save("d00",4,edlib(False),{"song.d00":b""})
    save("d001",4,edlib(True),{"song.d00":b""})
    for drums in (False,True):
        song,bank = composer(drums)
        save("rol2" if drums else "rol",4,song,{"song.rol":b"","standard.bnk":bank})
    for name in ["amd","amd2","mad","dfm","a2m","a2m8","a2m1","a2m5"]:
        save(name,4,admod(name),{"song."+name.rstrip("1258"):b""})
    for name, data in [("rad",rad(False)),("rad2",rad(True)),("hsc",hsc()),("lds",lds())]:
        save(name,4,data,{"song."+name.rstrip("2"):b""})

def admod(name):
    patch = bytes([1,1,26,2,241,242,7,7,0,0,1])
    notes = [46,50,43,47,45,49,41,48]
    if name.startswith("amd"):
        song = b"Steps".ljust(48,b"\0")+(bytes(23)+bytes([1,26,241,7,0,1,2,242,7,0,1]))*26
        song += bytes([1,0])+bytes(128)+b"MaDoKaN96"
        events = [bytes([0,16,((k-1)//12)*2+((k-1)%12+1)*16]) for k in notes]
        if name=="amd":
            return song+b"\x10"+b"".join(e+bytes(24) for e in events)+bytes(56*27)
        return song+b"\x11"+pack("<11H",0,*([1]*8),2,0)+b"".join(events)+bytes([184,1,0,192])
    if name=="mad":
        song = b"MAD+" + (bytes(8)+bytes([1,1,2,26,242,241,7,7,0,0,0,0]))*9
        song += bytes([0,1,1,16])
        return song+b"".join(bytes([k])+bytes(8) for k in (notes+[255]+[0]*23))+b"\1"
    if name=="dfm":
        song = b"DFM\x1a\1\0\5Steps".ljust(39,b"\0")+bytes([5])+bytes(384)+patch*32
        song += bytes([0])+bytes([128])*127+bytes([1,0])
        for row in range(64):
            if row%4==0 and row<32:
                k = notes[row//4]-1
                song += bytes([128+16*(k//12)+k%12+1,32])
            else:
                song += bytes([15 if row==32 else 0])
            song += bytes(8)
        return song
    new = name in ("a2m5","a2m8")
    header = b"\5Steps".ljust(8336,b"\0")+(patch+bytes(2))*250
    header += bytes([0])+bytes([128])*127+bytes([50,3])+bytes(int(new))
    pat = bytearray(64*4*(18 if new else 9))
    for i,k in enumerate(notes+[255]):
        off = 28*i*(1 if new else 9)
        pat[off:off+4] = bytes([k,1,1 if i==1 else 0,2 if i==1 else 0])
    version = 8 if new else 4
    if name in ("a2m1","a2m5"):
        version -= 3
        header,pat = sixpack(header),sixpack(pat)
    return b"_A2module_"+bytes(4)+pack("<BBHH",version,1,len(header),len(pat))+bytes(14 if new else 6)+header+pat

def sixpack(data):
    """Literal-only SixPack encoder for reproducible A2M tests."""
    leaf = 257+6*253
    parent = [i//2 for i in range(leaf*2)]
    children = [[i*2,i*2+1] for i in range(leaf)]
    weights = [1]*(leaf*2)
    bits = []
    def update(node):
        while node!=1:
            node = parent[node]
            left,right = children[node]
            weights[node] = weights[left]+weights[right]
        if weights[1]==2000:
            for i in range(1,len(weights)):
                weights[i] //= 2
    for v in [*data,256]:
        node = leaf+v
        path = []
        while node!=1:
            path.append(children[parent[node]][1]==node)
            node = parent[node]
        bits.extend(reversed(path))
        a = leaf+v
        weights[a] += 1
        if parent[a]==1:
            continue
        update(a)
        while parent[a]!=1:
            p = parent[a]
            g = parent[p]
            idx = int(children[g][0]==p)
            b = children[g][idx]
            if weights[a]>weights[b]:
                children[g][idx] = a
                children[p][children[p].index(a)] = b
                parent[b],parent[a] = p,g
                update(b)
                a = b
            a = parent[a]
    bits.extend([0]*(-len(bits)%16))
    return b"".join(pack("<H",sum(b<<(15-j) for j,b in enumerate(bits[i:i+16]))) for i in range(0,len(bits),16))

def composer(drums):
    header = pack("<HH40sHHHHBB",0,4,b"Steps",12,4,0,0,0,not drums)
    song = header.ljust(197,b"\0")+pack("<fHHf",100.,1,30,1.25)
    for i in range(11 if drums else 9):
        song += bytes(15)
        if i not in (0,8 if drums else 1):
            song += bytes(2+3*17)
            continue
        song += pack("<H",60)
        for k in [51,56,50,58,55,53,0,52,59,48]:
            song += pack("<HH",k+i,6)
        song += bytes(15)+pack("<HH9s3x",1,0,b"LIGHT")
        song += bytes(15)+pack("<HHf",1,12,0.75)
        song += bytes(15)+pack("<HHf",1,18,1.5)
    bank = pack("<BB6sHHII8xHB9s",1,0,b"ADLIB-",1,1,28,40,0,1,b"LIGHT")
    bank += bytes(2)
    for vol in [26,2]:
        bank += bytes([0,1,1,15,2,1,2,7,vol,0,0,0,1])
    return song,bank+bytes(2)

def xad(kind):
    header = pack("<4s36s36sHBB",b"XAD!",b"Steps",b"Test",kind,2,0)
    patch = bytes([1,1,26,2,241,242,7,7,0,0,1])
    notes = [27,33,31,29,26,35,25,32]
    if kind==1:
        rows = b"".join(bytes([k])+bytes(11) for k in notes+[64])
        return header+bytes(5)+bytes([12])+(patch[:8]+bytes([0,0,1]))*9+rows
    if kind==2:
        seq = bytes([136,0x30,0x33,0x34,0x31,0x39,0x32,0x36,0x35,0])
        return header+pack("<HH",4,20)+pack("<H",52)*8+pack("<HH",63,63)*8+patch+seq
    data = bytearray(2739)
    data[:12] = bytes([1,1,2,26,242,241,7,7,1,0,0,0])
    data[1537:1587] = bytes([255])*50
    for i,k in enumerate(notes+[127]):
        data[1587+36*i] = k
        data[1588+36*i] = [0,0x11,0x22,0xa3,0xb2,0xc2,0xf2,0,1][i]
    return header+data
