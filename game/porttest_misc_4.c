/* Port tests for engine/src/misc_4.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define NSLOT 29

static uint8_t this_[0x1000], other[0x1000], data[NSLOT][0x2400];
static uint8_t pools[3][0x18], flags[3][8], ents[3][6 * 0xdc0];
static uint64_t pool_ptr[3], nodes[64][2], refs[64], free_head;
static uint16_t texts[40][256], probe[256];

static void word(uint16_t *s) {
    int n = fx_rnd(4);
    for (int i = 0; i < 8; i++) s[i] = i < n ? 1 + fx_rnd(2) : 0;
}

void porttest_misc_4(CPU *c) {
    static const uint32_t slots[NSLOT] = {
        0x7f91f0, 0x7fbd30, 0x7fa7f0, 0x7fbd60, 0x7fbd68, 0x7fbd48, 0x7fbd98, 0x7fbda0, 0x7fbda8, 0x7f9638,
        0x7f9648, 0x7fbd38, 0x7fbd90, 0x7fbd88, 0x7fbd40, 0x7fbd50, 0x7fbd58, 0x7fbdb0, 0x7fbd70, 0x7fbd78,
        0x7fbd80, 0x7f9208, 0x7fb3d0, 0x7fca78, 0x7fca88, 0x7fca90, 0x7fb0c0, 0x7fb0a0, 0x7fa310 };
    static const uint32_t pool_slots[3] = { 0x7f9a38, 0x7f9720, 0x7f9a40 };
    static const uint32_t sizes[3] = { 0xdc0, 0x7b0, 0x270 };
    uint64_t keep[NSLOT], keep_pools[3], keep_free = GOT_(0x7fa1f8);
    for (int i = 0; i < NSLOT; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(data[i]);
    for (int i = 0; i < 3; i++) keep_pools[i] = GOT_(pool_slots[i]), pool_ptr[i] = AT(pools[i]), GOT_(pool_slots[i]) = AT(&pool_ptr[i]);
    GOT_(0x7fa1f8) = AT(&free_head);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint64_t t = AT(this_), o = AT(other);
        fx_noise(t, sizeof this_);
        fx_noise(o, sizeof other);
        fx_noise(AT(data), sizeof data);
        fx_noise(AT(ents), sizeof ents);
        *(uint32_t *)data[21] = fx_rnd(100000);

        fx_reset_ranges();
        fx_watch(t, sizeof this_);
        fx_watch(AT(data), sizeof data);
        fx_watch(AT(ents), sizeof ents);
        fx_watch(AT(nodes), sizeof nodes);
        fx_watch(AT(&free_head), 8);
        fx_watch(AT(texts), sizeof texts);

        FX_ARGS(fx_rnd(10), fx_rnd(10), 0, 0);
        FX_TEST(484244, 0);
        FX_TEST(4846a0, 0);

        /* queued big messages and the one to remove */
        for (int i = 0; i < 40; i++) word(texts[i]);
        word(probe);
        for (int i = 0; i < 32; i++)
            *(uint64_t *)(data[22] + 0x40 * i) = fx_rnd(5) ? AT(texts[fx_rnd(8)]) : 0;
        FX_ARGS(AT(probe), 0, 0, 0);
        FX_TEST(4c12c8, 0);
        for (int i = 0; i < 32; i++) {
            *(uint64_t *)(data[23] + 0x40 * i) = AT(texts[i]);
            if (!fx_rnd(3)) texts[i][0] = 0;
        }
        if (!fx_rnd(8)) for (int i = 0; i < 255; i++) probe[i] = 3, probe[255] = 0;
        FX_ARGS(AT(probe), 0, 0, 0);
        FX_TEST(4c0de4, 0);
        memset(probe, 0, sizeof probe);

        this_[0xc8] = fx_rnd(30);
        for (int i = 0; i < 16; i++) *(uint32_t *)(data[26] + 4 * i) = fx_rnd(30);
        *(uint32_t *)data[27] = fx_rnd(2) ? 0xffff & ~(1u << fx_rnd(16)) : (uint32_t)rand();
        FX_ARGS(t, fx_rnd(30), 0, 0);
        FX_TEST(3c632c, 32);

        /* pools of entities with reference lists */
        int used = 0;
        for (int p = 0; p < 3; p++) {
            *(uint64_t *)pools[p] = AT(ents[p]);
            *(uint64_t *)(pools[p] + 8) = AT(flags[p]);
            *(uint32_t *)(pools[p] + 0x10) = fx_rnd(6);
            for (int i = 0; i < 6; i++) {
                uint8_t *e = ents[p] + sizes[p] * i;
                flags[p][i] = fx_rnd(3) ? 0 : 0x80;
                uint64_t *link = (uint64_t *)(e + 0x60);
                for (int n = fx_rnd(4); n > 0 && used < 64; n--, used++) {
                    refs[used] = fx_rnd(2) ? AT(e) : o;
                    nodes[used][1] = AT(&refs[used]);
                    *link = AT(&nodes[used][0]);
                    link = &nodes[used][0];
                }
                *link = 0;
            }
        }
        free_head = fx_rnd(2) ? o : 0;
        FX_TEST(35de60, 0);

        for (int i = 0; i < 17; i++) *(uint32_t *)(this_ + 0x24 * i) = fx_rnd(20) ? 5 : 0xffffffffu;
        fx_noise(AT(flags[1]), 8);
        uint32_t index = fx_rnd(6);
        uint32_t handle = index << 8 | (fx_rnd(4) ? flags[1][index] : (uint8_t)rand());
        fx.s[0] = fx_anyf(0.0f, 100.0f);
        FX_ARGS(t, fx_rnd(10) ? handle : (uint32_t)rand() | 0x80000000u, rand(), 0);
        FX_TEST(3dd8e8, 0);

        for (int i = 0; i < 8; i++) {
            uint8_t *r = data[28] + 0x418 * i;
            r[0] = fx_rnd(5) != 0;
            *(uint64_t *)(r + 8) = 1 + fx_rnd(12);
            for (int k = 0; k < 33; k++)
                for (int j = 0; j < 3; j++) *(float *)(r + 0x14 + 16 * k + 4 * j) = fx_anyf(-900.0f, 900.0f);
        }
        for (int j = 0; j < 4; j++) ((float *)other)[j] = fx_anyf(-900.0f, 900.0f);
        fx.s[0] = fx_anyf(-0.5f, 1.5f);
        FX_ARGS(1 + fx_rnd(12), t, 0, 0);
        FX_TEST(3638e8, 32);
        FX_ARGS(1 + fx_rnd(12), o, fx_rnd(2), 0);
        FX_TEST(3634b0, 32);

        fx_noise(o, sizeof other);
        *(uint32_t *)(other + 0x3a8) = fx_rnd(2) ? 5 * fx_rnd(2) : fx_rnd(8);
        FX_ARGS(t, o, 0, 0);
        FX_TEST(3c8720, 0);
    }
    for (int i = 0; i < NSLOT; i++) GOT_(slots[i]) = keep[i];
    for (int i = 0; i < 3; i++) GOT_(pool_slots[i]) = keep_pools[i];
    GOT_(0x7fa1f8) = keep_free;
    rt_log("porttest: 3000 rounds of the misc_4 ports done, %d failures\n", fx.failures - failures);
}
