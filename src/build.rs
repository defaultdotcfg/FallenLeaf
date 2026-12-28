fn main() {
    for f in ["/work/lib/libacnl.a", "/work/shim.o", "/work/gpumem.o", "/work/codes.o", "/work/emit_gm107.o", "/work/cores.o", "/work/black.o", "/work/st_context.o", "/work/egl_switch.o", "/work/lib/libdrm_acnl.a"] {
        println!("cargo:rerun-if-changed={f}");
    }
    println!("cargo:rustc-link-search=native=/work/lib");
    println!("cargo:rustc-link-lib=static=acnl");
    // newlib and libnx refer to each other
    for a in ["/work/shim.o", "/work/gpumem.o", "/work/codes.o", "/work/emit_gm107.o", "/work/cores.o", "/work/black.o", "/work/st_context.o", "/work/egl_switch.o", "-L/work/lib", "-Wl,--wrap=thrd_create", "-Wl,--wrap=threadCreate", "-Wl,--wrap=threadClose", "-Wl,--wrap=abort", "-Wl,--wrap=diagAbortWithResult", "-Wl,--wrap=__assert_func", "-Wl,--wrap=_exit", "-Wl,--wrap=cnd_timedwait", "-Wl,--wrap=util_queue_add_job", "-Wl,--wrap=_util_queue_fence_wait", "-Wl,--wrap=_mesa_glthread_finish", "-Wl,--wrap=_mesa_glthread_finish_before", "-Wl,--wrap=nwindowDequeueBuffer", "-Wl,--wrap=nvFenceWait", "-Wl,--wrap=nv50_ir_generate_code", "-Wl,--wrap=nvc0_screen_create", "-Wl,--wrap=st_get_program_binary_driver_sha1", "-L/opt/devkitpro/libnx/lib", "-L/opt/devkitpro/portlibs/switch/lib", "-Wl,--start-group", "-lEGL", "-lglapi", "-ldrm_acnl", "-lcurl", "-lz", "-lnx", "-lstdc++", "-lc", "-lm", "-lsysbase", "-lgcc", "-Wl,--end-group"] {
        println!("cargo:rustc-link-arg-bins={a}");
    }
}
