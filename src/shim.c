#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <poll.h>
#include <errno.h>
#include <sys/socket.h>
#include <sys/ioctl.h>
#include <sys/filio.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <arpa/inet.h>
#include <switch.h>
#include <sys/iosupport.h>
#include <EGL/egl.h>
/* once the text console is closed, whatever still prints goes nowhere */
static ssize_t nul_write(struct _reent *r, void *fd, const char *p, size_t len){ (void)r; (void)fd; (void)p; return (ssize_t)len; }
static const devoptab_t nul_device = { .name = "nul", .write_r = nul_write };
static PadState pad;
static int picture;
void nx_mark(const char *what);
/* the console's own time, for a file's name */
#include <time.h>
void nx_stamp(char *out, size_t size){ time_t now = time(NULL); struct tm t; localtime_r(&now, &t); strftime(out, size, "%Y-%m-%d_%H-%M-%S", &t); }
/* the console's local time in seconds as it is right now, 0 when it can't be had: time() goes on from what it was at the start */
long long nx_clock(void){
  u64 now; TimeCalendarTime t; TimeCalendarAdditionalInfo more;
  if (R_FAILED(timeGetCurrentTime(TimeType_Default, &now)) || R_FAILED(timeToCalendarTimeWithMyRule(now, &t, &more))) return 0;
  return (long long)now + more.offset;
}
void nx_begin(void){ consoleInit(NULL); padConfigureInput(1, HidNpadStyleSet_NpadStandard); padInitializeDefault(&pad); hidInitializeTouchScreen(); }
void nx_show(void){ if (picture) return; fflush(stdout); consoleUpdate(NULL); }
/* 1 while the system isn't closing the program, reads the controls */
void nx_beat(void); void nx_black_begin(void); void nx_black_end(void); void nx_black_crash(ThreadExceptionDump *c);
int nx_alive(void){ nx_beat(); if (!appletMainLoop()) return 0; padUpdate(&pad); return 1; }
/* what's held, both sticks and the first finger on the panel (1280x720), -1 when none */
void nx_input(u64 *held, s32 sticks[4], s32 finger[2]){
  *held = padGetButtons(&pad);
  HidAnalogStickState l = padGetStickPos(&pad, 0), r = padGetStickPos(&pad, 1);
  sticks[0] = l.x; sticks[1] = l.y; sticks[2] = r.x; sticks[3] = r.y;
  HidTouchScreenState t = {0};
  finger[0] = finger[1] = -1;
  if (hidGetTouchScreenStates(&t, 1) && t.count > 0) { finger[0] = t.touches[0].x; finger[1] = t.touches[0].y; }
}
/* amiibo: the right Joy-Con's and the Pro Controller's readers, only while the game asks
   fills out (uid 7, model 7, date 4, writes 2, version 1, 1 unused, area size 2) and returns 1 w/ a tag in range
   the tag is only ever read */
