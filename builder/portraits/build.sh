#!/bin/bash
# build.sh linux|web : in acnl-nx, the engine. zakuro is a copy of the port's own, drawn by the CPU alone. Either it's new at the end or there's none
set -euo pipefail
S=$(cd "$(dirname "$0")" && pwd); W=/work/conv
case ${1-} in linux) O=$W/retratos/target/release/retratos;; web) O=$W/tw/wasm32-wasip1/release/libretratos.a;; *) echo "build.sh linux|web"; exit 2;; esac
done=; trap '[ -n "$done" ] || { rm -f $O; echo "portraits/build.sh: parou, sem a peca" >&2; }' EXIT; rm -f $O
. ~/.cargo/env; cd $W; sed -i 's/zakuro-gpu = { workspace = true, features = \["vulkan"\] }/zakuro-gpu = { workspace = true }/' zakuro/crates/zakuro-core/Cargo.toml
mkdir -p retratos; cd retratos; rm -rf src data; cp -r "$S/src" "$S/data" "$S/Cargo.toml" .; find src data -type f -exec touch {} +
case $1 in linux) cargo +nightly build --release --bin retratos;; web) RUSTFLAGS="-L/work/conv/lib/wasm32-wasip1 -C target-feature=+bulk-memory,+simd128" cargo +nightly rustc --release --lib --crate-type staticlib -Z build-std=std,panic_abort --target wasm32-wasip1 --target-dir $W/tw;; esac > ../retratos-$1.log 2>&1 || { grep -A6 '^error' ../retratos-$1.log | head -${2:-40} || true; exit 1; }
[ -s $O ]; done=1; ls -l $O
