/* Port tests for engine/src/world_3.rs (CEntity, CObject). */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define POOL 8

static uint8_t this_[0x400], matrix[0x80], parent[0x100], colmodel[0x40], info[0x100], special[0x40], count[4], camera[16],
    scorched[4], entries[POOL * 0x270], flags[POOL], in[32];
static struct { uint64_t entries, flags; uint32_t size, first; } pool;
static uint64_t vtable[16], models[16], models_ptr, pool_ptr, special_ptr;
static int on;

FAKE(331d94, fx_note(c->x[0]); c->x[0] = fx_next() % 2;)
FAKE(32feec, fx_note(c->x[0]); c->x[0] = fx_next();)
FAKE(47aa80, fx_note(c->x[0]);)
FAKE(40e840, fx_note(c->x[0]);)
FAKE(4ba3e8, )

int porttest_world_3_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x4ba408: fx_note(addr);  return 1;
    case 0x4ba3bc: fx_note(addr);  return 1;
    case 0x4b9fe8: fx_note(addr); fx_note(*(uint32_t *)&c->v[0].f[0]); return 1;
    case 0x4ba3d0: fx_note(addr);  return 1;
    case 0x4ba480: fx_note(addr);  return 1;
    case 0x469e34: fx_note(addr); fx_note(c->x[0]); c->x[0] = AT(colmodel); return 1;
    case 0x32e4c4:
        fx_note(addr); fx_note(c->x[0]); fx_bytes(c->x[1], 12); fx_note(*(uint32_t *)&c->v[0].f[0]);
        c->x[0] = fx_next() % 2;
        return 1;
    case 0x469fd8: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next(); return 1;
    case 0x3308cc: fx_note(addr); fx_note(c->x[0]); return 1;
    }
    return 0;
}

static void virtual_call(CPU *c) { fx_note(0x7713); fx_note(c->x[0]); c->x[0] = fx_next(); }

void porttest_world_3(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    static const uint32_t slots[] = { 0x7f8fa0, 0x7f8fb0, 0x7f9608, 0x7f9190, 0x7f9a40, 0x7fa2e8 };
    uint64_t keep[6];
    for (int i = 0; i < 6; i++) keep[i] = GOT_(slots[i]);
    models_ptr = AT(models), pool_ptr = AT(&pool), special_ptr = AT(special);
    GOT_(0x7f8fa0) = AT(count), GOT_(0x7f8fb0) = AT(&models_ptr), GOT_(0x7f9608) = AT(&special_ptr);
    GOT_(0x7f9190) = AT(camera), GOT_(0x7f9a40) = AT(&pool_ptr), GOT_(0x7fa2e8) = AT(scorched);
    uint64_t thunk = rt_thunk(virtual_call, "porttest_world_3_virtual");
    for (int i = 0; i < 16; i++) vtable[i] = thunk;
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(matrix), sizeof matrix);
        fx_noise(AT(info), sizeof info);
        M64(AT(this_)) = AT(vtable);
        M64(AT(this_) + 0x50) = fx_rnd(3) ? AT(matrix) : 0;
        M64(AT(this_) + 0x70) = fx_rnd(3) ? AT(parent) : 0;
        for (int i = 0; i < 16; i++) {
            MF32(AT(this_) + 0x10 + 4 * i) = fx_anyf(-10.0f, 10.0f);
            MF32(AT(colmodel) + 4 * i) = fx_anyf(-10.0f, 10.0f);
        }
        for (int i = 0; i < 4; i++) MF32(AT(in) + 4 * i) = fx_anyf(-10.0f, 10.0f);
        M16(AT(this_) + 0x7c) = fx_rnd(16);
        for (int i = 0; i < 16; i++) models[i] = AT(info) + i;
        M32(AT(count)) = fx_rnd(17);
        for (int i = 0; i < 14; i++) M16(AT(special) + 0x20 + 2 * i) = fx_rnd(40);
        pool.entries = AT(entries), pool.flags = AT(flags), pool.size = fx_rnd(POOL), pool.first = fx_rnd(POOL);
        for (int i = 0; i < POOL; i++) {
            flags[i] = fx_rnd(3) == 0 ? 0x80 : fx_rnd(0x80);
            uint64_t o = AT(entries) + i * 0x270;
            M64(o) = AT(vtable);
            M8(o + 0x1f4) = 1 + fx_rnd(3);
            for (int k = 0; k < 3; k++) MF32(o + 0x40 + 4 * k) = fx_anyf(-10.0f, 10.0f);
        }
        flags[POOL - 1] = 0x80;

        fx_reset_ranges();
        fx_watch(AT(this_), sizeof this_);
        fx_watch(AT(matrix), sizeof matrix);
        fx_watch(AT(scorched), sizeof scorched);
        fx_watch(AT(flags), sizeof flags);
        fx_watch(AT(&pool), sizeof pool);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(this_, 0, 0, 0);
        FX_TEST(331cc0, 32);
        FX_TEST(331d78, 32);
        FX_TEST(3326f0, -32);
        if ((int)M32(AT(count)) > (int16_t)M16(AT(this_) + 0x7c)) FX_TEST(3313f4, 0);
        FX_TEST(32fc18, 32);
        FX_TEST(32fc20, 0);
        FX_TEST(32fc24, 0);
        FX_TEST(32fc28, 0);
        FX_TEST(32fc2c, 0);
        FX_TEST(32fc30, 0);
        FX_TEST(35fa38, 32);
        FX_TEST(35fa40, 0);
        M8(AT(this_) + 0x5a) = fx_rnd(3) ? 0 : 0x20;
        M16(AT(this_) + 0x1f5) = fx_rnd(2) ? (fx_rnd(2) << 8) : rand();
        FX_TEST(35fa44, 32);
        FX_ARGS(this_, fx_rnd(2), 0, 0);
        FX_TEST(35fab8, 0);
        FX_ARGS(this_, fx_rnd(40), 0, 0);
        FX_TEST(32fdc4, 0);
        FX_TEST(3300cc, 0);
        FX_TEST(40ea38, 0);
        FX_ARGS(this_, (int)fx_rnd(20) - 3, 0, 0);
        FX_TEST(40ea48, 0);
        M64(AT(this_) + 0x58) &= ~0x800ull; /* the moving list is the real one */
        FX_ARGS(this_, fx_rnd(3) ? AT(parent) : 0, in, 0);
        FX_TEST(40e7b8, 0);
        FX_ARGS(this_, in, 0, 0);
        FX_TEST(40ea80, 0);
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(40eb54, 0);
        FX_TEST(40ebf8, 0);
        fx.s[0] = fx_anyf(0.0f, 20.0f);
        FX_ARGS(in, 0, 0, 0);
        FX_TEST(40ec9c, 0);
        FX_ARGS(AT(entries) + fx_rnd(POOL) * 0x270, 0, 0, 0);
        FX_TEST(40c0a0, 0);
        FX_ARGS(0, (fx_rnd(POOL - 1) << 8) | fx_rnd(256), 0, 0);
        FX_TEST(40c1a8, 64);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    for (int i = 0; i < 6; i++) GOT_(slots[i]) = keep[i];
    rt_log("porttest: 3000 rounds of the world_3 ports done, %d failures\n", fx.failures - failures);
}
