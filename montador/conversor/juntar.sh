# in fl-llvm, w/ /tmp/libconversor.a
cd /tmp; /b/wasi-sdk*/bin/clang --target=wasm32-wasip1 -O2 libconversor.a -o conversor.wasm -Wl,--strip-all -Wl,--gc-sections -Wl,--max-memory=4294967296 -Wl,-z,stack-size=8388608,--stack-first
