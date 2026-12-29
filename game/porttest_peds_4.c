/* Port tests for engine/src/peds_4.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t this_[0x1000], other[0x1000], assoc[0x80], assoc2[0x80], hier[0x40], veh[0x600], info[0x100];
static uint8_t mem[3][0x900], stats[0x40], model[0x100], tree[0x40], clump[0x40], defcol[0x100], node[0x40];
static uint8_t talk[0x38 * 0x18], points[0x90], scorched, gore, talkflag, paused;
static uint64_t models[128], models_ptr, stat_table[8], stat_ptr, points_ptr, defcol_ptr;
static uint32_t count_;
static uint64_t some(uint64_t a) { return fx_rnd(3) ? a : 0; }

FAKE(2ef5a0, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(2ef664, fx_note(c->x[0]);)
FAKE(3d9110, fx_note(c->x[0]); for (int k = 1; k < 4; k++) MF32(c->x[k]) = (float)(fx_next() % 200) * 0.25f;)
FAKE(42ecc8, fx_note(c->x[0]); c->x[0] = fx_next() % 2;)
FAKE(43afdc, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4469d0, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4471c8, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(44e33c, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4573bc, fx_note(c->x[0]); fx_note((uint32_t)c->x[2]); for (int k = 0; k < 4; k++) MF32(c->x[1] + 4 * k) = (float)(fx_next() % 100);)
FAKE(458e1c, fx_bytes(c->x[0], 16); fx_note((uint32_t)c->x[1]); MF32(c->x[0] + 8) = (float)(fx_next() % 100);)
FAKE(4619a8, fx_note(c->x[0]); fx_bytes(c->x[1], 16);)
FAKE(509144, fx_note(c->x[0]);)
FAKE(5684f0, for (int k = 1; k < 6; k++) fx_note((uint32_t)c->x[k]);)

static int on;
int porttest_peds_4_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x32fdc4: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x331cc0: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next() % 2; return 1;
    case 0x48fdec: fx_note(addr); fx_bytes(c->x[0], 16); c->v[0].d[0] = 0; c->v[0].f[0] = fx_next() % 3 == 0 ? 1.0f : (float)(fx_next() % 100) * 0.02f; return 1;
    case 0x4b9fe8: fx_note(addr); fx_note(c->v[0].d[0] & 0xffffffffu); return 1;
    case 0x4ba144: fx_note(addr); fx_note(c->v[0].d[0] & 0xffffffffu); return 1;
    case 0x4ba3d0: fx_note(addr); fx_note(1); return 1;
    case 0x4ba480: fx_note(addr); fx_note(2); return 1;
    case 0x4f6374: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); return 1;
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next(); return 1;
    case 0x2ea770: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); return 1;
    case 0x2ea8e0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); fx_note(c->v[0].d[0] & 0xffffffffu); c->x[0] = (uint32_t)c->x[2] == 0x9b || fx_next() % 2 ? AT(assoc2) : 0; return 1;
    case 0x2ef998: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 3 == 0 ? AT(assoc2) : 0; return 1;
    case 0x2ea3c8: fx_note(addr); fx_note(c->x[0]); c->x[0] = 0; return 1;
    case 0x30f954: fx_note(addr); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); fx_note(c->v[0].d[0] & 0xffffffffu); return 1;
    case 0x354150: fx_note(addr); c->x[0] = fx_next() % 2 ? AT(this_) : AT(other); return 1;
    case 0x41ae08: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x41b42c: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x42cce4: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x42cdc0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x43614c: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->x[2]); return 1;
    case 0x446f10: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x44ce58: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x44d3ec: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); return 1;
    case 0x469e34: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next() % 2 ? AT(defcol) + 0x80 : AT(tree); return 1;
    case 0x48bcc8: fx_note(addr); fx_note((uint32_t)c->x[0]); fx_bytes(c->x[1], 16); fx_bytes(c->x[2], 16); fx_note(c->x[3]); for (int k = 4; k < 8; k++) fx_note((uint32_t)c->x[k]); fx_note(c->v[0].d[0] & 0xffffffffu); return 1;
    case 0x51594c: fx_note(addr); fx_note((uint32_t)c->x[0]); c->x[0] = AT(info); return 1;
    case 0x5684f8: fx_note(addr); c->x[0] = AT(tree); return 1;
    }
    return 0;
}

void porttest_peds_4(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    static const uint32_t slots[] = {0x7fa2e8, 0x7f8fb0, 0x7f8fa0, 0x7f9348, 0x7fb5d8, 0x7f9a90, 0x7f92d0, 0x7f9970, 0x7fb698, 0x7f9498};
    uint64_t keep[10];
    for (int i = 0; i < 10; i++) keep[i] = GOT_(slots[i]);
    uint32_t time = M32(GOT_(0x7f9208));
    for (int i = 0; i < 128; i++) models[i] = AT(model);
    for (int i = 0; i < 8; i++) stat_table[i] = AT(stats);
    models_ptr = AT(models), stat_ptr = AT(stat_table), points_ptr = AT(points), defcol_ptr = AT(defcol);
    count_ = 128, paused = 1;
    GOT_(0x7fa2e8) = AT(&scorched), GOT_(0x7f8fb0) = AT(&models_ptr), GOT_(0x7f8fa0) = AT(&count_);
    GOT_(0x7f9348) = AT(&defcol_ptr), GOT_(0x7fb5d8) = AT(&stat_ptr), GOT_(0x7f9a90) = AT(&gore);
    GOT_(0x7f92d0) = AT(talk), GOT_(0x7f9970) = AT(&talkflag), GOT_(0x7fb698) = AT(&points_ptr);
    GOT_(0x7f9498) = AT(&paused);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(other), sizeof other);
        fx_noise(AT(assoc), sizeof assoc);
        fx_noise(AT(assoc2), sizeof assoc2);
        fx_noise(AT(veh), sizeof veh);
        fx_noise(AT(info), sizeof info);
        fx_noise(AT(model), sizeof model);
        fx_noise(AT(mem), sizeof mem);
        fx_noise(AT(talk), sizeof talk);
        uint64_t p = AT(this_), o = AT(other), a = AT(assoc), v = AT(veh);
        uint32_t now = 100000 + fx_rnd(100000);
        M32(GOT_(0x7f9208)) = now;
        for (int i = 0; i < 4; i++) {
            MF32(p + 0x40 + 4 * i) = fx_anyf(-5.0f, 5.0f);
            MF32(o + 0x40 + 4 * i) = fx_anyf(-5.0f, 5.0f);
            MF32(v + 0x40 + 4 * i) = fx_anyf(-5.0f, 5.0f);
        }
        for (int i = 0; i < 16; i++) MF32(p + 0x10 + 4 * i) = i >= 12 ? MF32(p + 0x40 + 4 * (i - 12)) : fx_anyf(-2.0f, 2.0f);
        for (int i = 0; i < 12; i++) MF32(v + 0x10 + 4 * i) = fx_anyf(-2.0f, 2.0f);
        if (fx_rnd(3) == 0) MF32(v + 0x20) = 0, MF32(v + 0x24) = 0;
        for (int i = 0; i < 36; i++) MF32(AT(points) + 4 * i) = fx_anyf(-3.0f, 3.0f);
        for (int i = 0; i < 16; i++) MF32(AT(model) + 0x70 + 4 * i) = fx_anyf(-3.0f, 3.0f);
        M32(AT(model) + 0x50) = fx_rnd(3) ? fx_rnd(0x40) : fx_rnd(2) ? 0x2d : 0x30;
        M32(AT(model) + 0x58) = fx_rnd(8);
        M32(AT(model) + 0x5c) = fx_rnd(3);
        M64(AT(model) + 0x60) = AT(tree);
        M64(AT(tree) + 0x30) = AT(clump);
        M64(p + 0x70) = AT(tree);
        M64(p + 0x658) = AT(stats);
        for (int i = 0; i < 3; i++) {
            uint64_t m = AT(mem[i]);
            M64(m + 0x658) = AT(stats) + 0x10;
            M32(m + 0x650) = fx_rnd(3) ? 5 : fx_rnd(8);
            for (int k = 0; k < 3; k++) MF32(m + 0x40 + 4 * k) = MF32(p + 0x40 + 4 * k) + fx_anyf(-8.0f, 8.0f);
        }
        fx_noise(AT(stats), sizeof stats);
        M16(p + 0x898) = fx_rnd(4);
        for (int i = 0; i < 4; i++) M64(p + 0x848 + 8 * i) = AT(mem[fx_rnd(3)]);
        MF32(p + 0x5a0) = fx_anyf(-1.0f, 100.0f);
        MF32(p + 0x5c8) = fx_anyf(-7.0f, 7.0f);
        MF32(p + 0x5cc) = fx_anyf(-7.0f, 7.0f);
        M64(p + 0x1c0) &= fx_rnd(2) ? ~0x1800ull : ~0ull;
        if (fx_rnd(3) == 0) M64(p + 0x1c0) |= 0x1800000000ull;
        M32(p + 0x3dc) = fx_rnd(2) ? fx_rnd(0x40) : (uint32_t[]){0xb, 0x2f, 0x30, 0x32, 0x36, 0x37, 0x39, 0x10}[fx_rnd(8)];
        M32(p + 0x270) = fx_rnd(2) ? fx_rnd(0x20) : (uint32_t[]){0, 7, 0x10, 0x11, 0x12}[fx_rnd(5)];
        M32(p + 0x370) = fx_rnd(3) ? fx_rnd(0x40) : fx_rnd(2) ? 0x2d : 0x30;
        M32(p + 0x650) = fx_rnd(2) ? 0 : fx_rnd(2) ? 4 : fx_rnd(8);
        M16(p + 0x7c) = fx_rnd(128);
        M16(v + 0x7c) = fx_rnd(128);
        M32(v + 0x58) = fx_rnd(3) ? (M32(v + 0x58) & ~0x1f0u) | 0x70 : M32(v + 0x58);
        M64(v + 0x248) = fx_rnd(4) ? 0 : o;
        M64(p + 0x280) = some(v);
        M64(p + 0x448) = some(o);
        M64(p + 0x610) = some(v);
        M64(p + 0x7d0) = some(o);
        M64(p + 0x7f8) = some(o);
        M64(p + 0x378) = some(a);
        M64(p + 0xda8) = some(o);
        M8(p + 0xda1) = fx_rnd(2);
        M8(p + 0xc6f) = fx_rnd(2);
        M8(p + 0x920) = fx_rnd(3) == 0;
        M8(p + 0x846) = fx_rnd(4);
        M8(p + 0x7cc) = fx_rnd(10);
        for (int i = 0; i < 10; i++) M32(p + 0x6a8 + i * 0x1c) = fx_rnd(3) == 0 ? 0x22 : fx_rnd(0x30);
        M32(p + 0x7e8) = fx_rnd(15);
        M32(o + 0x7e8) = fx_rnd(0x16);
        M32(o + 0x3dc) = fx_rnd(3) == 0 ? 0x37 : fx_rnd(0x40);
        M32(p + 0x818) = now + fx_rnd(5) - 2;
        M32(p + 0x8ec) = now + fx_rnd(5) - 2;
        M16(p + 0x8f2) = fx_rnd(5) == 0 ? 0xd1 : fx_rnd(4) == 0 ? (fx_rnd(2) ? 0x67 : 0x80) : 0x66 + fx_rnd(0x3a);
        for (int i = 0; i < 0x38; i++) {
            M32(AT(talk) + i * 0x18 + 0x14) = now + fx_rnd(5) - 3;
        }
        M32(AT(info) + 0x38) = fx_rnd(2) ? 8 + fx_rnd(2) : fx_rnd(16);
        MF32(AT(info) + 0x3c) = fx_anyf(0.0f, 2.0f);
        M32(AT(info) + 0x64) = fx_next() ^ fx_rnd(0x400000);
        for (int i = 0; i < 2; i++) {
            uint64_t x = i ? AT(assoc2) : a;
            M32(x + 0x20) = 0;
            M64(x + 0x30) = AT(hier);
            MF32(x + 0x3c) = fx_anyf(0.0f, 2.5f);
            M16(x + 0x44) = fx_rnd(2) ? 0xcc : 0x3e + fx_rnd(8);
        }
        MF32(AT(hier) + 0x24) = fx_rnd(3) == 0 ? MF32(a + 0x3c) + 0.5f : 0.5f + (float)fx_rnd(2500) * 0.001f;
        for (int i = 0; i < 18; i++) M64(p + 0x2d8 + 8 * i) = AT(node);
        M64(AT(node) + 0x10) = some(o);
        gore = fx_rnd(4) != 0, talkflag = fx_rnd(2), scorched = fx_rnd(2);

        fx_reset_ranges();
        fx_watch(p, sizeof this_);
        fx_watch(o, sizeof other);
        fx_watch(a, sizeof assoc);
        fx_watch(AT(assoc2), sizeof assoc2);
        fx_watch(v, sizeof veh);
        fx_watch(AT(model), sizeof model);
        fx_watch(AT(clump), sizeof clump);
        fx_watch(AT(talk), sizeof talk);
        fx_watch(AT(&scorched), 1);
        memset(fx.s, 0, sizeof fx.s);
        FX_ARGS(p, 0, 0, 0);
        FX_TEST(35fb1c, 32); FX_TEST(3d9064, 0); FX_TEST(44286c, 0); FX_TEST(41d34c, 0); FX_TEST(448128, 0); FX_TEST(44cce4, 0);
        FX_ARGS(p, v, fx_rnd(4), 0); FX_TEST(43bfe8, 0); FX_TEST(446da4, 0); FX_TEST(446898, 32);
        FX_ARGS(a, p, 0, 0); FX_TEST(445ca8, 0); FX_TEST(446cd0, 0); FX_TEST(4474e0, 0);
        M64(p + 0x610) = v; FX_ARGS(a, p, 0, 0); FX_TEST(44452c, 0);
        FX_ARGS((M64(p + 0x1c0) & 0x1800000000ull) != 0x1800000000ull || fx_rnd(3) ? a : 0, p, 0, 0); FX_TEST(44eaf8, 0);
        FX_ARGS(p, fx_rnd(128), 0, 0); FX_TEST(41a4c8, 0);
        FX_ARGS(p, fx_rnd(9), 0, 0); FX_TEST(454514, 0);
        FX_ARGS(p, 0xa + fx_rnd(12), 0, 0); FX_TEST(451f88, 0);
        FX_ARGS(p, o, 0, 0); FX_TEST(4520f0, 0);
        FX_ARGS(p, fx_rnd(2), 0, 0); FX_TEST(41a168, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    for (int i = 0; i < 10; i++) GOT_(slots[i]) = keep[i];
    M32(GOT_(0x7f9208)) = time;
    rt_log("porttest: 3000 rounds of the ped ports 4 done, %d failures\n", fx.failures - failures);
}
