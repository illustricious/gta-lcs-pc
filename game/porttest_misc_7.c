/* Port tests for engine/src/misc_7.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define NSLOT 16

static uint8_t this_[0x1000], data[NSLOT][0x3800], paths[0x40], pathnodes[64 * 0x14 + 0x20], infos[4][0x80], objects[4 * 32];
static uint64_t paths_ptr, models_ptr, models[256], objects_ptr, list_[8], stack[4];
static float out[8];

static float coord(void) { return fx_anyf(-60.0f, 60.0f); }

void porttest_misc_7(CPU *c) {
    static const uint32_t slots[NSLOT] = {
        0x7fb220, 0x7fb228, 0x7fb230, 0x7fb238, 0x7fb378, 0x7fb508, 0x7fb518, 0x7f8fa0, 0x7fb8d0, 0x7f9190,
        0x7fba50, 0x7fc2e8, 0x7f9208, 0x7fc350, 0x7f9338, 0x7fa8a0 };
    uint64_t keep[NSLOT], keep_models = GOT_(0x7f8fb0), keep_sp = c->x[31];
    for (int i = 0; i < NSLOT; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(data[i]);
    GOT_(0x7f8fb0) = AT(&models_ptr), models_ptr = AT(models);
    GOT_(0x7f9338) = AT(&paths_ptr), paths_ptr = AT(paths);
    GOT_(0x7fa8a0) = AT(&objects_ptr), objects_ptr = AT(objects);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint64_t t = AT(this_);
        fx_noise(t, sizeof this_);
        fx_noise(AT(data), sizeof data);
        fx_noise(AT(pathnodes), sizeof pathnodes);
        fx_noise(AT(infos), sizeof infos);
        fx_noise(AT(objects), sizeof objects);
        fx_noise(AT(out), sizeof out);
        fx_noise(AT(stack), sizeof stack);
        *(uint32_t *)data[7] = 200;
        for (int i = 0; i < 256; i++) models[i] = AT(infos[fx_rnd(4)]);
        for (int i = 0; i < 4; i++) {
            *(uint16_t *)(infos[i] + 0x3a) = fx_rnd(5) ? fx_rnd(4) : 0xffff;
            *(uint32_t *)(infos[i] + 0x5c) = fx_rnd(3), infos[i][0x68] = fx_rnd(3) ? fx_rnd(6) : 0;
        }

        fx_reset_ranges();
        fx_watch(t, sizeof this_);
        fx_watch(AT(data), sizeof data);
        fx_watch(AT(out), sizeof out);

        *(uint64_t *)paths = AT(pathnodes), *(uint32_t *)(paths + 0x2c) = fx_rnd(64);
        FX_TEST(3daaf8, 0);
        for (int i = 0; i < 17; i++) data[4][0x1c * i] = fx_rnd(20) != 0;
        if (!fx_rnd(4)) *(uint16_t *)(data[4] + 0x1c * 16 + 2) = 0xfffe + fx_rnd(2);
        for (int i = 0; i < 8; i++) fx.s[i] = coord();
        FX_ARGS(rand(), AT(stack), 0, 0);
        FX_TEST(3f2bc8, 32);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(362f6c, 0);
        *(uint32_t *)data[5] = fx_rnd(100);
        c->x[31] = AT(stack);
        FX_ARGS(fx_rnd(256), 0, 0, 0);
        FX_TEST(40a4f0, 0);
        c->x[31] = keep_sp;
        for (int i = 0; i < 4; i++) *(float *)(objects + 32 * i) = fx_rnd(2) ? 99999.0f : fx_anyf(0.0f, 200000.0f);
        FX_ARGS(fx_rnd(200), t, 0, 0);
        FX_TEST(40f400, 0);
        for (int i = 0; i < 8; i++) list_[i] = 1 + fx_rnd(10);
        int a = fx_rnd(4), b = fx_rnd(4);
        *(uint64_t *)(this_ + 0x10) = AT(list_), *(uint64_t *)(this_ + 0x18) = AT(list_ + a);
        *(uint64_t *)(this_ + 0x28) = AT(list_ + 4), *(uint64_t *)(this_ + 0x30) = AT(list_ + 4 + b);
        FX_ARGS(t, 1 + fx_rnd(10), 0, 0);
        FX_TEST(44ab84, 32);
        for (int i = 0; i < 8; i++) data[8][0xd8 * i] = fx_rnd(3), data[8][0xd8 * i + 1] = fx_rnd(2);
        FX_TEST(469364, 0);
        for (int i = 0; i < 3; i++) *(float *)(data[9] + 0x30 + 4 * i) = coord();
        for (int i = 0; i < 4; i++) ((float *)stack)[i] = coord();
        for (int i = 0; i < 56; i++) {
            *(uint64_t *)(data[10] + 0x78 * i + 0x10) = fx_rnd(8);
            data[10][0x78 * i + 0x40] = fx_rnd(3) ? fx_rnd(256) : 0;
        }
        fx.s[0] = fx_anyf(0.0f, 120.0f), fx.s[1] = coord();
        FX_ARGS(fx_rnd(10), AT(stack), 0, 0);
        FX_TEST(46e2a0, 0);
        *(uint32_t *)(this_ + 0x78) = fx_rnd(8) - 1;
        for (int k = 0; k < 6; k++)
            for (int j = 0; j < 4; j++) *(float *)(this_ + 0x14 * k + 4 * j) = j < 2 ? coord() : fx_anyf(-1.0f, 1.0f);
        fx.s[0] = coord(), fx.s[1] = coord(), fx.s[2] = fx_anyf(-30.0f, 10.0f);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(489c9c, 32);
        for (int i = 0; i < 48; i++) data[11][0x40 * i + 0x3a] = fx_rnd(30) != 0;
        for (int i = 0; i < 6; i++) fx.s[i] = coord();
        FX_ARGS(fx_rnd(256), rand(), AT(stack), rand());
        fx.x[4] = fx_rnd(256), fx.x[5] = fx_rnd(256), fx.x[6] = fx_rnd(256), fx.x[7] = rand();
        FX_TEST(49265c, 0);
        float v[2] = { coord(), coord() };
        /* the outputs sometimes share a word */
        FX_ARGS(AT(v), AT(&out[0]), AT(&out[1]), AT(&out[2]));
        fx.x[4] = AT(&out[fx_rnd(6) ? 3 : 0]), fx.x[5] = AT(&out[4]), fx.x[6] = AT(&out[5]);
        FX_TEST(495fc0, 0);
        FX_TEST(496454, 0);
        *(uint32_t *)data[12] = fx_rnd(100000);
        for (int i = 0; i < 32; i++) {
            uint8_t *m = data[13] + 0x19b + 0x1a0 * i;
            m[-1] = fx_rnd(4), m[0] = fx_rnd(3) == 0;
            *(uint16_t *)(m - 3) = fx_rnd(4) ? fx_rnd(16) : (uint16_t)rand();
            *(uint32_t *)(m - 0xb) = fx_rnd(100000);
        }
        FX_TEST(497804, 0);
        static const int special[4] = { 0xd5, 0xc5, 0x8a, 0xa5 };
        *(uint32_t *)data[7] = 256;
        FX_ARGS(fx_rnd(2) ? special[fx_rnd(4)] : fx_rnd(3) ? fx_rnd(256) : 0xa9, 0, 0, 0);
        FX_TEST(4b38d8, 32);
    }
    c->x[31] = keep_sp;
    for (int i = 0; i < NSLOT; i++) GOT_(slots[i]) = keep[i];
    GOT_(0x7f8fb0) = keep_models;
    rt_log("porttest: 3000 rounds of the misc_7 ports done, %d failures\n", fx.failures - failures);
}
