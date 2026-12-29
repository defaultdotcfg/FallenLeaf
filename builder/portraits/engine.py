# the number of what the engine makes. What people's computers keep of it is made again when this one changes, so:
# after any change to the sources below, make all the pictures and compare them. The same: engine.py same. Different: engine.py new
import os,sys,hashlib
H=os.path.dirname(os.path.abspath(__file__)); KEPT=H+'/engine.txt'
def sources():
    h=hashlib.sha256()
    for n in ('src/lib.rs','src/checksum.rs','data/model.z','data/pages.txt','data/portraits.txt','enlarge.py','adjust.py'): h.update(open(os.path.join(H,n),'rb').read().replace(b'\r\n',b'\n'))
    return h.hexdigest()[:16]
def number():
    n,of=open(KEPT).read().split(); assert of==sources(),'the engine changed since engine.txt: see engine.py'; return n
if __name__=='__main__':
    n=int(open(KEPT).read().split()[0]) if os.path.exists(KEPT) else 0; n+=sys.argv[1]=='new'; open(KEPT,'w',newline='\n').write('%d %s\n'%(n,sources())); print(n)
