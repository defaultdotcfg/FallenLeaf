# the program's folder and what a release needs: pacote.py VERSION PROGRAM.exe ZIG.exe OUT  ->  OUT/FallenLeaf-Montador/, its .zip, and OUT/partes/ w/ montador.txt
import sys,os,shutil,tarfile,hashlib,zipfile
H=os.path.dirname(os.path.abspath(__file__)); W=os.path.dirname(H); G=W+'/../web/pagina/'; ver,exe,zig,out=sys.argv[1:5]
F=out+'/FallenLeaf-Montador'; P=F+'/pecas'; Z=out+'/partes'
for d in(F,Z): shutil.rmtree(d,ignore_errors=True)
os.makedirs(P); os.makedirs(Z); shutil.copyfile(exe,F+'/FallenLeaf-Montador.exe')
for a,b in((zig,'zig.exe'),(W+'/conversor.exe','conversor.exe'),(W+'/retratos.exe','retratos.exe'),(W+'/port.o','port.o'),(G+'pecas/link.ld','link.ld'),(G+'pecas/icon.jpg','icon.jpg'),(G+'pecas/acnl.nacp','acnl.nacp'),(G+'LICENCAS.txt','LICENCAS.txt')): shutil.copyfile(a,P+'/'+b)
tarfile.open(G+'pecas/cabecalhos.tar.gz').extractall(P+'/inc',filter='data')
def under(*names):
    for n in names:
        if os.path.isfile(F+'/'+n): yield n
        else: yield from sorted(os.path.relpath(os.path.join(d,f),F).replace('\\','/') for d,_,fs in os.walk(F+'/'+n) for f in fs)
# what a half done work goes on w/ depends on these alone, so that a new port keeps what's compiled
h=hashlib.sha256(); [h.update(n.encode()+open(F+'/'+n,'rb').read()) for n in under('pecas/zig.exe','pecas/conversor.exe','pecas/retratos.exe','pecas/inc')]; open(P+'/versao.txt','w').write(h.hexdigest()[:16])
def pack(to,names,pre=''):
    # no dates in it: the same files make the same .zip
    with zipfile.ZipFile(to,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
        for n in names: i=zipfile.ZipInfo(pre+n); i.compress_type=zipfile.ZIP_DEFLATED; i.external_attr=0o644<<16; z.writestr(i,open(F+'/'+n,'rb').read())
text='versao %s\n'%ver
for n,w in(('programa',['FallenLeaf-Montador.exe']),('port',['pecas/port.o','pecas/link.ld','pecas/icon.jpg','pecas/acnl.nacp','pecas/LICENCAS.txt']),('ferramentas',['pecas/conversor.exe','pecas/retratos.exe','pecas/inc','pecas/versao.txt']),('compilador',['pecas/zig.exe'])):
    f=Z+'/'+n+'.zip'; pack(f,under(*w)); b=open(f,'rb').read(); text+='parte %s.zip %s %d\n'%(n,hashlib.sha256(b).hexdigest(),len(b))
for d in(P,Z): open(d+'/montador.txt','w',newline='\n').write(text)
pack(out+'/FallenLeaf-Montador.zip',['FallenLeaf-Montador.exe',*under('pecas')],'FallenLeaf-Montador/'); print(text,os.path.getsize(out+'/FallenLeaf-Montador.zip')>>20,'MB no .zip')
