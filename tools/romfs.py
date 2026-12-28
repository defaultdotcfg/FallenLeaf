import struct,sys,os
def u32(b,o=0): return struct.unpack_from('<I',b,o)[0]
def u64(b,o=0): return struct.unpack_from('<Q',b,o)[0]
def romfs(f,ncch):
    f.seek(ncch); h=f.read(0x200); assert h[0x100:0x104]==b'NCCH'
    base=ncch+u32(h,0x1B0)*0x200+0x1000
    f.seek(base); hd=f.read(0x28); _,_,_,dm,dmlen,_,_,fm,fmlen,data=struct.unpack('<10I',hd)
    f.seek(base+dm); D=f.read(dmlen); f.seek(base+fm); F=f.read(fmlen)
    def name(t,o,n): return t[o:o+n].decode('utf-16le')
    def walk(d,path):
        _,_,child,file,_,n=struct.unpack_from('<6I',D,d)
        while file!=0xFFFFFFFF:
            _,sib=struct.unpack_from('<2I',F,file); off=u64(F,file+8); size=u64(F,file+16); n2=u32(F,file+28)
            yield path+name(F,file+32,n2), base+data+off, size
            file=sib
        while child!=0xFFFFFFFF:
            _,sib=struct.unpack_from('<2I',D,child); n2=u32(D,child+20)
            yield from walk(child,path+name(D,child+24,n2)+'/')
            child=sib
    yield from walk(0,'')
def files(path):
    f=open(path,'rb'); h=f.read(0x200)
    assert h[0x100:0x104]==b'NCSD'
    return f,list(romfs(f,u32(h,0x120)*0x200))