static int nfc_up, nfc_count, nfc_have;
static NfcDeviceHandle nfc_devices[9];
static u8 nfc_tag[24];
static void nfc_fail(const char *step, Result rc){ static int said; if (said++ < 5){ char why[64]; snprintf(why, sizeof why, "NFC falhou em %s: 0x%x", step, rc); nx_mark(why); } }
int nx_amiibo(int wanted, u8 out[24]){
  Result rc;
  if (!wanted){
    if (nfc_up) for (int i = 0; i < nfc_count; i++){ nfpUnmount(&nfc_devices[i]); nfpStopDetection(&nfc_devices[i]); }
    nfc_have = 0;
    return 0;
  }
  if (!nfc_up){
    if (R_FAILED(rc = nfpInitialize(NfpServiceType_User))){ nfc_fail("iniciar", rc); return 0; }
    nfc_up = 1;
  }
  s32 n = 0;
  if (R_FAILED(rc = nfpListDevices(&n, nfc_devices, 9))){ nfc_fail("listar", rc); nfc_count = 0; return 0; }
  nfc_count = n;
  int present = 0;
  for (int i = 0; i < nfc_count; i++){
    NfcDeviceHandle *h = &nfc_devices[i];
    NfpDeviceState state;
    if (R_FAILED(nfpGetDeviceState(h, &state))) continue;
    if (state == NfpDeviceState_Initialized){ if (R_FAILED(rc = nfpStartDetection(h))) nfc_fail("procurar", rc); }
    else if (state == NfpDeviceState_TagRemoved){ nfpUnmount(h); nfpStopDetection(h); nfc_have = 0; }
    else if (state == NfpDeviceState_TagFound){
      if (R_FAILED(nfpMount(h, NfpDeviceType_Amiibo, NfpMountTarget_All)) && R_FAILED(rc = nfpMount(h, NfpDeviceType_Amiibo, NfpMountTarget_Rom))){ nfc_fail("montar", rc); continue; }
      NfpTagInfo tag = {0}; NfpModelInfo model = {0}; NfpCommonInfo common = {0};
      if (R_FAILED(rc = nfpGetTagInfo(h, &tag)) || R_FAILED(rc = nfpGetModelInfo(h, &model))){ nfc_fail("ler", rc); continue; }
      nfpGetCommonInfo(h, &common);
      memset(nfc_tag, 0, sizeof nfc_tag);
      memcpy(nfc_tag, tag.uid.uid, 7);
      memcpy(nfc_tag + 7, &model, 7);
      memcpy(nfc_tag + 14, &common.last_write_date, 4);
      memcpy(nfc_tag + 18, &common.write_counter, 2);
      nfc_tag[20] = common.version;
      u16 area = common.application_area_size;
      memcpy(nfc_tag + 22, &area, 2);
      nfc_have = 1; present = 1;
    }
    else if (state == NfpDeviceState_TagMounted) present = nfc_have;
  }
  if (present) memcpy(out, nfc_tag, sizeof nfc_tag);
  return present;
}
/* a TCP connection for the room, non blocking once open: the socket, or -errno */
/* the system's sockets, open only while something uses them: a program that ends w/ them open takes the system's network
   module down w/ it, and the console restarts */
static Mutex net_lock; static int net_users, net_up;
static int net(void){
  mutexLock(&net_lock);
  if (!net_up && R_SUCCEEDED(socketInitializeDefault())) net_up = 1;
  int up = net_up; net_users += up;
  mutexUnlock(&net_lock);
  return up;
}
static void net_done(void){
  mutexLock(&net_lock);
  if (net_users && !--net_users && net_up){ socketExit(); net_up = 0; }
  mutexUnlock(&net_lock);
}
/* whoever still uses them, the program is ending (no lock: it may be ending while one is held) */
void nx_net_leave(void){ if (net_up){ net_up = 0; socketExit(); } }
/* the program is ending: whoever waits for a connection stops */
static _Atomic int net_enough;
void nx_net_enough(void){ net_enough = 1; }
/* what the system said to each way of not being kept waiting, a bit each: asked for w/ the socket, set after, and a limit
   of its own. Set the usual way alone it still kept connect in for the minute the system takes to give up, and leaving the
   game waits for this thread */
