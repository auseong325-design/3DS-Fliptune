"""Stream QEMU TCG block logs; subtract startup by running two packet counts."""
from collections import Counter
from pathlib import Path
import struct
import subprocess as sp
import sys
from verify import QEMU, ROOT

def count(exe,packet,n):
    packet=packet[:16]+struct.pack("<II",n,0)+packet[24:]
    with sp.Popen(QEMU+["-d","in_asm,exec,nochain",exe],stdin=sp.PIPE,
                  stderr=sp.PIPE,stdout=sp.DEVNULL) as proc:
        # Do not block on the input pipe while QEMU is writing its log.
        proc.stdin.write(packet[:4096])
        proc.stdin.close()
        blocks={}
        stats=Counter()
        length=0
        for line in proc.stderr:
            if line.startswith(b"IN:"):
                name=line[3:].strip().decode() or "?"
                length=0
            elif line.startswith(b"OBJD-T:"):
                length+=len(line.split()[1])//8
            elif line.startswith(b"Trace "):
                key=line.split()[2]
                if length:
                    blocks[key]=(name,length)
                    length=0
                func,size=blocks[key]
                stats[func]+=size
        assert proc.wait()==0
        return stats

if __name__=="__main__":
    for mode in sys.argv[1:] or ["arm"]:
        for file in ["he.m4a","cbr128.mp3"]:
            p=(ROOT/(file+".fpk")).read_bytes()
            c=count(ROOT/mode/"test",p,8)
            c.subtract(count(ROOT/mode/"test",p,2))
            print(mode,file,sum(c.values()),"instructions / 6 packets")
            for name,n in c.most_common(20):
                print(name,n)
