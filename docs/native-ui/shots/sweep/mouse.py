import sys,time
from evdev import UInput, ecodes as e, AbsInfo
cap={e.EV_KEY:[e.BTN_LEFT,e.BTN_RIGHT],e.EV_ABS:[(e.ABS_X,AbsInfo(0,0,1919,0,0,0)),(e.ABS_Y,AbsInfo(0,0,1079,0,0,0))]}
u=UInput(cap,name='ns-mouse'); time.sleep(0.6)
def mv(x,y): u.write(e.EV_ABS,e.ABS_X,x); u.write(e.EV_ABS,e.ABS_Y,y); u.syn(); time.sleep(0.15)
def click(x,y,btn=e.BTN_LEFT,n=1):
    mv(x,y)
    for _ in range(n):
        u.write(e.EV_KEY,btn,1); u.syn(); time.sleep(0.05); u.write(e.EV_KEY,btn,0); u.syn(); time.sleep(0.08)
a=sys.argv[1:]
i=0
while i<len(a):
    c=a[i]
    if c=='c': click(int(a[i+1]),int(a[i+2])); i+=3
    elif c=='r': click(int(a[i+1]),int(a[i+2]),e.BTN_RIGHT); i+=3
    elif c=='m': mv(int(a[i+1]),int(a[i+2])); i+=3
    elif c=='w': time.sleep(float(a[i+1])); i+=2
    elif c=='s': import subprocess; subprocess.run(['grim','-g','%s'%a[i+2],a[i+1]]); i+=3
    else: raise SystemExit('bad '+c)
