#!/bin/bash
# port.sh [SOURCES] : the port alone, w/ nothing of the title in it, into /work/flm/port.o (app.sh's first part must have run).
# There's either a new port.o at the end or none
set -euo pipefail
A=${1:-/s/app}; F=/work/flm; O=$F/port.o; done=; trap '[ -n "$done" ] || { rm -f $O; echo "port.sh: parou, sem port.o" >&2; }' EXIT
rm -rf $O $F/in $F/r.rsp $F/app/target/aarch64-switch-horizon/release/acnl-nx
. ~/.cargo/env; export PATH=$PATH:$DEVKITPRO/devkitA64/bin
ARCH="-march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE"
export CC_aarch64_switch_horizon=aarch64-none-elf-gcc AR_aarch64_switch_horizon=aarch64-none-elf-ar CFLAGS_aarch64_switch_horizon="$ARCH -D__SWITCH__ -I$DEVKITPRO/libnx/include"
# every source there is, new ones too, and none that's gone. What didn't change keeps its date
mkdir -p $F/app/src; cd $F/app; as() { cmp -s "$1" "$2" || { echo "muda ${2##*/}"; cp "$1" "$2"; }; }
for f in "$A"/*.rs "$A"/pieces.txt; do n=${f##*/}; [ $n = build.rs ] || as "$f" src/$n; done; for f in src/*.rs; do [ -f "$A/${f##*/}" ] || rm "$f"; done
as "$A/build.rs" build.rs; if grep -q '^given = ' "$A/Cargo.toml"; then cp "$A/Cargo.toml" $F/toml; else sed 's/^\[dependencies\]/[features]\ngiven = []\n\n[dependencies]/' "$A/Cargo.toml" > $F/toml; fi; as $F/toml Cargo.toml; rm $F/toml; [ ! -f "$A/Cargo.lock" ] || as "$A/Cargo.lock" Cargo.lock
for n in shim gpumem cores black codes; do rm -f /work/$n.o; aarch64-none-elf-gcc $ARCH -O2 -D__SWITCH__ -I$DEVKITPRO/libnx/include -I$DEVKITPRO/portlibs/switch/include -DDRIVER="\"$(sha256sum $DEVKITPRO/portlibs/switch/lib/libEGL.a | cut -c1-8)\"" -c "$A/$n.c" -o /work/$n.o; done
# the link always fails, for what each person's copy gives isn't there yet. Any other error is a real one
CARGO_TARGET_AARCH64_SWITCH_HORIZON_LINKER=$F/cap.sh cargo +nightly build --release --features given -Z build-std=std,panic_abort -Z json-target-spec --target /work/t/aarch64-switch-horizon.json > $F/log 2>&1 || true
bad=$(grep -E '^error|undefined reference|multiple definition|cannot find|truncated to fit' $F/log | grep -vE "^error: (linking with .*cap\.sh. failed|could not compile .acnl-nx. \(bin)|undefined reference to .given_(town|looks|wear|mods|sizes)'" || true)
if [ -n "$bad" ] || ! grep -q 'undefined reference to .given_' $F/log || [ ! -s $F/in/args ]; then grep -A6 '^error' $F/log | cut -c1-300 | head -40 || true; printf '%s\n' "$bad" | sed 's/^.*undefined reference/undefined reference/' | cut -c1-200 | sort -u | head -20; exit 1; fi
cd $F; python3 fuse.py; aarch64-none-elf-ld @r.rsp
V=$(grep -o 'VERSION: &str = "[^"]*' "$A/main.rs" | cut -d'"' -f2); grep -aqF "$V" port.o || { echo "a versao $V nao esta no port.o"; exit 1; }
aarch64-none-elf-nm port.o > nm.out; [ $(grep -cE ' T (__wrap_(threadCreate|abort|_exit)|nx_black_begin)$' nm.out) = 4 ] || { echo "falta uma funcao do port"; exit 1; }; rm nm.out
done=1; echo "v$V"; ls -l port.o; sha256sum port.o