static int net_ways;
int nx_net_ways(void){ return net_ways; }
int nx_net_connect(const char *ip, int port){
  if (!net()) return -1;
  struct sockaddr_in a = {0};
  a.sin_family = AF_INET;
  a.sin_port = htons(port);
  if (inet_pton(AF_INET, ip, &a.sin_addr) != 1) { net_done(); return -EINVAL; }
  int s = socket(AF_INET, SOCK_STREAM | SOCK_NONBLOCK, 0);
  net_ways = s >= 0;
  if (s < 0) s = socket(AF_INET, SOCK_STREAM, 0);
  if (s < 0) { int e = errno; net_done(); return -e; }
  int yes = 1, most = 4;
  fcntl(s, F_SETFL, O_NONBLOCK);
  if (ioctl(s, FIONBIO, &yes) >= 0) net_ways |= 2;
  if (setsockopt(s, IPPROTO_TCP, TCP_KEEPINIT, &most, sizeof most) >= 0) net_ways |= 4;
  if (fcntl(s, F_GETFL, 0) == O_NONBLOCK) net_ways |= 8;
  if (connect(s, (struct sockaddr *)&a, sizeof a) < 0){
    if (errno != EINPROGRESS){ int e = errno; close(s); net_done(); return -e; }
    struct pollfd p = { .fd = s, .events = POLLOUT };
    int why = 0; socklen_t len = sizeof why;
    int up = 0;
    struct timespec from, now; clock_gettime(CLOCK_MONOTONIC, &from); now = from;
    while (!up && !net_enough && now.tv_sec - from.tv_sec < 5){ up = poll(&p, 1, 100); clock_gettime(CLOCK_MONOTONIC, &now); }
    if (up <= 0){ close(s); net_done(); return net_enough ? -ECANCELED : -ETIMEDOUT; }
    if (getsockopt(s, SOL_SOCKET, SO_ERROR, &why, &len) < 0 || why){ close(s); net_done(); return why ? -why : -1; }
  }
  int one = 1;
  setsockopt(s, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
  return s;
}
/* sends all of it, 0 when the connection is gone or stuck for 2 s */
int nx_net_send(int s, const unsigned char *b, size_t len){
  while (len){
    ssize_t n = send(s, b, len, MSG_DONTWAIT);
    if (n > 0){ b += n; len -= n; continue; }
    if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)){
      struct pollfd p = { .fd = s, .events = POLLOUT };
      if (poll(&p, 1, 2000) > 0) continue;
    }
    return 0;
  }
  return 1;
}
/* what has arrived: a count, 0 for nothing yet, -1 when the connection is gone */
long nx_net_recv(int s, unsigned char *b, size_t len){
  ssize_t n = recv(s, b, len, MSG_DONTWAIT);
  if (n > 0) return n;
  if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) return 0;
  return -1;
}
void nx_net_close(int s){ close(s); net_done(); }
/* the system's keyboard over the game, 1 when the text was confirmed */
int nx_keyboard(const char *guide, const char *initial, unsigned max, char *out, size_t size){
  SwkbdConfig k;
  if (R_FAILED(swkbdCreate(&k, 0))) return 0;
  swkbdConfigMakePresetDefault(&k);
  swkbdConfigSetGuideText(&k, guide);
  swkbdConfigSetInitialText(&k, initial);
  if (max) swkbdConfigSetStringLenMax(&k, max);
  Result rc = swkbdShow(&k, out, size);
  swkbdClose(&k);
  return R_SUCCEEDED(rc);
}
void nx_menu_close(void);
/* this very program again once it has ended, which begins w/ its menu: all of the game's and the GPU's memory is new then */
int nx_again(void){
  extern int __system_argc; extern char **__system_argv;
  if (!envHasNextLoad() || __system_argc < 1 || !__system_argv[0]) return 0;
  static char quoted[FS_MAX_PATH + 3];
  snprintf(quoted, sizeof quoted, "\"%s\"", __system_argv[0]);
  return R_SUCCEEDED(envSetNextLoad(__system_argv[0], quoted));
}
void nx_end(void){
  nx_menu_close();
  if (picture) return;
  printf("\nAperte + para sair.\n"); nx_show();
  while (nx_alive() && !(padGetButtonsDown(&pad) & HidNpadButton_Plus)) consoleUpdate(NULL);
  consoleExit(NULL);
}
/* Horizon homebrew has no dynamic loader: Vulkan is looked for and not found */
void *dlopen(const char *f, int m){ (void)f; (void)m; return NULL; }
void *dlsym(void *h, const char *n){ (void)h; (void)n; return NULL; }
int dlclose(void *h){ (void)h; return 0; }
char *dlerror(void){ return "no dynamic loading on Switch"; }
long sysconf(int n){ (void)n; return -1; }
ssize_t getrandom(void *buf, size_t len, unsigned flags){ (void)flags; randomGet(buf, len); return (ssize_t)len; }
/* MiB the process may use and has in use, and whether it has a game's memory */
void nx_memory(unsigned long *total, unsigned long *used){
  u64 t = 0, u = 0;
  svcGetInfo(&t, InfoType_TotalMemorySize, CUR_PROCESS_HANDLE, 0);
  svcGetInfo(&u, InfoType_UsedMemorySize, CUR_PROCESS_HANDLE, 0);
  *total = t >> 20; *used = u >> 20;
}
int nx_is_application(void){ AppletType a = appletGetAppletType(); return a == AppletType_Application || a == AppletType_SystemApplication; }
/* the menu b4 the game: a framebuffer in the console's place, its picture stays up while the game loads */
static Framebuffer menu; static int menu_up, menu_tall;
/* 1920x1080 on the dock, 1280x720 off it: how many rows it got, 0 when there's no window */
int nx_menu_open(int docked){
  fflush(stdout);
  picture = 1;
  devoptab_list[STD_OUT] = &nul_device;
  devoptab_list[STD_ERR] = &nul_device;
  if (menu_up) framebufferClose(&menu); else consoleExit(NULL);
  menu_up = 0;
  for (int tall = docked ? 1080 : 720; ; tall = 720) {
    if (R_SUCCEEDED(framebufferCreate(&menu, nwindowGetDefault(), tall * 16 / 9, tall, PIXEL_FORMAT_RGBA_8888, 2))) {
      if (R_SUCCEEDED(framebufferMakeLinear(&menu))) { menu_up = 1; menu_tall = tall; return tall; }
      framebufferClose(&menu);
    }
    if (tall == 720) return 0;
  }
}
void nx_menu_show(const u8 *pixels){
  u32 stride;
  u8 *out = framebufferBegin(&menu, &stride);
  size_t row = menu_tall * 16 / 9 * 4;
  for (int y = 0; y < menu_tall; y++) memcpy(out + y * stride, pixels + y * row, row);
  framebufferEnd(&menu);
}
void nx_menu_close(void){ if (menu_up) framebufferClose(&menu); menu_up = 0; }
void nx_sleep(u64 ns){ svcSleepThread(ns); }
/* the console's own font: how many bytes, copied to out when there's room */
/* the console's language, like pt-BR */
void nx_tongue(char out[8]){
  u64 code = 0;
  memset(out, 0, 8);
  if (R_FAILED(setInitialize())) return;
  if (R_SUCCEEDED(setGetSystemLanguage(&code))) memcpy(out, &code, 8);
  setExit();
}
size_t nx_font(u8 *out, size_t room){
  PlFontData font; size_t size = 0;
  if (R_FAILED(plInitialize(PlServiceType_User))) return 0;
  if (R_SUCCEEDED(plGetSharedFontByType(&font, PlSharedFontType_Standard))) { size = font.size; if (out && size <= room) memcpy(out, font.address, size); }
  plExit();
  return size;
}
/* what an address answers, as text: how long it is, or -curl's error */
#include <curl/curl.h>
struct answer { char *out; size_t size, used; };
static size_t answered(char *b, size_t one, size_t n, void *to){
  struct answer *a = to; size_t len = one * n;
  if (a->used + len >= a->size) return 0;
  memcpy(a->out + a->used, b, len); a->used += len;
  return len;
}
static int limited(void *none, curl_socket_t s, curlsocktype kind){
  (void)none; (void)kind; int yes = 1, most = 6;
  ioctl(s, FIONBIO, &yes); setsockopt(s, IPPROTO_TCP, TCP_KEEPINIT, &most, sizeof most);
  return CURL_SOCKOPT_OK;
}
long nx_fetch(const char *url, char *out, size_t size){
  if (!net()) return -CURLE_COULDNT_CONNECT;
  CURL *c = curl_easy_init();
  if (!c) { net_done(); return -CURLE_FAILED_INIT; }
  struct answer a = { out, size, 0 };
  curl_easy_setopt(c, CURLOPT_URL, url);
  curl_easy_setopt(c, CURLOPT_PROTOCOLS, CURLPROTO_HTTPS);
  curl_easy_setopt(c, CURLOPT_USERAGENT, "nx-homebrew");
  curl_easy_setopt(c, CURLOPT_NOSIGNAL, 1L);
  curl_easy_setopt(c, CURLOPT_CONNECTTIMEOUT, 6L);
  curl_easy_setopt(c, CURLOPT_TIMEOUT, 12L);
  curl_easy_setopt(c, CURLOPT_SOCKOPTFUNCTION, limited);
  curl_easy_setopt(c, CURLOPT_WRITEFUNCTION, answered);
  curl_easy_setopt(c, CURLOPT_WRITEDATA, &a);
  CURLcode rc = curl_easy_perform(c);
  curl_easy_cleanup(c);
  net_done();
  return rc == CURLE_OK ? (long)a.used : -(long)rc;
}
/* from here on the screen is OpenGL's, the console never comes back: making it again after EGL aborts */
static EGLDisplay dpy; static EGLSurface surf; static EGLContext ctx;
/* the window's buffers are made w/ the surface and stay as they are, taking them down while the driver's thread draws isn't
   safe. So they're always 1920x1080, and off the dock only 1280x720 of them go to the screen, pixel by pixel: GL's lower
   left, which is the last rows in memory */
