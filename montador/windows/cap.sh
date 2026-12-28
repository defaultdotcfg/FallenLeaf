#!/bin/bash
# links as ever, and keeps what the link was made of
D=/work/flm/in; rm -rf $D; mkdir -p $D; : > $D/args
for a in "$@"; do
  case "$a" in @*) f=${a#@}; cp "$f" $D/rsp; a=@$D/rsp;; /tmp/rustc*|*.rcgu.o) [ -f "$a" ] && { cp "$a" $D/; a=$D/${a##*/}; };; esac
  printf '%s\n' "$a" >> $D/args
done
exec aarch64-none-elf-gcc "$@" -Wl,-Map=/work/flm/map.txt
