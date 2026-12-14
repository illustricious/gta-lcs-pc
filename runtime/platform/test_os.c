/* Test of platform/os.h; needs no game files. Prints one line per check, exit code = number of failures.
 *   Windows: clang -I runtime runtime/platform/test_os.c runtime/platform/win/os_mem.c -o test_os.exe
 *   others:  zig cc -target x86_64-linux-gnu -I runtime runtime/platform/test_os.c runtime/platform/posix/os_mem.c -o test_os */
#include "platform/os.h"
#include <stdio.h>

static int failed;
static void check(const char *what, int ok) {
    printf("%-4s %s\n", ok ? "ok" : "FAIL", what);
    failed += !ok;
}

int main(void) {
    /* the addresses the runtime uses: the three modules of the game */
    static const uint64_t bases[] = {0x200000000ull, 0x210000000ull, 0x218000000ull};
    size_t n = 0x100000;
    for (int i = 0; i < 3; i++) check("map at a module base", os_map_at(bases[i], n));
    volatile uint8_t *m = (volatile uint8_t *)bases[0];
    check("mapped memory is zero", m[0] == 0 && m[n - 1] == 0);
    m[0] = 0x5a;
    m[n - 1] = 0xa5;
    check("a second mapping there is refused", !os_map_at(bases[0], n));
    check("an overlapping mapping is refused", !os_map_at(bases[0] + n / 2, n));
    check("the first mapping is untouched", m[0] == 0x5a && m[n - 1] == 0xa5);

    check("reserve a range", os_reserve_at(0x300000000ull, n));
    check("mapping over a reservation is refused", !os_map_at(0x300000000ull, n));

    check("readable: mapped", os_readable(bases[0], n));
    check("readable: across the end", !os_readable(bases[0] + n - 8, 0x10000));
    check("readable: reserved", !os_readable(0x300000000ull, 8));
    check("readable: nothing there", !os_readable(0x400000000ull, 8));

    uint8_t *a = os_alloc(0x200000);
    check("alloc anywhere", a != 0);
    check("allocated memory is zero", a && a[0] == 0 && a[0x1fffff] == 0);

    printf("%d failed\n", failed);
    return failed;
}
