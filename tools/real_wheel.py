# usage: wheel.py X Y NOTCHES [interval_s]   (negative notches scroll up); other args as mouse.py: c X Y click
import sys,time
from evdev import UInput, ecodes as e, AbsInfo
cap={e.EV_KEY:[e.BTN_LEFT],e.EV_REL:[e.REL_WHEEL],e.EV_ABS:[(e.ABS_X,AbsInfo(0,0,1919,0,0,0)),(e.ABS_Y,AbsInfo(0,0,1079,0,0,0))]}
u=UInput(cap,name='ns-wheel'); time.sleep(0.6)
a=sys.argv[1:]
def mv(x,y): u.write(e.EV_ABS,e.ABS_X,x); u.write(e.EV_ABS,e.ABS_Y,y); u.syn(); time.sleep(0.15)
i=0
while i<len(a):
    c=a[i]
    if c=='c':
        mv(int(a[i+1]),int(a[i+2])); u.write(e.EV_KEY,e.BTN_LEFT,1); u.syn(); time.sleep(.05); u.write(e.EV_KEY,e.BTN_LEFT,0); u.syn(); time.sleep(.5); i+=3
    elif c=='w':
        x,y,n=int(a[i+1]),int(a[i+2]),int(a[i+3]); iv=float(a[i+4]); mv(x,y)
        for _ in range(abs(n)):
            u.write(e.EV_REL,e.REL_WHEEL,-1 if n>0 else 1); u.syn(); time.sleep(iv)
        i+=5
    elif c=='t': time.sleep(float(a[i+1])); i+=2
    else: raise SystemExit('bad '+c)
