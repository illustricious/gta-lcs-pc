/* LCS_PNG_PROBE=<file listing PNG paths>: run the translated prepareForUploadPNG (libpng) and the Rust port on each
 * file and compare the pixels and the upload description, then exit. */
#include "rt.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void G_598310(CPU *);
void G_598310_orig(CPU *);

static void run(CPU *c, void (*fn)(CPU *), uint8_t *task, uint8_t *info, const uint8_t *file, uint32_t size) {
    CPU saved = *c;
    memset(task, 0, 64);
    memset(info, 0, 64);
    memcpy(task + 4, &size, 4);
    memcpy(task + 8, &file, 8);
    memcpy(task + 0x28, &info, 8);
    c->x[0] = (uint64_t)task;
    c->x[1] = 1;
    c->x[2] = 0;
    fn(c);
    *c = saved;
}

int png_probe(CPU *c, const char *list) {
    FILE *names = fopen(list, "r");
    if (!names) return 1;
    char path[1024];
    static uint8_t ta[64], tb[64], ia[64], ib[64];
    int total = 0, same = 0;
    while (fgets(path, sizeof path, names)) {
        path[strcspn(path, "\r\n")] = 0;
        FILE *f = fopen(path, "rb");
        if (!f) continue;
        fseek(f, 0, SEEK_END);
        uint32_t size = (uint32_t)ftell(f);
        fseek(f, 0, SEEK_SET);
        uint8_t *file = malloc(size + 1);
        size = (uint32_t)fread(file, 1, size, f);
        fclose(f);
        run(c, G_598310_orig, ta, ia, file, size);
        run(c, G_598310, tb, ib, file, size);
        uint32_t na, nb;
        uint8_t *pa, *pb;
        memcpy(&na, ta + 0x14, 4);
        memcpy(&nb, tb + 0x14, 4);
        memcpy(&pa, ta + 0x18, 8);
        memcpy(&pb, tb + 0x18, 8);
        size_t differ = 0;
        int worst = 0;
        if (na == nb && pa && pb)
            for (uint32_t i = 0; i < na; i++) {
                int d = abs((int)pa[i] - (int)pb[i]);
                if (d) differ++;
                if (d > worst) worst = d;
            }
        total++;
        if (na == nb && !differ && !memcmp(ia, ib, 0x30) && !memcmp(ta + 4, tb + 4, 4)) same++;
        else rt_log("png-probe: %s: bytes %u/%u, %zu differ, worst %d\n", path, na, nb, differ, worst);
        free(file);
    }
    fclose(names);
    rt_log("png-probe: %d files, %d identical\n", total, same);
    return total == same ? 0 : 1;
}
