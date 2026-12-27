"""Compare ordered writes including duplicates against a private AdPlug 2.4 install.
Extract libadplug-dev, libbinio-dev and libbinio1v5 into $CARGO_TARGET_DIR/ad.
Run old.py first. Use --write-pitch to recreate rol_pitch.h from the reference alone.
"""
from pathlib import Path
from struct import pack, unpack_from
import os
import subprocess as sp
import sys

root = Path(os.environ["CARGO_TARGET_DIR"])
ad = root/"ad"
lib = ad/"usr/lib/x86_64-linux-gnu"
host = r"""
#include <stdio.h>
#include <stdlib.h>
#include "vgm/opl.c"
#include "vgm/log.c"
#include "vgm/xad.c"
#include "vgm/rol.c"
void format_tag(track_info_t *i,const char *key,int enc,const void *s,uint32_t n){}
int main(int argc, char **argv) {
    uint8_t buf[150000];
    size_t n = fread(buf,1,sizeof(buf),stdin);
    log_t l = {0};
    if (!reserve(&l,256)) return 1;
    memset(l.data,0,256);
    l.used = 256;
    if (!strcmp(argv[1],"rix") || !strcmp(argv[1],"mkf")) {
        if (!rix(&l,NULL,buf,n,argc>3 ? 2 : 1)) return 6;
    } else if (!strncmp(argv[1],"ksm",3)) {
        uint8_t bank[8448];
        FILE *f = fopen(argv[2],"rb");
        if (!f || !ken(&l,buf,n,bank,fread(bank,1,sizeof(bank),f))) return 5;
        fclose(f);
    } else if (!strncmp(argv[1],"d00",3)) {
        if (!d00(&l,NULL,buf,n,argc>3 ? 2 : 1)) return 4;
    } else if (!strncmp(argv[1],"rol",3)) {
        uint8_t bank[1024];
        FILE *f = fopen(argv[2],"rb");
        if (!f || !visual(&l,buf,n,bank,fread(bank,1,sizeof(bank),f))) return 3;
        fclose(f);
    } else if (!(strncmp(argv[1],"xad",3)==0 ? xad : strcmp(argv[1],"mkj")==0 ? mkj : strcmp(argv[1],"hsc")==0 ? hsc : strcmp(argv[1],"imf")==0 ? imf :
          strcmp(argv[1],"wlf")==0 ? wlf : strcmp(argv[1],"lds")==0 ? lds : strncmp(argv[1],"rad",3)==0 ? rad : admod)(&l,NULL,buf,n)) return 2;
    unsigned tick = 0;
    for (unsigned j=256;j<l.used;j+=3) {
        uint8_t *p = l.data+j;
        if (*p==97) tick+=le16(p+1);
        else printf("%u %d %d\n",tick,p[1]+256*(*p==95),p[2]);
    }
    free(l.data);
}
"""
ref = r"""
#include <cstdio>
#include <adplug/adplug.h>
struct Capture: public Copl {
    double tick = 0;
    void init() override {}
    void write(int reg,int val) override {
        printf("%u %d %d\n",unsigned(tick+0.01),reg+256*getchip(),val&255);
    }
};
int main(int argc,char **argv) {
    Capture opl;
    CPlayer *p = CAdPlug::factory(argv[1],&opl);
    if (!p) return 1;
    if (argc>2) {
        if (p->getsubsongs()!=2) return 3;
        p->rewind(1);
    }
    fprintf(stderr,"%s\n",p->gettype().c_str());
    for (int i=0;i<100000 && p->update();i++) opl.tick+=44100./p->getrefresh();
    delete p;
}
"""
flags = ["-Icodec/render","-O2","-ffunction-sections","-Wl,--gc-sections"]
generate = sys.argv[1:] == ["--write-pitch"]
if not generate:
    sp.run(["cc",*flags,"-xc","-","-c","-o",ad/"host.o"],input=host.encode(),check=True)
    sp.run(["c++",*flags,ad/"host.o","codec/render/vgm/rad.cpp","codec/render/vgm/lds.cpp","codec/render/vgm/admod.cpp","codec/render/vgm/d00.cpp","codec/render/vgm/rix.cpp","-o",ad/"host"],check=True)
sp.run(["c++",f"-I{ad}/usr/include",f"-I{ad}/usr/include/libbinio","-xc++","-","-xnone",
        lib/"libadplug.a",f"-L{lib}",f"-Wl,-rpath,{lib}","-lbinio","-o",ad/"ref"],input=ref.encode(),check=True)


