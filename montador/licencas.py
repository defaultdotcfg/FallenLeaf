# LICENCAS.txt: what the builder hands out besides its own code, and under which terms
import subprocess,glob,os,re
seen={}
for d,t in(('/work/flm/app','aarch64-unknown-linux-gnu'),('/work/conv/retratos','wasm32-wasip1'),('/work/conv/conversor','wasm32-wasip1')):
    o=subprocess.run(['cargo','+nightly','tree','--offline','--edges','normal','--prefix','none','--format','{p}|{l}|{r}','--target',t],cwd=d,capture_output=True,text=True)
    print(d,o.returncode,o.stderr[-200:])
    for l in o.stdout.split('\n'):
        if l.count('|')<2: continue
        p,li,r=l.replace(' (*)','').split('|')[:3]; n,v=p.split()[:2]
        if n in('acnl-nx','retratos','conversor'): continue
        seen[n,v]=(li or 'MIT',r)
out=['The FallenLeaf builder is made of its own code (MIT) and of the works below.\n','LLVM (clang, lld, compiler-rt headers): Apache-2.0 with LLVM exceptions\nwasi-libc, wasi-sdk: Apache-2.0 with LLVM exceptions, Apache-2.0, MIT\nRust standard library: MIT or Apache-2.0\nzakuro, 3dsrecomp (fearkov): MIT\nACNL-Recomp (Lucas4411): MIT\nZig (in the Windows program): MIT\nlibnx (switchbrew): ISC\nnewlib (Red Hat and others): BSD style\nlibgcc, libstdc++ (FSF): GPL-3.0 with the GCC runtime library exception\nMesa (EGL, glapi, nouveau), libdrm: MIT\ncurl: curl license\nzlib: Zlib\nsymphonia is MPL-2.0; its source, unchanged: https://github.com/pdeljanov/Symphonia\n','Rust crates:']
texts={}
for (n,v),(l,r) in sorted(seen.items()):
    out.append(f'{n} {v}: {l}')
    d=glob.glob(f'/root/.cargo/registry/src/*/{n}-{v.lstrip("v")}')
    for f in sorted(glob.glob(d[0]+'/LICEN[SC]E*')+glob.glob(d[0]+'/COPYING*')) if d else []:
        if os.path.isfile(f): texts.setdefault(re.sub(r'\s+',' ',open(f,errors='replace').read()).strip(),[f,[]])[1].append(n)
for f,n in[('/work/zakuro/LICENSE','zakuro')]+[(f,'/'.join(f.split('/')[-2:])) for x in('curl','zlib') for f in glob.glob(f'/opt/devkitpro/portlibs/switch/licenses/switch-{x}/*')]: texts.setdefault(open(f,errors='replace').read(),[f,[]])[1].append(n)
# what isn't a crate: the whole texts, as the systems it's built on have them
D='/usr/share/doc/'; LL=glob.glob('/root/.rustup/toolchains/nightly-*/lib/rustlib/src/rust/src/llvm-project/libunwind/LICENSE.TXT')[0]
for f,n in((LL,'LLVM (clang, lld, compiler-rt, libunwind)'),(LL,'wasi-libc, wasi-sdk'),(D+'curl/copyright','curl'),(D+'libegl-mesa0/copyright','Mesa'),(D+'libdrm2/copyright','libdrm'),(D+'gcc-12/copyright','libgcc, libstdc++ (GCC), w/ the GCC Runtime Library Exception'),('/usr/share/common-licenses/GPL-3','GNU GPL, version 3'),('/tmp/zig-LICENSE','Zig (the Windows program)')):
    texts.setdefault(re.sub(r'\s+',' ',open(f,errors='replace').read()).strip(),[f,[]])[1].append(n)
open('/tmp/libnx-LICENSE','w').write("""Copyright libnx Authors

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted, provided that the above copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
"""); texts['libnx']=['/tmp/libnx-LICENSE',['libnx']]
# newlib's are in its headers, one notice after another
told=set(); N=[]
for f in sorted(glob.glob('/opt/devkitpro/devkitA64/aarch64-none-elf/include/**/*.h',recursive=True)):
    if '/c++/' in f: continue
    for c in re.findall(r'/\*.*?\*/',open(f,errors='replace').read()[:6000],re.S):
        t='\n'.join(re.sub(r'^\s*/?\*+/?\s?','',l).replace('*/','').rstrip() for l in c.split('\n')).strip(); k=re.sub(r'\W+','',t)
        if 'opyright' in t and k not in told: told.add(k); N.append(t)
open('/tmp/newlib-LICENSE','w').write('\n\n----\n\n'.join(N)); texts['newlib']=['/tmp/newlib-LICENSE',['newlib']]; print(len(N),'avisos do newlib')
for f,n in texts.values(): out.append('\n'+'='*78+'\n'+', '.join(n)+'\n'+'='*78+'\n'+open(f,errors='replace').read().strip())
open('/tmp/LICENCAS.txt','w').write('\n'.join(out)+'\n'); print(len(seen),'pacotes',len(texts),'textos', [k for k,x in seen.items() if x[0]=='MIT' and not x[1]][:12])
