/* the GL driver on a core of its own
   Mesa can take the calls down and have a thread of its own carry them out (its "glthread"), only nothing turns that on
   here: preparing the draws took 25 of a picture's 33 ms on the one core the game runs on too */
#include <stdatomic.h>
#include <pthread.h>
#include <threads.h>
#include <stdio.h>
#include <switch.h>
#include <EGL/egl.h>

/* struct gl_context, as this build of the driver has it */
enum { API = 8, DISPATCH = 64, OFFLOADED = 0xF0, DIRECT = 0xF4, SYNCS = 0xF8, ENABLED = 256, SET_BACKGROUND = 0x10000 + 2384 };
void _mesa_glthread_init(void *ctx);
void _mesa_glthread_finish(void *ctx);
void st_set_background_context(void *ctx, void *queue);
void *_glapi_get_context(void);
void _glapi_set_dispatch(void *table);
/* the table the driver's thread takes the calls from, and glPassThrough's place in it */
enum { SERVER_TABLE = 72, PASS_THROUGH = 1592 };
void _mesa_glthread_flush_batch(void *ctx);
void _mesa_marshal_PassThrough(float token);
u32 switch_swap_buffers(void *driver, void *display, void *surface);
static u8 *context;
static void *shown;
static _Atomic u64 busy;
static Thread *_Atomic driver;

/* first thing on the new thread: off the core the game is on */
static void settle(void *ctx, void *queue){ (void)ctx; (void)queue; svcSetThreadCoreMask(CUR_THREAD_HANDLE, 2, 1u << 2); atomic_store(&driver, threadGetSelf()); }

/* the driver was built w/ other numbers for C11's thread results than this C library has: 0 is success to it and 4 a wait
   that ran out, here 4 is success. Told 4 it took its thread for not made and freed what the thread was reading */
enum { DRIVER_SUCCESS = 0, DRIVER_ERROR = 2, DRIVER_TIMED_OUT = 4 };
int __real_cnd_timedwait(cnd_t *cond, mtx_t *mutex, const struct timespec *until);
int __wrap_cnd_timedwait(cnd_t *cond, mtx_t *mutex, const struct timespec *until){
  int is = __real_cnd_timedwait(cond, mutex, until);
  return is == thrd_success ? DRIVER_SUCCESS : is == thrd_timedout ? DRIVER_TIMED_OUT : DRIVER_ERROR;
}
/* the driver's threads compile shaders, which goes deep */
int __wrap_thrd_create(thrd_t *thread, thrd_start_t entry, void *arg){
  pthread_attr_t how; pthread_t made;
  pthread_attr_init(&how);
  pthread_attr_setstacksize(&how, 4 << 20);
  int bad = pthread_create(&made, &how, (void *(*)(void *))(void *)entry, arg);
  pthread_attr_destroy(&how);
  if (!bad) *thread = (thrd_t)made;
  return bad ? DRIVER_ERROR : DRIVER_SUCCESS;
}

/* the picture goes up from the thread that drew it, in its turn among the calls: nobody waits for the drawing to be done.
   glPassThrough does nothing in this kind of context, the driver hands it over like any other call */
/* the GPU's clocks (gpu/gl.rs): the token says which ended b4 this picture, so they're never asked b4 their turn, and one
   that has no answer yet is asked again next time */
