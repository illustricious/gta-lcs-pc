/* The part of the Win32 API that the runtime and the game code use, on top of POSIX (Linux for now: futex).
 * Only the posix build has this folder on its include path, so the Windows build never sees it. */
#pragma once
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <fnmatch.h>
#include <limits.h>
#include <pthread.h>
#include <sched.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#ifdef __linux__
#include <linux/futex.h>
#include <malloc.h>
#include <sys/syscall.h>
#else
#error "compat/windows.h: only Linux is implemented (futex, thread ids, malloc_usable_size)"
#endif

typedef int32_t LONG; /* 32 bit, as on Windows */
typedef uint32_t DWORD, UINT, ULONG;
typedef int BOOL;
typedef unsigned char UCHAR, *PUCHAR;
typedef void *HMODULE;
#define WINAPI
#define TRUE 1
#define FALSE 0
#define INFINITE 0xffffffffu
#define MAX_PATH 4096
#define FAILED(hr) ((hr) < 0)

typedef union LARGE_INTEGER { long long QuadPart; } LARGE_INTEGER;
typedef struct FILETIME { DWORD dwLowDateTime, dwHighDateTime; } FILETIME;

static inline int win_monotonic(struct timespec *t) { return clock_gettime(CLOCK_MONOTONIC, t); }
static inline BOOL QueryPerformanceCounter(LARGE_INTEGER *o) {
    struct timespec t;
    win_monotonic(&t);
    o->QuadPart = (long long)t.tv_sec * 1000000000 + t.tv_nsec;
    return TRUE;
}
static inline BOOL QueryPerformanceFrequency(LARGE_INTEGER *o) { o->QuadPart = 1000000000; return TRUE; }
static inline void GetSystemTimePreciseAsFileTime(FILETIME *f) {
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    uint64_t v = (uint64_t)t.tv_sec * 10000000 + (uint64_t)t.tv_nsec / 100 + 116444736000000000ull;
    f->dwLowDateTime = (DWORD)v;
    f->dwHighDateTime = (DWORD)(v >> 32);
}
static inline void win_sleep_ns(long long ns) {
    struct timespec t = {ns / 1000000000, ns % 1000000000};
    while (nanosleep(&t, &t) && errno == EINTR) {}
}
static inline void Sleep(DWORD ms) {
    if (ms == INFINITE) for (;;) pause();
    win_sleep_ns((long long)ms * 1000000);
}
static inline BOOL SwitchToThread(void) { sched_yield(); return TRUE; }
static inline UINT timeBeginPeriod(UINT ms) { (void)ms; return 0; }

typedef struct SYSTEM_INFO { DWORD dwNumberOfProcessors; } SYSTEM_INFO;
static inline void GetSystemInfo(SYSTEM_INFO *s) { s->dwNumberOfProcessors = (DWORD)sysconf(_SC_NPROCESSORS_ONLN); }

/* handles: threads, high resolution timers and read-only files */
typedef enum { WIN_THREAD, WIN_TIMER, WIN_FILE, WIN_FIND, WIN_STD } WinKind;
typedef struct WinObject {
    WinKind kind;
    pthread_t thread;
    DWORD (*fn)(void *);
    void *arg;
    volatile LONG done;
    long long due_ns;
    int fd;
    DIR *dir;
    char dir_path[MAX_PATH], pattern[256];
} WinObject, *HANDLE;
#define INVALID_HANDLE_VALUE ((HANDLE)(intptr_t)-1)

static inline long win_futex(volatile void *a, int op, int v, const struct timespec *t) {
    return syscall(SYS_futex, a, op, v, t, 0, 0);
}
static inline BOOL WaitOnAddress(volatile void *addr, const void *compare, size_t n, DWORD ms) {
    struct timespec t = {ms / 1000, (long)(ms % 1000) * 1000000};
    (void)n; /* always 4 here */
    if (win_futex(addr, FUTEX_WAIT_PRIVATE, *(const int *)compare, ms == INFINITE ? 0 : &t) && errno == ETIMEDOUT) return FALSE;
    return TRUE;
}
static inline void WakeByAddressSingle(void *a) { win_futex(a, FUTEX_WAKE_PRIVATE, 1, 0); }
static inline void WakeByAddressAll(void *a) { win_futex(a, FUTEX_WAKE_PRIVATE, INT_MAX, 0); }

