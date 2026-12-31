/* Port tests for engine/src/misc_2.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define NSLOT 30

static uint8_t this_[0x400], other[0x100], data[NSLOT][0x1000], texts[32][4];
static uint64_t bridge_ptr, list_ptr, models_ptr, models[256], nodes[4][2];
static uint8_t bridge[0x200], ped[0x1000], events[0x1000];
static uint16_t list[64];

void porttest_misc_2(CPU *c) {
    static const uint32_t slots[NSLOT] = {
        0x7f9208, 0x7f91e8, 0x7f9b50, 0x7fbbd8, 0x7f9258, 0x7f8fa0, 0x7fcc58, 0x7fbd48, 0x7fa6d0, 0x7fbdc0,
        0x7f91f0, 0x7f9df0, 0x7f9118, 0x7f9120, 0x7fb3d8, 0x7fca78, 0x7fcc40, 0x7fcc30, 0x7fcc38, 0x7fae98,
        0x7fb8d0, 0x7fb508, 0x7fb510, 0x7fb2b8, 0x7fb378, 0x7fc4a8, 0x7f9320, 0x7f9968, 0x7f9608, 0x7fb2c0 };
    uint64_t keep[NSLOT], keep_models = GOT_(0x7f8fb0);
    for (int i = 0; i < NSLOT; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(data[i]);
    GOT_(0x7f9608) = AT(&bridge_ptr), GOT_(0x7fb2c0) = AT(&list_ptr), GOT_(0x7f8fb0) = AT(&models_ptr);
    bridge_ptr = AT(bridge), list_ptr = AT(list), models_ptr = AT(models);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint64_t t = AT(this_), o = AT(other);
        fx_noise(t, sizeof this_);
        fx_noise(o, sizeof other);
        fx_noise(AT(data), sizeof data);
        fx_noise(AT(bridge), sizeof bridge);
        fx_noise(AT(texts), sizeof texts);
        fx_noise(AT(events), sizeof events);
        uint8_t *font = data[3];
        *(float *)data[2] = fx_anyf(0.0f, 2.0f), *(float *)data[1] = fx_anyf(0.0f, 3.0f);
        *(float *)(font + 0x24) = fx_rnd(2) ? 255.0f : fx_anyf(-20.0f, 300.0f);
        *(uint32_t *)data[4] = fx_rnd(7);
        *(uint32_t *)data[5] = fx_rnd(200);
        if (fx_rnd(2)) *(uint32_t *)data[6] |= 0x7f;
        if (fx_rnd(2)) *(uint32_t *)data[7] = 0;
        data[8][0] = fx_rnd(2), data[11][0] = fx_rnd(2), data[12][0] = fx_rnd(4);
        for (int i = 0; i < 4; i++) *(uint64_t *)(data[13] + 0x1a0 * i) = AT(ped);
        *(uint32_t *)(ped + 0x948) = fx_rnd(10);
        for (int i = 0; i < 32; i++) *(uint64_t *)(data[15] + 0x40 * i) = fx_rnd(3) ? AT(texts[i]) : 0;
        *(uint32_t *)data[23] = fx_rnd(40) - 4;
        for (int i = 0; i < 64; i++) list[i] = fx_rnd(50);
        for (int i = 0; i < 256; i++) models[i] = fx_rnd(8) ? 0x1000 + fx_rnd(300) : 0;
        GOT_(0x7f9320) = AT(events);
        *(float *)(this_ + 0x160) = fx_anyf(-0.05f, 0.05f);
        for (int i = 0; i < 6; i++) fx.s[i] = fx_anyf(-700.0f, 900.0f);

        fx_reset_ranges();
        fx_watch(t, sizeof this_);
        fx_watch(AT(data), sizeof data);
        fx_watch(AT(texts), sizeof texts);
        fx_watch(AT(events), sizeof events);
        fx_watch(AT(nodes), sizeof nodes);

        FX_ARGS(0, 0, 0, 0);
        FX_TEST(370d38, 32);
        FX_TEST(4ea428, 32);
        FX_TEST(47d398, 32);
        FX_TEST(478638, 0);
        FX_TEST(478650, 0);
        FX_TEST(478690, 0);
        FX_TEST(4755a8, 0);
        FX_TEST(475690, 0);
        FX_ARGS(o, 0, 0, 0);
        FX_TEST(47551c, 0);
        FX_TEST(4755ec, 0);
        FX_TEST(4756d4, 0);
        FX_TEST(4786cc, 0);
        FX_ARGS(fx_rnd(6) - 1, 0, 0, 0);
        FX_TEST(47563c, 0);
        FX_TEST(485578, 0);
        FX_TEST(46f7f0, 32);
        FX_TEST(3b0290, 32);
        FX_ARGS(fx_rnd(2) ? *(uint16_t *)(bridge + 0x106 + 4 * fx_rnd(2)) : fx_rnd(70000), 0, 0, 0);
        FX_TEST(3b02a8, 32);
        FX_TEST(3b1d38, 32);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(4859cc, 0);
        fx.s[0] = fx_anyf(-1.0f, 2.0f);
        FX_TEST(486e84, 0);
        FX_TEST(486e9c, 0);
        fx.s[0] = fx_anyf(-30.0f, 300.0f);
        FX_TEST(46f6cc, 0);
        FX_TEST(4c2274, 0);
        FX_TEST(4c1658, 0);
        if (fx_rnd(2)) *(uint64_t *)(this_ + 8) = 0;
        FX_TEST(4c19e8, 0);
        FX_TEST(4bfad8, 0);
        FX_TEST(4bffc0, 0);
        FX_TEST(4e7dd4, 0);
        FX_TEST(469338, 0);
        FX_TEST(40a4d4, 0);
        for (int i = 0; i < 16; i++) *(uint32_t *)(this_ + 0x24 * i) = fx_rnd(4);
        FX_ARGS(t, fx_rnd(4), 0, 0);
        FX_TEST(3dda80, 0);
        for (int i = 0; i < 6; i++) *(int32_t *)(this_ + 8 * i) = fx_rnd(4) ? (int)fx_rnd(100) : -1;
        FX_TEST(3dd658, 0);
        FX_ARGS(fx_rnd(60), 0, 0, 0);
        FX_TEST(3de09c, 32);
        for (int i = 0; i < 4; i++) nodes[i][0] = fx_rnd(3) ? AT(nodes[(i + 1) % 4]) : 0, nodes[i][1] = fx_rnd(3) ? AT(nodes[(i + 3) % 4]) : 0;
        static uint64_t head;
        head = fx_rnd(3) ? AT(nodes[1]) : 0;
        fx_watch(AT(&head), sizeof head);
        FX_ARGS(AT(nodes[0]), AT(&head), 0, 0);
        FX_TEST(3ded70, 0);
        FX_TEST(3ded8c, 0);
        uint32_t handle = fx_rnd(20) | (fx_rnd(3) << 16);
        *(uint16_t *)(data[24] + (handle & 0xffff) * 0x1c + 2) = fx_rnd(3);
        FX_ARGS(fx_rnd(8) ? handle : 0xffffffffu, 0, 0, 0);
        FX_TEST(3f2b98, 32);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(3f50a8, 32);
        this_[8] = fx_rnd(4) ? fx_rnd(64) : fx_rnd(8) << 3 * fx_rnd(2);
        FX_TEST(3d21c0, -32);
        *(uint16_t *)(this_ + 0x98) = fx_rnd(9);
        FX_TEST(3af638, 0);
        FX_TEST(49e368, 0);
        *(uint16_t *)(this_ + 8) = fx_rnd(12);
        static uint8_t vectors[32];
        fx_noise(AT(vectors), sizeof vectors);
        FX_ARGS(t, AT(vectors), AT(vectors + 16), 0);
        FX_TEST(4b47a8, 0);
        FX_ARGS(t, fx_rnd(5) ? 0x1000 + fx_rnd(300) : 0, 0, 0);
        FX_TEST(4bd478, 0);
        *(uint16_t *)(this_ + 0x50) = fx_rnd(2) ? fx_rnd(256) : fx_rnd(2) ? 0xffff : 0x8000 + fx_rnd(100);
        FX_TEST(4bd4e0, 64);
        FX_TEST(3333a8, 0);
    }
    for (int i = 0; i < NSLOT; i++) GOT_(slots[i]) = keep[i];
    GOT_(0x7f8fb0) = keep_models;
    rt_log("porttest: 3000 rounds of the misc_2 ports done, %d failures\n", fx.failures - failures);
}
