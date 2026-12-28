# the changes to the copies of zakuro and recomp-abi, so they build w/o a graphics card or system libraries
import re
def e(p,*r):
    s=open(p).read()
    for a,b in r: assert s.count(a)==1,(p,a); s=s.replace(a,b)
    open(p,'w').write(s)
Z='zakuro/crates/zakuro-core/'
e(Z+'src/lib.rs',('std::sync::Arc<zakuro_gpu::SharedDevice>','std::sync::Arc<()>'))
s=open(Z+'src/loader.rs').read(); i=s.index('    if system.config.hardware_renderer {\n        match system.gpu.enable_hardware_renderer'); j=s.index('    if system.config.interpolate {',i); open(Z+'src/loader.rs','w').write(s[:i].replace('let mut on_gpu = false;','let on_gpu = false;')+s[j:])
e('abi/Cargo.toml',('default = ["load"]','default = []'))
e('abi/src/lib.rs',('    /// a library 3dsrecomp build made.\n    #[cfg(feature = "load")]\n    pub fn open(','    /// none here\n    #[cfg(not(feature = "load"))]\n    pub fn open(_: &std::path::Path) -> Result<Library, String> { Err("no libraries here".into()) }\n    /// a library 3dsrecomp build made.\n    #[cfg(feature = "load")]\n    pub fn open('))
open(Z+'src/services/shared_font.rs','a').write("""
/// nobody's fonts to look in here
#[cfg(target_os = "wasi")]
fn font_candidates() -> Vec<std::path::PathBuf> { Vec::new() }
""")
