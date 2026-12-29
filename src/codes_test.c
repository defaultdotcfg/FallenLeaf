#include <unistd.h>
#include "app/codes.c"
#include <assert.h>
void _ZN7nv50_irL11interpApplyEPKNS_10FixupEntryEPjRKNS_9FixupDataE(void){}
void _ZN7nv50_irL8selpFlipEPKNS_10FixupEntryEPjRKNS_9FixupDataE(void){}
static int real, odd;
void nx_append(const char *file, const void *bytes, size_t size){ FILE *f = fopen(file, "ab"); assert(f); fwrite(bytes, 1, size, f); fclose(f); }
int __real_nv50_ir_generate_code(void *what){
  u8_ *info = what; real++; const u32_ *t; memcpy(&t, info + TOKENS, 8); u32_ n = 16 + (t[1] % 97) * 8;
  u8_ *code = malloc(n); for (u32_ i = 0; i < n; i++) code[i] = t[1] * 7 + i; memcpy(info + CODE, &code, 8); memcpy(info + CODE_SIZE, &n, 4);
  info[8] = 9 + odd; { void *junk = &real + real; memcpy(info + IMMEDIATES, &junk, 8); } info[1060] ^= 0x55; info[3010] = t[1];
  u32_ r = t[1] % 4; if (r){ u8_ *p = calloc(1, 16 + 20 * 8); memcpy(p + 12, &r, 4); for (u32_ i = 0; i < r * 20; i++) p[16 + i] = i + t[1]; memcpy(info + RELOCS, &p, 8); }
  u32_ x = t[1] % 3; if (x){ u8_ *p = calloc(1, 8 + 16 * 8); memcpy(p, &x, 4); for (u32_ i = 0; i < x; i++){ Fixup o = { (uintptr_t)PATCHES[i & 1], t[1] + i, 0 }; memcpy(p + 8 + 16 * i, &o, 16); } memcpy(info + FIXUPS, &p, 8); }
  void *s = malloc(8); memcpy(info + SYMBOLS, &s, 8); return t[1] == 13 ? -3 : 0;
}
static void same(int seed, int lazy){
  u32_ t[4] = { 2 | 2 << 8, seed, 5, 6 }; u8_ a[INFO] = {0}, b[INFO]; u32_ *p = t; void *slots = (void *)0x1234; a[TYPE] = 1; a[2020] = seed;
  memcpy(a + TOKENS, &p, 8); memcpy(a + SLOTS, &slots, 8); memcpy(b, a, INFO);
  int before = real; int rb = __wrap_nv50_ir_generate_code(b); assert((real == before) == lazy);
  int ra = __real_nv50_ir_generate_code(a); real--; assert(ra == rb); if (ra) return;
  u8_ *x, *y; u32_ n; memcpy(&n, a + CODE_SIZE, 4); memcpy(&x, a + CODE, 8); memcpy(&y, b + CODE, 8); assert(!memcmp(x, y, n));
  memcpy(&x, a + RELOCS, 8); memcpy(&y, b + RELOCS, 8); assert(!x == !y); if (x){ memcpy(&n, x + 12, 4); assert(!memcmp(x, y, 16 + 20 * n)); }
  memcpy(&x, a + FIXUPS, 8); memcpy(&y, b + FIXUPS, 8); assert(!x == !y); if (x){ memcpy(&n, x, 4); assert(!memcmp(x, y, 8 + 16 * n)); }
  static const int P[] = { CODE, RELOCS, FIXUPS, SYMBOLS, IMMEDIATES }; for (int i = 0; i < 5; i++){ memset(a + P[i], 0, 8); memset(b + P[i], 0, 8); } assert(!memcmp(a, b, INFO));
}
static void fresh(void){ checked = 4; free(table); table = 0; room = count = 0; }
int main(void){
  const char *file = "/tmp/codes.bin"; remove(file);
  checked = 4; nx_codes_open(file, 0); for (int i = 0; i < 700; i++) same(i, 0); for (int i = 0; i < 700; i++) if (i != 13) same(i, 1);
  fresh(); nx_codes_open(file, 0); assert(count == 699); for (int i = 0; i < 700; i++) if (i != 13) same(i, 1);
  /* cut short */
  FILE *f = fopen(file, "rb"); fseek(f, 0, SEEK_END); long n = ftell(f); fclose(f); assert(!truncate(file, n - 5));
  fresh(); nx_codes_open(file, 0); assert(count == 698); same(699, 0); fresh(); nx_codes_open(file, 0); assert(count == 699); same(699, 1);
  /* a wrong byte half way: from there on made anew */
  f = fopen(file, "r+b"); fseek(f, n / 2, SEEK_SET); int c = fgetc(f); fseek(f, n / 2, SEEK_SET); fputc(c ^ 1, f); fclose(f);
  fresh(); nx_codes_open(file, 0); assert(count > 300 && count < 400); same(0, 1); same(600, 0);
  fresh(); nx_codes_open(file, 1); assert(count == 0); same(1, 0); same(1, 1); assert(!wrong);
  for (int i = 2; i < 10; i++) same(i, 0); checked = 0; for (int i = 2; i < 6; i++) same(i, 0); assert(!wrong && checked == 4); same(6, 1);
  checked = 0; odd = 1; same(7, 0); assert(wrong == 1 && !path[0]); same(8, 0); same(8, 0); assert(!fopen(file, "rb")); puts("codes ok"); return 0;
}