static inline LONG InterlockedIncrement(volatile LONG *p) { return __atomic_add_fetch(p, 1, __ATOMIC_SEQ_CST); }
static inline LONG InterlockedDecrement(volatile LONG *p) { return __atomic_sub_fetch(p, 1, __ATOMIC_SEQ_CST); }
static inline LONG InterlockedExchange(volatile LONG *p, LONG v) { return __atomic_exchange_n(p, v, __ATOMIC_SEQ_CST); }
static inline LONG InterlockedCompareExchange(volatile LONG *p, LONG v, LONG expected) {
    __atomic_compare_exchange_n(p, &expected, v, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
    return expected;
}

typedef pthread_mutex_t CRITICAL_SECTION;
static inline void InitializeCriticalSection(CRITICAL_SECTION *m) {
    pthread_mutexattr_t a;
    pthread_mutexattr_init(&a);
    pthread_mutexattr_settype(&a, PTHREAD_MUTEX_RECURSIVE);
    pthread_mutex_init(m, &a);
    pthread_mutexattr_destroy(&a);
}
#define EnterCriticalSection pthread_mutex_lock
#define LeaveCriticalSection pthread_mutex_unlock
typedef pthread_rwlock_t SRWLOCK;
#define SRWLOCK_INIT PTHREAD_RWLOCK_INITIALIZER
#define AcquireSRWLockExclusive pthread_rwlock_wrlock
#define ReleaseSRWLockExclusive pthread_rwlock_unlock

static inline DWORD GetCurrentThreadId(void) { return (DWORD)syscall(SYS_gettid); }
static inline HANDLE win_new(WinKind k) {
    HANDLE h = (HANDLE)calloc(1, sizeof(WinObject));
    if (h) h->kind = k;
    return h;
}
static void *win_thread_entry(void *p) {
    HANDLE h = (HANDLE)p;
    h->fn(h->arg);
    __atomic_store_n(&h->done, 1, __ATOMIC_SEQ_CST);
    WakeByAddressAll((void *)&h->done);
    return 0;
}
#define STACK_SIZE_PARAM_IS_A_RESERVATION 0x10000
static inline HANDLE CreateThread(void *sa, size_t stack, DWORD (*fn)(void *), void *arg, DWORD flags, DWORD *id) {
    (void)sa; (void)flags;
    HANDLE h = win_new(WIN_THREAD);
    if (!h) return 0;
    h->fn = fn;
    h->arg = arg;
    pthread_attr_t a;
    pthread_attr_init(&a);
    if (stack) pthread_attr_setstacksize(&a, stack);
    int err = pthread_create(&h->thread, &a, win_thread_entry, h);
    pthread_attr_destroy(&a);
    if (err) { free(h); return 0; }
    pthread_detach(h->thread); /* waiting goes through h->done; the handle itself is never reused */
    if (id) *id = 0;
    return h;
}
#define TIMER_ALL_ACCESS 0
static inline HANDLE CreateWaitableTimerExW(void *sa, const void *name, DWORD flags, DWORD access) {
    (void)sa; (void)name; (void)flags; (void)access;
    return win_new(WIN_TIMER);
}
static inline BOOL SetWaitableTimer(HANDLE h, const LARGE_INTEGER *due, LONG period, void *fn, void *arg, BOOL resume) {
    (void)period; (void)fn; (void)arg; (void)resume;
    h->due_ns = -due->QuadPart * 100; /* only relative times are used */
    return TRUE;
}
static inline DWORD WaitForSingleObject(HANDLE h, DWORD ms) {
    if (h->kind == WIN_TIMER) { win_sleep_ns(h->due_ns); return 0; }
    LONG zero = 0;
    while (!__atomic_load_n(&h->done, __ATOMIC_SEQ_CST))
        if (!WaitOnAddress(&h->done, &zero, 4, ms)) return 0x102;
    return 0;
}

/* process */
static inline HANDLE GetCurrentProcess(void) { return 0; }
static inline BOOL TerminateProcess(HANDLE h, UINT code) { (void)h; fflush(0); _exit((int)code); }
static inline DWORD GetModuleFileNameA(HMODULE m, char *out, DWORD cap) {
    (void)m;
    ssize_t n = readlink("/proc/self/exe", out, cap - 1);
    if (n < 0) n = 0;
    out[n] = 0;
    return (DWORD)n;
}
#define MB_OK 0
#define MB_ICONERROR 0
static inline int MessageBoxA(void *w, const char *text, const char *title, UINT type) {
    (void)w; (void)type;
    fprintf(stderr, "%s: %s\n", title, text);
    return 0;
}
#define STD_ERROR_HANDLE 2
static inline HANDLE GetStdHandle(DWORD n) {
    static WinObject std_handle = {.kind = WIN_STD};
    (void)n;
    return &std_handle; /* there is always a terminal or a redirect: keep stderr as it is */
}

/* C runtime names */
#define _strdup strdup
#define _stricmp strcasecmp
#define _strnicmp strncasecmp
#define _fseeki64(f, o, w) fseeko((f), (off_t)(o), (w))
#define _ftelli64(f) ((long long)ftello(f))
#define _mkdir(p) mkdir((p), 0755)
#define _chdir chdir
#define _getcwd(p, n) getcwd((p), (size_t)(n))
static inline void *_aligned_malloc(size_t n, size_t align) {
    void *p = 0;
    return posix_memalign(&p, align < sizeof(void *) ? sizeof(void *) : align, n) ? 0 : p;
}
#define _aligned_free free
static inline void *_aligned_realloc(void *old, size_t n, size_t align) {
    void *p = _aligned_malloc(n, align);
    if (p && old) {
        size_t have = malloc_usable_size(old);
        memcpy(p, old, have < n ? have : n);
        free(old);
    }
    return p;
}
/* the Microsoft forms take the context first; qsort_r takes it last */
typedef int (*WinCompare)(void *, const void *, const void *);
struct WinSort { WinCompare fn; void *ctx; };
static int win_sort_adapter(const void *a, const void *b, void *p) {
    struct WinSort *s = (struct WinSort *)p;
    return s->fn(s->ctx, a, b);
}
static inline void qsort_s(void *base, size_t n, size_t width, WinCompare fn, void *ctx) {
    struct WinSort s = {fn, ctx};
    qsort_r(base, n, width, win_sort_adapter, &s);
}
static inline void *bsearch_s(const void *key, const void *base, size_t n, size_t width, WinCompare fn, void *ctx) {
    size_t lo = 0, hi = n;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        const char *at = (const char *)base + mid * width;
        int r = fn(ctx, key, at);
        if (!r) return (void *)at;
        if (r < 0) hi = mid; else lo = mid + 1;
    }
    return 0;
}
typedef void (*WinInvalidParameter)(const wchar_t *, const wchar_t *, const wchar_t *, unsigned, uintptr_t);
static inline void _set_invalid_parameter_handler(WinInvalidParameter h) { (void)h; }