void nx_gl_settle(void);
static int window_tall;
int nx_window_fit(int docked){
  NWindow *w = nwindowGetDefault();
  nx_gl_settle();
  if (window_tall != 1080) return window_tall;
  Result rc = docked ? nwindowSetCrop(w, 0, 0, 0, 0) : nwindowSetCrop(w, 0, 1080 - 720, 1280, 1080);
  return docked || R_FAILED(rc) ? 1080 : 720;
}
/* what of it really goes to the screen */
void nx_window(unsigned out[2]){
  NWindow *w = nwindowGetDefault(); u32 width = 0, height = 0;
  nwindowGetDimensions(w, &width, &height);
  if (w->crop.right > w->crop.left && w->crop.bottom > w->crop.top) { width = w->crop.right - w->crop.left; height = w->crop.bottom - w->crop.top; }
  out[0] = width; out[1] = height;
}
static void gl_failed(const char *step){ char why[64]; snprintf(why, sizeof why, "EGL falhou em %s: 0x%x", step, eglGetError()); nx_mark(why); nx_net_leave(); svcExitProcess(); }
void nx_gl_start(void){
  fflush(stdout);
  if (!picture) consoleExit(NULL);
  nx_menu_close();
  picture = 1;
  devoptab_list[STD_OUT] = &nul_device;
  devoptab_list[STD_ERR] = &nul_device;
  dpy = eglGetDisplay(EGL_DEFAULT_DISPLAY);
  if (!dpy || !eglInitialize(dpy, NULL, NULL) || !eglBindAPI(EGL_OPENGL_API)) gl_failed("iniciar");
  const EGLint cfg_attr[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_BIT, EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_NONE };
  EGLConfig cfg; EGLint n = 0;
  if (!eglChooseConfig(dpy, cfg_attr, &cfg, 1, &n) || !n) gl_failed("config");
  window_tall = 720;
  if (R_SUCCEEDED(nwindowSetDimensions(nwindowGetDefault(), 1920, 1080))) window_tall = 1080;
  surf = eglCreateWindowSurface(dpy, cfg, nwindowGetDefault(), NULL);
  if (!surf) gl_failed("superficie");
  const EGLint a[] = { EGL_CONTEXT_MAJOR_VERSION, 4, EGL_CONTEXT_MINOR_VERSION, 3, EGL_CONTEXT_OPENGL_PROFILE_MASK, EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT, EGL_NONE };
  ctx = eglCreateContext(dpy, cfg, EGL_NO_CONTEXT, a);
  if (!ctx || !eglMakeCurrent(dpy, surf, surf, ctx)) gl_failed("contexto");
  eglSwapInterval(dpy, 0);
}
/* all that was opened given back, on the thread w/ the context once nothing draws. The driver's session w/ the system, and
   the memory it lent the GPU, outlived the program otherwise */
