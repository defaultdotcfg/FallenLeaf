#!/bin/bash
# in acnl-nx: the staticlib and the linux program; linked in fl-llvm by its clang. Either both are new at the end or there's none
set -euo pipefail
S=$(cd "$(dirname "$0")" && pwd); W=/work/conv; P=$W/conversor/target/release/conversor; L=$W/tw/wasm32-wasip1/release/libconversor.a; done=; trap '[ -n "$done" ] || { rm -f $P $L; echo "converter/build.sh: parou, sem as pecas" >&2; }' EXIT
rm -f $P $L; . ~/.cargo/env; cd $W; rm -rf 3dsrecomp; mkdir 3dsrecomp; git -C /root/.cargo/git/db/3dsrecomp-27387cfb22fa8170 archive df82e6e | tar x -C 3dsrecomp; rm -f 3dsrecomp/rust-toolchain.toml; find 3dsrecomp -type f -exec touch {} +
sed -i '/0x0004_000E => return error/d' 3dsrecomp/src/rom.rs; mkdir -p conversor; cd conversor; rm -rf src; cp -r "$S/src" "$S/Cargo.toml" .; find src -type f -exec touch {} +
cargo +nightly build --release --bin conversor > ../linux.log 2>&1 & one=$!
RUSTFLAGS="-L/work/conv/lib/wasm32-wasip1 -C target-feature=+bulk-memory" cargo +nightly rustc --release --lib --crate-type staticlib -Z build-std=std,panic_abort --target wasm32-wasip1 --target-dir $W/tw > ../web.log 2>&1 && two=0 || two=1
wait $one && [ $two = 0 ] || { grep -hA6 '^error' ../linux.log ../web.log | head -40 || true; exit 1; }
[ -s $P ] && [ -s $L ]; done=1; ls -l $P $L
