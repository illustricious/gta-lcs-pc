/* Port tests for engine/src/world_4.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define POOL 8

static uint8_t this_[0x2000], camera[0x1000], target[0x400], player[0x900], peds[3][0x400], streaming[0x30480],
    view[16], entries[POOL * 0x270], flags[POOL], g[6][16];
static struct { uint64_t entries, flags; uint32_t size, first; } pool;
static uint64_t players[4 * 0x34], rsl_camera, stream_ptr, pool_ptr, vtable[16];
static int on;

FAKE(5197a4, fx_note(c->x[0]); fx_note(*(uint32_t *)&c->v[0].f[0]); c->x[0] = fx_next();)
FAKE(37c934, fx_bytes(c->x[0], 16); for (int i = 1; i < 8; i++) fx_note((uint32_t)c->x[i]);
     fx_note(M8(c->x[31])); fx_note(M8(c->x[31] + 8)); fx_note(*(uint32_t *)&c->v[0].f[0]);
     c->x[0] = fx_next() % 4 ? AT(peds[fx_next() % 3]) : 0;)
FAKE(5682c8, )
FAKE(30f9b0, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]);)
FAKE(30f9cc, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next();)
FAKE(333214, fx_note(c->x[0]);)
FAKE(352404, fx_note(c->x[0]);)
FAKE(40bb08, fx_note(c->x[0]); c->x[0] = fx_next();)
FAKE(40bf1c, fx_note(c->x[0]);)
FAKE(32f4b8, fx_note(c->x[0]);)

int porttest_world_4_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next(); return 1;
    case 0x51980c: fx_note(addr); fx_note(c->x[0]); c->v[0].f[0] = (float)(fx_next() % 100) * 0.1f; return 1;
    case 0x354150: fx_note(addr); c->x[0] = AT(peds[0]); return 1;
    case 0x2e1da4:
    case 0x51b400: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next(); return 1;
    }
    return 0;
}

static void create_object(CPU *c) { fx_note(0x7713); fx_note(c->x[0]); }

static void floats(uint64_t at, int n, float range) {
    for (int i = 0; i < n; i++) MF32(at + 4 * i) = fx_anyf(-range, range);
}

void porttest_world_4(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    static const uint32_t slots[] = { 0x7f91e8, 0x7f9208, 0x7f96a8, 0x7f9710, 0x7f9098, 0x7f9118, 0x7f9190, 0x7f9120,
                                      0x7f9330, 0x7f93a0, 0x7f9060, 0x7f9a40, 0x7f9178, 0x7fcdb0,
                                      0x7f9608, 0x7fb548 };
    static uint8_t disabled[8], water[0x6000];
    static uint64_t water_ptr;
    static float levels[4];
    static uint8_t special[0x40];
    static uint64_t special_ptr;
    uint64_t keep[16], x31 = c->x[31];
    for (int i = 0; i < 16; i++) keep[i] = GOT_(slots[i]);
    for (int i = 0; i < 6; i++) GOT_(slots[i]) = AT(g[i]);
    GOT_(0x7f9190) = AT(camera), GOT_(0x7f9120) = AT(players), GOT_(0x7f9330) = AT(&rsl_camera);
    GOT_(0x7f93a0) = AT(view), GOT_(0x7f9060) = AT(&stream_ptr), GOT_(0x7f9a40) = AT(&pool_ptr);
    GOT_(0x7f9178) = AT(disabled), water_ptr = AT(water), GOT_(0x7fcdb0) = AT(&water_ptr); /* no collision loading; a water map of one level */
    M64(AT(water) + 8) = AT(levels);
    disabled[0] = 1, stream_ptr = AT(streaming), pool_ptr = AT(&pool);
    uint64_t thunk = rt_thunk(create_object, "porttest_world_4_virtual");
    for (int i = 0; i < 16; i++) vtable[i] = thunk;
    special_ptr = AT(special), GOT_(0x7f9608) = AT(&special_ptr);
    GOT_(0x7fb548) = AT(vtable) - 0x10;
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(camera), sizeof camera);
        fx_noise(AT(target), sizeof target);
        floats(AT(g[0]), 1, 5.0f);
        M32(AT(g[1])) = rand();
        floats(AT(g[2]), 1, 1.0f);
        M8(AT(g[5])) = fx_rnd(4);
        rsl_camera = rand();
        for (int i = 0; i < 14; i++) M16(AT(special) + 0x20 + 2 * i) = fx_rnd(40);
        for (int i = 0; i < 4; i++) players[i * 0x34] = AT(player);
        M16(AT(player) + 0x898) = fx_rnd(4);
        for (int i = 0; i < 3; i++) {
            M64(AT(player) + 0x848 + 8 * i) = fx_rnd(3) ? AT(peds[i]) : 0;
            M32(AT(peds[i]) + 0x3dc) = fx_rnd(3) ? 1 : 0x37;
            M64(AT(peds[i]) + 0x58) = (uint64_t)rand() << 40 ^ (uint64_t)rand() << 16 ^ (fx_rnd(3) ? 6 : 2);
            floats(AT(peds[i]) + 0x40, 2, 2.0f);
        }
        floats(AT(camera) + 0x10, 2, 1.0f);
        floats(AT(camera) + 0xaa0, 2, 1.0f);
        floats(AT(view), 3, 3.0f);
        floats(AT(this_) + 0x17c, 4, 3.0f);
        floats(AT(this_) + 0x19c, 3, fx_rnd(3) ? 3.0f : 0.0f);
        floats(AT(this_) + 0x1ac, 4, 3.0f);
        floats(AT(target), 3, 3.0f);
        floats(AT(target) + 0x40, 2, 1.0f);
        memset(water + 0x10, fx_rnd(3) ? 1 : 0x80, sizeof water - 0x10);
        floats(AT(levels), 4, 3.0f);
        floats(AT(target) + 0x48, 1, 5.0f);
        M64(AT(target) + 0x58) = fx_rnd(2) ? 6 : 2;
        M16(AT(target) + 0x182) = fx_rnd(2) << 4;
        M16(AT(target) + 0x2d2) = fx_rnd(3) == 0 ? 0x100 : 0;
        M32(AT(target) + 0x1c8) = fx_rnd(3) == 0 ? 0x10000 : 0;
        M8(AT(this_) + 0x1980) = fx_rnd(4) != 0;
        M16(AT(this_) + 0x1a90) = fx_rnd(3), M16(AT(this_) + 0x1a9a) = fx_rnd(3);
        floats(AT(this_) + 0x1a68, 2, fx_rnd(3) ? 3.0f : 0.0f);
        MF32(AT(this_) + 0x1984) = fx_rnd(3) == 0 ? 255.0f : fx_anyf(0.0f, 255.0f);
        floats(AT(this_) + 0x1a64, 1, 255.0f);
        M8(AT(this_) + 0x198b) = fx_rnd(3) != 0, M8(AT(this_) + 0x198c) = fx_rnd(2);
        M64(AT(streaming) + 0x30470) = fx_rnd(2) ? AT(peds[1]) : 0;
        pool.entries = AT(entries), pool.flags = AT(flags), pool.size = POOL, pool.first = fx_rnd(POOL);
        fx_noise(AT(flags), sizeof flags);

        fx_reset_ranges();
        fx_watch(AT(this_), sizeof this_);
        fx_watch(AT(camera), sizeof camera);
        fx_watch(AT(peds), sizeof peds);
        fx_watch(AT(streaming) + 0x30460, 0x20);
        fx_watch(AT(g), sizeof g);
        fx_watch(AT(flags), sizeof flags);
        fx_watch(AT(&pool), sizeof pool);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(this_, target, 0, 0);
        FX_TEST(31efac, 0);
        FX_TEST(3134a4, 0);
        FX_TEST(322ae8, 0);
        FX_TEST(322b74, 0);
        FX_TEST(31b00c, 0);
        FX_TEST(31b2d4, 0);
        FX_TEST(31393c, 0);
        M64(AT(this_) + 0x250) = fx_rnd(5) ? AT(target) : 0;
        FX_TEST(313ba4, 32);
        FX_TEST(32e660, 0);
        FX_TEST(32bcb8, 0);
        FX_TEST(32be14, 0);
        FX_TEST(4a6750, 0);
        FX_ARGS(target, 0, 0, 0);
        FX_TEST(4af898, 0);

        M64(AT(this_) + 0x50) = fx_rnd(2) ? AT(target) : 0;
        M64(AT(this_) + 0x60) = 0;
        FX_ARGS(this_, 0, 0, 0);
        FX_TEST(32fcbc, 0);
        FX_TEST(32fd3c, 0);
        FX_TEST(32fda0, 0);
        FX_TEST(3478f4, 0);
        FX_TEST(3479c4, 0);
        FX_TEST(347a00, 0);
        FX_TEST(40b9c0, 0);
        M16(AT(this_) + 0x7c) = 0xffff;
        FX_ARGS(this_, fx_rnd(40), 0, 0);
        FX_TEST(40ba68, 0);
        FX_ARGS(AT(entries) + fx_rnd(POOL) * 0x270, 0, 0, 0);
        FX_TEST(40c034, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    c->x[31] = x31;
    for (int i = 0; i < 16; i++) GOT_(slots[i]) = keep[i];
    rt_log("porttest: 3000 rounds of the world_4 ports done, %d failures\n", fx.failures - failures);
}