void nx_close(void){
  nx_mark("9 saindo: rede");
  nx_net_leave();
  nx_mark("10 saindo: amiibo");
  if (nfc_up){
    for (int i = 0; i < nfc_count; i++){ nfpUnmount(&nfc_devices[i]); nfpStopDetection(&nfc_devices[i]); }
    nfpExit(); nfc_up = 0;
  }
  if (dpy){
    nx_mark("11 saindo: video");
    eglMakeCurrent(dpy, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
    if (ctx) eglDestroyContext(dpy, ctx);
    if (surf) eglDestroySurface(dpy, surf);
    eglTerminate(dpy);
    ctx = NULL; surf = NULL; dpy = NULL;
  }
  nx_mark("12 saida completa");
}
void *nx_gl_proc(const char *name){ return (void*)eglGetProcAddress(name); }
/* sound: four buffers going round, 11 ms in each */
enum { SOUNDS = 4, SOUND_BYTES = 0x1000 };
static AudioOutBuffer sounds[SOUNDS];
static u8 sound_memory[SOUNDS][SOUND_BYTES] __attribute__((aligned(0x1000)));
static u32 sounds_used;
u32 nx_sound_open(void){
  if (R_FAILED(audoutInitialize())) return 0;
  if (audoutGetChannelCount() != 2 || R_FAILED(audoutStartAudioOut())) { audoutExit(); return 0; }
  sounds_used = 0;
  return audoutGetSampleRate();
}
void nx_sound_play(const s16 *samples, u32 frames){
  static int settled;
  if (!settled) {
    /* off the game's core, and ahead of what else runs on this one */
    settled = 1;
    svcSetThreadCoreMask(CUR_THREAD_HANDLE, 1, 1u << 1);
    svcSetThreadPriority(CUR_THREAD_HANDLE, 0x2B);
  }
  AudioOutBuffer *free_one = NULL;
  if (sounds_used < SOUNDS) free_one = &sounds[sounds_used++];
  else {
    /* none comes back while the console sleeps or HOME is up: this block is let go */
    u32 count = 0;
    if (R_FAILED(audoutWaitPlayFinish(&free_one, &count, 200000000ull)) || !count || !free_one) { svcSleepThread(5000000); return; }
  }
  u8 *memory = sound_memory[free_one - sounds];
  memcpy(memory, samples, frames * 4);
  *free_one = (AudioOutBuffer){ .buffer = memory, .buffer_size = SOUND_BYTES, .data_size = frames * 4 };
  if (R_FAILED(audoutAppendAudioOutBuffer(free_one))) svcSleepThread(5000000);
}
void nx_sound_close(void){ audoutStopAudioOut(); audoutExit(); }

/* a headset's mic: four buffers going round, 21 ms in each */
enum { MICS = 4, MIC_BYTES = 0x1000 };
static AudioInBuffer mics[MICS];
static u8 mic_memory[MICS][MIC_BYTES] __attribute__((aligned(0x1000)));
u32 nx_mic_open(char *name, u32 room){
  static char names[4][0x100];
  svcSetThreadCoreMask(CUR_THREAD_HANDLE, 1, 1u << 1);
  svcSetThreadPriority(CUR_THREAD_HANDLE, 0x2B);
  Result rc = audinInitialize();
  if (R_FAILED(rc)) return rc;
  u32 count = 0;
  memset(names, 0, sizeof names);
  if (R_SUCCEEDED(audinListAudioIns(names[0], 4, &count))) {
    u32 at = 0;
    for (u32 i = 0; i < count && i < 4 && at < room; i++) at += snprintf(name + at, room - at, i ? ", %.60s" : "%.60s", names[i]);
  }
  if (R_FAILED(rc = audinStartAudioIn())) { audinExit(); return rc; }
  for (int i = 0; i < MICS; i++) {
    mics[i] = (AudioInBuffer){ .buffer = mic_memory[i], .buffer_size = MIC_BYTES, .data_size = MIC_BYTES };
    if (R_FAILED(rc = audinAppendAudioInBuffer(&mics[i]))) { audinStopAudioIn(); audinExit(); return rc; }
  }
  return 0;
}
u32 nx_mic_hear(s16 *pairs){
  AudioInBuffer *full = NULL;
  u32 count = 0;
  if (R_FAILED(audinWaitCaptureFinish(&full, &count, 200000000ull)) || !count || !full) { svcSleepThread(5000000); return 0; }
  u32 size = full->data_size < MIC_BYTES ? full->data_size : MIC_BYTES;
  armDCacheFlush(full->buffer, MIC_BYTES);
  memcpy(pairs, full->buffer, size);
  full->data_size = MIC_BYTES;
  audinAppendAudioInBuffer(full);
  return size / 4;
}
void nx_mic_close(void){ audinStopAudioIn(); audinExit(); }

/* 1 on the dock */
int nx_docked(void){ return appletGetOperationMode() == AppletOperationMode_Console; }
int nx_gl_swap_there(void *surface);
void nx_gl_swap(void){ if (!nx_gl_swap_there(surf)) eglSwapBuffers(dpy, surf); }

/* breadcrumbs: how far start-up got, readable on the card after a crash */
u64 nx_since_boot(void){ return armTicksToNs(armGetSystemTick()) / 1000000; }
void nx_mark(const char *what){
  FILE *f = fopen("sdmc:/switch/acnl/boot.txt", "a");
  if (f) { fprintf(f, "%s\n", what); fclose(f); }
}
void userAppInit(void){ remove("sdmc:/switch/acnl/boot.txt"); nx_mark("1 libnx iniciada"); nx_black_begin();
  /* an emulator never hands back what its video driver was lent: held open, it's never waited for */
  if (!access("sdmc:/switch/acnl/emulador.txt", F_OK)) nvInitialize(); }
void userAppExit(void){ nx_black_end(); }
/* on a crash, write where it happened as offsets into this program */
extern char _start[];
__attribute__((aligned(16))) u8 __nx_exception_stack[0x8000];
u64 __nx_exception_stack_size = sizeof(__nx_exception_stack);
u32 __nx_exception_ignoredebug = 1;
void __libnx_exception_handler(ThreadExceptionDump *c){
  nx_black_crash(c);
  FILE *f = fopen("sdmc:/switch/acnl/boot.txt", "a");
  if (f) {
    u64 base = (u64)_start, sp = c->sp.x;
    fprintf(f, "FALHA desc=0x%x base=%lx pc=%lx lr=%lx far=%lx sp=%lx\n", c->error_desc, base, c->pc.x - base, c->lr.x - base, c->far.x, sp);
    fflush(f);
    MemoryInfo m; u32 p;
    if (R_SUCCEEDED(svcQueryMemory(&m, &p, sp))) {
      u64 end = m.addr + m.size; int n = 0;
      for (u64 a = sp & ~7ull; a + 8 <= end && n < 60; a += 8) {
        u64 v = *(u64*)a;
        if (v >= base && v - base < 0x10d00000ull) { fprintf(f, "  pilha+%lx: %lx\n", a - sp, v - base); n++; }
      }
    }
    fclose(f);
  }
  nx_net_leave();
  svcExitProcess();
}
