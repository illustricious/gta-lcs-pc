/* Port tests for engine/src/world_1.rs (CCamera, CCam). */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(a) M32(AT(a))

static uint8_t this_[0x2000], camera[0x1000], vehicle[0x200], ped[0x700], other[0x200], handling[0x100], matrix[0x80],
    spare[0x80], players[4 * 0x1a0], in[64], out[32], g[17][0x80];
static uint64_t has_vehicle, has_ped;
static int on;

FAKE(4af5b8, fx_note(c->x[0]);)
FAKE(4866f8, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(486e7c, fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = fx_next();)
FAKE(5197d4, fx_note(c->x[0]); c->x[0] = AT(matrix);)

int porttest_world_1_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x354150: fx_note(addr); c->x[0] = has_ped; return 1;
    case 0x354114: fx_note(addr); c->x[0] = has_vehicle; return 1;
    case 0x2e1e24:
    case 0x51b400: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x370cfc:
    case 0x370d10: fx_note(addr); return 1;
    }
    return 0;
}

static void floats(void *at, int n, float range) {
    for (int i = 0; i < n; i++) MF32(AT(at) + 4 * i) = fx_anyf(-range, range);
}

void porttest_world_1(CPU *c) {
    static const uint32_t slots[17] = { 0x7f9498, 0x7f9688, 0x7f9690, 0x7f9208, 0x7f96a0, 0x7f96a8, 0x7f9710, 0x7f9738,
                                        0x7f9748, 0x7f9740, 0x7f96d0, 0x7f96e8, 0x7f9750, 0x7f9488, 0x7f9118, 0x7f9190,
                                        0x7f9120 };
    uint64_t keep[17], x8 = c->x[8];
    for (int i = 0; i < 17; i++) keep[i] = GOT_(slots[i]);
    for (int i = 0; i < 15; i++) GOT_(slots[i]) = AT(g[i]);
    GOT_(0x7f9190) = AT(camera), GOT_(0x7f9120) = AT(players);
    on = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(camera), sizeof camera);
        fx_noise(AT(matrix), sizeof matrix);
        fx_noise(AT(handling), sizeof handling);
        fx_noise(AT(g), sizeof g);
        for (int i = 0; i < 4; i++) M64(AT(players) + i * 0x1a0) = AT(ped);
        W(g[14]) = fx_rnd(4);
        M8(AT(g[0])) = fx_rnd(4) == 0, M8(AT(g[1])) = fx_rnd(3) == 0, M8(AT(g[13])) = fx_rnd(3) != 0;
        M8(AT(g[6])) = fx_rnd(4) ? fx_rnd(3) : 0xff;
        floats(g[10], 1, 20.0f), floats(g[11], 1, 20.0f), floats(g[12], 3, 20.0f);
        static const uint32_t states[] = { 0x35, 0x38, 0x3a, 0x3c, 0x32, 1 };
        M32(AT(ped) + 0x3dc) = states[fx_rnd(6)];
        floats(ped + 0x20, 2, 2.0f);
        M64(AT(ped) + 0x608) = AT(other);
        has_ped = fx_rnd(4) ? AT(ped) : 0;
        has_vehicle = fx_rnd(2) ? AT(vehicle) : 0;
        fx_noise(AT(vehicle), sizeof vehicle);
        M64(AT(vehicle) + 0x188) = AT(handling);
        M64(AT(vehicle) + 0x58) = (M64(AT(vehicle) + 0x58) & ~0xeull) | (fx_rnd(3) == 0 ? 6 : fx_rnd(2) ? 4 : 2);
        M64(AT(camera) + 0xae8) = AT(vehicle);
        M16(AT(handling) + 0xce) = fx_rnd(16);

        M8(AT(this_) + 0x8f) = fx_rnd(3);
        for (int i = 0; i < 3; i++) {
            uint64_t cam = AT(this_) + i * 0x298;
            M16(cam + 0x1bc) = fx_rnd(2) ? 0x11 : fx_rnd(3) == 0 ? 0xf : 4 + fx_rnd(22);
            M32(cam + 0x1d8) = fx_rnd(5);
            floats((void *)(cam + 0x34c), 3, 20.0f);
            floats((void *)(cam + 0x264), 1, 100.0f);
            floats((void *)(cam + 0x344), 1, 1.5f);
        }
        M8(AT(this_) + 0x1ae4) = fx_rnd(3) == 0;
        M8(AT(this_) + 0x6d) = fx_rnd(2), M8(AT(this_) + 0x6e) = fx_rnd(3) == 0, M8(AT(this_) + 0x1980) = fx_rnd(4) == 0;
        M32(AT(this_) + 0x1adc) = fx_rnd(3);
        M32(AT(this_) + 0xd0) = fx_rnd(3);
        MF32(AT(this_) + 0x1984) = fx_rnd(2) ? 0.0f : fx_anyf(1.0f, 200.0f);
        floats(this_ + 0x198, 1, 2.0f);
        floats(this_ + 0x12c, 1, 3.0f);
        M32(AT(this_) + 0x90) = M32(AT(g[3])) - fx_rnd(3000);
        for (int i = 0; i < 4; i++) M64(AT(this_) + 0xaf0 + 8 * i) = fx_rnd(2) ? AT(other) + 8 * i : 0;
        M64(AT(this_) + 0x3f0) = AT(vehicle);
        M64(AT(this_) + 0x19d0) = fx_rnd(3) ? AT(spare) : 0;
        floats(this_ + 0x19f0, 16, 1.0f);
        floats(in, 16, 20.0f);

        uint64_t old_matrix = M64(AT(this_) + 0x19d0);
        fx_reset_ranges();
        fx_watch(AT(this_), sizeof this_);
        fx_watch(AT(camera), sizeof camera);
        fx_watch(AT(g), sizeof g);
        fx_watch(AT(out), sizeof out);
        memset(fx.s, 0, sizeof fx.s);

        M64(AT(this_) + 0x19d0) = AT(spare);
        FX_ARGS(this_, 0, 0, 0);
        FX_TEST(32e45c, 0);
        M64(AT(this_) + 0x19d0) = old_matrix;
        FX_ARGS(this_, in, in + 16, 0);
        FX_TEST(326ec0, 0);
        FX_TEST(326f0c, 0);
        FX_TEST(32e0a4, 0);
        FX_TEST(327f00, 0);
        FX_TEST(329914, 0);
        FX_TEST(329d04, -32);
        FX_TEST(329d8c, 32);
        FX_TEST(32e06c, 0);
        FX_TEST(327c64, 0);
        FX_TEST(3268dc, 0);
        FX_ARGS(this_, fx_rnd(2), 0, 0);
        FX_TEST(327c64, 0);
        fx.s[0] = fx_anyf(-1.0f, 3.0f);
        FX_ARGS(this_, fx_rnd(3), 0, 0);
        FX_TEST(328094, 0);
        fx.s[0] = fx_anyf(0.0f, 3.0f);
        for (int i = 1; i < 4; i++) fx.s[i] = fx_anyf(-60.0f, 60.0f);
        FX_ARGS(this_, 0, 0, 0);
        FX_TEST(327df8, 0);
        memset(fx.s, 0, sizeof fx.s);
        fx.x[4] = fx_rnd(3);
        FX_ARGS(this_, fx_rnd(2) ? AT(other) : 0, fx_rnd(3), fx_rnd(3));
        FX_TEST(32b89c, 0);
        fx.x[4] = 0;
        FX_ARGS(this_, in, fx_rnd(3), fx_rnd(3));
        FX_TEST(32e014, 0);
        uint32_t colour = fx_rnd(3) ? 2 : fx_rnd(256);
        FX_ARGS(this_, colour, fx_rnd(4) ? 2 : fx_rnd(256), fx_rnd(4) ? 2 : fx_rnd(256));
        FX_TEST(32e0f4, 0);
        FX_ARGS(this_, fx_rnd(0x32), fx_rnd(100), fx_rnd(100));
        FX_TEST(32e16c, 0);
        FX_ARGS(this_, (int)fx_rnd(5) - 1 & 0xffff, 0, 0);
        FX_TEST(32e33c, 0);
        FX_ARGS(this_, other, 0, 0);
        FX_TEST(32e24c, 0);
        memset(fx.s, 0, sizeof fx.s);

        M8(AT(this_) + 0x1a) = fx_rnd(5) == 0;
        M32(AT(this_) + 0x30) = (int)fx_rnd(5) - 1;
        M32(AT(this_) + 0x34) = 1 + fx_rnd(3);
        floats(this_ + 0x1dc, 20, 20.0f);
        c->x[8] = AT(out);
        FX_ARGS(this_, in, 0, 0);
        FX_TEST(313604, 0);
        c->x[8] = x8;

        M16(AT(this_) + 0x1c) = fx_rnd(3) == 0 ? 4 : fx_rnd(3);
        M8(AT(camera) + 0x6e) = fx_rnd(4) != 0;
        M64(AT(this_) + 0x250) = fx_rnd(2) ? AT(ped) : AT(other);
        FX_ARGS(this_, 0, 0, 0);
        FX_TEST(322c98, 32);
    }
    on = 0;
    for (int i = 0; i < 17; i++) GOT_(slots[i]) = keep[i];
    rt_log("porttest: 3000 rounds of the world_1 ports done, %d failures\n", fx.failures - failures);
}