extern _Atomic u32 nx_gpu_asked[8], nx_gpu_told[8], nx_gpu_fresh;
void _mesa_GetQueryObjectuiv(unsigned id, unsigned what, unsigned *out);
/* thousandths of a ns in one of the GPU's: its clock isn't the console's, measured once at the start (main.rs) */
_Atomic u32 nx_gpu_scale = 1000;
static void read_clocks(u32 ended){
  static u32 waiting;
  waiting |= ended;
  for (int i = 0; i < 8; i++){
    if (!(waiting >> i & 1)) continue;
    unsigned id = atomic_load(&nx_gpu_asked[i]), ready = 0, ns = 0;
    _mesa_GetQueryObjectuiv(id, 0x8867 /* GL_QUERY_RESULT_AVAILABLE */, &ready);
    if (!ready) continue;
    _mesa_GetQueryObjectuiv(id, 0x8866 /* GL_QUERY_RESULT */, &ns);
    atomic_store(&nx_gpu_told[i], ns > 1000000000u ? UINT32_MAX : (u32)((u64)ns * atomic_load(&nx_gpu_scale) / 1000) + 1);
    waiting &= ~(1u << i);
  }
}
static void swap_here(float token){
  read_clocks((u32)token);
  switch_swap_buffers(NULL, NULL, shown);
  u64 ticks = 0;
  /* (25 is the newer systems' number for it) */
  if (R_SUCCEEDED(svcGetInfo(&ticks, 25, CUR_THREAD_HANDLE, UINT64_MAX)) || R_SUCCEEDED(svcGetInfo(&ticks, 0xF0000002, CUR_THREAD_HANDLE, UINT64_MAX))) atomic_store(&busy, ticks);
}
/* 0 when the driver has no thread of its own */
int nx_gl_swap_there(void *surface){
  if (!context) return 0;
  shown = surface;
  _mesa_marshal_PassThrough((float)atomic_exchange(&nx_gpu_fresh, 0));
  _mesa_glthread_flush_batch(context);
  return 1;
}

/* w/ the context current; 1 when the driver has its thread, 0 when it goes on as b4 */
int nx_gl_own_core(void){
  u8 *ctx = _glapi_get_context();
  if (!ctx || *(u32 *)(ctx + API) != 3 || ctx[ENABLED]) return 0;
  void **hook = (void **)(ctx + SET_BACKGROUND);
  if (*hook != (void *)st_set_background_context) return 0;
  *hook = (void *)settle;
  _mesa_glthread_init(ctx);
  if (!ctx[ENABLED]) return 0;
  _glapi_set_dispatch(*(void **)(ctx + DISPATCH));
  *(void **)(*(u8 **)(ctx + SERVER_TABLE) + PASS_THROUGH) = (void *)swap_here;
  context = ctx;
  return 1;
}
/* everything called so far carried out, what isn't a GL call may touch the context then */
void nx_gl_settle(void){ if (context) _mesa_glthread_finish(context); }
/* the thread gone, the calls carried out where they're made again: b4 the program ends, or it would outlive it */
void _mesa_glthread_destroy(void *ctx);
void nx_gl_one_core(void){ if (context) _mesa_glthread_destroy(context); context = NULL; }
/* how long who waits for what, only timed: the calls go on as they are */
enum { FULL, DRAIN, WINDOW, GPU_DRIVER, GPU_GAME, KINDS };
static _Atomic u32 times[KINDS]; static _Atomic u64 ticks_in[KINDS], longest;
static void waited(int kind, u64 start, int always){
  u64 took = armGetSystemTick() - start;
  atomic_fetch_add(&ticks_in[kind], took);
  /* 50 us */
  if (always || took > 960) atomic_fetch_add(&times[kind], 1);
  if (kind == WINDOW && took > atomic_load(&longest)) atomic_store(&longest, took);
}
/* the queue between the two threads, its jobs and how many go in */
enum { QUEUE = 0x50, QUEUED = 92, MOST = 104, GLTHREAD_END = 0x10000 + 0x50 + 648 };
/* the driver tells that a batch is done w/ a plain write, and the game's thread looks at it w/ a plain read: right on a
   PC, only this processor may show the word b4 what the batch wrote. The game's thread then saw old lists of the GPU's
   buffers and let go of one twice. All a batch wrote is out b4 the word is, and nothing's read b4 the word was */
