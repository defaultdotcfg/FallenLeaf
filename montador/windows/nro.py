# an ELF of three segments into an NRO w/ its icon and its name card: nro.py ELF OUT [ICON NACP]
import struct,sys
def nro(elf,icon=b'',nacp=b''):
    po,=struct.unpack_from('<Q',elf,32); n,=struct.unpack_from('<H',elf,56); al=lambda x:(x+0xFFF)&~0xFFF
    segs=[s for s in (struct.unpack_from('<IIQQQQQQ',elf,po+56*i) for i in range(n)) if s[0]==1]; assert len(segs)==3
    end=al(segs[2][3]+segs[2][5]); out=bytearray(end); places=[]
    for _,_,off,va,_,fs,ms,_ in segs: out[va:va+fs]=elf[off:off+fs]; places.append((va,al(fs)))
    d=segs[2]; bss=max(0,al(d[3]+d[6])-end)
    out[0x10:0x20]=struct.pack('<4sIII',b'NRO0',0,end,0)
    out[0x20:0x40]=struct.pack('<8I',*places[0],*places[1],*places[2],bss,0); out[0x40:0x80]=bytes(0x40)
    # the build id's note, if there's one
    so,=struct.unpack_from('<Q',elf,40); sn,=struct.unpack_from('<H',elf,60)
    for i in range(sn):
        t,=struct.unpack_from('<I',elf,so+64*i+4); o,z=struct.unpack_from('<QQ',elf,so+64*i+24)
        if t==7 and elf[o+12:o+16]==b'GNU\0' and struct.unpack_from('<I',elf,o+8)[0]==3: b=elf[o+16:o+16+min(32,z-16)]; out[0x40:0x40+len(b)]=b
    if icon or nacp: out+=struct.pack('<4sI6Q',b'ASET',0,0x38,len(icon),0x38+len(icon),len(nacp),0,0)+icon+nacp
    return bytes(out)
if __name__=='__main__':
    a=sys.argv; open(a[2],'wb').write(nro(open(a[1],'rb').read(),*[open(x,'rb').read() for x in a[3:5]]))
