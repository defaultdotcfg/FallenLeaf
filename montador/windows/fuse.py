import shlex,subprocess,os
os.chdir('/work/flm'); A=[l.rstrip('\n') for l in open('in/args')]
c=subprocess.run(['aarch64-none-elf-gcc','-###',*A],capture_output=True,text=True).stderr
c=[l for l in c.split('\n') if 'collect2' in l][-1]; a=shlex.split(c)[1:]; out=[]; i=0
drop=('-pie','--gc-sections','--no-dynamic-linker','--nx-module-name','--eh-frame-hdr','-lacnl','--as-needed','--no-as-needed','-Bdynamic','-Bstatic','--allow-multiple-definition')
while i<len(a):
    x=a[i]
    if x in('-plugin','-T','-o','-z'): i+=2; continue
    if not(x.startswith(('-plugin','--spare-dyn','--build-id','-Map')) or x in drop): out.append(x)
    i+=1
open('r.rsp','w').write('\n'.join(['-r','-o','port.o','--allow-multiple-definition','-u','memcpy','-u','memset','-u','memmove']+[shlex.quote(x) for x in out]))
