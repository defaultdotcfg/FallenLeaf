/* gpumem.c on a PC, against a driver and a GPU made up here: cc -I. -fsanitize=address,undefined gpumem_test.c */
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef uint64_t u64; typedef uint32_t u32; typedef uint8_t u8; typedef int64_t s64; typedef u32 Result; typedef u64 iova_t; typedef int Mutex;
typedef struct { int x; } NvAddressSpace; typedef struct { u32 handle, id, size; void *cpu_addr; int kind; bool has_init, is_cpu_cacheable; } NvMap;
static u64 now; static int locked;
static void mutexLock(Mutex *m){ (void)m; assert(!locked); locked = 1; } static void mutexUnlock(Mutex *m){ (void)m; locked = 0; }
static u64 armGetSystemTick(void){ return now; } static u64 armTicksToNs(u64 t){ return t * 1000000; }
static void armDCacheFlush(void *p, size_t n){ (void)p; (void)n; }
static void svcSleepThread(s64 ns){ now += (u64)ns / 1000000; }
#define MANY 40000
static struct { u64 freed; u8 *cpu; int mapped, open; } all[MANY]; static NvAddressSpace space; static long unmaps, closes; static int early;
static Result nvAddressSpaceUnmap(NvAddressSpace *s, iova_t at){ assert(s == &space && all[at].mapped); if (!early) assert(now - all[at].freed >= 500); all[at].mapped = 0; unmaps++; return 0; }
static void nvMapClose(NvMap *m){ assert(m->has_init && all[m->handle].open && !all[m->handle].mapped && all[m->handle].cpu == m->cpu_addr); all[m->handle].open = 0; closes++; }
static void nvAddressSpaceClose(NvAddressSpace *s){ (void)s; for (int i = 0; i < MANY; i++) assert(!all[i].mapped && !all[i].open); }
static size_t room = (size_t)-1, taken; static long refused;
static void *sys_memalign(size_t a, size_t n){ if (a == 0x1000 && taken + n > room){ refused++; return NULL; } if (a == 0x1000) taken += n; return aligned_alloc(a, n); }
#define memalign sys_memalign
#include "part.h"
int main(void){
  static struct { NvMap map; int id; size_t size; } have[400]; static u8 seen[MANY]; int next = 0; srand(7);
  for (int round = 0; round < 38000; round++){
    now += (u64)(rand() % 12); int k = rand() % 400;
    if (have[k].map.has_init){
      int id = have[k].id; void *at = have[k].map.cpu_addr; all[id].freed = now;
      gpu_unmap(&space, (iova_t)id); gpu_map_close(&have[k].map); assert(!have[k].map.has_init);
      assert(all[id].mapped && all[id].open); seen[id] = ((u8 *)at)[100];
      gpu_free(at); assert(((u8 *)at)[0] == (u8)id && ((u8 *)at)[100] == seen[id]);   /* what's being read is whole */
    } else {
      size_t size = 0x1000ul << rand() % 6; u8 *at = gpu_memalign(0x1000, size); assert(at);
      for (int i = 0; i < next; i++) if (all[i].cpu == at) assert(!all[i].mapped && !all[i].open);   /* nobody else's any more */
      memset(at, (u8)next, size); all[next].cpu = at; all[next].mapped = all[next].open = 1;
      have[k].map = (NvMap){ (u32)next, 0, (u32)size, at, 0, true, false }; have[k].id = next++;
    }
  }
  unsigned out[6]; nx_gpu_memory(out); printf("feitos %d, desfeitos %ld e %ld, reaproveitados %u, novos %u, atrasadas %u, segurados %u\n", next, unmaps, closes, out[2], out[3], out[4], out[5]);
  assert(out[4] == 0 && out[2] > 1000 && unmaps > next / 2);
  /* short of memory it waits instead of failing */
  for (int k = 0; k < 400; k++) if (have[k].map.has_init){ void *at = have[k].map.cpu_addr; all[have[k].id].freed = now; gpu_unmap(&space, (iova_t)have[k].id); gpu_map_close(&have[k].map); gpu_free(at); }
  room = taken; u64 b4 = now; void *big = gpu_memalign(0x1000, 0x400000); assert(!big && refused && now - b4 == 500);
  early = 1; gpu_space_close(&space); puts("tudo certo"); return 0;
}