def measure_pitch():
    """Read all twelve F-numbers at each of 25 bend steps from the OPL port."""
    from ad_fixtures import composer
    _, bank = composer(False)
    (ad / "standard.bnk").write_bytes(bank)
    song = ad / "measure.rol"
    rows = []
    for step in range(25):
        # Give pitch its own tick before the twelve key-ons.
        bend = 1.0 if not step else 1.0 + (step + 0.5) / 25
        data = pack("<HH40sHHHHBB", 0, 4, b"Pitch", 12, 4, 0, 0, 0, 1).ljust(197, b"\0")
        data += pack("<fH", 100., 0) + bytes(15) + pack("<H", 26)
        data += pack("<HH", 48, 2)
        data += b"".join(pack("<HH", 48 + i, 2) for i in range(12))
        data += bytes(15) + pack("<HH9s3x", 1, 0, b"LIGHT")
        data += bytes(17 + 15) + pack("<HHf", 1, 1, bend) + bytes(8 * 68)
        song.write_bytes(data)
        def numbers(cmd):
            low, out = None, []
            for line in sp.check_output(cmd, input=data, stderr=sp.DEVNULL, timeout=10).splitlines():
                _, reg, value = map(int, line.split())
                if reg == 0xa0:
                    low = value
                if reg == 0xb0 and low is not None and value & 32:
                    out.append(low + ((value & 3) << 8))
                    low = None
            assert len(out) == 14, (step, out)
            return out[2:]
        measured = numbers([ad / "ref", song])
        if not generate:
            assert measured == numbers([ad / "host", "rol", ad / "standard.bnk"]), step
        rows.append(measured)
    return rows


if generate:
    rows = measure_pitch()
    header = """// SPDX-License-Identifier: LGPL-2.1-or-later
// Measured from AdPlug 2.4 OPL writes by ad_compare.py --write-pitch, 2026-12-27.
// Copyright (C) 1999 - 2006 Simon Peter et al. See rol.c for credits and terms.
static const uint16_t tuning[25][12] = {
"""
    for row in rows:
        header += "    {" + ", ".join(map(str, row)) + "},\n"
    Path(__file__).with_name("vgm").joinpath("rol_pitch.h").write_text(
        header + "};\n", encoding="utf-8", newline="\n")
    sys.exit(0)
if "rol" in sys.argv[1:] or not sys.argv[1:]:
    measure_pitch()
    print("ROL: 300 pitch settings agree")

for name in sys.argv[1:] or ["rad","rad2","hsc","imf","wlf","lds","amd","amd2","mad","dfm","a2m","a2m8","a2m1","a2m5","rol","rol2","d00","d001","mkj","ksm","ksm2","rix","mkf","xad1","xad2","xad3"]:
    fixture = (root/"render/fixtures"/name).read_bytes()
    data = fixture[20:20+unpack_from("<I",fixture,4)[0]]
    song = ad/("song."+name.rstrip("12358"))
    song.write_bytes(data)
    side = ad/("insts.dat" if name.startswith("ksm") else "standard.bnk")
    if name.startswith(("rol","ksm")):
        side.write_bytes(fixture[20+len(data)+72:])
    ours = sp.check_output([ad/"host",name,side],input=data).splitlines()
    theirs = sp.check_output([ad/"ref",song],timeout=10).splitlines()
    if name=="mkf":
        other_song = ad/"second.rix"
        other_song.write_bytes(data[unpack_from("<I",data,8)[0]:])
        second = sp.check_output([ad/"host",name,"-","2"],input=data).splitlines()
        assert second==sp.check_output([ad/"ref",other_song],timeout=10).splitlines() and ours!=second
    if name.startswith("d00"):
        second = sp.check_output([ad/"host",name,"-","2"],input=data).splitlines()
        other = sp.check_output([ad/"ref",song,"2"],timeout=10).splitlines()
        assert other[1:]==second and ours!=second
    if name=="rad":  # AdPlug 2.4 resets the unused second bank on OPL2.
        theirs = [row for row in theirs if int(row.split()[1])<256]
    if name=="hsc":  # The end marker in AdPlug also plays row zero again.
        assert [x.split()[1:] for x in theirs[-3:]] == [x.split()[1:] for x in ours[111:114]]
        theirs = theirs[:-3]
    if name=="xad2":  # At loop detection, PSI has issued the next row already.
        assert [x.split()[1:] for x in theirs[-32:]] == [x.split()[1:] for x in ours[107:139]]
        theirs = theirs[:-32]
    print(name,len(ours),len(theirs),flush=True)
    if ours!=theirs:
        for i,(a,b) in enumerate(zip(ours,theirs)):
            if a!=b:
                print(i,ours[i:i+5],theirs[i:i+5],flush=True)
                break
        raise AssertionError(name)
