/* Shared part of porttest_fx.h. */
#include "porttest_fx.h"

struct fx_state fx;
struct range { uint64_t at; int n; };
static struct range ranges[256];
static int nranges;
static uint8_t before[0x80000], first[0x80000], second[0x80000];
static size_t total;

uint32_t porttest_real;
int porttest_stream_active;
uint64_t porttest_ltm;
int porttest_area_active;
int porttest_rsl_active;
int porttest_stream_faked(uint32_t address, CPU *c) {
    if (!fx.on || !porttest_stream_active) return 0;
    fx_note(address);
    fx_note((uint32_t)c->x[0]);
    if (address != 0x4bbb30) fx_note(c->x[1]);
    if (address == 0x4bb908 || address == 0x3a7c90) fx_note(c->x[2]);
    if (address == 0x3a7d74) fx_note((uint32_t)c->x[2]);
    if (address == 0x4bb7e0 || address == 0x3a7d74) c->x[0] = fx_next() % 4 != 0;
    return 1;
}
uint64_t porttest_releases; /* reference count that such a removal drops to 0 */
uint64_t porttest_streaming; /* when set, a faked RemoveModel also takes the record off the loaded list */
int porttest_ped_active;
int porttest_faked(uint32_t address, CPU *c) {
    if (!fx.on || address == porttest_real) return 0;
    /* ported functions that other ports' tests record: answered by the running test, if any */
    if (address == 0x327df8 || address == 0x32fdc4 || address == 0x460e38 || address == 0x4f8b24 || address == 0x331cc0 || address == 0x4f6374 || address == 0x378ef4 || address == 0x3790e4 || address == 0x44d338 || address == 0x43709c || address == 0x4f7218) return porttest_game_fake(address, c);
    if (address == 0x35dc58 || address == 0x42a020 || address == 0x37359c || address == 0x37e8a8) {
        if (!porttest_ped_active) return 0;
        fx_note(address);
        if (address != 0x37e8a8) fx_note(c->x[0]);
        if (address == 0x35dc58) fx_note(c->x[1]);
        return 1;
    }
    /* these have tests of their own elsewhere: replaced only while porttest_area runs */
    if (!porttest_area_active && (address == 0x3cddc8 || address == 0x373250 || address == 0x35dc00 ||
                                  address == 0x3bc824 || address == 0x507e6c || address == 0x352168 ||
                                  address == 0x37a80c || address == 0x37ad14 || address == 0x37b2bc ||
                                  address == 0x37b7e0)) return 0;
    fx_note(address);
    if (address == 0x4a981c || address == 0x4ad86c) fx_note((uint32_t)c->x[0]);
    if (address == 0x4ab5e4 || address == 0x4ab6d8 || address == 0x4aafe4) fx_note((uint32_t)c->x[0]);
    if (address == 0x4a7df8 || address == 0x4aa76c) fx_note(c->x[0]); /* a position, a list */
    if (address == 0x51a5bc) fx_note(c->x[0]), c->x[0] = porttest_ltm;
    /* CWorld's areas and ground height (porttest_area.c) */
    if (address == 0x373250 || address == 0x3bc824) fx_note(c->x[0]);
    if (address == 0x35dc00) fx_note(c->x[0]), fx_note(c->x[1]);
    if (address == 0x507e6c) fx_note((uint32_t)c->x[0]);
    if (address == 0x352168) fx_note(c->x[0]), fx_note(c->x[1]);
    if (address == 0x37a80c) {
        fx_note(c->x[0]), fx_note(c->x[1]), fx_note((uint32_t)c->x[2] & 1), fx_note(c->x[3]), fx_note((uint32_t)c->x[4] & 0xffff);
        fx_note(c->x[5]), fx_note(*(uint32_t *)&c->v[0].f[0]);
    }
    if (address == 0x37ad14 || address == 0x37b2bc || address == 0x37b7e0) {
        for (int i = 0; i < (address == 0x37b2bc ? 7 : 6); i++) fx_note(i == 4 && address != 0x37b2bc ? c->x[i] & 0xffff : c->x[i]);
        if (address == 0x37b7e0) fx_note((uint32_t)c->x[6] & 1), fx_note((uint32_t)c->x[7] & 1);
    }
    if (address == 0x37e188 || address == 0x37e414) {
        fx_note(c->x[0]);
        for (int i = 0; i < (address == 0x37e188 ? 8 : 4); i++) fx_note(*(uint32_t *)&c->v[i].f[0]);
    }
    if (address == 0x3cddc8) { /* FindNodeClosestToCoors */
        fx_bytes(c->x[1], 16);
        for (int i = 2; i < 7; i++) fx_note((uint32_t)c->x[i]);
        fx_note(*(uint32_t *)&c->v[0].f[0]);
        c->x[0] = fx_next() % 8;
    }
    if (address == 0x37ba70) { /* FindGroundZFor3DCoord */
        for (int i = 0; i < 3; i++) fx_note(*(uint32_t *)&c->v[i].f[0]);
        M8(c->x[0]) = fx_next() % 5 != 0;
        c->v[0].f[0] = c->v[2].f[0] + (float)((int)(fx_next() % 17) - 8) * 0.5f;
    }
    if (address == 0x4aa318) fx_note((uint32_t)c->x[0]), fx_note((uint32_t)c->x[1]);
    if (address == 0x4af0e8) fx_note((uint32_t)c->x[0]);       /* RequestModelStream */
    if (address == 0x4aacc0) fx_note((uint32_t)c->x[0] & 1);   /* LoadAllRequestedModels */
    if (address == 0x4a9ad0) fx_note((uint32_t)c->x[0]), c->x[0] = fx_next() % 2; /* ProcessLoadingChannel */
    if (address == 0x4ae100 || address == 0x4adbd8)            /* ConvertBufferToObject, ConvertModelBufferChunk */
        fx_note(c->x[0]), fx_note((uint32_t)c->x[1]), c->x[0] = fx_next() % 2;
    if (address == 0x4abb78) fx_note((uint32_t)c->x[0]), c->x[0] = fx_next() % 2; /* AreAnimsUsedByRequestedModels */
    if (address == 0x4abda8) c->x[0] = fx_next() % 2;                             /* RemoveLoadedVehicle */
    if (address == 0x4a981c && porttest_streaming) {
        uint64_t record = porttest_streaming + (uint32_t)c->x[0] * 0x20ull, next = M64(record + 8), prev = M64(record + 0x10);
        if (next) M64(next + 8) = prev, M64(prev) = next, M64(record + 8) = 0, M64(record + 0x10) = 0;
        M8(record + 0x18) = 0;
        if (porttest_releases) M16(porttest_releases) = 0; /* removing one model can free another */
    }
    return 1;
}
void fx_note(uint64_t v) { if (fx.n < 4096) fx.log[fx.n++] = v; }
uint32_t fx_next(void) { fx.seed ^= fx.seed << 13; fx.seed ^= fx.seed >> 17; fx.seed ^= fx.seed << 5; return fx.seed; }
void fx_bytes(uint64_t at, int n) {
    uint64_t h = 1469598103934665603ull;
    for (int i = 0; i < n; i++) h = (h ^ M8(at + i)) * 1099511628211ull;
    fx_note(h);
}
void fx_reset_ranges(void) { nranges = 0; total = 0; }
void fx_watch(uint64_t at, int n) {
    if (nranges == 256 || total + n > sizeof before) { rt_log("porttest: fx_watch overflow\n"); abort(); }
    ranges[nranges].at = at;
    ranges[nranges++].n = n;
    total += n;
}
static void save(uint8_t *to) {
    size_t off = 0;
    for (int i = 0; i < nranges; i++) memcpy(to + off, (void *)ranges[i].at, ranges[i].n), off += ranges[i].n;
}
static void restore(void) {
    size_t off = 0;
    for (int i = 0; i < nranges; i++) memcpy((void *)ranges[i].at, before + off, ranges[i].n), off += ranges[i].n;
}
unsigned fx_rnd(unsigned n) { return (unsigned)((((unsigned)rand() << 15) ^ (unsigned)rand()) % n); }
float fx_anyf(float lo, float hi) {
    unsigned k = fx_rnd(12);
    return k == 0 ? 0.0f : k == 1 ? 1.0f : k == 2 ? hi : k == 3 ? lo : lo + (hi - lo) * (float)fx_rnd(100000) / 100000.0f;
}
void fx_noise(uint64_t at, int n) { for (int i = 0; i < n; i++) M8(at + i) = (uint8_t)rand(); }

