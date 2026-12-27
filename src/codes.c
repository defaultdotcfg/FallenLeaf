/* the GPU's own code for each shader, kept on the card
   the driver's "program binaries" still hold its middle language: every start it goes thru the whole compiler again,
   two seconds for a big vertex shader. here what goes into that compiler and what comes out are kept instead */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef __SWITCH__
#include <switch.h>
static uint64_t now_us(void){ return armTicksToNs(armGetSystemTick()) / 1000; }
#else
static uint64_t now_us(void){ return 0; }
#endif
typedef uint8_t u8_; typedef uint32_t u32_; typedef uint64_t u64_;

/* struct nv50_ir_prog_info, as this build of the driver has it */
enum { INFO = 3096, TYPE = 2, CODE = 24, CODE_SIZE = 32, TOKENS = 48, RELOCS = 56, FIXUPS = 64, SYMBOLS = 72, SYMBOL_COUNT = 80, IMMEDIATES = 2992, IMMEDIATE_TYPES = 3000, SLOTS = 3080, PRIVATE = 3088,
  USED = 8, USED_END = 48 }; /* registers, stack, sizes: these go with the code */
enum { COMPUTE = 5, RELOC = 20, RELOC_HEAD = 16, MAX_CODE = 1 << 20, MAX_FIXES = 1 << 16 };

int __real_nv50_ir_generate_code(void *info);
/* the only two that patch code later, by their number in the file */
void _ZN7nv50_irL11interpApplyEPKNS_10FixupEntryEPjRKNS_9FixupDataE(void);
void _ZN7nv50_irL8selpFlipEPKNS_10FixupEntryEPjRKNS_9FixupDataE(void);
/* onto the end of a file, by a thread that has the time (gpu/gl.rs) */
void nx_append(const char *file, const void *bytes, size_t size);
static void (*const PATCHES[2])(void) = { _ZN7nv50_irL11interpApplyEPKNS_10FixupEntryEPjRKNS_9FixupDataE, _ZN7nv50_irL8selpFlipEPKNS_10FixupEntryEPjRKNS_9FixupDataE };

typedef struct { u64_ key[2]; u32_ code, relocs, fixups, sum; } Head; /* then the info, the code, the relocs and the fixups */
typedef struct { u64_ patch; u32_ value, zero; } Fixup;
/* the file is one build of the compiler's only: app.sh gives the start of its library's sha256 */
#ifndef DRIVER
#define DRIVER "00000000"
#endif
static const char MAGIC[17] = "ACNL-2-" DRIVER "\n";

static char path[256];
static Head **table; static u32_ room, count;
static u32_ hits, misses, wrong, checked, varied; static u64_ spent;
static char told[200]; /* the first thing a check found */

static u32_ total(const Head *h){ return INFO + h->code + h->relocs * RELOC + h->fixups * 8; }
static void mix(u64_ h[2], const void *data, size_t size){
  const u8_ *p = data;
  for (; size >= 8; p += 8, size -= 8){ u64_ w; memcpy(&w, p, 8); h[0] = (h[0] ^ w) * 0x9E3779B97F4A7C15ull; h[0] ^= h[0] >> 29; h[1] = (h[1] + w) * 0xC2B2AE3D27D4EB4Full; h[1] ^= h[1] >> 31; }
  for (; size; p++, size--){ h[0] = (h[0] ^ *p) * 0x100000001B3ull; h[1] = (h[1] + *p) * 0xC2B2AE3D27D4EB4Full; h[1] ^= h[1] >> 31; }
}
static u32_ sum(const Head *h){ u64_ s[2] = { h->key[0], h->key[1] }; mix(s, &h->code, 12); mix(s, h + 1, total(h)); return (u32_)(s[0] ^ s[0] >> 32 ^ s[1]); }
static Head **slot(const u64_ key[2]){
  u32_ i = key[0] & (room - 1);
  while (table[i] && (table[i]->key[0] != key[0] || table[i]->key[1] != key[1])) i = (i + 1) & (room - 1);
  return &table[i];
}
static void keep(Head *h){
  if ((count + 1) * 2 > room){
    u32_ before = room; Head **old = table;
    Head **bigger = calloc(room ? room * 2 : 512, sizeof *bigger);
    if (!bigger) return;
    table = bigger; room = room ? room * 2 : 512;
    for (u32_ i = 0; i < before; i++) if (old[i]) *slot(old[i]->key) = old[i];
    free(old);
  }
  Head **at = slot(h->key);
  if (!*at){ *at = h; count++; }
}

