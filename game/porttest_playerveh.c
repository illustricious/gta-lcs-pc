/* Port tests for engine/src/playerveh.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t this_[0x1000], other[0x200], assoc[3][0x80], names[2][32], hier[2][16], info[0x100], matrix[0x80], node[16], players[4 * 0x1a0];
static uint64_t vtable[64], models[64], models_ptr;
static uint32_t assoc_count;

static uint64_t next_assoc(uint64_t at) {
    uint32_t i = at ? (uint32_t)((at - AT(assoc)) / sizeof assoc[0]) + 1 : 0;
    return i < assoc_count ? AT(assoc[i]) : 0;
}

FAKE(4c7db4, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]);)
FAKE(519ce8, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]);)
FAKE(3d1d60, fx_note(c->x[0]); c->x[0] = fx_next() % 2;)
FAKE(51efd8, fx_note(c->x[0]);)

static int on;
int porttest_playerveh_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x2ef998: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 4 ? AT(assoc[0]) : 0; return 1;
    case 0x2ea738: fx_note(addr); fx_note((uint32_t)c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 3 ? AT(assoc[1]) : 0; return 1;
    case 0x2ea770: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); c->x[0] = fx_next() % 3 ? AT(assoc[2]) : 0; return 1;
    case 0x51594c: fx_note(addr); fx_note((uint32_t)c->x[0]); c->x[0] = AT(info); return 1;
    case 0x469ff0: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x51b400: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x4f71cc: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x46c0f8: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); return 1;
    case 0x4eb24c: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next() % 2; return 1;
    case 0x2efae8: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = next_assoc(0); return 1;
    case 0x2efb20: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = next_assoc(c->x[0]); return 1;
    case 0x4b92f8: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next() % 2; return 1;
    case 0x4b93d8: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next(); return 1;
    }
    return 0;
}

static void horn_call(CPU *c) { fx_note(0x7714); fx_note(c->x[0]); } /* takes no argument */
static void virtual_call(CPU *c) { fx_note(0x7713); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 4; }

