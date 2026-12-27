"""Contact sheet of emulator pictures: sheet.py out.png in1.png in2.png ..."""
import sys
from PIL import Image, ImageDraw
W=[Image.open(p).convert('RGB').crop((448,64,848,544)) for p in sys.argv[2:]]; n=min(5,len(W)); r=(len(W)+n-1)//n; s=Image.new('RGB',(n*404,r*496),(40,40,40)); d=ImageDraw.Draw(s)
for i,(im,p) in enumerate(zip(W,sys.argv[2:])): s.paste(im,(i%n*404,i//n*496+14)); d.text((i%n*404+4,i//n*496+1),p.replace('\\','/').split('/')[-1],fill='white')
s.save(sys.argv[1])
