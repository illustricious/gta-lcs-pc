/* LCS_RS_OFF: run the recompiled original instead of chosen Rust ports, without rebuilding, to find the port behind a
 * problem. The value is a list of libGame addresses ("4ae100,4a9ad0"), "@file" holding such a list, or "all". The
 * start of each chosen port is overwritten with a jump to its original. tools/ports_of.py lists a commit's ports. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "rt.h"
#ifdef _WIN32
#include <windows.h>
#else
#include <sys/mman.h>
#include <unistd.h>
#endif

extern const struct RsPort { uint32_t address; void (*port)(CPU *); void (*orig)(CPU *); } rs_ports[];

static int writable(uint8_t *at, int on) {
#ifdef _WIN32
    DWORD old;
    return VirtualProtect(at, 5, on ? PAGE_EXECUTE_READWRITE : PAGE_EXECUTE_READ, &old) != 0;
#else
    uintptr_t page = (uintptr_t)sysconf(_SC_PAGESIZE), from = (uintptr_t)at & ~(page - 1);
    return mprotect((void *)from, (uintptr_t)at + 5 - from, PROT_READ | PROT_EXEC | (on ? PROT_WRITE : 0)) == 0;
#endif
}

static int turn_off(const struct RsPort *p) {
    uint8_t *at = (uint8_t *)(uintptr_t)p->port;
    /* the linker may give identical ports one body: patching it would turn off all of them */
    for (const struct RsPort *q = rs_ports; q->address; q++)
        if (q != p && q->port == p->port) return 0;
    int32_t rel = (int32_t)((uint8_t *)(uintptr_t)p->orig - (at + 5));
    if (!writable(at, 1)) return 0;
    at[0] = 0xe9; /* jmp rel32 */
    memcpy(at + 1, &rel, 4);
    writable(at, 0);
#ifdef _WIN32
    FlushInstructionCache(GetCurrentProcess(), at, 5);
#endif
    return 1;
}

void rs_ports_off(void) {
    const char *value = getenv("LCS_RS_OFF");
    if (!value || !*value) return;
    static char list[65536];
    if (*value == '@') {
        FILE *f = fopen(value + 1, "r");
        if (!f) { rt_log("LCS_RS_OFF: cannot open %s\n", value + 1); return; }
        list[fread(list, 1, sizeof list - 1, f)] = 0;
        fclose(f);
    } else {
        snprintf(list, sizeof list, "%s", value);
    }
    int off = 0;
    if (strncmp(list, "all", 3) == 0) {
        for (const struct RsPort *p = rs_ports; p->address; p++) off += turn_off(p);
    } else {
        for (char *t = strtok(list, ", \t\r\n"); t; t = strtok(0, ", \t\r\n")) {
            uint32_t address = (uint32_t)strtoul(t, 0, 16);
            const struct RsPort *p = rs_ports;
            while (p->address && p->address != address) p++;
            if (p->address && turn_off(p)) off++;
            else rt_log("LCS_RS_OFF: %s is not a port that can be turned off\n", t);
        }
    }
    rt_log("LCS_RS_OFF: %d ports run the original\n", off);
}
