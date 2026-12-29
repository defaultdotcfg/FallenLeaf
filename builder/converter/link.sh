#!/bin/bash
# link.sh [conversor|retratos] : in fl-llvm, w/ /tmp/libNAME.a, which goes away once it's used: the next one has to be a new one
set -euo pipefail
n=${1:-conversor}; cd /tmp; rm -f $n.wasm; trap '[ -z "${bad-1}" ] || rm -f /tmp/$n.wasm' EXIT
/b/wasi-sdk*/bin/clang --target=wasm32-wasip1 -O2 lib$n.a -o $n.wasm -Wl,--strip-all -Wl,--gc-sections -Wl,--max-memory=4294967296 -Wl,-z,stack-size=8388608,--stack-first
bad=; rm lib$n.a; ls -l $n.wasm; sha256sum $n.wasm
