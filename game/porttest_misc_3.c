/* Port tests for engine/src/misc_3.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define NSLOT 31

static uint8_t this_[0x1000], other[0x400], third[0x200], data[NSLOT][0x2000], infos[4][0x80], objects[8][0x80];
static uint64_t models_ptr, models[256], camera_ptr, entities[8][16];
static uint16_t wide[2][64];
static uint8_t keep_route[4020], keep_moving[0x500], keep_shots[0x15e0], keep_extent[8];

void porttest_misc_3(CPU *c) {
    static const uint32_t slots[NSLOT] = {
        0x7f8fa0, 0x7fa310, 0x7f9118, 0x7f9120, 0x7f9208, 0x7fb3b0, 0x7fbaf0, 0x7fbb68, 0x7fbb78, 0x7fbb70,
        0x7fa6d0, 0x7fbbf8, 0x7fbc00, 0x7fbbd8, 0x7fbec8, 0x7fa178, 0x7fbdb0, 0x7fbdb8, 0x7fc0b0, 0x7fc0a0,
        0x7fc378, 0x7fd390, 0x7f9320, 0x7f9968, 0x7f91e8, 0x7fc1f0, 0x7fc1f8, 0x7fc200, 0x7fcc48, 0x7fcc50,
        0x7fcf40 };
    uint64_t keep[NSLOT], keep_models = GOT_(0x7f8fb0), keep_camera = GOT_(0x7fca28);
    uint64_t route = G_BASE + 0x8b6204, moving = G_BASE + 0x8bbc35, shots = G_BASE + 0x9cd350, extent = G_BASE + 0x8ec580;
    memcpy(keep_route, (void *)route, sizeof keep_route);
    memcpy(keep_moving, (void *)moving, sizeof keep_moving);
    memcpy(keep_shots, (void *)shots, sizeof keep_shots);
    memcpy(keep_extent, (void *)extent, sizeof keep_extent);
    for (int i = 0; i < NSLOT; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(data[i]);
    GOT_(0x7fcc50) = AT(data[29]) + 0x100;
    GOT_(0x7f8fb0) = AT(&models_ptr), GOT_(0x7fca28) = AT(&camera_ptr);
    models_ptr = AT(models), camera_ptr = AT(third);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint64_t t = AT(this_), o = AT(other), q = AT(third);
        fx_noise(t, sizeof this_);
        fx_noise(o, sizeof other);
        fx_noise(q, sizeof third);
        fx_noise(AT(data), sizeof data);
        fx_noise(AT(infos), sizeof infos);
        fx_noise(AT(objects), sizeof objects);
        fx_noise(route, 4000);
        for (int i = 0; i < 200; i++) *(uint16_t *)(route + 0x14 * i) = fx_rnd(5) ? 3 : 0xffff;
        for (int i = 0; i < 256; i++) models[i] = AT(infos[fx_rnd(4)]);
        for (int i = 0; i < 4; i++) infos[i][0x28] = fx_rnd(5);
        *(uint32_t *)data[0] = fx_rnd(200);
        data[2][0] = fx_rnd(4);
        for (int i = 0; i < 4; i++) *(uint64_t *)(data[3] + 0x1a0 * i) = o;
        for (int i = 0; i < 52; i++) *(uint64_t *)(data[5] + 8 * i) = fx_rnd(2) ? AT(entities[fx_rnd(8)]) : 0;
        *(uint32_t *)data[4] = fx_rnd(100);
        for (int i = 0; i < 64; i++) {
            uint8_t *e = data[22] + 0x30 * i;
            *(uint32_t *)e = fx_rnd(3), *(uint32_t *)(e + 0x28) = fx_rnd(100), *(uint32_t *)(e + 0x2c) = fx_rnd(4);
        }
        *(uint32_t *)data[14] = fx_rnd(3);
        *(float *)data[24] = fx_anyf(0.0f, 3.0f);
        *(uint32_t *)data[28] = fx_rnd(8) - 1;
        for (int i = 0; i < 8; i++) {
            *(uint64_t *)(data[29] + 0x100 + 0x90 * i) = AT(objects[i]);
            *(float *)(objects[i] + 0x40) = fx_anyf(-120.0f, 120.0f);
            *(float *)(objects[i] + 0x44) = fx_anyf(-120.0f, 120.0f);
        }
        for (int i = 0; i < 6; i++) fx.s[i] = fx_anyf(-60.0f, 60.0f);

        fx_reset_ranges();
        fx_watch(t, sizeof this_);
        fx_watch(o, sizeof other);
        fx_watch(AT(data), sizeof data);
        fx_watch(AT(entities), sizeof entities);
        fx_watch(route, sizeof keep_route);
        fx_watch(moving, sizeof keep_moving);
        fx_watch(shots, sizeof keep_shots);
        fx_watch(extent, sizeof keep_extent);

        *(uint32_t *)(this_ + 0x10) = fx_rnd(20), *(uint32_t *)(this_ + 0x14) = fx_rnd(20);
        FX_ARGS(t, fx_rnd(50), 0, 0);
        FX_TEST(2e6488, 64);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(2e6874, 0);
        FX_ARGS(t, fx_rnd(3) ? fx_rnd(200) : 0xffffffffu, 0, 0);
        FX_TEST(2e881c, 0);
        *(uint64_t *)this_ = o, *(uint32_t *)(this_ + 0xc) = fx_rnd(20);
        FX_ARGS(t, q, 0, 0);
        FX_TEST(32f4c8, 0);
        *(uint16_t *)(this_ + 0x7c) = fx_rnd(200);
        *(uint32_t *)data[0] = 200;
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(33092c, 32);
        FX_TEST(36301c, 0);
        *(uint32_t *)(other + 0x398) = 0;
        static uint8_t ped[0x1000];
        for (int i = 0; i < 4; i++) *(uint64_t *)(data[3] + 0x1a0 * i) = AT(ped);
        *(uint32_t *)(ped + 0x948) = fx_rnd(9);
        FX_TEST(3b1cec, 0);
        for (int i = 0; i < 3; i++) *(uint32_t *)(this_ + 0x44 + 0x58 * i) = fx_rnd(4);
        FX_ARGS(t, fx_rnd(4), fx_rnd(2), 0);
        FX_TEST(3cb4d8, 0);
        FX_TEST(3dc4e0, 0);
        for (int i = 0; i < 50; i++) this_[8 * i] = fx_rnd(40) ? 1 : 0;
        FX_ARGS(t, rand(), fx_rnd(5), 0);
        FX_TEST(3dc99c, 0);
        *(uint16_t *)(this_ + 0x21c) = fx_rnd(30);
        this_[0x21e] = fx_rnd(2), this_[0x215] = fx_rnd(2);
        FX_ARGS(t, fx_rnd(2), 0, 0);
        FX_TEST(3e3e20, 0);
        FX_ARGS(fx_rnd(100), q, 0, 0);
        FX_TEST(459150, 0);
        FX_TEST(3f2e54, 0);
        FX_ARGS(t, fx_rnd(5) ? fx_rnd(50) : 0xffffffffu, 0x2d + fx_rnd(4), 0);
        FX_TEST(3f6d80, 32);
        FX_TEST(470330, 0);
        FX_ARGS(q, fx_rnd(5), 0, 0);
        FX_TEST(473ba0, 0);
        FX_TEST(46ffbc, 0);
        FX_TEST(474ba0, 0);
        FX_TEST(475990, 0);
        data[15][0] = fx_rnd(256);
        FX_TEST(4828ec, 0);
        for (int i = 0; i < 64; i++) wide[0][i] = i < 63 && fx_rnd(20) ? 1 + fx_rnd(3) : 0;
        FX_ARGS(AT(wide[0]), fx_rnd(4), 0, 0);
        FX_TEST(485460, 0);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(4859a0, 0);
        *(uint32_t *)q = fx_rnd(40);
        if (fx_rnd(2)) *(uint16_t *)(data[18] + 2 * *(uint32_t *)q) = 0;
        FX_ARGS(t, fx_rnd(2) ? o : 0, q, 0);
        FX_TEST(48d7fc, 0);
        FX_TEST(498c7c, 0);
        *(uint64_t *)(this_ + 0x10) = fx_rnd(2) ? t + 0x10 : o;
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(4bdcfc, 32);
        for (int i = 0; i < 3; i++) ((float *)this_)[i] = fx_anyf(-900.0f, 900.0f), ((float *)third)[i] = fx_anyf(-900.0f, 900.0f);
        FX_TEST(4bdfe4, -32);
        *(uint32_t *)(this_ + 0x110) = fx_rnd(80);
        FX_TEST(52b0dc, 32);
        FX_ARGS(t, fx_rnd(16), 0, 0);
        FX_TEST(534614, 0);
        FX_TEST(3333f4, 0);
        for (int i = 0; i < 2; i++) ((float *)other)[i] = fx_anyf(-50.0f, 50.0f);
        fx.s[0] = fx_anyf(-1.0f, 1.0f), fx.s[1] = fx_anyf(-1.0f, 1.0f), fx.s[2] = fx_anyf(-1.0f, 1.0f), fx.s[3] = fx_anyf(-1.0f, 1.0f);
        FX_ARGS(t, o, 0, 0);
        FX_TEST(3bd614, -32);
        for (int i = 0; i < 6; i++) *(uint32_t *)(this_ + 8 * i) = fx_rnd(4), *(uint32_t *)(this_ + 8 * i + 4) = fx_rnd(2000);
        FX_ARGS(t, fx_rnd(4), 0, 0);
        FX_TEST(3dd6c4, 0);
        FX_TEST(3dd740, 32);
        this_[0x618] = fx_rnd(2);
        *(uint64_t *)(this_ + 0x610) = fx_rnd(3) ? o : 0;
        *(float *)(other + 0x160) = fx_anyf(-0.05f, 0.05f);
        *(uint32_t *)(this_ + 0x3e4) = fx_rnd(3);
        *(uint64_t *)(this_ + 0x1c0) = fx_rnd(2) ? 1 : fx_rnd(0x2000);
        *(float *)(this_ + 0x380) = fx_rnd(3) ? 0.0f : 1.0f, *(float *)(this_ + 0x384) = fx_rnd(3) ? 0.0f : 1.0f;
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(3f4130, 32);
        FX_TEST(48fc40, 0);
        for (int k = 0; k < 2; k++)
            for (int i = 0; i < 64; i++) wide[k][i] = i < 8 && fx_rnd(10) ? 1 + fx_rnd(2) : 0;
        FX_ARGS(AT(wide[0]), AT(wide[1]), fx_rnd(8), 0);
        FX_TEST(4be478, 32);
        fx.s[0] = fx_anyf(-120.0f, 120.0f), fx.s[1] = fx_anyf(-120.0f, 120.0f);
        FX_TEST(4e8ac4, 0);
        FX_TEST(5088ec, 0);
    }
    for (int i = 0; i < NSLOT; i++) GOT_(slots[i]) = keep[i];
    GOT_(0x7f8fb0) = keep_models, GOT_(0x7fca28) = keep_camera;
    memcpy((void *)route, keep_route, sizeof keep_route);
    memcpy((void *)moving, keep_moving, sizeof keep_moving);
    memcpy((void *)shots, keep_shots, sizeof keep_shots);
    memcpy((void *)extent, keep_extent, sizeof keep_extent);
    rt_log("porttest: 3000 rounds of the misc_3 ports done, %d failures\n", fx.failures - failures);
}
