# port.sh : the port alone, w/ nothing of the title in it, into /work/flm/port.o (app.sh's first part must have run)
. ~/.cargo/env; export PATH=$PATH:$DEVKITPRO/devkitA64/bin
ARCH="-march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE"
export CC_aarch64_switch_horizon=aarch64-none-elf-gcc AR_aarch64_switch_horizon=aarch64-none-elf-ar CFLAGS_aarch64_switch_horizon="$ARCH -D__SWITCH__ -I$DEVKITPRO/libnx/include"
cd /work/flm/app; for f in src/*.rs src/pieces.txt; do cmp -s /s/app/${f#src/} $f || { echo "muda $f"; cp /s/app/${f#src/} $f; }; done; cp /s/app/build.rs .; cp /s/app/given.rs src/; grep -q "^given" Cargo.toml || sed -i "s/^\[dependencies\]/[features]\ngiven = []\n\n[dependencies]/" Cargo.toml
for n in shim gpumem cores; do aarch64-none-elf-gcc $ARCH -O2 -D__SWITCH__ -I$DEVKITPRO/libnx/include -I$DEVKITPRO/portlibs/switch/include -c /s/app/$n.c -o /work/$n.o || exit 1; done
aarch64-none-elf-gcc $ARCH -O2 -Wall -D__SWITCH__ -I$DEVKITPRO/libnx/include -c /s/app/black.c -o /work/black.o || exit 1
rm -f target/aarch64-switch-horizon/release/acnl-nx /work/flm/port.o
CARGO_TARGET_AARCH64_SWITCH_HORIZON_LINKER=/work/flm/cap.sh cargo +nightly build --release --features given -Z build-std=std,panic_abort -Z json-target-spec --target /work/t/aarch64-switch-horizon.json > ../log 2>&1; echo rc=$?; grep -A6 "^error" ../log | cut -c1-300 | head -20
cd /work/flm && python3 fuse.py && aarch64-none-elf-ld @r.rsp && ls -l port.o && aarch64-none-elf-nm port.o | grep -E "__wrap_(threadCreate|abort|_exit)|nx_black|__real_"
