#!/bin/bash
# compila para o Switch o C que o 3dsrecomp gerou da sua cópia: 2-game.sh /work/jogo/code
SRC=$(cd "${1:?informe a pasta code gerada pelo 3dsrecomp}" && pwd) || exit 1
OUT=/work/obj; mkdir -p $OUT /work/lib; export SRC OUT PATH=$DEVKITPRO/devkitA64/bin:$PATH
one() { aarch64-none-elf-gcc -march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE -O2 -ffp-contract=off -fno-math-errno -ffunction-sections -w -D__SWITCH__ -I"$SRC" -I$DEVKITPRO/libnx/include -c "$1" -o $OUT/$(basename "${1%.c}").o || echo "FALHOU $1"; }
export -f one
rm -f $OUT/*.o /work/lib/libacnl.a
ls -S "$SRC"/*.c | xargs -P ${JOBS:-$(nproc)} -I{} bash -c 'one {}'
a=$(ls $OUT/*.o | wc -l); b=$(ls "$SRC"/*.c | wc -l); echo "$a de $b arquivos"
[ $a = $b ] || exit 1
aarch64-none-elf-ar rcs /work/lib/libacnl.a $OUT/*.o && ls -l /work/lib/libacnl.a
