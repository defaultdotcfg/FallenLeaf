export LD_LIBRARY_PATH=/work/conv/lib64; . ~/.cargo/env; cd /work/conv/conversor; export PATH=/work/conv/bin:$PATH; x86_64-w64-mingw32-dlltool --version 2>&1 | head -2
cargo +nightly rustc -j4 --release --lib --crate-type staticlib -Z build-std=std,panic_abort --target x86_64-pc-windows-gnu --target-dir /work/conv/tz -- --print native-static-libs 2>&1 | grep -vE "^ *Compiling" | tail -15
