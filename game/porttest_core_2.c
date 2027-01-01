/* Port tests for engine/src/core_2.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define F32(p) (*(float *)(p))
#define U16(p) (*(uint16_t *)(p))
#define U32(p) (*(uint32_t *)(p))
#define U64(p) (*(uint64_t *)(p))

extern int porttest_area_active;

static int on;
static uint8_t things[24][0x400], models[80][0x60], nodes[32][0x20], ped[0xe00], player[0x80], table[3 * 0x40 + 0x80],
    point[16], stack[0x400];
static uint64_t models_at[80], models_ptr, table_ptr, node_head, sectors_ptr, player_car;
static uint32_t count_, now, sirens;
static uint16_t scan;
static int32_t couple[2];
static int cars;

static float coord(float r) { return fx_anyf(-r, r); }

int porttest_core_2_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next(); return 1;
    case 0x354150: fx_note(addr); c->x[0] = AT(player); return 1;
    case 0x354114: fx_note(addr); c->x[0] = player_car; return 1;
    case 0x378ef4: fx_note(addr); return 1;
    case 0x3790e4: {
        fx_note(addr);
        fx_bytes(c->x[0], 16);
        fx_note((uint32_t)c->x[1] & 1), fx_note((uint32_t)c->x[3]), fx_note((uint32_t)c->x[5] & 1);
        fx_note((uint32_t)c->x[6] & 1), fx_note((uint32_t)c->x[7] & 1), fx_note(*(uint32_t *)&c->v[0].f[0]);
        for (int i = 0; i < 3; i++) fx_note(M8(c->x[31] + 8 * i));
        M16(c->x[2]) = cars;
        for (int i = 0; i < cars; i++) M64(c->x[4] + 8 * i) = AT(things[fx_next() % 24]);
        return 1;
    }
    }
    return 0;
}

FAKE(4d8070, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(377530, for (int i = 0; i < 3; i++) fx_note(c->x[i]); fx_note((uint32_t)c->x[3] & 1); fx_note((uint32_t)c->x[4] & 1);
     fx_note(*(uint32_t *)&c->v[0].f[0]); fx_note(*(uint32_t *)&c->v[1].f[0]);)

void porttest_core_2(CPU *c) {
    static const uint32_t slots[] = { 0x7fa8a8, 0x7f8fa0, 0x7f8fb0, 0x7f9e10, 0x7f9838, 0x7f9e08, 0x7fa868, 0x7f9208, 0 };
    static uint8_t keep_list[20 * 8];
    uint8_t *list = (uint8_t *)(G_BASE + 0x872e18);
    uint64_t keep[8], keep_sp = c->x[31];
    for (int i = 0; slots[i]; i++) keep[i] = GOT_(slots[i]);
    GOT_(0x7fa8a8) = AT(&table_ptr), table_ptr = AT(table);
    GOT_(0x7f8fa0) = AT(&count_), GOT_(0x7f8fb0) = AT(&models_ptr), models_ptr = AT(models_at);
    GOT_(0x7f9e10) = AT(&scan), GOT_(0x7f9838) = AT(&sectors_ptr), sectors_ptr = 0x10000000;
    GOT_(0x7f9e08) = AT(&node_head), GOT_(0x7fa868) = AT(&sirens), GOT_(0x7f9208) = AT(&now);
    memcpy(keep_list, list, sizeof keep_list);
    int failures = fx.failures;
    on = 1;
    porttest_area_active = 1;
    for (int it = 0; it < 4000; it++) {
        /* couples */
        static const uint8_t pool[] = { 9, 14, 15, 0x11, 0x17, 0x18, 0x1a, 0x1b, 0x1e, 0x20, 0x22, 0x26, 0x27, 0x2c,
                                        0x30, 0x31, 0x32, 0x36, 0x37, 0x38, 0x39, 0x3e, 0x40, 0x41 };
        for (int i = 0; i < 3 * 16 + 32; i++) U32(table + 4 * i) = pool[fx_rnd(sizeof pool)];
        for (int i = 0; i < 80; i++) {
            models_at[i] = AT(models[i]);
            U32(models[i] + 0x54) = fx_rnd(3) ? 4 + fx_rnd(2) : 0;
            U32(models[i] + 0x58) = fx_rnd(3) ? 1 : 0x27;
        }
        count_ = 80; /* the original reads the model even of an occupation past the count */
        fx_reset_ranges();
        fx_watch(AT(couple), sizeof couple);
        FX_ARGS(fx_rnd(3), AT(&couple[0]), AT(&couple[1]), 0);
        FX_TEST(465080, 0);

        /* tyres and explosions: only the sector addresses are passed on */
        fx_noise(AT(ped), sizeof ped);
        F32(ped + 0x40) = coord(fx_rnd(6) ? 1900.0f : 2100.0f), F32(ped + 0x44) = coord(fx_rnd(6) ? 1900.0f : 2100.0f);
        scan = fx_rnd(8) ? fx_rnd(100) : 0xffff;
        fx_reset_ranges();
        fx_watch(AT(&scan), 2);
        FX_ARGS(AT(ped), 0, 0, 0);
        FX_TEST(4d7edc, 0);
        F32(point) = coord(fx_rnd(6) ? 1900.0f : 2100.0f), F32(point + 4) = coord(fx_rnd(6) ? 1900.0f : 2100.0f);
        fx.s[0] = fx_anyf(0.0f, 60.0f), fx.s[1] = coord(100.0f);
        fx_reset_ranges();
        FX_ARGS(AT(point), rand(), rand(), rand());
        FX_TEST(377374, 0);

        /* siren list: up to 24 vehicles, so that the limit of 20 is reached */
        int n = fx_rnd(25);
        fx_noise(AT(things), sizeof things);
        node_head = n ? AT(nodes[0]) : 0;
        for (int i = 0; i < n; i++) {
            U64(nodes[i]) = AT(things[i]), U64(nodes[i] + 0x10) = i + 1 < n ? AT(nodes[i + 1]) : 0;
            uint8_t *v = things[i];
            U64(v + 0x58) = (fx_rnd(8) ? 4 : fx_rnd(16)) | (fx_rnd(6) ? 0x10 : 0x50);
            v[0x331] = it & 1 ? fx_rnd(20) != 0 : fx_rnd(3) == 0; /* odd rounds: enough to fill the list */
            U16(v + 0x244) = fx_rnd(4) ? fx_rnd(3) : 0xffff;
            F32(v + 0x40) = coord(20.0f), F32(v + 0x44) = coord(20.0f);
        }
        F32(player + 0x40) = coord(20.0f), F32(player + 0x44) = coord(20.0f);
        player_car = n && fx_rnd(2) ? AT(things[fx_rnd(n)]) : 0;
        fx_reset_ranges();
        fx_watch(AT(&sirens), 4);
        fx_watch(AT(list), 20 * 8);
        FX_TEST(378890, 0);

        /* sexy cars */
        fx_noise(AT(ped), sizeof ped);
        static uint8_t handling[24][0xe0];
        for (int i = 0; i < 24; i++) U64(things[i] + 0x188) = AT(handling[i]), U32(handling[i] + 0xd4) = 39990 + fx_rnd(20);
        U32(ped + 0x3dc) = fx_rnd(3) ? fx_rnd(0x28) : fx_rnd(2) ? 0x32 : 0x39;
        U64(ped + 0x1c0) &= fx_rnd(3) ? ~0x1800ull : ~0ull;
        F32(ped + 0x5a0) = fx_rnd(4) ? 1.0f : coord(1.0f);
        now = fx_rnd(1000), U32(ped + 0x818) = fx_rnd(3) ? 0 : fx_rnd(1000);
        U32(ped + 0x370) = fx_rnd(2) ? 0x2d + fx_rnd(4) : fx_rnd(8);
        cars = fx_rnd(7);
        U64(ped + 0x610) = fx_rnd(3) ? 0 : AT(things[fx_rnd(24)]);
        fx_reset_ranges();
        fx_watch(AT(ped), sizeof ped);
        c->x[31] = AT(stack) + sizeof stack;
        FX_ARGS(AT(ped), 0, 0, 0);
        FX_TEST(41d524, 0);
        c->x[31] = keep_sp;
    }
    porttest_area_active = 0;
    on = 0;
    for (int i = 0; slots[i]; i++) GOT_(slots[i]) = keep[i];
    memcpy(list, keep_list, sizeof keep_list);
    rt_log("porttest: 4000 rounds of the core_2 ports done, %d failures\n", fx.failures - failures);
}