/* _fullpath, for paths that exist */
static inline char *_fullpath(char *out, const char *in, size_t cap) {
    char full[PATH_MAX];
    if (!realpath(in, full) || strlen(full) >= cap) return 0;
    return strcpy(out, full);
}

/* files */
#define INVALID_FILE_ATTRIBUTES 0xffffffffu
#define FILE_ATTRIBUTE_DIRECTORY 0x10
#define FILE_ATTRIBUTE_NORMAL 0x80
#define GENERIC_READ 0x80000000u
#define FILE_SHARE_READ 1
#define OPEN_EXISTING 3
static inline DWORD GetFileAttributesA(const char *path) {
    struct stat s;
    if (stat(path, &s)) return INVALID_FILE_ATTRIBUTES;
    return S_ISDIR(s.st_mode) ? FILE_ATTRIBUTE_DIRECTORY : FILE_ATTRIBUTE_NORMAL;
}
static inline HANDLE CreateFileA(const char *path, DWORD access, DWORD share, void *sa, DWORD how, DWORD flags, void *tmpl) {
    (void)access; (void)share; (void)sa; (void)how; (void)flags; (void)tmpl;
    int fd = open(path, O_RDONLY);
    if (fd < 0) return INVALID_HANDLE_VALUE;
    HANDLE h = win_new(WIN_FILE);
    h->fd = fd;
    return h;
}
typedef struct OVERLAPPED { DWORD Offset, OffsetHigh; } OVERLAPPED;
static inline BOOL ReadFile(HANDLE h, void *to, DWORD n, DWORD *got, OVERLAPPED *o) {
    off_t at = (off_t)(((uint64_t)o->OffsetHigh << 32) | o->Offset);
    ssize_t r = pread(h->fd, to, n, at);
    *got = r < 0 ? 0 : (DWORD)r;
    return r >= 0;
}
typedef struct WIN32_FIND_DATAA {
    DWORD dwFileAttributes, nFileSizeHigh, nFileSizeLow;
    char cFileName[256];
} WIN32_FIND_DATAA;
static inline BOOL FindNextFileA(HANDLE h, WIN32_FIND_DATAA *d) {
    struct dirent *e;
    while ((e = readdir(h->dir))) {
        if (fnmatch(h->pattern, e->d_name, 0)) continue;
        char full[MAX_PATH + 256];
        struct stat s;
        snprintf(full, sizeof full, "%s/%s", h->dir_path, e->d_name);
        if (stat(full, &s)) continue;
        d->dwFileAttributes = S_ISDIR(s.st_mode) ? FILE_ATTRIBUTE_DIRECTORY : FILE_ATTRIBUTE_NORMAL;
        d->nFileSizeHigh = (DWORD)((uint64_t)s.st_size >> 32);
        d->nFileSizeLow = (DWORD)s.st_size;
        snprintf(d->cFileName, sizeof d->cFileName, "%s", e->d_name);
        return TRUE;
    }
    return FALSE;
}
static inline BOOL FindClose(HANDLE h) {
    closedir(h->dir);
    free(h);
    return TRUE;
}
static inline HANDLE FindFirstFileA(const char *pattern, WIN32_FIND_DATAA *d) {
    const char *slash = strrchr(pattern, '/');
    if (!slash) return INVALID_HANDLE_VALUE;
    HANDLE h = win_new(WIN_FIND);
    snprintf(h->dir_path, sizeof h->dir_path, "%.*s", (int)(slash - pattern), pattern);
    snprintf(h->pattern, sizeof h->pattern, "%s", slash + 1);
    h->dir = opendir(h->dir_path);
    if (!h->dir) { free(h); return INVALID_HANDLE_VALUE; }
    if (!FindNextFileA(h, d)) { FindClose(h); return INVALID_HANDLE_VALUE; }
    return h;
}
static inline BOOL CloseHandle(HANDLE h) {
    if (h && h != INVALID_HANDLE_VALUE && h->kind == WIN_FILE) { close(h->fd); free(h); }
    return TRUE;
}
