/* LCS_ZIP_PROBE=<file listing zlib stream files>: run the translated Inflate (zlib) and the Rust port on each, with
 * the exact, a larger and a smaller output buffer and with a damaged stream; then both Deflates. Exits. */
#include "rt.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void G_526d78(CPU *);
void G_526d78_orig(CPU *);
void G_3868b4(CPU *);
void G_3868b4_orig(CPU *);

static int inflate_run(CPU *c, void (*fn)(CPU *), void *out, const void *in, uint32_t size) {
    CPU saved = *c;
    c->x[0] = (uint64_t)out;
    c->x[1] = (uint64_t)in;
    c->x[2] = size;
    fn(c);
    int result = (int)c->x[0];
    *c = saved;
    return result;
}

/* a guest IFile over memory: Read at vtable+0x10, Write at +0x18 */
typedef struct {
    uint64_t *vtable;
    uint8_t *data;
    size_t size, at;
} Mem;
static void mem_read(CPU *c) {
    Mem *m = (Mem *)c->x[0];
    size_t n = m->size - m->at < c->x[2] ? m->size - m->at : (size_t)c->x[2];
    memcpy((void *)c->x[1], m->data + m->at, n);
    m->at += n;
    c->x[0] = n;
}
static void mem_write(CPU *c) {
    Mem *m = (Mem *)c->x[0];
    memcpy(m->data + m->size, (void *)c->x[1], (size_t)c->x[2]);
    m->size += (size_t)c->x[2];
    c->x[0] = c->x[2];
}

static uint8_t *load(const char *path, size_t *size) {
    FILE *f = fopen(path, "rb");
    if (!f) return 0;
    fseek(f, 0, SEEK_END);
    *size = (size_t)ftell(f);
    fseek(f, 0, SEEK_SET);
    uint8_t *p = calloc(1, *size + 0x1000);
    *size = fread(p, 1, *size, f);
    fclose(f);
    return p;
}

int zip_probe(CPU *c, const char *list) {
    FILE *names = fopen(list, "r");
    if (!names) return 1;
    static uint64_t vtable[4];
    vtable[2] = rt_thunk(mem_read, "zip_probe_read");
    vtable[3] = rt_thunk(mem_write, "zip_probe_write");
    char path[1024];
    int streams = 0, cases = 0, same = 0, deflates = 0, deflate_ok = 0;
    enum { MAX = 8 << 20 };
    uint8_t *a = malloc(MAX), *b = malloc(MAX);
    while (fgets(path, sizeof path, names)) {
        path[strcspn(path, "\r\n")] = 0;
        size_t n;
        uint8_t *in = load(path, &n);
        if (!in) continue;
        streams++;
        memset(a, 0, MAX);
        inflate_run(c, G_526d78_orig, a, in, MAX);
        /* the real length: the last byte that any run of the original writes */
        size_t len = MAX;
        while (len && !a[len - 1]) len--;
        uint32_t sizes[4] = {MAX, (uint32_t)len, (uint32_t)len + 100, (uint32_t)(len / 2)};
        for (int k = 0; k < 5; k++) {
            uint32_t size = k < 4 ? sizes[k] : MAX;
            if (k == 4) { in[0] ^= 0x55; } /* broken header */
            memset(a, 0xcd, MAX);
            memset(b, 0xcd, MAX);
            int ra = inflate_run(c, G_526d78_orig, a, in, size), rb = inflate_run(c, G_526d78, b, in, size);
            cases++;
            /* what lies in the buffer after an error is not used */
            if (ra == rb && (ra != 1 || !memcmp(a, b, MAX))) same++;
            else rt_log("zip-probe: %s case %d: %d/%d\n", path, k, ra, rb);
            if (k == 4) in[0] ^= 0x55;
        }
        /* Deflate the file itself with both, then inflate each result and compare with the input */
        for (int k = 0; k < 2; k++) {
            uint8_t *packed = malloc(n + n / 8 + 0x10000);
            Mem from = {vtable, in, n, 0}, to = {vtable, packed, 0, 0};
            CPU saved = *c;
            c->x[0] = (uint64_t)&from;
            c->x[1] = (uint64_t)&to;
            (k ? G_3868b4 : G_3868b4_orig)(c);
            uint64_t total = c->x[0];
            *c = saved;
            deflates++;
            if (n <= MAX && inflate_run(c, G_526d78_orig, a, packed, MAX) == 1 && !memcmp(a, in, n) && total == to.size)
                deflate_ok++;
            else rt_log("zip-probe: %s deflate %d failed, %llu/%zu bytes\n", path, k, (unsigned long long)total, to.size);
            free(packed);
        }
        free(in);
    }
    fclose(names);
    rt_log("zip-probe: %d streams, inflate %d/%d alike, deflate %d/%d read back\n", streams, same, cases, deflate_ok, deflates);
    return same == cases && deflate_ok == deflates ? 0 : 1;
}
