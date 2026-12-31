/* Port tests for engine/src/misc_5.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define NSLOT 20

static uint8_t this_[0x200], other[0x400], data[NSLOT][0x2400], records[6][0x108], cars[8 * 0x7b0], car_flags[8];
static uint8_t pool[0x18], siren_copy[0x100];
static uint64_t pool_ptr, list_items[8][2], list[8], stack[8], config_ptr, textures[6];
static float vec[4][4];
static uint8_t keep_route[4000];

static float coord(void) { return fx_anyf(-60.0f, 60.0f); }

void porttest_misc_5(CPU *c) {
    static const uint32_t slots[NSLOT] = {
        0x7fc020, 0x7fc028, 0x7fc030, 0x7fc398, 0x7fc490, 0x7f9190, 0x7fba50, 0x7fb238, 0x7f91e8, 0x7f9880,
        0x7fc2f0, 0x7fc2f8, 0x7fc2a8, 0x7f9888, 0x7f9870, 0x7fc2b0, 0x7fc2c8, 0x7fb5e0, 0x7f9208, 0x7f90a0 };
    uint64_t keep[NSLOT], keep_pool = GOT_(0x7f9720), keep_sp = c->x[31];
    uint64_t route = G_BASE + 0x8b6204;
    static uint64_t occluders;
    memcpy(keep_route, (void *)route, sizeof keep_route);
    for (int i = 0; i < NSLOT; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(data[i]);
    GOT_(0x7f9720) = AT(&pool_ptr), pool_ptr = AT(pool);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint64_t t = AT(this_), o = AT(other);
        fx_noise(t, sizeof this_);
        fx_noise(o, sizeof other);
        fx_noise(AT(data), sizeof data);
        fx_noise(AT(records), sizeof records);
        fx_noise(AT(cars), sizeof cars);
        fx_noise(route, sizeof keep_route);
        for (int i = 0; i < 200; i++) *(uint16_t *)(route + 0x14 * i) = fx_rnd(150);
        occluders = AT(data[1]) + 0x100;
        *(uint64_t *)data[1] = occluders;
        *(uint32_t *)data[0] = fx_rnd(8) ? fx_rnd(0x15e) : 0x15e;
        *(uint32_t *)data[3] = fx_rnd(34);
        *(float *)data[8] = fx_anyf(0.0f, 3.0f);
        data[9][0] = fx_rnd(6) == 0;
        *(uint16_t *)data[10] = fx_rnd(0x32);
        *(uint32_t *)data[18] = fx_rnd(100000);
        config_ptr = AT(data[19]) + 0x10;
        *(uint64_t *)data[19] = config_ptr;
        *(float *)(data[19] + 0x10 + 0x2b7c) = fx_anyf(0.1f, 3.0f);
        for (int i = 0; i < 3; i++) *(float *)(data[5] + 0x30 + 4 * i) = coord();
        for (int i = 0; i < 4; i++)
            for (int j = 0; j < 4; j++) vec[i][j] = coord();

        fx_reset_ranges();
        fx_watch(t, sizeof this_);
        fx_watch(AT(data), sizeof data);
        fx_watch(AT(records), sizeof records);
        fx_watch(AT(cars), sizeof cars);
        fx_watch(route, sizeof keep_route);

        for (int i = 0; i < 7; i++) fx.s[i] = fx_anyf(-40000.0f, 40000.0f);
        fx.s[6] = fx_anyf(-1100.0f, 1100.0f);
        FX_TEST(4889b8, 0);

        for (int i = 0; i < 8; i++) fx.s[i] = coord();
        FX_ARGS(AT(vec[0]), AT(vec[1]), AT(vec[2]), AT(vec[3]));
        fx.x[4] = fx_rnd(16), fx.x[5] = fx_rnd(256), fx.x[6] = fx_rnd(256), fx.x[7] = fx_rnd(256);
        *(float *)stack = fx_anyf(0.0f, 200.0f);
        c->x[31] = AT(stack);
        FX_TEST(49c514, 0);

        /* coronas: identifiers 1..4, some slots free */
        for (int i = 0; i < 56; i++) {
            uint8_t *e = data[6] + 0x78 * i;
            *(uint64_t *)(e + 0x10) = fx_rnd(20) ? 5 + fx_rnd(3) : fx_rnd(5);
            e[0x40] = fx_rnd(3) ? 0 : fx_rnd(256);
        }
        for (int i = 0; i < 4; i++) stack[i] = fx_rnd(256);
        fx.s[0] = fx_anyf(-3.0f, 3.0f), fx.s[1] = fx_anyf(0.0f, 120.0f), fx.s[2] = coord(), fx.s[3] = coord();
        FX_ARGS(1 + fx_rnd(4), fx_rnd(256), fx_rnd(256), fx_rnd(256));
        fx.x[4] = fx_rnd(3) ? fx_rnd(256) : 0, fx.x[5] = AT(vec[0]), fx.x[6] = rand(), fx.x[7] = fx_rnd(256);
        FX_TEST(46e0a4, 0);
        c->x[31] = keep_sp;

        FX_ARGS(fx_rnd(160), 0, 0, 0);
        FX_TEST(458fc0, 0);

        /* attractors: records that share a few objects, and a list of effects in use */
        int n = fx_rnd(6);
        for (int i = 0; i < 6; i++) *(uint64_t *)records[i] = fx_rnd(8) ? 1 + fx_rnd(2) : 0;
        int used = fx_rnd(5);
        for (int i = 0; i < used; i++) {
            list_items[i][1] = AT(records[fx_rnd(6)]) + 8 + 0x40 * fx_rnd(4);
            list[i] = AT(list_items[i]);
        }
        *(uint64_t *)(this_ + 0x78) = AT(list), *(uint64_t *)(this_ + 0x80) = AT(list + used);
        *(uint64_t *)(this_ + 0x90) = AT(records[0]), *(uint64_t *)(this_ + 0x98) = AT(records[0]) + 0x108 * n;
        FX_ARGS(t, fx_rnd(10) ? AT(records[fx_rnd(6)]) + 8 + 0x40 * fx_rnd(4) : o, 0, 0);
        FX_TEST(449478, 0);

        for (int i = 0; i < 16; i++) data[7][0x20 + 0x24 * i] = fx_rnd(12) != 0;
        FX_ARGS(AT(vec[0]), AT(vec[1]), 0, 0);
        FX_TEST(3dc08c, 0);

        *(float *)(this_ + 0x48) = fx_anyf(0.0f, 6.3f);
        *(float *)(this_ + 0x4c) = coord(), *(float *)(this_ + 0x50) = coord();
        fx.s[0] = fx_rnd(3) ? fx_anyf(-10.0f, 10.0f) : *(float *)(this_ + 0x48);
        fx.s[1] = fx_rnd(3) ? coord() : *(float *)(this_ + 0x4c) + 0.01f;
        fx.s[2] = fx_rnd(3) ? coord() : *(float *)(this_ + 0x50) - 0.01f;
        fx.s[3] = fx_anyf(0.0f, 5.0f);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(4e9ce0, 32);

        for (int i = 12; i < 18; i++) *(uint64_t *)data[i] = rand();
        for (int i = 0; i < 4; i++) fx.s[i] = coord();
        FX_ARGS(fx_rnd(9), AT(vec[0]), rand(), fx_rnd(256));
        fx.x[4] = fx_rnd(256), fx.x[5] = fx_rnd(256);
        FX_TEST(492dcc, 0);

        /* traffic ahead of a siren */
        *(uint64_t *)pool = AT(cars), *(uint64_t *)(pool + 8) = AT(car_flags), *(uint32_t *)(pool + 0x10) = fx_rnd(9);
        for (int i = 0; i < 8; i++) {
            uint8_t *v = cars + 0x7b0 * i;
            car_flags[i] = fx_rnd(6) ? 0 : 0x80;
            *(float *)(v + 0x20) = fx_anyf(-1.0f, 1.0f), *(float *)(v + 0x24) = fx_anyf(-1.0f, 1.0f);
            *(float *)(v + 0x40) = coord(), *(float *)(v + 0x44) = fx_anyf(-6.0f, 6.0f), *(float *)(v + 0x48) = fx_anyf(-6.0f, 6.0f);
            *(float *)(v + 0x90) = fx_anyf(-1.0f, 1.0f), *(float *)(v + 0x94) = fx_anyf(-0.3f, 0.3f);
            *(uint32_t *)(v + 0x3a8) = fx_rnd(3) ? 5 * fx_rnd(2) : 2;
            *(uint64_t *)(v + 0x58) = (uint64_t)rand() << 9 | (fx_rnd(5) ? 0x20 : 0x40) | fx_rnd(16);
            v[0x2cc] = fx_rnd(8) ? 1 : 0;
            *(uint32_t *)(v + 0x2cd) = fx_rnd(8) ? 0 : fx_rnd(16);
            v[0x1c5] = fx_rnd(5), v[0x1c7] = fx_rnd(12);
        }
        memset(siren_copy, 0, sizeof siren_copy);
        *(float *)(other + 0x40) = fx_anyf(-5.0f, 5.0f), *(float *)(other + 0x44) = fx_anyf(-2.0f, 2.0f);
        *(float *)(other + 0x48) = fx_anyf(-2.0f, 2.0f);
        *(float *)(other + 0x90) = fx_anyf(-1.0f, 1.0f), *(float *)(other + 0x94) = fx_anyf(-0.2f, 0.2f);
        FX_ARGS(fx_rnd(8) ? o : AT(cars), 0, 0, 0);
        FX_TEST(3b226c, 0);

        fx.s[0] = fx_rnd(3) ? fx_anyf(0.0f, 2000.0f) : (float)(50 * fx_rnd(40));
        FX_TEST(365060, 64);
    }
    c->x[31] = keep_sp;
    for (int i = 0; i < NSLOT; i++) GOT_(slots[i]) = keep[i];
    GOT_(0x7f9720) = keep_pool;
    memcpy((void *)route, keep_route, sizeof keep_route);
    rt_log("porttest: 3000 rounds of the misc_5 ports done, %d failures\n", fx.failures - failures);
}
