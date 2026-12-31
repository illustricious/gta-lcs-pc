/* Port tests for engine/src/misc_1.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t this_[0x400], other[0x100], third[0x100], globals[16][64], blocks[0x300];
static uint64_t block_ptr, vt_ptr;
static uint16_t text[64];

static void floats(uint8_t *p, int n) {
    for (int i = 0; i + 4 <= n; i += 4) *(float *)(p + i) = fx_rnd(6) ? fx_anyf(-60.0f, 60.0f) : fx_rnd(2) ? NAN : 0.0f;
}

void porttest_misc_1(CPU *c) {
    static const uint32_t slots[] = { 0x7f9770, 0x7f9788, 0x7f9790, 0x7f97b8, 0x7f97c0, 0x7f97c8, 0x7f9780, 0x7f9768,
                                      0x7f9778, 0x7f9798, 0x7f9208, 0x7fcc30, 0x7f9230, 0x7fb580, 0x7fb238, 0x7faa70 };
    uint64_t keep[16];
    static uint8_t keep_route[4000];
    uint64_t route = G_BASE + 0x8b6204;
    memcpy(keep_route, (void *)route, sizeof keep_route);
    for (int i = 0; i < 16; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(globals[i]);
    GOT_(0x7fb238) = AT(blocks);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint64_t t = AT(this_), o = AT(other), q = AT(third);
        fx_noise(t, sizeof this_);
        fx_noise(o, sizeof other);
        fx_noise(q, sizeof third);
        for (int i = 0; i < 16; i++) fx_noise(AT(globals[i]), 64);
        fx_noise(AT(blocks), sizeof blocks);
        *(float *)globals[12] = fx_anyf(0.0f, 0.4f), *(float *)globals[13] = fx_anyf(0.0f, 0.4f);
        if (fx_rnd(2)) globals[0][0] = fx_rnd(24);
        for (int i = 0; i < 6; i++) fx.s[i] = fx_anyf(-60.0f, 60.0f);

        fx_reset_ranges();
        fx_watch(t, sizeof this_);
        fx_watch(AT(globals), sizeof globals);
        fx_watch(AT(blocks), sizeof blocks);
        fx_watch(route, sizeof keep_route);

        FX_ARGS(rand(), 0, 0, 0);
        FX_TEST(32e888, 0);
        FX_TEST(32e8f4, -32);
        FX_TEST(32ebf4, 0);
        FX_TEST(32ec34, 0);
        FX_TEST(32ec90, 0);
        FX_TEST(3dabdc, 0);
        FX_TEST(458f8c, 0);

        fx.x[4] = rand();
        FX_ARGS(t, o, q, rand());
        FX_TEST(3a647c, 0);
        FX_TEST(3a64c0, 0);
        FX_TEST(3a650c, 0);
        FX_TEST(3a6558, 0);
        FX_TEST(3a7470, 0);
        FX_TEST(3a74c4, 0);
        FX_ARGS(t, o, rand(), rand());
        FX_TEST(3a74dc, 0);
        FX_TEST(457354, 0);
        FX_TEST(412c90, 0);
        FX_TEST(38514c, 0);

        floats(this_, 0x40);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(352764, 32);
        FX_TEST(3527ac, 32);
        if (fx_rnd(3) == 0) *(float *)(this_ + 0xc) = *(float *)(this_ + 4 * fx_rnd(2));
        FX_TEST(4eb1ec, -32);
        FX_TEST(4eb21c, -32);
        FX_TEST(4eb2f8, -32);
        FX_TEST(4eb2d4, 32);
        fx.s[0] = fx_anyf(-0.5f, 2.0f);
        FX_TEST(4eb38c, 0);
        FX_TEST(4e7264, 0);
        FX_TEST(4e7280, 0);

        for (int i = 0; i < 64; i++) text[i] = i < 63 && fx_rnd(12) ? 1 + fx_rnd(60000) : 0;
        FX_ARGS(AT(text), 0, 0, 0);
        FX_TEST(4be3b8, 32);
        floats(other, 0x50), floats(third, 0x50);
        static uint8_t ped[0x700];
        *(uint64_t *)(ped + 0x610) = fx_rnd(5) ? q : 0;
        FX_ARGS(AT(ped), o, 0, 0);
        FX_TEST(4190f0, 32);
        FX_ARGS(t, fx_rnd(8), 0, 0);
        FX_TEST(415754, 32);
        uint32_t id = 1 + fx_rnd(3);
        for (int i = 0; i < 3; i++) *(uint32_t *)(this_ + 0x44 + 0x58 * i) = 1 + fx_rnd(3);
        *(uint32_t *)this_ = 1 + fx_rnd(3);
        FX_ARGS(t, id, 0, 0);
        FX_TEST(3cb444, 0);
        FX_TEST(3cb468, 0);
    }
    for (int i = 0; i < 16; i++) GOT_(slots[i]) = keep[i];
    memcpy((void *)route, keep_route, sizeof keep_route);
    rt_log("porttest: 3000 rounds of the misc_1 ports done, %d failures\n", fx.failures - failures);
}
