# in acnl-nx: the staticlib and the linux program; linked in fl-llvm by its clang
. ~/.cargo/env; cd /work/conv; rm -rf 3dsrecomp; mkdir 3dsrecomp; git -C /root/.cargo/git/db/3dsrecomp-27387cfb22fa8170 archive df82e6e | tar x -C 3dsrecomp; rm -f 3dsrecomp/rust-toolchain.toml; find 3dsrecomp -type f -exec touch {} +
sed -i '/0x0004_000E => return error/d' 3dsrecomp/src/rom.rs; cd conversor
cargo +nightly build --release --bin conversor 2>&1 | tail -1 &
RUSTFLAGS="-L/work/conv/lib/wasm32-wasip1 -C target-feature=+bulk-memory" cargo +nightly rustc --release --lib --crate-type staticlib -Z build-std=std,panic_abort --target wasm32-wasip1 --target-dir /work/conv/tw 2>&1 | tail -1; wait