static void (*_Atomic carry_out)(void *, int);
static void carry_out_and_tell(void *job, int thread){
  atomic_load(&carry_out)(job, thread);
  atomic_thread_fence(memory_order_seq_cst);
}
void __real_util_queue_add_job(void *queue, void *job, void *fence, void *run, void *cleanup, size_t size);
void __wrap_util_queue_add_job(void *queue, void *job, void *fence, void *run, void *cleanup, size_t size){
  int full = context && (u8 *)queue == context + QUEUE && *(volatile u32 *)((u8 *)queue + QUEUED) == *(volatile u32 *)((u8 *)queue + MOST);
  u64 start = armGetSystemTick();
  /* (the context's own queue only ever carries batches out) */
  if (context && (u8 *)queue == context + QUEUE){ atomic_store(&carry_out, (void (*)(void *, int))run); run = (void *)carry_out_and_tell; }
  __real_util_queue_add_job(queue, job, fence, run, cleanup, size);
  if (full) waited(FULL, start, 1);
}
void __real__util_queue_fence_wait(void *fence);
void __wrap__util_queue_fence_wait(void *fence){
  u64 start = armGetSystemTick();
  __real__util_queue_fence_wait(fence);
  if (context && (u8 *)fence > context && (u8 *)fence < context + GLTHREAD_END) waited(DRAIN, start, 1);
}
/* its batches, the last one handed over and where each one's word is */
enum { BATCHES = 0x108, BATCH = 0x2038, LAST = 0x10050 + 640, TOLD = 32 };
static void see_the_last(void *ctx){
  if (!context || ctx != context) return;
  u8 *fence = context + BATCHES + (size_t)*(int *)(context + LAST) * BATCH;
  if (!atomic_load_explicit((_Atomic int *)(fence + TOLD), memory_order_acquire)) __wrap__util_queue_fence_wait(fence);
  atomic_thread_fence(memory_order_seq_cst);
}
void __real__mesa_glthread_finish(void *ctx);
void __wrap__mesa_glthread_finish(void *ctx){ see_the_last(ctx); __real__mesa_glthread_finish(ctx); }
void __real__mesa_glthread_finish_before(void *ctx, const char *what);
void __wrap__mesa_glthread_finish_before(void *ctx, const char *what){ see_the_last(ctx); __real__mesa_glthread_finish_before(ctx, what); }
Result __real_nwindowDequeueBuffer(NWindow *window, s32 *slot, NvMultiFence *fence);
Result __wrap_nwindowDequeueBuffer(NWindow *window, s32 *slot, NvMultiFence *fence){
  u64 start = armGetSystemTick();
  Result rc = __real_nwindowDequeueBuffer(window, slot, fence);
  waited(WINDOW, start, 0);
  return rc;
}
Result __real_nvFenceWait(NvFence *fence, s32 timeout);
Result __wrap_nvFenceWait(NvFence *fence, s32 timeout){
  u64 start = armGetSystemTick();
  Result rc = __real_nvFenceWait(fence, timeout);
  waited(threadGetSelf() == atomic_load(&driver) ? GPU_DRIVER : GPU_GAME, start, 0);
  return rc;
}
/* times and us since the last call: full, drain, window and its longest, GPU on the driver's thread and on the game's */
void nx_waits(unsigned out[11]){
  static const int AT[KINDS] = { 0, 2, 4, 7, 9 };
  for (int i = 0; i < KINDS; i++){ out[AT[i]] = atomic_exchange(&times[i], 0); out[AT[i] + 1] = armTicksToNs(atomic_exchange(&ticks_in[i], 0)) / 1000; }
  out[6] = armTicksToNs(atomic_exchange(&longest, 0)) / 1000;
}
/* batches' worth handed over, done here while waiting, and the waits */
void nx_gl_handed(unsigned out[4]){
  static u64 before;
  u64 now = atomic_load(&busy);
  out[0] = out[1] = out[2] = 0;
  /* and the ms its thread worked */
  out[3] = (unsigned)((now - before) * 10 / 192000); before = now;
  if (!context) return;
  out[0] = atomic_exchange((_Atomic unsigned *)(context + OFFLOADED), 0);
  out[1] = atomic_exchange((_Atomic unsigned *)(context + DIRECT), 0);
  out[2] = atomic_exchange((_Atomic unsigned *)(context + SYNCS), 0);
}
