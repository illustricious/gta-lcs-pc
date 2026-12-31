/* Port tests for engine/src/misc_6.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define NSLOT 19

static uint8_t this_[0x1000], other[0x400], data[NSLOT][0x3800], records[4][0x108];
static uint64_t list_[12], nodes[8][4], first_node[2];
static uint8_t keep_bullets[0x1920];

void porttest_misc_6(CPU *c) {
    static const uint32_t slots[NSLOT] = {
        0x7fb3b0, 0x7f9208, 0x7fb468, 0x7f9698, 0x7f99e0, 0x7f9398, 0x7fbae0, 0x7fbae8, 0x7fbad0, 0x7fa8b0,
        0x7f96b0, 0x7f96b8, 0x7f9238, 0x7fc518, 0x7fc520, 0x7fd2f8, 0x7fd588, 0x7fc9e0, 0x7fa2c0 };
    uint64_t keep[NSLOT], bullets = G_BASE + 0x9caba8;
    memcpy(keep_bullets, (void *)bullets, sizeof keep_bullets);
    for (int i = 0; i < NSLOT; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(data[i]);
    GOT_(0x7fc9e0) = GOT_(0x7fa2c0) = AT(list_);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint64_t t = AT(this_), o = AT(other);
        fx_noise(t, sizeof this_);
        fx_noise(o, sizeof other);
        fx_noise(AT(data), sizeof data);
        fx_noise(bullets, sizeof keep_bullets);
        fx_noise(AT(records), sizeof records);

        fx_reset_ranges();
        fx_watch(t, sizeof this_);
        fx_watch(o, sizeof other);
        fx_watch(AT(data), sizeof data);
        fx_watch(AT(list_), sizeof list_);
        fx_watch(AT(nodes), sizeof nodes);
        fx_watch(AT(first_node), sizeof first_node);
        fx_watch(bullets, sizeof keep_bullets);

        FX_ARGS(o, t, 0, 0);
        FX_TEST(339190, 0);
        for (int i = 0; i < 52; i++) ((uint64_t *)data[0])[i] = fx_rnd(8) ? 1 + fx_rnd(60) : 0;
        FX_ARGS(1 + fx_rnd(60), fx_rnd(2), 0, 0);
        FX_TEST(3f09d4, 0);
        this_[0x1f4] = fx_rnd(4);
        FX_ARGS(fx_rnd(8) ? t : 0, 0, 0, 0);
        FX_TEST(3f995c, 0);
        FX_ARGS(t, fx_rnd(24), fx_rnd(2), fx_rnd(2));
        fx.x[4] = fx_rnd(2);
        FX_TEST(3f9cec, 32);
        for (int i = 0; i < 4; i++) *(uint64_t *)records[i] = rand();
        *(uint64_t *)(this_ + 0x90) = AT(records), *(uint64_t *)(this_ + 0x98) = AT(records) + 0x108 * fx_rnd(5);
        FX_ARGS(t, fx_rnd(8) ? AT(records[fx_rnd(4)]) + 8 + 0x40 * fx_rnd(4) : o, 0, 0);
        FX_TEST(449400, 64);
        data[3][0] = fx_rnd(2);
        FX_TEST(46f828, 0);
        *(uint16_t *)data[6] = fx_rnd(0x32);
        *(uint64_t *)data[8] = AT(first_node);
        FX_ARGS(o, fx_rnd(10), 0, 0);
        FX_TEST(4702b8, 0);
        *(uint64_t *)data[9] = t;
        FX_TEST(48b678, 0);
        for (int i = 10; i < 13; i++) *(float *)(data[i] + (i < 12 ? 0x200 : 0)) = fx_anyf(-2.0f, 2.0f);
        ((float *)other)[0] = fx_anyf(-9.0f, 9.0f), ((float *)other)[1] = fx_anyf(-9.0f, 9.0f);
        FX_ARGS(o, fx_rnd(4) ? t : o, 0, 0);
        FX_TEST(48e728, 0);
        FX_TEST(49efe8, 0);
        FX_ARGS(t, 0, 0, 0);
        FX_TEST(4b40cc, 0);

        /* a used list of a few nodes and an empty free list */
        uint64_t l = AT(list_);
        int n = fx_rnd(8);
        uint64_t previous = l;
        for (int i = 0; i < n; i++) {
            *(uint64_t *)(previous + 0x18) = AT(nodes[i]);
            nodes[i][2] = previous;
            previous = AT(nodes[i]);
        }
        *(uint64_t *)(previous + 0x18) = l + 0x20;
        list_[6] = previous;                              /* the tail's "before" */
        list_[8 + 3] = l + 0x40, list_[8 + 2] = l + 0x40; /* free list: points at itself */
        FX_TEST(4bdd50, 0);
        FX_TEST(4bdd9c, 0);
        FX_TEST(50490c, 0);
        *(uint32_t *)(this_ + 0x110) = fx_rnd(0x34);
        *(uint32_t *)(this_ + 0x120) = fx_rnd(600) - 100;
        FX_ARGS(t, fx_rnd(600) - 100, 0, 0);
        FX_TEST(52cfb4, 32);
        *(uint32_t *)(this_ + 0x110) = fx_rnd(4);
        for (int i = 0; i < 4; i++) *(uint32_t *)(data[15] + 0x8cc * i + 8) = fx_rnd(6);
        FX_TEST(534350, 0);
    }
    for (int i = 0; i < NSLOT; i++) GOT_(slots[i]) = keep[i];
    memcpy((void *)bullets, keep_bullets, sizeof keep_bullets);
    rt_log("porttest: 3000 rounds of the misc_6 ports done, %d failures\n", fx.failures - failures);
}
