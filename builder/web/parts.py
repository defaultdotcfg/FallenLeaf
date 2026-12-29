# what the page downloads: parts.py DIR OUT  ->  OUT is the whole page, as it goes to gh-pages
# DIR has fl.wasm, converter.wasm, portraits.wasm and port.o. The rest is in page/
import sys,os,gzip,json,re,shutil,hashlib,runpy
H=os.path.dirname(os.path.abspath(__file__)); src,out=sys.argv[1:3]; P=out+'/parts'
shutil.copytree(H+'/page',out,dirs_exist_ok=True); size={}
def put(n,b): z=gzip.compress(b,9,mtime=0); open(P+'/'+n+'.gz','wb').write(z); size[n+'.gz']=len(z)
raw={n:open(src+'/'+n,'rb').read() for n in('fl.wasm','converter.wasm','portraits.wasm','port.o')}
for n,b in raw.items(): put(n,b)
heads=open(P+'/headers.tar.gz','rb').read(); size['headers.tar.gz']=len(heads)
# what's compiled is good for as long as these are the same, whatever the port is
h=hashlib.sha256(); [h.update(x) for x in(raw['fl.wasm'],raw['converter.wasm'],heads)]; w=open(H+'/page/wasi.js',encoding='utf-8').read(); h.update(re.search(r"FLAGS = '([^']*)'",w)[1].encode()); h.update(re.search(r'const eased = .*|function eased.*',open(H+'/page/wasi.js',encoding='utf-8').read()+open(H+'/page/worker.js',encoding='utf-8').read())[0].encode())
engine=runpy.run_path(H+'/../portraits/engine.py')['number']()
j=json.load(open(P+'/list.json')); j.pop('id',None); j.update(size=size,code=h.hexdigest()[:12],engine=engine); json.dump(j,open(P+'/list.json','w',newline='\n')); print(j['code'],engine,sum(size.values())>>20,'MB')
