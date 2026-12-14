/* Operating system calls of the runtime, one implementation per platform (platform/win, platform/posix).
 * So far: memory. The guest is mapped at fixed addresses, so mapping at an exact address must either succeed
 * there or fail; it must never move or replace an existing mapping. */
#pragma once
#include <stddef.h>
#include <stdint.h>

void *os_alloc(size_t n);                  /* zeroed, read/write, anywhere; NULL on failure */
int os_map_at(uint64_t addr, size_t n);    /* zeroed, read/write, exactly at addr; 0 if that is not possible */
int os_reserve_at(uint64_t addr, size_t n); /* address range only, no access; 0 if that is not possible */
int os_readable(uint64_t addr, size_t n);  /* can [addr, addr + n) be read? For crash dumps. */
