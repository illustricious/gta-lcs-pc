/* Memory for the runtime on Windows. */
#include "platform/os.h"
#include <windows.h>

void *os_alloc(size_t n) { return VirtualAlloc(0, n, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE); }

int os_map_at(uint64_t addr, size_t n) {
    return VirtualAlloc((void *)addr, n, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) == (void *)addr;
}

int os_reserve_at(uint64_t addr, size_t n) { return VirtualAlloc((void *)addr, n, MEM_RESERVE, PAGE_NOACCESS) != 0; }

int os_readable(uint64_t addr, size_t n) {
    MEMORY_BASIC_INFORMATION mi;
    if (!VirtualQuery((void *)addr, &mi, sizeof mi)) return 0;
    if (mi.State != MEM_COMMIT || (mi.Protect & (PAGE_NOACCESS | PAGE_GUARD))) return 0;
    return (uint64_t)mi.BaseAddress + mi.RegionSize >= addr + n;
}
