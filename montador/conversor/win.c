/* conversor.exe : zig cc -target x86_64-windows-gnu -O2 -s win.c libconversor.a -o conversor.exe -Wl,--stack,8388608 -lntdll -luserenv -lws2_32 -ldbghelp -lunwind */
#include <stdlib.h>
#include <windows.h>
/* zig has no import library for these three: looked for in the system itself */
static FARPROC there(const char *n){ FARPROC f = GetProcAddress(LoadLibraryA("api-ms-win-core-synch-l1-2-0.dll"), n); if (!f) abort(); return f; }
BOOL WINAPI WaitOnAddress(volatile VOID *a, PVOID c, SIZE_T n, DWORD ms){ static BOOL (WINAPI *f)(volatile VOID *, PVOID, SIZE_T, DWORD); if (!f) f = (void *)there("WaitOnAddress"); return f(a, c, n, ms); }
VOID WINAPI WakeByAddressSingle(PVOID a){ static VOID (WINAPI *f)(PVOID); if (!f) f = (void *)there("WakeByAddressSingle"); f(a); }
VOID WINAPI WakeByAddressAll(PVOID a){ static VOID (WINAPI *f)(PVOID); if (!f) f = (void *)there("WakeByAddressAll"); f(a); }
int conversor_main(void);
/* a panic ends the program, so nothing ever unwinds to here */
__attribute__((weak)) unsigned long long _Unwind_GetTextRelBase(void *c){ (void)c; abort(); }
__attribute__((weak)) unsigned long long _Unwind_GetDataRelBase(void *c){ (void)c; abort(); }
int main(void){ return conversor_main(); }