/* `forget`: the last run didn't get past its first screens, nothing it was given is trusted */
void nx_codes_open(const char *file, int forget){
  snprintf(path, sizeof path, "%s", file);
  if (forget) remove(path);
  long good = 0, size = 0; u8_ *all = NULL;
  FILE *f = fopen(path, "rb");
  if (f){
    fseek(f, 0, SEEK_END); size = ftell(f); fseek(f, 0, SEEK_SET);
    all = size > 0 ? malloc(size) : NULL;
    if (all && fread(all, 1, size, f) != (size_t)size) size = 0;
    fclose(f);
  }
  if (all && size >= 16 && !memcmp(all, MAGIC, 16)){
    for (good = 16; size - good >= (long)sizeof(Head);){
      Head h; memcpy(&h, all + good, sizeof h);
      if (h.code > MAX_CODE || h.relocs > MAX_FIXES || h.fixups > MAX_FIXES || size - good - (long)sizeof h < (long)total(&h)) break;
      Head *own = malloc(sizeof h + total(&h));
      if (!own) break;
      memcpy(own, all + good, sizeof h + total(&h));
      if (sum(own) != h.sum){ free(own); break; }
      keep(own);
      good += sizeof h + total(&h);
    }
  }
  /* what's behind a record cut short would never be found */
  if (good != size || !good){
    f = fopen(path, "wb");
    if (f){ if (good) fwrite(all, 1, good, f); else fwrite(MAGIC, 1, 16, f); fclose(f); }
  }
  free(all);
}
const char *nx_codes_told(void){ return told; }
void nx_codes(unsigned out[6]){ out[5] = varied; out[0] = count; out[1] = hits; out[2] = misses; out[3] = wrong; out[4] = (unsigned)(spent / 1000); }

static int put_back(const Head *h, u8_ *info){
  const u8_ *from = (const u8_ *)(h + 1), *data = from + INFO;
  u8_ *code = malloc(h->code), *relocs = NULL, *fixups = NULL;
  if (h->relocs) relocs = malloc(RELOC_HEAD + h->relocs * RELOC);
  if (h->fixups) fixups = malloc(8 + h->fixups * sizeof(Fixup));
  if (!code || (h->relocs && !relocs) || (h->fixups && !fixups)){ free(code); free(relocs); free(fixups); return 0; }
  memcpy(code, data, h->code); data += h->code;
  if (relocs){ memset(relocs, 0, RELOC_HEAD); memcpy(relocs + 12, &h->relocs, 4); memcpy(relocs + RELOC_HEAD, data, h->relocs * RELOC); data += h->relocs * RELOC; }
  if (fixups){
    memset(fixups, 0, 8); memcpy(fixups, &h->fixups, 4);
    for (u32_ i = 0; i < h->fixups; i++, data += 8){
      u32_ which, value; memcpy(&which, data, 4); memcpy(&value, data + 4, 4);
      Fixup one = { (u64_)(uintptr_t)PATCHES[which & 1], value, 0 };
      memcpy(fixups + 8 + i * sizeof one, &one, sizeof one);
    }
  }
  void *tokens, *slots, *mine;
  memcpy(&tokens, info + TOKENS, 8); memcpy(&slots, info + SLOTS, 8); memcpy(&mine, info + PRIVATE, 8);
  memcpy(info, from, INFO);
  memcpy(info + TOKENS, &tokens, 8); memcpy(info + SLOTS, &slots, 8); memcpy(info + PRIVATE, &mine, 8);
  memcpy(info + CODE, &code, 8); memcpy(info + RELOCS, &relocs, 8); memcpy(info + FIXUPS, &fixups, 8);
  return 1;
}

