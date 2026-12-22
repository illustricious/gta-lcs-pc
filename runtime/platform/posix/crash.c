/* Linux side of the two things that have no Win32 look-alike: crash reports and a deep main-thread stack. */
#define _GNU_SOURCE
#include "platform/os.h"
#include <signal.h>
#include <stdio.h>
#include <sys/resource.h>
#include <unistd.h>

static void (*report)(void);

static void on_signal(int sig, siginfo_t *info, void *ctx) {
    (void)ctx;
    fprintf(stderr, "\nHOST SIGNAL %d, address %p\n", sig, info->si_addr);
    if (report) report();
    fflush(stderr);
    _exit(6);
}

void os_crash_handler(void (*fn)(void)) {
    static char stack[1 << 20];
    stack_t ss = {.ss_sp = stack, .ss_size = sizeof stack};
    sigaltstack(&ss, 0); /* this thread only: a stack overflow elsewhere ends without a report */
    report = fn;
    struct sigaction a = {0};
    a.sa_sigaction = on_signal;
    a.sa_flags = SA_SIGINFO | SA_ONSTACK | SA_RESETHAND;
    sigaction(SIGSEGV, &a, 0);
    sigaction(SIGBUS, &a, 0);
    sigaction(SIGILL, &a, 0);
    sigaction(SIGFPE, &a, 0);
}

/* The Windows build reserves 256 MiB; Linux grows the main stack up to the limit in force at the time of the fault.
   macOS does not grow it: build.py links with -Wl,-stack_size,0x10000000 (256 MiB), so nothing to do at run time. */
#ifndef __APPLE__
__attribute__((constructor)) static void deep_stack(void) {
    struct rlimit r;
    if (getrlimit(RLIMIT_STACK, &r)) return;
    rlim_t want = 256ull << 20;
    if (r.rlim_max != RLIM_INFINITY && r.rlim_max < want) want = r.rlim_max;
    if (r.rlim_cur != RLIM_INFINITY && r.rlim_cur < want) {
        r.rlim_cur = want;
        setrlimit(RLIMIT_STACK, &r);
    }
}
#endif

/* The Rust engine is a no_std staticlib with panic=abort; its compiler_builtins unwind tables still reference the
   personality routine on ELF. Nothing ever unwinds, so a stub satisfies the linker. */
void rust_eh_personality(void) {}
