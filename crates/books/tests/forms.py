# SPDX-License-Identifier: MIT
"""Regenerate nested and inline PDF fixtures with qpdf, Cairo and Poppler.
Run python3 crates/books/tests/forms.py, then the scan example on shots/forms/*.pdf,
then run this file with --check. Requires the same PC packages as scans.py.
"""
import base64
from pathlib import Path
import subprocess as sp
import sys
import zlib

from PIL import Image, ImageDraw
import numpy as np

from scans import encode, fax, image, segment, stream

ROOT = Path("shots/forms")
ROOT.mkdir(parents=True, exist_ok=True)
W, H = 96, 128
art = Image.new("L", (W,H), 255)
draw = ImageDraw.Draw(art)
for y in range(8, H-8, 24):
    for i in range(5):
        draw.line((4,y+i*3,91,y+i*3), fill=0)
    for x in range(12,91,16):
        draw.ellipse((x-2,y+2,x+2,y+6), fill=0)
        draw.line((x+2,y+4,x+2,y-3), fill=0)
raw = art.tobytes()
grey = "/ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode"
paint = f"{W} 0 0 {H} 0 0 cm ".encode()
bounds = f"/BBox [0 0 {W} {H}]"
form = "/Type /XObject /Subtype /Form "


def save(name, content, extra=(), resources=""):
    # Stream 5 is also the mutation target. For forms put the nested body there.
    items = [b"<< /Type /Catalog /Pages 2 0 R >>",
             b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
             f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << {resources} >> /Contents 4 0 R >>".encode()]
    if extra:
        items.extend([stream("", content), *extra])
    else:
        items.extend([stream("", b"q Q"), stream("", content)])
        items[2] = items[2].replace(b"/Contents 4", b"/Contents 5")
    data = bytearray(b"%PDF-1.7\n%\xf0\xf0\xf0\xf0\n")
    offsets = []
    for i, obj in enumerate(items,1):
        offsets.append(len(data))
        data.extend(f"{i} 0 obj\n".encode()+obj+b"\nendobj\n")
    start = len(data)
    data.extend(f"xref\n0 {len(items)+1}\n0000000000 65535 f \n".encode())
    for p in offsets:
        data.extend(f"{p:010} 00000 n \n".encode())
    data.extend(f"trailer\n<< /Root 1 0 R /Size {len(items)+1} >>\nstartxref\n{start}\n%%EOF\n".encode())
    (ROOT/(name+".pdf")).write_bytes(data)


def inline(payload, params=b"", h=H, channels=b"/G"):
    return (f"BI /W {W} /H {h} /CS ".encode()+channels+b" /BPC 8 "+params+
            b" ID\n"+payload+b"\nEI\n")


def generate():
    img = image(W,H,grey,zlib.compress(raw))
    save("original", paint+b"/Photo Do", [img], "/XObject << /Photo 5 0 R >>")
    save("blank", b"q Q")
    save("nested", b"q /Wrap Do Q", [
        stream(form+bounds+" /Resources << /XObject << /Inset 6 0 R >> >>", b"q 1 0 0 1 -4 0 cm /Inset Do Q"),
        stream(form+bounds+" /Matrix [1 0 0 1 4 0] /Resources << /XObject << /Third 7 0 R >> >>", b"/Third Do"),
        stream(form+bounds+" /Resources << /XObject << /Photo 8 0 R >> >>", paint+b"/Photo Do"),
        img], "/XObject << /Wrap 5 0 R >>")
    save("inherit", b"/Wrap Do", [stream(form+bounds,paint+b"/Photo Do"),img],
         "/XObject << /Wrap 5 0 R /Photo 6 0 R >>")
    save("clip", b"/Wrap Do", [stream(form+"/BBox [8 0 88 128] /Resources << /XObject << /X 6 0 R >> >>",paint+b"/X Do"),img],
         "/XObject << /Wrap 5 0 R >>")
    save("embedded", b"/Wrap Do", [stream(form+bounds,paint+inline(raw))],"/XObject << /Wrap 5 0 R >>")
    noisy = b" EI BT (wrong) Tj ET EI "+raw[24:]
    assert len(noisy) == len(raw)
    save("raw",paint+inline(noisy))
    save("stored",paint+inline(zlib.compress(noisy,0),b"/F /Fl"))
    save("zlib",paint+inline(zlib.compress(raw),b"/F /Fl"))
    # A clear every 128 literals keeps every LZW code exactly nine bits.
    codes = [k for i in range(0, len(raw), 128) for k in (256, *raw[i:i+128])] + [257]
    bits = "".join(f"{code:09b}" for code in codes)
    bits += "0" * (-len(bits) % 8)
    packed = int(bits, 2).to_bytes(len(bits)//8, "big")
    save("lzw", paint+inline(packed, b"/F /LZW"))
    save("chain",paint+inline(base64.a85encode(zlib.compress(raw))+b"~>", b"/F [/A85 /Fl]"))
    save("hex",paint+inline(raw.hex().encode()+b">", b"/F /AHx"))
    save("png",paint+inline(zlib.compress(b"".join(b"\0"+raw[p:p+W] for p in range(0,len(raw),W))),
                              b"/F /Fl /DP << /Predictor 15 /Columns 96 >>"))
    save("strips",b"".join(f"q {W} 0 0 16 0 {H-y-16} cm ".encode()+
                           inline(zlib.compress(raw[y*W:(y+16)*W]), b"/F/Fl",16)+b"Q\n"
                           for y in range(0,H,16)))
    jpg=encode(art,"JPEG", quality=97)
    comment=b"\xff\xfe\0\x08 EI \xff\xd9"
    save("dct",paint+inline(jpg[:2]+comment+jpg[2:],b"/F/DCT"))
    save("jpx",paint+inline(encode(art.convert("RGB"),"JPEG2000"),b"/F /JPXDecode",channels=b"/RGB"))
    mono=art.convert("1")
    mono.save(ROOT/"art.png")
    jb=sp.check_output(["jbig2","-p","-d",ROOT/"art.png"]) + segment(2,51,b"")
    for key, filt, data in [("jbig2",b"/JBIG2Decode",jb),
                            ("fax",b"/CCF /DP << /K -1 /Columns 96 /BlackIs1 true >>",fax(mono))]:
        save(key,paint+inline(data,b"/F "+filt).replace(b"/BPC 8", b"/BPC 1",1))
    save("ocr",paint+inline(raw)+b"BT /F1 12 Tf 3 Tr (hidden) Tj ET",
         resources="/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>")
    sp.run(["qpdf", ROOT/"nested.pdf", "--object-streams=generate", ROOT/"packed.pdf"],check=True)
    sp.run(["qpdf", ROOT/"blank.pdf", "--overlay", ROOT/"original.pdf", "--", ROOT/"overlay.pdf"],check=True)
    sp.run(["pdftocairo","-pdf",ROOT/"original.pdf",ROOT/"cairo.pdf"],check=True)
    for path in ROOT.glob("*.pdf"):
        if path.stem!="blank":
            sp.run(["pdftocairo","-png","-r","72","-singlefile",path,path.with_suffix("")],check=True)



def check():
    for path in sorted(ROOT.glob("*.pdf")):
        if path.stem == "blank":
            continue
        ref = np.array(Image.open(path.with_suffix(".png")))
        actual = np.fromfile(path.with_suffix(".rgb"),dtype="uint8").reshape(ref.shape)
        delta = np.abs(actual.astype(int)-ref)
        print(path.stem, np.any(delta!=0,axis=2).sum(), "pixels changed, max", delta.max())
        assert delta.max() <= (1 if path.stem=="dct" else 0), path.stem


if __name__ == "__main__":
    if "--check" in sys.argv:
        check()
    else:
        generate()