void fx_twice(CPU *c, void (*orig)(CPU *), void (*port)(CPU *), uint32_t entry, int bits) {
    static uint64_t first_log[4096];
    uint32_t seed = (uint32_t)rand() | 1;
    uint64_t result[2];
    int first_n = 0;
    save(before);
    for (int run = 0; run < 2; run++) {
        CPU t = *c;
        for (int i = 0; i < 8; i++) t.x[i] = fx.x[i], t.v[i].f[0] = fx.s[i];
        restore();
        fx.on = 1;
        fx.seed = seed;
        fx.n = 0;
        (run ? port : orig)(&t);
        fx.on = 0;
        result[run] = bits == 64 ? t.x[0] : bits == 32 ? (uint32_t)t.x[0] : bits == -32 ? (uint32_t)t.v[0].d[0] : 0;
        save(run ? second : first);
        if (!run) memcpy(first_log, fx.log, 8 * fx.n), first_n = fx.n;
    }
    int calls = first_n != fx.n || memcmp(first_log, fx.log, 8 * fx.n) != 0;
    int memory = memcmp(first, second, total) != 0;
    if ((calls || memory || result[0] != result[1]) && fx.failures++ < 20)
        rt_log("porttest: MISMATCH 0x%x calls %d memory %d result %llx/%llx\n", entry, calls, memory,
               (unsigned long long)result[0], (unsigned long long)result[1]);
}

/* for the recorders of game/porttest.c that the porttest_*.c tests also reach (it cannot include porttest_fx.h) */
int porttest_fx_on(void) { return fx.on; }
void porttest_fx_note(uint64_t v) { fx_note(v); }
