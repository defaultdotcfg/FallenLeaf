/* the GPU's memory, apart from everything else's. libdrm_nouveau takes it from the heap and gives it back once a picture's
   been handed to the GPU, not once it's drawn: elsewhere the kernel keeps it for that long, here nothing does. The engine that
   copies may still be writing there, and what's being drawn may still read it: w/ its address gone by then the GPU faults and
   the system ends the program. So a freed block keeps its address, its handle and its contents for a while, all together, and
   nothing about it is written down inside it. */
#include <malloc.h>
#include <stdlib.h>
#include <string.h>
#include <switch.h>
typedef struct Block { struct Block *next; u8 *at; size_t size; u64 freed; unsigned after; bool marked; } Block;
/* what the driver wanted gone: an address of the GPU's, or a handle when there's no space */
typedef struct Gone { struct Gone *next; NvAddressSpace *space; iova_t at; NvMap map; u64 asked; } Gone;
#define BUCKETS 1024
#define MARK 0x5a
#define IDLE_MOST (160ul << 20)
/* the longest picture seen took the GPU 145 ms */
#define WAIT 500
static Block *used[BUCKETS], *idle, **idle_end = &idle;
static Gone *gone, **gone_end = &gone;
/* how many were asked for and how many are done, in that order */
static unsigned asked, done;
static size_t idle_size, live_size;
static unsigned late, reused, made;
static Mutex lock;
static unsigned bucket(const void *p){ return ((uintptr_t)p >> 12) % BUCKETS; }
static u64 now_ms(void){ return armTicksToNs(armGetSystemTick()) / 1000000; }
/* three spots of a block that's all done keep a mark, gone when something still wrote there */
static void spots(const Block *b, u8 *out[3]){ out[0] = b->at; out[1] = b->at + (b->size / 2 & ~63ul); out[2] = b->at + b->size - 64; }
static void mark(Block *b){
  u8 *at[3]; spots(b, at);
  for (int i = 0; i < 3; i++){ memset(at[i], MARK, 64); armDCacheFlush(at[i], 64); }
  b->marked = true;
}
static void check(Block *b){
  u8 *at[3]; spots(b, at);
  if (!b->marked) return;
  for (int i = 0; i < 3; i++){
    armDCacheFlush(at[i], 64);
    for (int k = 0; k < 64; k++) if (at[i][k] != MARK){ late++; return; }
  }
}
static void finish(NvAddressSpace *space, iova_t at, NvMap *map){ if (space) nvAddressSpaceUnmap(space, at); else nvMapClose(map); }
static void finish_first(void){
  Gone *g = gone;
  gone = g->next;
  if (!gone) gone_end = &gone;
  finish(g->space, g->at, &g->map);
  free(g); done++;
}
/* a few at a time, many at once would be seen */
static void sweep(void){
  u64 now = now_ms();
  for (int i = 0; i < 8 && gone && now - gone->asked >= WAIT; i++) finish_first();
  int n = 0;
  for (Block *b = idle; b && n < 8 && (int)(done - b->after) >= 0; b = b->next) if (!b->marked){ mark(b); n++; }
}
static bool later(NvAddressSpace *space, iova_t at, const NvMap *map){
  Gone *g = malloc(sizeof *g);
  if (!g) return false;
  *g = (Gone){ .space = space, .at = at, .asked = now_ms() };
  if (map) g->map = *map;
  mutexLock(&lock);
  *gone_end = g; gone_end = &g->next; asked++;
  sweep();
  mutexUnlock(&lock);
  return true;
}
/* these three are the driver's own calls */
Result gpu_unmap(NvAddressSpace *space, iova_t at){ return later(space, at, NULL) ? 0 : nvAddressSpaceUnmap(space, at); }
void gpu_map_close(NvMap *map){
  if (!map->has_init) return;
  if (!later(NULL, 0, map)){ nvMapClose(map); return; }
  map->has_init = false; map->cpu_addr = NULL;
}
void gpu_space_close(NvAddressSpace *space){
  mutexLock(&lock); while (gone) finish_first(); mutexUnlock(&lock);
  nvAddressSpaceClose(space);
}
static Block *leave(Block **from){
  Block *b = *from;
  *from = b->next;
  if (idle_end == &b->next) idle_end = from;
  idle_size -= b->size;
  while (gone && (int)(done - b->after) < 0) finish_first();
  check(b);
  return b;
}
static void give_back(void){ Block *old = leave(&idle); free(old->at); free(old); }
void *gpu_memalign(size_t align, size_t size){
  if (align != 0x1000) return memalign(align, size);
  size = (size + 0xfff) & ~0xffful;
  mutexLock(&lock);
  sweep();
  u64 now = now_ms();
  Block *b = NULL;
  /* oldest first */
  for (Block **p = &idle; *p && now - (*p)->freed >= WAIT; p = &(*p)->next)
    if ((*p)->size >= size && (*p)->size - size <= size / 8){ b = leave(p); reused++; break; }
  while (!b && idle && idle_size > IDLE_MOST && now - idle->freed >= WAIT) give_back();
  if (!b && (b = malloc(sizeof *b))){
    b->size = size;
    b->at = memalign(0x1000, size);
    /* short of memory: all that has waited goes back first, and the rest is waited for */
    while (!b->at && idle){
      u64 age = now_ms() - idle->freed;
      if (age < WAIT) svcSleepThread((s64)(WAIT - age) * 1000000);
      give_back(); b->at = memalign(0x1000, size);
    }
    if (!b->at){ free(b); b = NULL; }
    made++;
  }
  if (b){ Block **to = &used[bucket(b->at)]; b->next = *to; *to = b; live_size += b->size; }
  mutexUnlock(&lock);
  return b ? b->at : NULL;
}
void gpu_free(void *p){
  if (!p) return;
  mutexLock(&lock);
  for (Block **at = &used[bucket(p)]; *at; at = &(*at)->next)
    if ((*at)->at == p){
      Block *b = *at;
      *at = b->next;
      b->next = NULL; b->freed = now_ms(); b->after = asked; b->marked = false;
      *idle_end = b; idle_end = &b->next;
      idle_size += b->size; live_size -= b->size;
      mutexUnlock(&lock);
      return;
    }
  mutexUnlock(&lock);
  free(p);
}
/* MiB in use and waiting, blocks taken again and new ones, those written to after they were
   done with, and the addresses and handles kept for now */
