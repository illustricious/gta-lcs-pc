/* Memory for the runtime on Linux, macOS and FreeBSD. Cross-compiles with zig cc (test: platform/test_os.c), not run yet. */
#define _DEFAULT_SOURCE
#include "platform/os.h"
#include <errno.h>
#include <sys/mman.h>
#include <unistd.h>

#ifndef MAP_ANONYMOUS
#define MAP_ANONYMOUS MAP_ANON
#endif
#ifndef MAP_NORESERVE
#define MAP_NORESERVE 0
#endif

static void *map(void *hint, size_t n, int prot, int extra) {
    void *p = mmap(hint, n, prot, MAP_PRIVATE | MAP_ANONYMOUS | extra, -1, 0);
    return p == MAP_FAILED ? 0 : p;
}

void *os_alloc(size_t n) { return map(0, n, PROT_READ | PROT_WRITE, 0); }

/* Exactly at addr, without replacing what is there. */
static int map_exact(uint64_t addr, size_t n, int prot, int extra) {
#if defined(MAP_FIXED_NOREPLACE) /* Linux 4.17+ */
    extra |= MAP_FIXED_NOREPLACE;
#elif defined(MAP_EXCL) /* FreeBSD */
    extra |= MAP_FIXED | MAP_EXCL;
#endif
    /* Elsewhere (macOS) the address is only a hint; a mapping placed somewhere else is released again. */
    void *p = map((void *)addr, n, prot, extra);
    if (p && p != (void *)addr) { munmap(p, n); return 0; }
    return p != 0;
}

int os_map_at(uint64_t addr, size_t n) { return map_exact(addr, n, PROT_READ | PROT_WRITE, 0); }

int os_reserve_at(uint64_t addr, size_t n) { return map_exact(addr, n, PROT_NONE, MAP_NORESERVE); }

/* The kernel refuses (EFAULT) to copy unreadable memory into a pipe; one byte per page is enough. */
int os_readable(uint64_t addr, size_t n) {
    int fd[2], ok = 1;
    if (!n || pipe(fd)) return 0;
    uint64_t page = (uint64_t)sysconf(_SC_PAGESIZE), last = addr + n - 1;
    for (uint64_t a = addr; ok; a = (a & ~(page - 1)) + page) {
        char c;
        ok = write(fd[1], (const void *)a, 1) == 1 && read(fd[0], &c, 1) == 1;
        if ((a & ~(page - 1)) == (last & ~(page - 1))) break;
    }
    close(fd[0]);
    close(fd[1]);
    return ok;
}