void porttest_playerveh(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    extern uint64_t porttest_ltm;
    static const uint32_t moved[] = { 0x7f9120, 0x7f8fb0 };
    uint64_t keep[2], keep_ltm = porttest_ltm, count = GOT_(0x7f8fa0), paused = GOT_(0x7f9498);
    uint32_t keep_count = M32(count);
    uint8_t keep_paused = M8(paused);
    for (int i = 0; i < 2; i++) keep[i] = GOT_(moved[i]);
    uint64_t thunk = rt_thunk(virtual_call, "porttest_playerveh_virtual");
    for (int i = 0; i < 64; i++) vtable[i] = thunk;
    vtable[0x148 / 8] = rt_thunk(horn_call, "porttest_playerveh_horn");
    GOT_(0x7f9120) = AT(players), GOT_(0x7f8fb0) = AT(&models_ptr);
    models_ptr = AT(models), porttest_ltm = AT(matrix);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(other), sizeof other);
        fx_noise(AT(assoc), sizeof assoc);
        fx_noise(AT(matrix), sizeof matrix);
        assoc_count = fx_rnd(4);
        M32(count) = fx_rnd(60);
        M8(paused) = fx_rnd(4) == 0;
        for (int i = 0; i < 64; i++) models[i] = AT(node) + i;
        for (int i = 0; i < 2; i++) {
            memset(names[i], 0, sizeof names[i]);
            names[i][8] = 'a' + fx_rnd(2);
            M64(AT(assoc[i]) + 0x30) = AT(names[i]);
        }
        static const uint32_t kinds[] = { 0, 5, 9 };
        uint32_t kind = kinds[1 + fx_rnd(2)];
        M32(AT(info) + 0x60) = fx_rnd(10);
        for (int i = 0; i < 10; i++) M32(AT(this_) + 0x6a8 + i * 0x1c) = kinds[fx_rnd(3)];
        M32(AT(this_) + 0x3dc) = fx_rnd(3) == 0 ? 0x16 : fx_rnd(2) ? 0x10 : fx_rnd(40);
        M8(AT(this_) + 0x7cc) = fx_rnd(10);
        if (fx_rnd(2)) M8(AT(this_) + 0xda0) &= ~7;
        M16(AT(this_) + 0x7c) = (int)fx_rnd(70) - 6;
        M64(AT(this_)) = AT(vtable);
        M64(AT(this_) + 0x50) = fx_rnd(3) ? AT(matrix) : 0;
        M64(AT(this_) + 0x70) = fx_rnd(4) ? AT(other) : 0;
        M64(AT(other)) = AT(vtable);
        M64(AT(other) + 0x70) = AT(node);
        if (fx_rnd(2)) M64(AT(other) + 0x58) = (M64(AT(other) + 0x58) & ~0xeull) | 6;
        for (int i = 0; i < 4; i++) M64(AT(players) + i * 0x1a0) = fx_rnd(3) ? AT(other) : 0;
        static const int nodes[] = { 0x3b0, 0x4c0 };
        for (int n = 0; n < 2; n++)
            for (int i = 0; i < 8; i++)
                if (n == 1 || i < 4) M64(AT(this_) + nodes[n] + 8 * i) = fx_rnd(3) ? AT(node) : 0;
        static uint32_t position[4];
        for (int i = 0; i < 3; i++) position[i] = fx_rnd(5) ? (uint32_t)(rand() << 16 ^ rand()) : 0x80000000u;
        uint64_t held = fx_rnd(2) ? AT(other) : AT(node);
        for (int i = 0; i < 4; i++) {
            if (fx_rnd(2)) M64(AT(this_) + 0x710 + 8 * i) = held;
            if (fx_rnd(2)) M64(AT(this_) + 0x628 + 8 * i) = held;
        }

        fx_reset_ranges();
        fx_watch(AT(this_), sizeof this_);
        fx_watch(AT(assoc), sizeof assoc);
        fx_watch(AT(players), sizeof players);
        fx_watch(AT(position), sizeof position);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(fx_rnd(4), 0, 0, 0);
        FX_TEST(45aa38, 0);
        FX_ARGS(this_, kind, fx_rnd(2), fx_rnd(2));
        FX_TEST(45f57c, 0);
        FX_TEST(45fba8, 32);
        FX_TEST(4618ac, 32);
        FX_TEST(330484, 0);
        if (M64(AT(this_) + 0x70)) FX_TEST(3308e0, 0);
        FX_TEST(4cd928, 0);
        FX_TEST(4d899c, 0);
        FX_ARGS(this_, fx_rnd(8), position, 0);
        FX_TEST(4c59cc, 0);
        FX_TEST(4c63d0, 32);
        FX_TEST(4c6450, 32);
        FX_TEST(4c64b4, 32);
        FX_ARGS(this_, fx_rnd(4), position, 0);
        FX_TEST(4d9924, 0);
        FX_ARGS(this_, fx_rnd(8), fx_rnd(7), fx_rnd(2));
        FX_TEST(4c770c, 0);
        FX_ARGS(this_, position, 0, 0);
        FX_TEST(4ceff4, 0);
        FX_TEST(4def08, 0);
        FX_ARGS(this_, rand(), 0, 0);
        FX_TEST(4c4b38, 0);
        FX_TEST(4d98d4, 0);
        FX_ARGS(this_, other, 0, 0);
        FX_TEST(4dae04, 0);
        FX_ARGS(this_, held, 0, 0);
        FX_TEST(4d6ab0, 0);
        FX_TEST(4e2ac4, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    porttest_ltm = keep_ltm;
    for (int i = 0; i < 2; i++) GOT_(moved[i]) = keep[i];
    M32(count) = keep_count, M8(paused) = keep_paused;
    rt_log("porttest: 3000 rounds of the player and vehicle ports done, %d failures\n", fx.failures - failures);
}