void nx_gpu_memory(unsigned out[6]){ out[5] = asked - done; out[0] = live_size >> 20; out[1] = idle_size >> 20; out[2] = reused; out[3] = made; out[4] = late; }
/* the driver can hand out compiled programs, only it takes a disk cache for the sign that it may, and never fills in
   whose programs they are */
void *__real_nvc0_screen_create(void *device);
static void *a_disk_cache(void *screen){ static int none[64]; (void)screen; return none; }
void *__wrap_nvc0_screen_create(void *device){
  u8 *screen = __real_nvc0_screen_create(device);
  if (screen) *(void *(**)(void *))(screen + 272) = a_disk_cache;
  return screen;
}
void __wrap_st_get_program_binary_driver_sha1(void *ctx, u8 *sha1){ (void)ctx; memset(sha1, 0x24, 20); }
/* the official fast clock for loading, only till the game shows up */
void nx_loading(int on){ appletSetCpuBoostMode(on ? ApmCpuBoostMode_FastLoad : ApmCpuBoostMode_Normal); }
/* the thread that reads the game's files goes to a core of its own */
void nx_reader_core(void){ svcSetThreadCoreMask(CUR_THREAD_HANDLE, 1, 1u << 1); }
/* the system's own handheld setups: the GPU at 307 (what a program gets unasked), 384 or 460 MHz, the CPU at its usual
   1020 in all of them. The docked ones are left alone. Returns what the system said */
static const u32 SPEEDS[3] = { 0x00020003, 0x00020004, 0x92220008 };
static bool speeds_open;
unsigned nx_speed(unsigned which){
  if (which > 2) return 1;
  if (!speeds_open){ Result rc = apmInitialize(); if (R_FAILED(rc)) return rc; speeds_open = true; }
  return apmSetPerformanceConfiguration(ApmPerformanceMode_Normal, SPEEDS[which]);
}
/* back to what it was w/o this program */
void nx_speed_end(void){ if (!speeds_open) return; apmSetPerformanceConfiguration(ApmPerformanceMode_Normal, SPEEDS[0]); apmExit(); speeds_open = false; }
/* the setup in use, and what the GPU, the CPU and the memory run at in MHz: 0 when the system won't tell */
void nx_speeds(unsigned out[4]){
  static const PcvModuleId IDS[3] = { PcvModuleId_GPU, PcvModuleId_CpuBus, PcvModuleId_EMC };
  static const PcvModule OLD[3] = { PcvModule_GPU, PcvModule_CpuBus, PcvModule_EMC };
  memset(out, 0, 4 * sizeof *out);
  appletGetCurrentPerformanceConfiguration(&out[0]);
  bool now = hosversionAtLeast(8, 0, 0);
  if (R_FAILED(now ? clkrstInitialize() : pcvInitialize())) return;
  for (int i = 0; i < 3; i++){
    u32 hz = 0;
    if (now){
      ClkrstSession session;
      if (R_FAILED(clkrstOpenSession(&session, IDS[i], 3))) continue;
      if (R_FAILED(clkrstGetClockRate(&session, &hz))) hz = 0;
      clkrstCloseSession(&session);
    } else if (R_FAILED(pcvGetClockRate(OLD[i], &hz))) hz = 0;
    out[1 + i] = (hz + 500000) / 1000000;
  }
  if (now) clkrstExit(); else pcvExit();
}
