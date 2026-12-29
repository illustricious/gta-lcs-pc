/* Port tests for engine/src/peds_1.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t this_[0x1000], other[0x1000], assoc[0x80], info[0x100], stats[0x80], matrix[0x80], players[4 * 0x1a0], fight[16];
static uint64_t vtable[64], fight_ptr;
static void virtual_call(CPU *c) { fx_note(0x7713); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); }

FAKE(48ffb8, fx_note(c->x[0]);)
FAKE(4ba328, )
FAKE(4ba3bc, )
FAKE(4ba408, )
FAKE(459258, fx_note(c->x[0]);)
FAKE(453a64, fx_note(c->x[0]);)
FAKE(444658, fx_note(c->x[0]);)
FAKE(4260f0, fx_note(c->x[0]);)
FAKE(42b018, fx_note(c->x[0]); fx_note(c->x[1]); fx_note((uint32_t)c->x[2]); fx_note(c->x[3]); fx_note(c->x[4]); fx_note((uint32_t)c->x[5]); fx_note(c->v[0].d[0] & 0xffffffffu);)

static int on;
int porttest_peds_1_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x51b400: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x51594c: fx_note(addr); fx_note((uint32_t)c->x[0]); c->x[0] = AT(info); return 1;
    case 0x42cdc0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x41b988: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x41b42c: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x435ff0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x41b6c8: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x42727c: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x2ef998: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 4 ? AT(assoc) : 0; return 1;
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next(); return 1;
    case 0x2d2eb8: fx_note(addr); for (int k = 0; k < 6; k++) fx_note(k < 2 ? c->x[k] : (uint32_t)c->x[k]); return 1;
    case 0x327eb0: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x44d724: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x2ea61c: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next() % 500; return 1;
    }
    return 0;
}

void porttest_peds_1(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    uint64_t keep_players = GOT_(0x7f9120), keep_fight = GOT_(0x7fb750), directional = GOT_(0x7fa2e8);
    uint32_t time = M32(GOT_(0x7f9208));
    uint8_t keep_directional = M8(directional);
    uint64_t thunk = rt_thunk(virtual_call, "porttest_peds_1_virtual");
    for (int i = 0; i < 64; i++) vtable[i] = thunk;
    GOT_(0x7f9120) = AT(players), GOT_(0x7fb750) = AT(&fight_ptr);
    fight_ptr = AT(fight);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(other), sizeof other);
        fx_noise(AT(assoc), sizeof assoc);
        fx_noise(AT(info), sizeof info);
        fx_noise(AT(stats), sizeof stats);
        M32(GOT_(0x7f9208)) = rand();
        M8(directional) = rand();
        M64(AT(this_)) = AT(vtable);
        M64(AT(this_) + 0x50) = fx_rnd(3) ? AT(matrix) : 0;
        M64(AT(this_) + 0x70) = AT(matrix);
        M64(AT(this_) + 0x658) = AT(stats);
        M64(AT(this_) + 0x7d0) = 0;
        M32(AT(this_) + 0x3dc) = fx_rnd(3) == 0 ? 0xc : fx_rnd(2) ? 2 + fx_rnd(2) : fx_rnd(2) ? 0x32 + 7 * fx_rnd(2) : fx_rnd(60);
        M32(AT(this_) + 0x370) = fx_rnd(3) == 0 ? (fx_rnd(2) ? 0x2d : 0x30) : fx_rnd(60);
        M32(AT(this_) + 0x650) = fx_rnd(2) ? 0 : fx_rnd(20);
        M32(AT(this_) + 0x270) = fx_rnd(2) ? 0x22 : fx_rnd(60);
        M32(AT(this_) + 0x3e4) = fx_rnd(4);
        if (fx_rnd(2)) M16(AT(this_) + 0x8f2) = 0x67;
        for (int i = 0; i < 4; i++) M64(AT(players) + i * 0x1a0) = fx_rnd(3) ? AT(other) : 0;
        uint64_t leader = fx_rnd(3) ? AT(other) : 0;

        fx_reset_ranges();
        fx_watch(AT(this_), sizeof this_);
        fx_watch(AT(other), sizeof other);
        fx_watch(AT(assoc), sizeof assoc);
        fx_watch(directional, 1);
        memset(fx.s, 0, sizeof fx.s);
        FX_ARGS(this_, rand(), rand(), 0);
        FX_TEST(35fbd0, 0); FX_TEST(419ee8, 0); FX_TEST(42cdb4, 0); FX_TEST(42eca4, 0);
        FX_TEST(431e00, 0); FX_TEST(442800, 0); FX_TEST(440c8c, 0); FX_TEST(44ccc8, 32); FX_TEST(44ccd8, 0);
        FX_TEST(453da4, 64); FX_TEST(461270, 0); FX_TEST(4618ec, 32); FX_TEST(42aa38, 0); FX_TEST(4354a4, 0);
        FX_TEST(460e38, 0); FX_TEST(41a4a4, 0);
        FX_ARGS(fx_rnd(2) ? assoc : 0, this_, 0, 0);
        FX_TEST(433b90, 0); FX_TEST(433de0, 0); FX_TEST(4346e0, 0);
        FX_ARGS(this_, leader, 0, 0); FX_TEST(429d78, 0); FX_TEST(423f64, 0);
        FX_ARGS(fx_rnd(4), 0, 0, 0); FX_TEST(45aa88, 0); FX_TEST(45aaa0, 0);
        FX_ARGS(fx_rnd(3) ? 0x24 + fx_rnd(0x32) : rand(), 0, 0, 0); FX_TEST(4357f0, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    GOT_(0x7f9120) = keep_players, GOT_(0x7fb750) = keep_fight;
    M32(GOT_(0x7f9208)) = time, M8(directional) = keep_directional;
    rt_log("porttest: 3000 rounds of the ped ports 1 done, %d failures\n", fx.failures - failures);
}
