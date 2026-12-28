/* what went wrong, kept by means that need nothing that may be broken by then: no heap, no stdio, a file opened at the
   start. Tells a crash, the program giving up and a game that stopped, w/ where each thread was */
#include <stdarg.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <switch.h>
#define KEPT "/switch/acnl/falha.txt"
#define B4 "/switch/acnl/falha_anterior.txt"
extern char _start[], __rodata_start[];
static FsFile file; static int open_; static s64 at;
static Mutex lock;
static void say(const char *what, ...){
  static char text[512]; va_list all;
  if (!open_) return;
  mutexLock(&lock);
  va_start(all, what); int n = vsnprintf(text, sizeof text, what, all); va_end(all);
  if (n > (int)sizeof text - 1) n = sizeof text - 1;
  if (n > 0 && R_SUCCEEDED(fsFileWrite(&file, at, text, (u64)n, FsWriteOption_Flush))) at += n;
  mutexUnlock(&lock);
}
/* from the start of the program to the end of its code */
static u64 inside(u64 where){ u64 base = (u64)_start; return where >= base && where < (u64)__rodata_start ? where - base : 0; }

/* every thread there is */
enum { MOST = 48, WORDS = 40 };
static Thread *_Atomic all[MOST];
Result __real_threadCreate(Thread *t, ThreadFunc f, void *arg, void *stack, size_t size, int prio, int core);
Result __wrap_threadCreate(Thread *t, ThreadFunc f, void *arg, void *stack, size_t size, int prio, int core){
  Result rc = __real_threadCreate(t, f, arg, stack, size, prio, core);
  if (R_SUCCEEDED(rc)) for (int i = 0; i < MOST; i++){ Thread *none = NULL; if (atomic_compare_exchange_strong(&all[i], &none, t)) break; }
  return rc;
}
Result __real_threadClose(Thread *t);
Result __wrap_threadClose(Thread *t){
  for (int i = 0; i < MOST; i++){ Thread *it = t; if (atomic_compare_exchange_strong(&all[i], &it, NULL)) break; }
  return __real_threadClose(t);
}
/* the words on a stack that lead into the code */
static int trail(u64 sp, u64 *out, int most){
  MemoryInfo m; u32 p; int n = 0;
  if (R_FAILED(svcQueryMemory(&m, &p, sp)) || !(m.perm & Perm_R)) return 0;
  u64 end = m.addr + m.size; if (end - sp > 0x8000) end = sp + 0x8000;
  for (u64 a = (sp + 7) & ~7ull; a + 8 <= end && n < most; a += 8){ u64 v = inside(*(u64 *)a); if (v) out[n++] = v; }
  return n;
}
static void say_trail(const u64 *words, int n){
  for (int i = 0; i < n; i += 8){
    char line[160]; int k = 0;
    for (int j = i; j < n && j < i + 8; j++) k += snprintf(line + k, sizeof line - k, " %lx", words[j]);
    say("  %s\n", line);
  }
}
static struct { Handle handle; u64 pc, lr, sp; int n; u64 words[WORDS]; } seen[MOST + 1];
/* all are looked at first and told of after: one that's stopped may hold what writing needs */
static void everyone(Handle but){
  static ThreadContext c; int count = 0;
  for (int i = -1; i < MOST; i++){
    Thread *t = i < 0 ? NULL : atomic_load(&all[i]);
    Handle h = i < 0 ? envGetMainThreadHandle() : t ? t->handle : 0;
    if (!h || h == but || R_FAILED(svcSetThreadActivity(h, ThreadActivity_Paused))) continue;
    if (R_SUCCEEDED(svcGetThreadContext3(&c, h))){
      seen[count].handle = h; seen[count].pc = c.pc.x; seen[count].lr = c.lr; seen[count].sp = c.sp;
      seen[count].n = trail(c.sp, seen[count].words, WORDS); count++;
    }
    svcSetThreadActivity(h, ThreadActivity_Runnable);
  }
  for (int i = 0; i < count; i++){
    say("thread %x pc=%lx lr=%lx sp=%lx\n", seen[i].handle, inside(seen[i].pc) ? inside(seen[i].pc) : seen[i].pc, inside(seen[i].lr), seen[i].sp);
    say_trail(seen[i].words, seen[i].n);
  }
}

