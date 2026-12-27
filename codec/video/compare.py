"""Compare every output plane, in display order."""
import math
import subprocess as sp
import sys
import numpy as np

# Pictures of cameras have all levels; asked for the others, FFmpeg would convert them.
kind = sp.check_output(["ffprobe","-v","error","-select_streams","v","-show_entries","stream=pix_fmt","-of","csv=p=0",sys.argv[1]])
ref = sp.check_output(["ffmpeg","-v","error","-threads","1","-i",sys.argv[1],"-map","0:v","-vsync","0",
                       "-pix_fmt","yuvj420p" if b"yuvj" in kind else "yuv420p","-f","rawvideo","-"])
got = open("compare.yuv","rb").read()
assert len(got)==len(ref)>0,(len(got),len(ref))
if ref==got:
    print("exact")
else:
    diff=np.frombuffer(got,np.uint8).astype(np.float32)-np.frombuffer(ref,np.uint8)
    db=10*math.log10(255**2/np.mean(diff*diff))
    print(f"{db:.2f} dB")
    assert db>(45 if b"420" in kind else 30) # only half the colour of a camera is shown
