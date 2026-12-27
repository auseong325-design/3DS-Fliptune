# SPDX-License-Identifier: MIT
from paint import Art, screw, ground, key, lens, strip, white, ink
from signs import Big, starter, star, tint
from parts import spot
import numpy as np


def draw(g):
    for name in ('G_PLAY','G_LIST','G_KEYS'):
        g.sprite(name,ground(name=='G_PLAY',name=='G_KEYS'),fmt='etc1')
    for name in ('KEY','KEY_DOWN','PLATE','DARK','SLOT','LATCH'):
        g.nine(name,key(name),(9,9,10,11),fmt='rgba8')
    for name in ('MEMORY','PICK','FLOAT','CORK'):
        g.nine(name,strip(name in ('PICK','CORK'),name in ('FLOAT','CORK')),(8,8,12,8),fmt='rgba8')
    for name,w,h in [('BIG',99,99),('SIDE',80,63),('ROUND',30,30)]:
        for down in (False,True):
            g.sprite(name+('_DOWN' if down else ''),lens(w,h,down,name!='SIDE'),fmt='rgba8')
    for name,w,h in [('KNOB',11,16),('FADER',21,13)]:
        a=Art(w,h)
        a.box(0,0,w,h,'6f4619',3)
        a.box(.9,.8,w-1.9,h-2,['fffec4','ffdc28','ff9f14','ffe550'],2.5)
        if name=='FADER':
            a.box(2,6,17,1,'963919')
        else:
            a.box(5,3,1,10,'9f3b12')
        g.sprite(name,a.done(),fmt='rgba8')
        if name=='FADER':
            a.box(0,0,w,h,'476c76',3)
            a.box(1,1,w-2,h-2,['fff9dc','f5d58a','f3edce'],2)
            a.box(2,6,17,1,'866547')
            g.sprite('IDLE',a.done(),fmt='rgba8')
    for name in ('TAB','TAB_ON','TAB_DOWN'):
        a=Art(64,28,'074960')
        a.box(.5,1,63,28,'052f48',4)
        active=name=='TAB_ON'
        a.box(1.5,2 if active else 4,61,26 if active else 22,
              ['ffffeb','ffdd55','ffac17','ffde5b'] if active else
              ['53bdc1','92f9e9'] if name=='TAB_DOWN' else
              ['e9fff9','baffec','6ae4d7','94f5e9'],3)
        a.box(5,3 if active else 5,54,.6,white)
        g.sprite(name,a.done(),fmt='rgba8')
    signs=starter()
    next_key=Big(34,24).box(28,4,31,20).poly([(3,4),(14.5,12),(3,20)]).poly([(15,4),(26.5,12),(15,20)]).done()
    signs.update(S_PLAY=Big(32,36).poly([(5,2),(29,18),(5,34)]).done(),
                 S_PAUSE=Big(32,36).box(5,4,13,32).box(19,4,27,32).done(),
                 S_NEXT=next_key,S_PREV=next_key[:,::-1],
                 PLAYS=Big(11,12).poly([(1,1),(10,6),(1,11)]).done(),
                 STAR=star(8,4.3,18),STAR_ROW=star(5,2.8,11),
                 STAR_OFF=np.clip(star(8,4.3,18)-star(5.5,2.8,18),0,1),
                 DOT=Big(10,12).oval(0,7,6,12).box(4.5,1.5,6,10).poly([(5,0),(10,2),(10,5),(5,3)]).done())
    a=Art(56,36)
    a.box(0,0,56,36,'074755',5)
    a.box(1,1,54,34,['fff3aa','ff9f0a','de550d'],4)
    a.box(3,3,50,30,'097782',3)
    a.box(4,4,48,28,['a7e6dc','f6ffed','e7fff8','b6f4e2'],2)
    for x in [3,53]:
        for y in [3,33]:
            screw(a,x,y,1.45)
    g.nine('BOARD',a.done(),(7,7,7,7),fmt='rgba8')
    for name,mask in signs.items():
        g.sprite(name,mask,fmt='a4')
    a=Art(16,16)
    a.oval(8,8,6.6,6.6,'0b6a83')
    a.oval(8,7.5,5.6,5.6,'fffdef')
    a.box(2.5,6,11,4,'ff6817',1)
    a.oval(6,4.5,1.5,1,white)
    g.sprite('BUOY',a.done(),fmt='rgba8')
    a=Art(17,17)
    a.line(ink,1.4,3,1,3,16)
    a.poly('dd4109',4,1,16,5,4,10)
    g.sprite('FLAG',a.done(),fmt='rgba8')
    g.sprite('SPOT',tint(spot(),(8,54,82)),fmt='rgba8')
    g.sprite('BLANK',np.ones((4,4,4)),fmt='rgba8')
