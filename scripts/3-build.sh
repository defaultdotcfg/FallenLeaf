#!/bin/bash
# monta o /work/FallenLeaf.nro
R=$(cd "$(dirname "$0")/.." && pwd)
[ -f /work/lib/libacnl.a ] || { echo "falta o codigo do jogo: rode antes o 2-game.sh"; exit 1; }
. ~/.cargo/env; export PATH=$PATH:$DEVKITPRO/devkitA64/bin
ARCH="-march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE"
export CC_aarch64_switch_horizon=aarch64-none-elf-gcc AR_aarch64_switch_horizon=aarch64-none-elf-ar
export CFLAGS_aarch64_switch_horizon="$ARCH -D__SWITCH__ -I$DEVKITPRO/libnx/include"
mkdir -p /work/app/src; cp "$R"/src/Cargo.{toml,lock} "$R"/src/build.rs /work/app/; cp "$R"/src/*.rs "$R"/src/pieces.txt /work/app/src/; rm -f /work/app/src/build.rs
# sem os dados da sua cópia o menu abre sem retratos e sem o assistente de cidade
for f in looks wear town; do if [ -f "$R/data/$f.bin" ]; then cp "$R/data/$f.bin" /work/app/src/; else : > /work/app/src/$f.bin; echo "aviso: data/$f.bin nao existe, fica de fora"; fi; done
if [ -f "$R/data/setups.bin" ]; then cp "$R/data/setups.bin" /work/app/src/; else printf 'ACNLFS2\n' > /work/app/src/setups.bin; echo "aviso: data/setups.bin nao existe, os efeitos serao preparados jogando"; fi
aarch64-none-elf-gcc $ARCH -O2 -D__SWITCH__ -I$DEVKITPRO/libnx/include -I$DEVKITPRO/portlibs/switch/include -c "$R/src/shim.c" -o /work/shim.o || exit 1
aarch64-none-elf-gcc $ARCH -O2 -D__SWITCH__ -I$DEVKITPRO/libnx/include -c "$R/src/gpumem.c" -o /work/gpumem.o || exit 1
aarch64-none-elf-gcc $ARCH -O2 -D__SWITCH__ -I$DEVKITPRO/libnx/include -DDRIVER="\"$(sha256sum $DEVKITPRO/portlibs/switch/lib/libEGL.a | cut -c1-8)\"" -c "$R/src/codes.c" -o /work/codes.o || exit 1
aarch64-none-elf-gcc $ARCH -O2 -Wall -D__SWITCH__ -I$DEVKITPRO/libnx/include -I$DEVKITPRO/portlibs/switch/include -c "$R/src/cores.c" -o /work/cores.o || exit 1
aarch64-none-elf-gcc $ARCH -O2 -Wall -D__SWITCH__ -I$DEVKITPRO/libnx/include -c "$R/src/black.c" -o /work/black.o || exit 1
# the two functions codes.c names, seen from outside their file
(cd /work && aarch64-none-elf-ar x $DEVKITPRO/portlibs/switch/lib/libEGL.a codegen_nv50_ir_emit_gm107.cpp.o && aarch64-none-elf-objcopy --globalize-symbol=_ZN7nv50_irL11interpApplyEPKNS_10FixupEntryEPjRKNS_9FixupDataE --globalize-symbol=_ZN7nv50_irL8selpFlipEPKNS_10FixupEntryEPjRKNS_9FixupDataE codegen_nv50_ir_emit_gm107.cpp.o emit_gm107.o) || exit 1
# the driver's hook for its own thread, told from others by cores.c
(cd /work && aarch64-none-elf-ar x $DEVKITPRO/portlibs/switch/lib/libEGL.a state_tracker_st_context.c.o && aarch64-none-elf-objcopy --globalize-symbol=st_set_background_context state_tracker_st_context.c.o st_context.o) || exit 1
# the driver's own swap, called by cores.c w/o EGL around it
(cd /work && aarch64-none-elf-ar x $DEVKITPRO/portlibs/switch/lib/libEGL.a drivers_switch_egl_switch.c.o && aarch64-none-elf-objcopy --globalize-symbol=switch_swap_buffers drivers_switch_egl_switch.c.o egl_switch.o) || exit 1
# the driver's library w/ the GPU's memory from gpumem.c
aarch64-none-elf-objcopy --redefine-sym memalign=gpu_memalign --redefine-sym free=gpu_free --redefine-sym nvAddressSpaceUnmap=gpu_unmap --redefine-sym nvMapClose=gpu_map_close --redefine-sym nvAddressSpaceClose=gpu_space_close $DEVKITPRO/portlibs/switch/lib/libdrm_nouveau.a /work/lib/libdrm_acnl.a || exit 1
cd /work/app; rm -f target/aarch64-switch-horizon/release/acnl-nx /work/FallenLeaf.nro
cargo +nightly build --release -Z build-std=std,panic_abort -Z json-target-spec --target /work/t/aarch64-switch-horizon.json > /work/app.log 2>&1
echo rc=$?
grep -E '^error' /work/app.log | sort | uniq -c | head; grep -o "undefined reference to \`[^']*'" /work/app.log | sort | uniq -c | head -30
grep -A8 '^error' /work/app.log | grep -v '"aarch64' | head -30 | cut -c1-300
f=target/aarch64-switch-horizon/release/acnl-nx
if [ -f $f ]; then
  export PATH=$PATH:$DEVKITPRO/tools/bin
  nacptool --create "FallenLeaf" "defaultdotcfg" "v$(grep -o 'VERSION: &str = "[^"]*' "$R/src/main.rs" | cut -d'"' -f2)" /work/acnl.nacp && elf2nro $f /work/FallenLeaf.nro --nacp=/work/acnl.nacp --icon="$R/src/icon.jpg"
  ls -l /work/FallenLeaf.nro
  echo "game functions linked: $(aarch64-none-elf-nm $f | grep -cE ' [tT] (m0[0-9]{2}_)?f_[0-9A-F]+')"
  echo "tpidr_el0: $(aarch64-none-elf-objdump -d $f | grep -c tpidr_el0)"
  aarch64-none-elf-size $f
fi
