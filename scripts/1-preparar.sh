#!/bin/bash
# instala o Rust, baixa o zakuro na versão certa e aplica os remendos. Roda uma vez, dentro do container
set -e
R=$(cd "$(dirname "$0")/.." && pwd); W=/work
ZAKURO=${ZAKURO:-https://github.com/fearkov/zakuro}; COMMIT=14e5786904727f8438600741e6b74b65be5e9f42
mkdir -p $W/lib $W/t
if [ ! -f ~/.cargo/env ]; then
  cd /tmp; u=https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init
  curl -sSfO $u; curl -sSf $u.sha256 | awk '{print $1"  rustup-init"}' | sha256sum -c -
  chmod +x rustup-init; ./rustup-init -y -q --profile minimal --default-toolchain nightly -c rust-src
fi
. ~/.cargo/env
if [ ! -d $W/zakuro ]; then
  git init -q $W/zakuro; cd $W/zakuro
  git fetch -q --depth 1 "$ZAKURO" $COMMIT; git checkout -q FETCH_HEAD
  git apply "$R/patches/zakuro.patch"
  cp "$R/gl/gl.rs" crates/zakuro-gpu/src/raster/gl.rs; cp "$R/gl/image.rs" crates/zakuro-fs/src/image.rs
fi
cp "$R/scripts/aarch64-switch-horizon.json" $W/t/
# a libc do Rust erra o tamanho de alguns tipos no Switch
mkdir -p $W/app/src; cp "$R"/src/Cargo.{toml,lock} $W/app/; [ -f $W/app/src/main.rs ] || echo 'fn main(){}' > $W/app/src/main.rs
alvo="-Z build-std=std,panic_abort -Z json-target-spec --target $W/t/aarch64-switch-horizon.json --target x86_64-unknown-linux-gnu"
(cd $W/app; cargo +nightly fetch $alvo)
d=$(ls -d ~/.cargo/registry/src/*/libc-0.2.191) || { echo "a libc 0.2.191 nao veio: este Rust e de outra versao, veja o README"; exit 1; }
grep -q 'target_os = "horizon")))\] {' $d/src/unix/newlib/mod.rs || patch -s -d $d -p1 < "$R/patches/libc-newlib.patch"
echo "pronto: $(rustc +nightly -V)"
