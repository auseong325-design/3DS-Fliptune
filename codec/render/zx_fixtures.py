"""Synthetic interrupt-driven patterns for the Spectrum readers."""
from struct import pack

def fixture(kind):
    data = bytearray(224)
    def word(at, val):
        data[at:at+2] = pack("<H",val)
    def add(slot, values):
        word(slot,len(data))
        data.extend(values)
    def lanes(table, start, notes, rest, end, skip):
        add(table, start+notes+[end])
        add(table+2, [skip,rest,end])
        add(table+4, [skip,rest,end])
    data[0] = 5
    if kind in ("pt1","pt2"):
        one = kind == "pt1"
        pos = 99 if one else 131
        data[1] = 1
        word(pos-32,150)
        data[pos-30:pos-26] = b"Test"
        data[pos+1] = 255
        add(5,[2,0,14,160,0,12,2,3] if one else [2,0,1,224,0,20,192,2])
        add(pos-64,[0,1] if one else [2,0,0,1])
        if one:
            lanes(150,[97,112,172,177],[41,44,0x8b,22,0,46,129,40,144,128,33,35],128,255,184)
        else:
            lanes(150,[225,96,30,32],[169,14,2,172,13,4,0,0,174,0x7b,20,0,168,112,224,161,163],224,0,39)
    elif kind == "stc":
        word(1,126)
        word(3,129)
        word(5,162)
        data[7:11] = b"Test"
        data[27] = 1
        data[28:124] = bytes([14,160,0,12,2,3]*16)
        data[124:129] = bytes([2,4,0,1,1])
        data[131] = 2
        data[162] = 1
        lanes(163,[97,112,161],[41,44,139,22,46,130,40,129,128,33,35],128,255,168)
    elif kind == "stp":
        for i,x in enumerate([10,14,20,52]):
            word(1+2*i,x)
        data[10:14] = bytes([1,0,0,1])
        add(20,[0,2,0,1])
        add(52,[0,2,142,1,0,0,12,6,1,0])
        lanes(14,[97,112,128,242],[42,45,203,12,47,112,240,2,41,224,208,34,36],208,0,135)
    elif kind in ("asc","as0"):
        at = 1 if kind=="as0" else 2
        word(at,at+8)
        word(at+2,48)
        word(at+4,120)
        data[at+6] = 1
        word(48,64)
        word(120,64)
        data[112:118] = bytes([128,1,232,64,255,210])
        data[184:188] = bytes([128,1,64,255])
        for i,track in enumerate([[160,192,239,96,42,43,245,1,46,240,4,44,248,224,45,35,239,41,95,37,255],
                                  [103,95,255],[103,95,255]]):
            word(at+8+2*i,len(data)-at-8)
            data.extend(track)
    elif kind == "psc":
        word(71,172)
        data[73] = 5
        word(74,140)
        word(76,124)
        word(140,72)
        data[200:212] = bytes([0,0,0,15,104,0,1,0,1,12,168,0])
        data[212:216] = bytes([96,1,160,255])
        data[173] = 8
        data[181] = 255
        word(182,172)
        add(174,[128,160,102,42,192,107,2,43,192,46,192,109,1,44,192,87,45,192,102,41,192,124,192,37,192])
        add(176,[122,10,44,0,199])
        add(178,[199])
    elif kind=="sqt":
        for i,v in enumerate([220,10,14,18,24,24,40,0,140,0,176,194]):
            word(2*i,v)
        data[24:32] = bytes([2,0,2,0,129,0,5,0])
        data[40:138] = bytes([0,32]+[14,64,0,12,112,2]*16)
        data[140:174] = bytes([0,32]+[1,0]*16)
        data[176:190] = bytes([8,42,194,16,130,97,1,46,130,103,1,111,193,162])
        data[194:197] = bytes([8,111,166])
    elif kind=="gtr":
        data = bytearray(1500)
        data[:5] = bytes([5,71,84,82,17])
        data[293] = 1
        add(39,[0,8,14,64,0,0,12,64,2,0])
        add(69,[0,2,0,1])
        lanes(101,[96,112,224+15],[41,44,46,40,208,43,33,35],224,255,135)
        for start,end in [(39,69),(69,101),(101,293)]:
            for at in range(start+2,end,2):
                if data[at:at+2]==bytes(2):
                    data[at:at+2] = data[start:start+2]
    elif kind=="ftc":
        data[:8] = b"Module: "
        data[50] = 59
        data[67:70] = b"08\x05"
        word(75,216)
        data[214] = 255
        word(222,65535)
        add(216,[0,204,47,137,140,142,136,64,48,129,131,255])
        add(218,[71,255])
        add(220,[71,255])
        add(82,[1,0,1,64,0,0,14,0,64,2,0,12,0])
        add(146,[1,0,1,0,0,0,1])
        for start,end in [(82,146),(146,212),(216,222)]:
            for at in range(start,end,2):
                src = at if start==216 else start
                word(at,(int.from_bytes(data[src:src+2],"little")&4095)+0x7000)
    else:
        raise ValueError(kind)
    return data
