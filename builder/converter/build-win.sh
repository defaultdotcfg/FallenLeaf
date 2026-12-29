#!/bin/bash
# in acnl-nx, after build.sh (it brings 3dsrecomp): the staticlib for Windows, linked with win.c by zig. Either it's new at the end or there's none
set -euo pipefail
S=$(cd "$(dirname "$0")" && pwd); W=/work/conv; L=$W/tz/x86_64-pc-windows-gnu/release/libconversor.a; done=; trap '[ -n "$done" ] || { rm -f $L; echo "converter/build-win.sh: parou, sem a peca" >&2; }' EXIT
rm -f $L; export LD_LIBRARY_PATH=$W/lib64; . ~/.cargo/env; export PATH=$W/bin:$PATH; [[ $(x86_64-w64-mingw32-dlltool --version 2>&1 || true) == *dlltool*USAGE* ]] || { echo "o dlltool nao abre"; exit 1; }
cd $W/conversor; rm -rf src; cp -r "$S/src" "$S/Cargo.toml" .; find src -type f -exec touch {} +
cargo +nightly rustc -j4 --release --lib --crate-type staticlib -Z build-std=std,panic_abort --target x86_64-pc-windows-gnu --target-dir $W/tz -- --print native-static-libs > ../win.log 2>&1 || { grep -A6 '^error' ../win.log | head -40 || true; exit 1; }
[ -s $L ]; done=1; grep 'native-static-libs:' ../win.log || true; ls -l $L
