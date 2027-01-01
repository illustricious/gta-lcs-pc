/* Port tests for engine/src/misc_9.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define F32(p) (*(float *)(p))
#define U16(p) (*(uint16_t *)(p))
#define U32(p) (*(uint32_t *)(p))
#define U64(p) (*(uint64_t *)(p))
#define NSLOT 32
#define SIZE 0x3400

static uint8_t data[NSLOT][SIZE], a_[0x400], b_[0x400], nodes[8][0x40];
static uint16_t text[0x140];
static uint8_t generators[0x30 * 0x1f8];
static uint64_t ptr;

static float coord(void) { return fx_anyf(-60.0f, 60.0f); }

void porttest_misc_9(CPU *c) {
    static const uint32_t slots[NSLOT] = {
        0x7fa930, 0x7fa200, 0x7fa1f8, 0x7fa208, 0x7fa210, 0x7fa218, 0x7f9880, 0x7fc2f0, 0x7fc2f8, 0x7fcc40, 0x7fb418,
        0x7f9208, 0x7f9270, 0x7f9a78, 0x7f9190, 0x7fc880, 0x7fa170, 0x7fd2f8, 0x7fbf50, 0x7fd388, 0x7fd380, 0x7fd2e8,
        0x7fd3c0, 0x7fd3e8, 0x7fbdc0, 0x7f91f0, 0x7fbf18, 0x7fbe38, 0x7fbde8, 0x7fb448, 0x7fb450, 0x7fb558 };
    static uint8_t keep_list[0x48], keep_particles[0x3080], keep_colours[0x90];
    uint8_t *list = (uint8_t *)(G_BASE + 0x862fd8), *particles = (uint8_t *)(G_BASE + 0x8b2930),
            *colours = (uint8_t *)(G_BASE + 0x9bea40);
    uint64_t keep[NSLOT], keep_sp = c->x[31];
    for (int i = 0; i < NSLOT; i++) keep[i] = GOT_(slots[i]), GOT_(slots[i]) = AT(data[i]);
    GOT_(0x7fb418) = AT(generators);
    GOT_(0x7fa170) = AT(&ptr);
    memcpy(keep_list, list, sizeof keep_list);
    memcpy(keep_particles, particles, sizeof keep_particles);
    memcpy(keep_colours, colours, sizeof keep_colours);
    int failures = fx.failures;
    for (int it = 0; it < 2000; it++) {
        fx_noise(AT(data), sizeof data);
        fx_noise(AT(a_), sizeof a_);
        fx_noise(AT(b_), sizeof b_);
#define BEGIN(p, n) (fx_reset_ranges(), fx_watch(AT(p), n))
        /* key of a text */
        for (int i = 0; i < 64; i++) a_[i] = fx_rnd(3) ? 'a' - 3 + fx_rnd(32) : 1 + fx_rnd(255);
        a_[fx_rnd(64)] = 0;
        fx_reset_ranges();
        FX_ARGS(AT(a_), 0, 0, 0);
        FX_TEST(383ca8, 32);

        BEGIN(data[1], SIZE);
        fx_watch(AT(data[2]), 8);
        FX_TEST(35db2c, 0);

        /* sorted list of up to 4 links, free list behind it */
        int used = fx_rnd(5);
        uint64_t head = AT(list) - 0x18, tail = AT(list) + 8, spare = AT(list) + 0x28, prev = head;
        for (int i = 0; i < used; i++) U64(prev + 0x18) = AT(nodes[i]), U64(nodes[i] + 0x10) = prev, prev = AT(nodes[i]);
        U64(prev + 0x18) = tail, U64(tail + 0x10) = prev;
        U64(spare + 0x18) = AT(nodes[5]), U64(nodes[5] + 0x10) = spare;
        U64(nodes[5] + 0x18) = AT(nodes[6]);
        fx_reset_ranges();
        fx_watch(AT(list), 0x48);
        fx_watch(AT(nodes), sizeof nodes);
        for (int i = 3; i < 6; i++) fx_watch(AT(data[i]), 4);
        FX_TEST(35e264, 0);

        /* shadow */
        data[6][0] = !fx_rnd(8), U16(data[7]) = fx_rnd(52);
        BEGIN(data[8], 0x40 * 48);
        fx_watch(AT(data[7]), 2);
        for (int i = 0; i < 8; i++) fx.s[i] = coord();
        FX_ARGS(rand(), rand(), AT(b_), rand());
        for (int i = 4; i < 8; i++) fx.x[i] = rand();
        c->x[31] = AT(a_);
        FX_TEST(492fb0, 0);
        c->x[31] = keep_sp;

        U32(data[9]) = fx_rnd(4) ? fx_rnd(16) : 0x1f2 + fx_rnd(4);
        fx_noise(AT(generators), sizeof generators);
        BEGIN(generators, sizeof generators);
        fx_watch(AT(data[9]), 4);
        FX_ARGS(rand(), rand(), rand(), rand());
        for (int i = 4; i < 8; i++) fx.x[i] = rand();
        for (int i = 0; i < 8; i++) fx.s[i] = coord();
        FX_TEST(4e7d44, 32);

        BEGIN(a_, sizeof a_);
        FX_ARGS(AT(a_), AT(b_), 0, 0);
        FX_TEST(448ee4, 0);

        BEGIN(data[12], 0x680);
        fx_watch(AT(colours), 0x90);
        FX_TEST(4b4cc0, 0);

        U32(data[13]) = fx_rnd(20);
        for (int i = 0; i < 3; i++) F32(data[14] + 0x30 + 4 * i) = coord(), F32(a_ + 4 * i) = coord();
        BEGIN(data[15], 0x14 * 16);
        fx_watch(AT(data[13]), 4);
        FX_ARGS(AT(a_), rand(), 0, 0);
        FX_TEST(4b7858, 0);

        if (!fx_rnd(4)) b_[0] = b_[1] = b_[2] = fx_rnd(2) ? 0 : b_[0];
        else if (!fx_rnd(3)) b_[fx_rnd(3)] = b_[fx_rnd(3)];
        BEGIN(a_, 16);
        FX_ARGS(AT(a_), AT(b_), 0, 0);
        FX_TEST(46c54c, 0);

        a_[0] = !fx_rnd(3);
        BEGIN(a_, 0x80);
        FX_ARGS(AT(a_), 0, 0, 0);
        FX_TEST(2d1ee0, 32);

        /* occluders: small boxes in wide ones, so that both answers come up */
        for (int k = 0; k < 6; k++)
            for (int j = 0; j < 5; j++) {
                F32(a_ + 0x14 * k + 4 * j) = j < 2 ? fx_anyf(-3.0f, 3.0f) : fx_anyf(-1.0f, 1.0f);
                F32(b_ + 0x14 * k + 4 * j) = j < 2 ? coord() : fx_anyf(-1.0f, 1.0f);
            }
        U32(a_ + 0x78) = fx_rnd(5) - 1, U32(b_ + 0x78) = fx_rnd(4) - 1;
        fx_reset_ranges();
        FX_ARGS(AT(a_), AT(b_), 0, 0);
        FX_TEST(489720, 32);

        ptr = AT(data[16]);
        for (int i = 0; i < 3; i++) F32(data[16] + 0x6c + 4 * i) = fx_rnd(3) ? fx_anyf(-2.0f, 800.0f) : 1.0f;
        BEGIN(a_, 0x40);
        FX_ARGS(AT(a_), 0, 0, 0);
        FX_TEST(5342a0, 0);

        static const int types[8] = { 0xb, 0xd, 0xe, 0x57, 0x58, 0x6d, 0x56, 3 };
        U32(a_ + 0x110) = fx_rnd(3);
        int entry = fx_rnd(8);
        U32(data[17] + U32(a_ + 0x110) * 0x8cc + entry * 0x14 + 0x34) = types[fx_rnd(8)];
        fx_reset_ranges();
        FX_ARGS(AT(a_), entry, 0, 0);
        FX_TEST(534560, -32);

        /* big message */
        int style = fx_rnd(3) ? 5 : fx_rnd(6);
        F32(data[24] + 4 * style) = fx_rnd(6) ? 0.0f : 1.0f;
        for (int i = 0; i < 0x140; i++) text[i] = 1 + fx_rnd(3);
        if (fx_rnd(8)) text[fx_rnd(40)] = 0;
        for (int i = 0; i < 48; i++) U16(data[26] + style * 0x200 + 2 * i) = fx_rnd(8) ? text[i] : 7;
        BEGIN(data[25], SIZE);
        fx_watch(AT(data[26]), SIZE);
        fx_watch(AT(data[27]), 4);
        fx_watch(AT(data[28]), 2);
        fx_watch(AT(text), sizeof text);
        FX_ARGS(AT(text), style, 0, 0);
        FX_TEST(48549c, 0);

        /* particle objects */
        BEGIN(particles, 70 * 0xb0);
        for (int i = 29; i < 32; i++) fx_watch(AT(data[i]), 8);
        FX_TEST(40fffc, 0);
        static uint8_t obj[4][0xb0];
        fx_noise(AT(obj), sizeof obj);
        U16(obj[0] + 0x88) = fx_rnd(4);
        U64(obj[0] + 0x60) = fx_rnd(3) ? AT(obj[1]) : 0;
        U64(obj[0] + 0x68) = fx_rnd(3) ? AT(obj[2]) : 0;
        U64(data[31]) = fx_rnd(3) ? AT(obj[3]) : 0;
        BEGIN(obj, sizeof obj);
        for (int i = 29; i < 32; i++) fx_watch(AT(data[i]), 8);
        FX_ARGS(AT(obj[0]), 0, 0, 0);
        FX_TEST(410654, 0);
    }
    c->x[31] = keep_sp;
    for (int i = 0; i < NSLOT; i++) GOT_(slots[i]) = keep[i];
    memcpy(list, keep_list, sizeof keep_list);
    memcpy(particles, keep_particles, sizeof keep_particles);
    memcpy(colours, keep_colours, sizeof keep_colours);
    rt_log("porttest: 2000 rounds of the misc_9 ports done, %d failures\n", fx.failures - failures);
}
