# what a release has, one .zip: package.py VERSION PROGRAM.exe ZIG.exe TOOLS OUT  ->  OUT/FallenLeaf/ and OUT/FallenLeaf.zip. TOOLS has converter.exe, portraits.exe and port.o
import sys,os,re,shutil,tarfile,hashlib,zipfile
G=os.path.dirname(os.path.abspath(__file__))+'/../../web/page/'; ver,exe,zig,W,out=sys.argv[1:6]; assert re.fullmatch(r'\d+\.\d+\.\d+',ver)
F=out+'/FallenLeaf'; P=F+'/files'; shutil.rmtree(F,ignore_errors=True)
os.makedirs(P); shutil.copyfile(exe,F+'/FallenLeaf.exe')
for a,b in((zig,'zig.exe'),(W+'/converter.exe','converter.exe'),(W+'/portraits.exe','portraits.exe'),(W+'/port.o','port.o'),(G+'parts/link.ld','link.ld'),(G+'parts/icon.jpg','icon.jpg'),(G+'parts/acnl.nacp','acnl.nacp'),(G+'LICENSES.txt','LICENSES.txt')): shutil.copyfile(a,P+'/'+b)
tarfile.open(G+'parts/headers.tar.gz').extractall(P+'/inc',filter='data'); open(P+'/version.txt','w',newline='\n').write(ver+'\n')
def under(*names):
    for n in names:
        if os.path.isfile(F+'/'+n): yield n
        else: yield from sorted(os.path.relpath(os.path.join(d,f),F).replace('\\','/') for d,_,fs in os.walk(F+'/'+n) for f in fs)
# what's compiled is good for as long as these are the same, whatever the port is
h=hashlib.sha256(); [h.update(n.encode()+open(F+'/'+n,'rb').read()) for n in under('files/zig.exe','files/converter.exe','files/inc')]
# the engine's goes by a number, since most of its changes make the same pictures: engine.py has it
import runpy; engine=runpy.run_path(G+'../../portraits/engine.py')['number'](); open(P+'/build-id.txt','w',newline='\n').write('%s\n%s\n'%(h.hexdigest()[:16],engine))
# no dates in it: the same files make the same .zip
to=out+'/FallenLeaf.zip'
with zipfile.ZipFile(to,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
    for n in under('FallenLeaf.exe','files'): i=zipfile.ZipInfo('FallenLeaf/'+n); i.compress_type=zipfile.ZIP_DEFLATED; i.external_attr=0o644<<16; z.writestr(i,open(F+'/'+n,'rb').read())
b=open(to,'rb').read(); print(ver,hashlib.sha256(b).hexdigest(),len(b))
