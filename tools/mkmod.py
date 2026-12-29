# makes, from the user's own game, smaller copies of the balloon and the title logo as a mod
import sys,struct,os; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); from arc import *
out,balloon,logo=sys.argv[1],float(sys.argv[2]),float(sys.argv[3])
f,l=files('/work/game/game.cci'); game={n:(o,s) for n,o,s in l}
h=open('/work/game/update.cia','rb'); hs,_,_,cert,tik,tmd,meta,content=struct.unpack('<IHHIIIIQ',h.read(0x20)); al=lambda x:(x+63)&~63
update={n:(o,s) for n,o,s in romfs(h,al(hs)+al(cert)+al(tik)+al(tmd))}
def shrink(fh,table,path,layout,pane,scale,anchor,drop=0):
    o,s=table[path]; fh.seek(o); d=bytearray(fh.read(s))
    (off,ln),=[(off,ln) for n,off,ln in darc(d) if n.endswith('/'+layout)]
    (at,),=[(p[-1],) for p in panes(bytes(d[off:off+ln])) if p[2]==pane]
    at+=off
    ty,=struct.unpack_from('<f',d,at+40); sx,sy=struct.unpack_from('<2f',d,at+60)
    # what sits at the anchor's height stays there
    struct.pack_into('<f',d,at+40,ty+anchor*(1-scale)); struct.pack_into('<2f',d,at+60,sx*scale,sy*scale)
    # the title places the balloon's pane itself, so it goes down from the layout's root
    if drop:
        root,=[off+p[-1] for p in panes(bytes(d[off:off+ln])) if p[2]=='RootPane']
        struct.pack_into('<f',d,root+40,-drop)
    to=os.path.join(out,'mods/0004000000086300/romfs',path); os.makedirs(os.path.dirname(to),exist_ok=True)
    open(to,'wb').write(d); print(path,pane,'->',scale,len(d))
shrink(f,game,'Layout/msgWin/msg_win.arc','msg_win.bclyt','N_win_msg',balloon,0)
shrink(h,update,'Layout/Title/opng_titl.arc','opng_titl_logo.bclyt','RootPane',logo,112)

# the counter of bells up in the right corner, about the pane's own place there
shrink(h,update,'Layout/Menu/time_bel_win.arc','time_bel_win.bclyt','N_bell',0.7,0)

# the windows come and go at once: each smooth curve of their in and out animations holds its last value
# the title's own notices (saving, preparing the town) come in w/ an animation of their own and rest lower than the speech,
# about where its arrow is
LOW=-146
def freeze(d):
    count=0
    for n,off,ln in darc(d):
        base=n.split('/')[-1]
        if not (base.endswith('.bclan') and ('_in' in base or '_out' in base)): continue
        c=d[off:off+ln]; p=struct.unpack_from('<H',c,6)[0]
        while p<len(c):
            kind=c[p:p+4]; size=u32(c,p+4)
            if kind==b'pai1':
                entries,table=struct.unpack_from('<HI',c,p+14)
                for i in range(entries):
                    e=p+u32(c,p+table+4*i)
                    name=c[e:e+20].split(b'\0')[0]
                    for t in range(c[e+20]):
                        g=e+u32(c,e+24+4*t)
                        if c[g:g+4] not in (b'CLPA',b'CLVC'): continue
                        for j in range(c[g+4]):
                            k=g+u32(c,g+8+4*j); _,target,curve,_,keys,_,at=struct.unpack_from('<BBBBHHI',c,k)
                            if curve!=2: continue
                            last=struct.unpack_from('<f',c,k+at+12*(keys-1)+4)[0]
                            # where the balloon rests (and where it waits, off the screen), for the smaller size
                            if name==b'N_win_msg_00' and target==1: last={-73:LOW if base=='msg_win_in_hard.bclan' else -118,-186:-310}[round(last)]
                            for q in range(keys): struct.pack_into('<2f',d,off+k+at+12*q+4,last,0.0)
                            count+=1
            p+=size
    return count
for path in ('Layout/msgWin/msg_win.arc','Layout/selWin/slct_win.arc','Layout/selWin/cmn_slct_win.arc'):
    fh,table=(h,update) if path in update else (f,game)
    to=os.path.join(out,'mods/0004000000086300/romfs',path)
    if os.path.exists(to): d=bytearray(open(to,'rb').read())
    else: o,s=table[path]; fh.seek(o); d=bytearray(fh.read(s))
    n=freeze(d); os.makedirs(os.path.dirname(to),exist_ok=True); open(to,'wb').write(d)
    print(path,'in update' if path in update else 'in game','frozen curves',n)
