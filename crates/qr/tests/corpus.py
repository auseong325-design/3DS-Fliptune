"""OpenCV creates Model 2 symbols independently. Stream the images to the checker."""
import cv2 as cv
import numpy as np
import sys, struct
cv.setNumThreads(1)
rng=np.random.default_rng(8742)
for v in range(1,41):
    for level in range(4):
        p=cv.QRCodeEncoder_Params()
        p.version=v
        p.correction_level=level
        text=f'QR{v:02}{level}'
        a=cv.QRCodeEncoder_create(p).encode(text)
        n=17+4*v
        assert a.shape==(n+4,n+4),a.shape
        def emit(label,im):
            sys.stdout.buffer.write(struct.pack('<16s5sHH',label.encode(),text.encode(),im.shape[1],im.shape[0])+im.tobytes())
        emit('symbols',a[2:-2,2:-2])
        for w,h in [(640,480),(400,240)]:
            d=h//(n+8)
            if d<1: continue
            side=d*(n+4)
            img=np.full((h,w),255,np.uint8)
            y,x=(h-side)//2,(w-side)//2
            img[y:y+side,x:x+side]=cv.resize(a,(side,side),interpolation=cv.INTER_NEAREST)
            emit('clear'+str(w),img)
            if v>12 or h!=240: continue
            emit('mirror',255-img[:,::-1])
            emit('turn',cv.warpAffine(img,cv.getRotationMatrix2D((200,120),v*49+level*13,.81),(w,h),borderValue=255))
            dst=np.float32([[x+5,y+12],[x+side-7,y+1],[x+side+6,y+side-5],[x-7,y+side-13]])
            mat=cv.getPerspectiveTransform(np.float32([[0,0],[n+4,0],[n+4,n+4],[0,n+4]]),dst)
            emit('slant',cv.warpPerspective(cv.resize(a,None,fx=8,fy=8,interpolation=cv.INTER_NEAREST),mat@np.diag([.125,.125,1]),(w,h),borderValue=255))
            emit('blur',cv.GaussianBlur(img,(7,7),1.05))
            emit('noise',(img.astype(float)+rng.normal(0,22,img.shape)).clip(0,255).astype('uint8'))
            emit('shadow',(img*(.2+.8*np.arange(w)/w)).astype('uint8'))
            emit('contrast',img//9+112)
            mask=img.copy()
            cv.circle(mask,(200+n*d//2,120+n*d//2),d*4,116,-1)
            emit('corner',mask)
            if v==3 and level==2: cv.imwrite('shots/qr/sees.png',img)
