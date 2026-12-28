import sys,struct,os; sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); from romfs import *
def darc(d):
    assert d[:4]==b'darc',d[:8]
    table=u32(d,0x10); root_len=u32(d,table+8); names=table+root_len*12
    def nm(o):
        e=names+o
        while d[e:e+2]!=b'\0\0': e+=2
        return d[names+o:e].decode('utf-16le')
    out=[]; dirs=[]
    for i in range(1,root_len):
        a,off,ln=struct.unpack_from('<III',d,table+i*12)
        while dirs and i>=dirs[-1][0]: dirs.pop()
        if a>>24: dirs.append((ln,nm(a&0xFFFFFF)))
        else: out.append(('/'.join(x[1] for x in dirs)+'/'+nm(a&0xFFFFFF),off,ln))
    return out
def panes(d):
    assert d[:4]==b'CLYT'
    o=struct.unpack_from('<H',d,6)[0]; depth=0; res=[]
    for _ in range(struct.unpack_from('<H',d,0x10)[0]):
        kind=d[o:o+4].decode(); size=u32(d,o+4)
        if kind in('pas1','grs1'): depth+=1
        elif kind in('pae1','gre1'): depth-=1
        elif kind in('pan1','pic1','txt1','wnd1','bnd1','prt1'):
            name=d[o+12:o+36].split(b'\0')[0].decode(errors='replace')
            tx,ty,tz,rx,ry,rz,sx,sy,w,h=struct.unpack_from('<10f',d,o+36)
            res.append((depth,kind,name,tx,ty,sx,sy,w,h,o))
        o+=size
    return res
if __name__=='__main__':
    f,l=files('/work/game/game.cci'); m={n:(o,s) for n,o,s in l}
    for want in sys.argv[1:]:
        o,s=m[want]; f.seek(o); d=f.read(s)
        print('==',want,s,d[:4])
        for n,off,ln in darc(d):
            print(' ',n,ln)
            if n.endswith('.bclyt'):
                c=d[off:off+ln]; lw,lh=struct.unpack_from('<2f',c,c.find(b'lyt1')+12)
                print('   layout',lw,lh)
                for dep,k,name,tx,ty,sx,sy,w,h,_ in panes(c)[:40]:
                    print('   ','  '*dep,k,name,'t=%g,%g s=%g,%g size=%g,%g'%(tx,ty,sx,sy,w,h))
