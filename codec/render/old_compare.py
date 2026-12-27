"""Independent replay of the first bar of the synthetic fixtures in old.py.
Pass a private copy of HivelyTracker Replayer_Windows (see NOTICES) as argv[1].
Pass the ayumi directory as argv[2] to check the AY and YM oscillator frequencies.
Needs numpy, cc and libopenmpt.so.0 on the PC. No music files are downloaded.
"""
from pathlib import Path
import ctypes as c
import os
import subprocess as sp
import sys
import numpy as np

base = Path(os.environ["CARGO_TARGET_DIR"])/"render"
rate = 32728
ptr = c.c_void_p
size = c.c_size_t
mpt = c.CDLL("libopenmpt.so.0")
mpt.openmpt_module_create_from_memory.argtypes = [ptr,size,ptr,ptr,ptr]
mpt.openmpt_module_create_from_memory.restype = ptr
mpt.openmpt_module_read_interleaved_stereo.argtypes = [ptr,c.c_int,size,ptr]
mpt.openmpt_module_read_interleaved_stereo.restype = size
mpt.openmpt_module_destroy.argtypes = [ptr]

def pitch(audio):
    # First sustained note. Each take starts at the same tick.
    start, count = int(rate*0.02), int(rate*0.09)
    w = audio[start:start+count]
    assert np.ptp(w) > 0
    spectrum = abs(np.fft.rfft((w-w.mean())*np.hanning(count), rate*4))
    return np.argmax(spectrum)/4

def compare(name, ref):
    raw = (base/"fixtures"/name).read_bytes()
    audio = sp.run([base/"host/test"],input=raw,capture_output=True,env=dict(os.environ, PLAY="1"),check=True).stdout
    measured = pitch(np.frombuffer(audio,"<i4")[::2].astype(float))
    original = pitch(ref(raw[20:]))
    print(name, "first pitch in Hz, Fliptune and reference", measured, original, flush=True)
    assert abs(measured-original) <= max(1,original*0.015)

def openmpt(data):
    m = mpt.openmpt_module_create_from_memory(data,len(data),None,None,None)
    if not m:
        raise ValueError("not accepted by libopenmpt")
    audio = np.zeros((rate,2),dtype="<i2")
    mpt.openmpt_module_read_interleaved_stereo(m,rate,rate,audio.ctypes.data)
    mpt.openmpt_module_destroy(m)
    return audio[:,0].astype(float)

if len(sys.argv)>1 and sys.argv[1] != "-":
    src = Path(sys.argv[1])
    so = base/"reference.so"
    sp.run(["cc","-shared","-fPIC","-fcommon","-O2","-o",so,src/"hvl_replay.c",src/"hvl_tables.c","-lm"],check=True)
    h = c.CDLL(str(so))
    h.hvl_InitReplayer()
    h.hvl_ParseTune.argtypes = [ptr,c.c_uint,c.c_uint,c.c_uint]
    h.hvl_ParseTune.restype = ptr
    h.hvl_DecodeFrame.argtypes = [ptr,ptr,ptr,c.c_int]
    h.hvl_FreeTune.argtypes = [ptr]
    def hively(data):
        song = h.hvl_ParseTune(data,len(data),rate,2)
        assert song
        audio = np.zeros((rate,2),dtype="<i2")
        for i in range(50):
            at = audio.ctypes.data + i*(rate//50)*4
            h.hvl_DecodeFrame(song,at,at+2,4)
        h.hvl_FreeTune(song)
        return audio[:,0].astype(float)
    for name in ("hvl","ahx"):
        compare(name,hively)
for name in ("ims","digi","dtm","mptm","mo3","mo3d","mo3p","plm","c67","dmf","dmfh","ams","amsp","gt2","j2b0","j2b1","symmod","sympack","symshort"):
    compare(name,openmpt)
if os.environ.get("PACKED_SAMPLES"):
    for name in ("mo3mp3","mo3ogg"):
        compare(name,openmpt)
    def synth(name):
        raw = (base/"fixtures"/name).read_bytes()
        audio = sp.run([base/"host/test"],input=raw,capture_output=True,env=dict(os.environ,PLAY="1"),check=True).stdout
        return np.frombuffer(audio,"<i4")[::2].astype(float)
    sf3 = synth("sf3")
    assert np.array_equal(sf3,synth("sf3card"))
    ref = synth("sf3ref")
    corr = np.corrcoef(sf3,ref)[0,1]
    print("SF3 and FFmpeg-decoded SF2",pitch(sf3),pitch(ref),corr)
    assert corr > .99 and abs(pitch(sf3)-44100/32) < 5
if os.environ.get("TFMX_REF"):
    h = c.CDLL(os.environ["TFMX_REF"])
    h.tfmxdec_new.restype = ptr
    h.tfmxdec_init.argtypes = [ptr,ptr,c.c_uint32,c.c_int]
    h.tfmxdec_mixer_init.argtypes = [ptr]+[c.c_int]*5
    h.tfmxdec_buffer_fill.argtypes = [ptr,ptr,c.c_uint32]
    h.tfmxdec_delete.argtypes = [ptr]
    def hippel(data):
        song = h.tfmxdec_new()
        audio = np.zeros((rate,2),dtype="<i2")
        try:
            assert h.tfmxdec_init(song,data,len(data),0)
            h.tfmxdec_mixer_init(song,rate,16,2,0,75)
            h.tfmxdec_buffer_fill(song,audio.ctypes.data,audio.nbytes)
        finally:
            h.tfmxdec_delete(song)
        return audio[:,0].astype(float)
    def whole(name):
        raw = (base/"fixtures"/name).read_bytes()
        return sp.run([base/"host/test"],input=raw,capture_output=True,env=dict(os.environ,PLAY="1"),check=True).stdout
    assert whole("tfx") == whole("mdat") == whole("tfmod")
    for name in ("fc13","fc14","hip","hipc","tfx"):
        compare(name,hippel)
if len(sys.argv)>2:
    # Replay the first tone directly on a second chip implementation.
    src = Path(sys.argv[2])
    so = base/"ayumi.so"
    program = """
#include "ayumi.h"
void render(double *out, int count, int hz, int ym) {
    struct ayumi a = {0};
    ayumi_configure(&a,ym,hz,32728);
    ayumi_set_pan(&a,0,0.5,0);
    ayumi_set_tone(&a,0,291);
    ayumi_set_mixer(&a,0,0,1,0);
    ayumi_set_volume(&a,0,13);
    for (int i=0;i<count;i++) {
        ayumi_process(&a);
        out[i]=a.left;
    }
}
"""
    sp.run(["cc","-shared","-fPIC","-O2","-o",so,"-I",src,src/"ayumi.c","-x","c","-","-lm"],
           input=program.encode(),check=True)
    y = c.CDLL(str(so))
    y.render.argtypes = [ptr,c.c_int,c.c_int,c.c_int]
    for name,hz,ym in [("ym",2000000,1),("ym3",2000000,1),("vtx",1773400,0),("psg",1773400,0),("pt3",1773400,0),("s98",2000000,0)]:
        tone = np.zeros(rate)
        y.render(tone.ctypes.data,rate,hz,ym)
        compare(name,lambda data: tone)
