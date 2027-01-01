/* Port tests for engine/src/core_3.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define F32(p) (*(float *)(p))
#define U16(p) (*(uint16_t *)(p))
#define U32(p) (*(uint32_t *)(p))
#define U64(p) (*(uint64_t *)(p))

extern int porttest_area_active, porttest_ped_active;

static int on;
static uint8_t peds[12][0xe00], veh[0x800], obj[0x40], infos[2 * 0x1a0], fires[8 + 40 * 0x40 + 0x40], point[16],
    stack[0x400], player_index;
static float step;

int porttest_core_3_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x44d338: fx_note(addr); fx_note(c->x[0]); fx_note(*(uint32_t *)&c->v[0].f[0]); c->x[0] = fx_next() & 1; return 1;
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next(); return 1;
    case 0x354150: fx_note(addr); c->x[0] = AT(peds[fx_next() % 4 ? 0 : 1]); return 1;
    case 0x4663b4: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1] & 1); c->x[0] = AT(peds[8 + fx_next() % 4]); return 1;
    }
    return 0;
}

/* half of the time the noise is replaced by one of the values the code tests for */
static uint32_t pick(const uint32_t *v, int n) { return v[fx_rnd(n)]; }

static void make_ped(uint8_t *p) {
    static const uint32_t states[] = { 0, 1, 0xb, 0x32, 0x32, 0x37, 0x29 }, kinds[] = { 0, 4, 5, 6 };
    fx_noise(AT(p), 0xe00);
    U32(p + 0x3dc) = pick(states, 7), U32(p + 0x650) = pick(kinds, 4);
    U16(p + 0x7c) = fx_rnd(3);
    p[0x1d8] = fx_rnd(3);
    F32(p + 0x5a0) = fx_rnd(4) ? fx_anyf(0.0f, 200.0f) : 0.5f, F32(p + 0x5a4) = fx_anyf(0.0f, 200.0f);
    F32(p + 0xf0) = fx_anyf(0.0f, 500.0f), F32(p + 0x40) = fx_anyf(-5.0f, 5.0f), F32(p + 0x44) = fx_anyf(-5.0f, 5.0f);
    U64(p + 0x610) = fx_rnd(4) ? AT(veh) : 0;
    U64(p + 0x448) = fx_rnd(2) ? AT(obj) : 0;
}

static void make_vehicle(void) {
    static const uint32_t models[] = { 0x8c, 0x93, 0x97, 0x9d, 0x9e, 0xa6, 0xb5, 0x94, 0x10 };
    for (size_t i = 0; i < sizeof veh; i += 4) F32(veh + i) = fx_anyf(0.5f, 5.0f); /* real floats: the physics callees run */
    U16(veh + 0x7c) = pick(models, 9);
    for (int i = 0; i < 9; i++) U64(veh + 0x248 + 8 * i) = fx_rnd(3) ? 0 : AT(peds[fx_rnd(8)]);
    veh[0x291] = fx_rnd(5) == 0, veh[0x293] = fx_rnd(5) == 0, veh[0x2cc] = fx_rnd(6);
    veh[0x2cd] = fx_rnd(256);
    U32(veh + 0x3a8) = fx_rnd(2) ? 5 : fx_rnd(5);
    for (int i = 0x30; i < 0x4c; i += 4) F32(veh + i) = fx_anyf(-5.0f, 5.0f);
}

void porttest_core_3(CPU *c) {
    static const uint32_t slots[] = { 0x7f9120, 0x7f9118, 0x7f91e8, 0 };
    uint64_t keep[4], keep_sp = c->x[31];
    for (int i = 0; slots[i]; i++) keep[i] = GOT_(slots[i]);
    GOT_(0x7f9120) = AT(infos), GOT_(0x7f9118) = AT(&player_index), GOT_(0x7f91e8) = AT(&step);
    int failures = fx.failures;
    on = 1;
    porttest_area_active = porttest_ped_active = 1;
    for (int it = 0; it < 4000; it++) {
        for (int i = 0; i < 12; i++) make_ped(peds[i]);
        uint8_t *ped = peds[2];
        if (fx_rnd(4) == 0) U64(veh + 0x248) = AT(ped);
        make_vehicle();
        if (fx_rnd(4) == 0) U64(veh + 0x248) = AT(ped);
        fx_reset_ranges();
        fx_watch(AT(ped), 0xe00);
        FX_ARGS(AT(ped), 0, 0, 0);
        porttest_real = 0x43709c;
        FX_TEST(43709c, 0);

        make_vehicle();
        for (int i = 0; i < 12; i++) /* mostly seated states, so that yes happens too */
            if (fx_rnd(4)) U32(peds[i] + 0x3dc) = fx_rnd(2) ? 0x32 : 0x37, peds[i][0x1d8] = fx_rnd(2);
        fx_reset_ranges();
        FX_ARGS(AT(veh), 0, 0, 0);
        porttest_real = 0x4f7218;
        FX_TEST(4f7218, 32);
        porttest_real = 0;

        make_vehicle();
        fx_noise(AT(infos), sizeof infos);
        player_index = fx_rnd(2);
        fx_reset_ranges();
        fx_watch(AT(veh), sizeof veh);
        fx_watch(AT(infos), sizeof infos);
        fx_watch(AT(peds[0]), 2 * 0xe00);
        FX_ARGS(AT(veh), AT(peds[fx_rnd(2)]), 0, 0);
        FX_TEST(4f8c08, 0);

        make_vehicle();
        for (int i = 8; i < 12; i++) {
            if (fx_rnd(2)) U32(peds[i] + 0x650) = 4;
        }
        for (int i = 0; i < 8; i++)
            if (fx_rnd(2)) U32(peds[i] + 0x650) = 4 + fx_rnd(2);
        int seat = fx_rnd(8);
        if (fx_rnd(5)) U64(veh + 0x250 + 8 * seat) = 0;
        fx_reset_ranges();
        fx_watch(AT(veh), sizeof veh);
        fx_watch(AT(peds[8]), 4 * 0xe00);
        FX_ARGS(AT(veh), seat, 0, 0);
        FX_TEST(4f8f64, 64);

        fx_noise(AT(fires), sizeof fires);
        for (int i = 0; i < 40; i++) {
            uint8_t *f = fires + 8 + 0x40 * i;
            f[0] = fx_rnd(8) == 0;
            for (int k = 4; k < 16; k += 4) F32(f + k) = fx_anyf(-20.0f, 20.0f);
            F32(f + 0x38) = fx_anyf(0.0f, 2.0f);
        }
        for (int k = 0; k < 12; k += 4) F32(point + k) = fx_anyf(-20.0f, 20.0f);
        step = fx_anyf(0.0f, 10.0f);
        fx.s[0] = fx_anyf(0.0f, 30.0f);
        fx_reset_ranges();
        fx_watch(AT(fires), sizeof fires);
        c->x[31] = AT(stack) + sizeof stack;
        FX_ARGS(AT(fires), AT(point), 0, 0);
        FX_TEST(33a1f8, 32);
        c->x[31] = keep_sp;
    }
    porttest_area_active = porttest_ped_active = 0;
    on = 0;
    for (int i = 0; slots[i]; i++) GOT_(slots[i]) = keep[i];
    rt_log("porttest: 4000 rounds of the core_3 ports done, %d failures\n", fx.failures - failures);
}