/* none when there's something in it this doesn't know */
static Head *take(const u64_ key[2], const u8_ *info){
  u8_ *code, *relocs, *fixups; u32_ size;
  memcpy(&code, info + CODE, 8); memcpy(&size, info + CODE_SIZE, 4); memcpy(&relocs, info + RELOCS, 8); memcpy(&fixups, info + FIXUPS, 8);
  Head h; memset(&h, 0, sizeof h);
  h.key[0] = key[0]; h.key[1] = key[1]; h.code = size;
  if (relocs) memcpy(&h.relocs, relocs + 12, 4);
  if (fixups) memcpy(&h.fixups, fixups, 4);
  if (!code || !size || size > MAX_CODE || h.relocs > MAX_FIXES || h.fixups > MAX_FIXES) return NULL;
  Head *own = malloc(sizeof h + total(&h));
  if (!own) return NULL;
  *own = h;
  u8_ *to = (u8_ *)(own + 1);
  memcpy(to, info, INFO);
  static const int POINTERS[] = { CODE, TOKENS, RELOCS, FIXUPS, SYMBOLS, SYMBOL_COUNT, IMMEDIATES, IMMEDIATE_TYPES, SLOTS, PRIVATE }; /* the immediates are freed by the compiler itself */
  for (unsigned i = 0; i < sizeof POINTERS / sizeof *POINTERS; i++) memset(to + POINTERS[i], 0, 8);
  to += INFO;
  memcpy(to, code, size); to += size;
  if (h.relocs) memcpy(to, relocs + RELOC_HEAD, h.relocs * RELOC);
  for (u32_ i = 0; i < h.relocs; i++) memset(to + i * RELOC + 13, 0, 3); /* never written by the compiler: whatever malloc had there */
  to += h.relocs * RELOC;
  for (u32_ i = 0; i < h.fixups; i++, to += 8){
    Fixup one; memcpy(&one, fixups + 8 + i * sizeof one, sizeof one);
    u32_ which = one.patch == (u64_)(uintptr_t)PATCHES[0] ? 0 : one.patch == (u64_)(uintptr_t)PATCHES[1] ? 1 : 2;
    if (which == 2){ free(own); return NULL; }
    memcpy(to, &which, 4); memcpy(to + 4, &one.value, 4);
  }
  own->sum = sum(own);
  return own;
}

/* the same request compiled twice needn't give the same bytes: the compiler has sets ordered by address. what it's asked
   is all in the key and which compiler it is in the file's first line, so only what the rest of the driver sees of a
   shader (its inputs, outputs and properties) has to be the same. 0: it isn't */
static int agrees(const Head *had, const Head *again){
  const u8_ *a = (const u8_ *)(had + 1), *b = (const u8_ *)(again + 1);
  u32_ at = 0, size = total(had) < total(again) ? total(had) : total(again), many = 0, first = size;
  int same = 1;
  for (; at < size; at++) if (a[at] != b[at]){
    if (!many++) first = at;
    if (at < INFO && (at < USED || at >= USED_END)){ if (same) first = at; same = 0; }
  }
  if (!told[0] || !same)
    snprintf(told, sizeof told, "%s: tipo %u, codigo %u e %u, relocacoes %u e %u, ajustes %u e %u, %u bytes diferentes, o primeiro em %u",
      same ? "compilado diferente, interface igual" : "INTERFACE DIFERENTE", a[TYPE], had->code, again->code, had->relocs, again->relocs, had->fixups, again->fixups, many, first);
  return same;
}

int __wrap_nv50_ir_generate_code(void *what){
  u8_ *info = what;
  const u32_ *tokens; memcpy(&tokens, info + TOKENS, 8);
  if (!path[0] || info[TYPE] == COMPUTE || info[40] || !tokens) return __real_nv50_ir_generate_code(info);
  u64_ start = now_us(), key[2] = { 0x243F6A8885A308D3ull, 0x13198A2E03707344ull };
  u8_ asked[INFO]; memcpy(asked, info, INFO);
  memset(asked + TOKENS, 0, 8); memset(asked + SLOTS, 0, 8); memset(asked + PRIVATE, 0, 8);
  mix(key, asked, INFO);
  /* TGSI: the first word has the header's length and the body's */
  mix(key, tokens, ((tokens[0] & 0xFF) + (tokens[0] >> 8)) * 4);
  const Head *had = room ? *slot(key) : NULL;
  /* the first few small ones are compiled all the same: when they don't agree, nothing kept is used */
  if (had && had->code < 4096 && checked < 4){
    checked++;
    int result = __real_nv50_ir_generate_code(info);
    Head *again = result ? NULL : take(key, info);
    if (!again || (again->sum != had->sum && !agrees(had, again))){ wrong++; remove(path); path[0] = 0; }
    else if (again->sum != had->sum) varied++;
    free(again);
    spent += now_us() - start;
    return result;
  }
  if (had && put_back(had, info)){ hits++; spent += now_us() - start; return 0; }
  int result = __real_nv50_ir_generate_code(info);
  spent += now_us() - start;
  misses++;
  if (result) return result;
  Head *own = take(key, info);
  if (!own){ wrong++; return 0; }
  nx_append(path, own, sizeof *own + total(own));
  keep(own);
  return 0;
}
