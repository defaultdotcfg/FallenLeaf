import struct, sys
al=lambda x:(x+63)//64*64
f=open(sys.argv[1],'rb'); hs,_,_,c,t,m,_,_=struct.unpack('<IHHIIIIQ',f.read(32))
f.seek(al(al(al(al(hs)+c)+t)+m)); h=f.read(0x200); assert h[0x100:0x104]==b'NCCH'
n=struct.unpack_from('<I',h,0x104)[0]*0x200
f.seek(-0x200,1); o=open(sys.argv[2],'wb')
while n:
    b=f.read(min(n,1<<22)); o.write(b); n-=len(b)