/* the game says it goes on once a frame */
static _Atomic u32 beat; static Thread looker; static UEvent leave; static int looks;
void nx_beat(void){ atomic_fetch_add(&beat, 1); }
static void look(void *none){
  (void)none; u32 last = 0; int still = 0, told = 0;
  while (R_FAILED(waitSingle(waiterForUEvent(&leave), 1000000000ull))){
    u32 now = atomic_load(&beat);
    if (now != last){ if (told) say("voltou depois de %d s\n", still); last = now; still = told = 0; continue; }
    if (++still == 12 && now && !told){ told = 1; say("PARADO ha 12 s, quadro %u\n", now); everyone(looker.handle); say("fim\n"); }
  }
}
void nx_black_begin(void){
  FsFileSystem *card = fsdevGetDeviceFileSystem("sdmc"); s64 size = 0;
  if (!card) return;
  if (R_SUCCEEDED(fsFsOpenFile(card, KEPT, FsOpenMode_Read, &file))){
    fsFileGetSize(&file, &size); fsFileClose(&file);
    /* (one w/ nothing to tell isn't kept) */
    if (size > 40){ fsFsDeleteFile(card, B4); fsFsRenameFile(card, KEPT, B4); } else fsFsDeleteFile(card, KEPT);
  }
  fsFsCreateFile(card, KEPT, 0, 0);
  open_ = R_SUCCEEDED(fsFsOpenFile(card, KEPT, FsOpenMode_Write | FsOpenMode_Append, &file));
  say("base %lx\n", (u64)_start);
  ueventCreate(&leave, false);
  if (R_SUCCEEDED(__real_threadCreate(&looker, look, NULL, NULL, 0x4000, 0x20, -2))){
    if (R_SUCCEEDED(threadStart(&looker))) looks = 1; else __real_threadClose(&looker);
  }
}
void nx_black_end(void){
  if (looks){ looks = 0; ueventSignal(&leave); threadWaitForExit(&looker); __real_threadClose(&looker); }
  if (open_){ open_ = 0; fsFileClose(&file); }
}
/* told by the handler in shim.c */
void nx_black_crash(ThreadExceptionDump *c){
  static _Atomic int once; static u64 words[WORDS];
  if (atomic_exchange(&once, 1)){ say("FALHA dentro da falha pc=%lx far=%lx\n", inside(c->pc.x), c->far.x); return; }
  Thread *me = threadGetSelf();
  say("FALHA desc=%x thread %x pc=%lx (%lx) lr=%lx far=%lx sp=%lx quadro %u\n", c->error_desc, me ? me->handle : 0, inside(c->pc.x), c->pc.x, inside(c->lr.x), c->far.x, c->sp.x, atomic_load(&beat));
  for (int i = 0; i < 29; i += 4) say("  x%d %lx %lx %lx %lx\n", i, c->cpu_gprs[i].x, i + 1 < 29 ? c->cpu_gprs[i + 1].x : 0, i + 2 < 29 ? c->cpu_gprs[i + 2].x : 0, i + 3 < 29 ? c->cpu_gprs[i + 3].x : 0);
  say_trail(words, trail(c->sp.x, words, WORDS));
  everyone(me ? me->handle : 0);
  say("fim\n");
}
/* the ways a program gives up that no handler sees */
static void gave_up(const char *how, u64 from, u64 code){
  static u64 words[WORDS]; u64 sp; __asm__("mov %0, sp" : "=r"(sp));
  say("DESISTIU %s de %lx, %lx, quadro %u\n", how, inside(from), code, atomic_load(&beat)); say_trail(words, trail(sp, words, WORDS));
}
void NX_NORETURN __real_abort(void);
void NX_NORETURN __wrap_abort(void){ gave_up("abort", (u64)__builtin_return_address(0), 0); __real_abort(); }
void NX_NORETURN __real_diagAbortWithResult(Result rc);
void NX_NORETURN __wrap_diagAbortWithResult(Result rc){ gave_up("diag", (u64)__builtin_return_address(0), rc); __real_diagAbortWithResult(rc); }
void NX_NORETURN __real___assert_func(const char *f, int l, const char *fn, const char *e);
void NX_NORETURN __wrap___assert_func(const char *f, int l, const char *fn, const char *e){ say("assert %s:%d %s: %s\n", f, l, fn ? fn : "", e); gave_up("assert", (u64)__builtin_return_address(0), 0); __real___assert_func(f, l, fn, e); }
void NX_NORETURN __real__exit(int code);
void NX_NORETURN __wrap__exit(int code){ if (code) gave_up("exit", (u64)__builtin_return_address(0), (u64)code); __real__exit(code); }
