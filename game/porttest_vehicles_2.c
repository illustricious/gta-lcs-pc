/* Port tests for engine/src/vehicles_2.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(n) ((uint32_t)c->x[n])

#define NPOOL 8
static uint8_t pool_entries[NPOOL * 0x7b0], pool_flags[16], this_[0x1000], ped[0x1000], node[14][0x80], store[0x3000], handling[0x100];
static uint8_t model[0x100], ents[4][0x400], trains[0x100], lines[2][0x40], track_nodes[2][8 * 16], paths[64 * 0x14], zone[0x40];
static uint64_t pool[3], vtable[64], models[256], models_ptr, store_ptr, trains_ptr, pool_ptr, paths_ptr[1], paths_ptr2;
static uint32_t counters[16], load_array[8 * 25], load_counts[8], used[8], sums[8 * 25], rating_counts[8], rating_models[8 * 25];
static uint64_t load_array_ptr, load_counts_ptr, interesting[2];
static float tunes[8];
static int on;

FAKE(4f9a34, fx_note(c->x[0]); c->x[0] = fx_next() % 4 != 0;) /* IsVehiclePointerValid */
FAKE(47b06c, fx_note(c->x[0]); fx_note(W(1));)                /* CGlass::CarWindscreenShatters */
FAKE(333474, for (int i = 0; i < 5; i++) fx_note(i < 2 || i == 4 ? W(i) : c->x[i]);) /* CEventList::RegisterEvent */
FAKE(3b4eb0, fx_note(c->x[0]);)                               /* CCarCtrl::PossiblyRemoveVehicle */
FAKE(35466c, fx_note(W(0) & 0xff); c->x[0] = AT(&tunes[4]);)  /* FindPlayerCentreOfWorld */
FAKE(4623d0, c->v[0].f[0] = (float)(fx_next() % 100);)        /* GetPopulationCullRange */
FAKE(3dbcb4, fx_note(c->x[0]); fx_note(W(1));)                /* CRoadBlocks::GenerateRoadBlockCopsForCar */
FAKE(3b86e8, fx_note(c->x[0]); fx_note(c->v[0].d[0] & 0xffffffffu); fx_note(c->v[1].d[0] & 0xffffffffu);)
FAKE(3b8e20, fx_note(c->x[0]); c->x[0] = fx_next() % 2;)
FAKE(3b92fc, fx_note(c->x[0]);)
FAKE(4da1a4, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note(c->x[3]); fx_note(W(4));) /* CBike::KnockOffRider */

int porttest_vehicles_2_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x354150: fx_note(addr); c->x[0] = AT(ped); return 1;
    case 0x354114: fx_note(addr); c->x[0] = fx_next() % 2 ? AT(this_) : AT(ped); return 1;
    case 0x354174: fx_note(addr); for (int k = 0; k < 3; k++) MF32(c->x[8] + 4 * k) = (float)(fx_next() % 401) * 0.25f - 50.0f; return 1;
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next() % 4 ? fx_next() >> 1 : (fx_next() % 2 ? 0x7fffffffu : 0); return 1;
    case 0x2e0b40: fx_note(addr); c->v[0].f[0] = (float)(fx_next() % 100001) / 100000.0f; return 1;
    case 0x30f954: fx_note(addr); fx_note(W(1)); fx_note(W(2)); fx_note(c->v[0].d[0] & 0xffffffffu); return 1;
    case 0x4c7db4: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); c->x[0] = fx_next(); return 1;
    case 0x519ce8: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); return 1;
    case 0x51c63c: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); return 1;
    }
    return 0;
}

static void call118(CPU *c) { fx_note(0x118); fx_note(c->x[0]); fx_note(c->x[1]); }
static void call100(CPU *c) { fx_note(0x100); fx_note(W(1)); c->x[0] = fx_next() % 2; }
static void call_d8(CPU *c) { fx_note(0xd8); fx_note(W(1)); fx_note(W(2)); fx_note(c->v[0].d[0] & 0xffffffffu); }

static float small_float(void) { return (fx_rnd(2) ? 1.0f : -1.0f) * (float)(1 + fx_rnd(30000)) / 9973.0f; } /* never zero: signs of zero differ in the physics ports */

void porttest_vehicles_2(CPU *c) {
    static const uint32_t moved[] = { 0x7fa390, 0x7fcb60, 0x7fcbb8, 0x7fcbc0, 0x7fcbc8, 0x7fcbf8, 0x7fcc00, 0x7f8fa0, 0x7f8fb0,
                                      0x7f9718, 0x7f9720, 0x7f9060, 0x7f9118, 0x7f9338, 0x7fa890, 0x7fa898, 0x7faec8, 0x7faed0,
                                      0x7faed8, 0x7faee0, 0x7faf00, 0x7faea0, 0x7f9ef8, 0x7faea8, 0x7faeb0, 0x7faf08 };
    uint64_t values[] = { AT(&counters[0]), AT(&tunes[0]), AT(&tunes[1]), AT(&tunes[2]), AT(&tunes[3]), AT(&tunes[6]), AT(&tunes[7]),
                          AT(&counters[1]), AT(&models_ptr), AT(&trains_ptr), AT(&pool_ptr), AT(&store_ptr), AT(&counters[2]),
                          AT(&paths_ptr2), AT(&load_array_ptr), AT(&load_counts_ptr), AT(used), AT(sums), AT(rating_counts),
                          AT(rating_models), AT(interesting), AT(&counters[3]), AT(&counters[4]), AT(&counters[5]),
                          AT(&counters[6]), AT(&counters[7]) };
    enum { N = sizeof moved / sizeof moved[0] };
    uint64_t keep[N];
    extern int porttest_area_active, porttest_ped_active;
    for (int i = 0; i < N; i++) keep[i] = GOT_(moved[i]), GOT_(moved[i]) = values[i];
    store_ptr = AT(store), models_ptr = AT(models), trains_ptr = AT(trains), pool_ptr = AT(pool);
    paths_ptr2 = AT(paths_ptr), paths_ptr[0] = AT(paths);
    load_array_ptr = AT(load_array), load_counts_ptr = AT(load_counts);
    pool[0] = AT(pool_entries), pool[1] = AT(pool_flags);
    for (int i = 0; i < 256; i++) models[i] = AT(model);
    vtable[0x118 / 8] = rt_thunk(call118, "porttest_vehicles_2_118");
    vtable[0x100 / 8] = rt_thunk(call100, "porttest_vehicles_2_100");
    vtable[0xd8 / 8] = rt_thunk(call_d8, "porttest_vehicles_2_d8");
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    uint64_t v = AT(this_);
    for (int it = 0; it < 3000; it++) {
        fx_noise(v, sizeof this_);
        fx_noise(AT(ped), sizeof ped);
        fx_noise(AT(node), sizeof node);
        M64(v) = AT(vtable);
        M64(v + 0x70) = AT(ped);
        M64(v + 0x188) = AT(handling);
        fx_noise(AT(handling), sizeof handling);
        for (int i = 0x10; i < 0x4c; i += 4) MF32(v + i) = small_float();
        for (int i = 0; i < 3; i++) MF32(v + 0x90 + 4 * i) = fx_rnd(4) ? small_float() : 0.01f;
        for (int i = 0x80; i < 0x128; i += 4) if (i != 0x84) MF32(v + i) = small_float(); /* what the physics ports compare */
        MF32(v + 0xf0) = (float)(1 + fx_rnd(3000)), MF32(v + 0xf4) = (float)(1 + fx_rnd(3000)); /* a zero mass gives NaNs whose bits differ */
        MF32(AT(ped) + 0xf0) = fx_anyf(0.0f, 100.0f);
        for (int i = 0x40; i < 0x4c; i += 4) MF32(v + i) = small_float(), MF32(AT(ped) + i) = small_float();
        M32(v + 0x3a8) = fx_rnd(2) ? 5 : fx_rnd(5);
        M8(v + 0x294) = fx_rnd(9);
        for (int i = 0; i < 8; i++) M64(v + 0x250 + 8 * i) = fx_rnd(3) ? AT(node) : 0;
        for (int i = 0; i < 16; i++) M64(v + 0x4c0 + 8 * i) = fx_rnd(4) ? AT(node[i % 14]) : 0;
        for (int i = 0; i < 13; i++) M64(v + 0x4f8 + 8 * i) = fx_rnd(4) ? AT(node[i]) : 0;
        M16(v + 0x7c) = fx_rnd(4) == 0 ? 0xa2 : fx_rnd(50);
        counters[1] = 200;
        M8(AT(model) + 0x68) = fx_rnd(6);
        for (int i = 0; i < 6; i++) M8(v + 0x3b0 + i) = fx_rnd(2);
        for (int i = 6; i < 0x1c; i++) M8(v + 0x3b0 + i) = fx_rnd(5);
        static const uint32_t states[] = { 0, 0x10, 0x20, 0x30 };
        M64(v + 0x58) = (M64(v + 0x58) & ~0x1f0ull) | states[fx_rnd(4)];
        if (fx_rnd(2)) M16(v + 0x2d2) &= ~0x200;
        M64(v + 0x248) = fx_rnd(3) ? AT(ped) : 0;
        for (int i = 0x48c; i < 0x4a0; i++) M8(v + i) = fx_rnd(2);
        for (int i = 0; i < 4; i++) MF32(v + 0x560 + 4 * i) = fx_rnd(2) ? 0.5f : 1.0f;
        for (int i = 0; i < 8; i++) tunes[i] = fx_anyf(0.0f, 2.0f);
        tunes[4] = small_float(), tunes[5] = small_float();
        for (int i = 0; i < 16; i++) counters[i] = i == 1 ? counters[1] : fx_rnd(3);

        fx_noise(AT(pool_entries), sizeof pool_entries);
        M32(AT(pool) + 0x10) = fx_rnd(NPOOL + 1);
        for (int i = 0; i < 16; i++) pool_flags[i] = fx_rnd(3) == 0 ? 0x80 : fx_rnd(64);
        for (int i = 0; i < NPOOL; i++) {
            uint64_t e = AT(pool_entries) + i * 0x7b0;
            M16(e + 0x7c) = fx_rnd(3) - 1;
            MF32(e + 0x40) = fx_anyf(-60.0f, 60.0f), MF32(e + 0x44) = fx_anyf(-60.0f, 60.0f);
        }
        for (int i = 0; i < 4; i++) {
            fx_noise(AT(ents[i]), sizeof ents[i]);
            M64(AT(ents[i])) = AT(vtable);
            M64(AT(ents[i]) + 0x58) = (M64(AT(ents[i]) + 0x58) & ~0xeull) | (fx_rnd(3) ? 4 : 6);
            M16(AT(ents[i]) + 0x7c) = fx_rnd(3) ? 1 : 0xa2;
        }
        uint8_t count = fx_rnd(5);
        for (int i = 0; i < 4; i++) M64(v + 0x130 + 8 * i) = fx_rnd(4) ? AT(ents[i]) : 0;
        for (int k = 0; k < 2; k++) {
            M64(AT(trains) + 0x70 + 8 * k) = fx_rnd(4) ? AT(lines[k]) : 0;
            M16(AT(lines[k]) + 8) = (int)fx_rnd(10) - 1;
            M64(AT(lines[k]) + 0x10) = AT(track_nodes[k]);
            for (int i = 0; i < 8 * 4; i++) MF32(AT(track_nodes[k]) + 4 * i) = fx_rnd(8) ? fx_anyf(-50.0f, 50.0f) : 20000.0f;
        }
        fx_noise(AT(paths), sizeof paths);
        M32(v + 0x19c) = fx_rnd(64);
        M64(v + 0x238) = AT(ped);
        fx_noise(AT(zone), sizeof zone);
        for (int i = 0; i < 8; i++) M16(AT(zone) + 2 + 2 * i) = fx_rnd(1100);
        static const int stores[] = { 0x58, 0x78, 0x98, 0x1298, 0x13d8, 0x1458, 0x1478 };
        for (int i = 0; i < 7; i++) store[stores[i]] = fx_rnd(4) != 0;
        for (int i = 0; i < 8; i++) load_counts[i] = 1 + fx_rnd(20), rating_counts[i] = fx_rnd(6), used[i] = fx_rnd(100);
        for (int i = 0; i < 8; i++)
            for (int k = 0, sum = 0; k < 25; k++) {
                sum += 1 + fx_rnd(20);
                sums[i * 25 + k] = sum;
                load_array[i * 25 + k] = fx_rnd(200), rating_models[i * 25 + k] = fx_rnd(200);
            }
        interesting[0] = fx_rnd(2) ? v : 0, interesting[1] = fx_rnd(2) ? v : AT(ped);
        static float at[4];
        for (int i = 0; i < 3; i++) at[i] = fx_anyf(-50.0f, 50.0f);
        if (fx_rnd(4) == 0) MF32(v + 0x588) = 0.0f;
        else MF32(v + 0x588) = fx_anyf(-1.0f, 10.0f);
        M16(v + 0x486) = fx_rnd(33);
        MF32(v + 0x488) = small_float(), MF32(v + 0x48c) = small_float();
        M8(v + 0x2cc) = fx_rnd(7);

        fx_reset_ranges();
        fx_watch(v, sizeof this_);
        fx_watch(AT(node), sizeof node);
        fx_watch(AT(pool_entries), sizeof pool_entries);
        fx_watch(AT(counters), sizeof counters);
        fx_watch(AT(used), sizeof used);
        fx_watch(AT(load_counts), sizeof load_counts);
        fx_watch(AT(load_array), sizeof load_array);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(v, ped, 0, 0);
        FX_TEST(4f8900, 32);
        FX_ARGS(v, ped, fx_rnd(10), 0);
        FX_TEST(4f8a14, 32);
        FX_ARGS(v, fx_rnd(14), fx_rnd(6), fx_rnd(2));
        FX_TEST(4c77c4, 0);
        FX_ARGS(v, fx_rnd(14), fx_rnd(7), fx_rnd(2));
        FX_TEST(4c7938, 0);
        FX_ARGS(v, fx_rnd(2) ? 0xd + fx_rnd(4) : fx_rnd(4), fx_rnd(2), 0);
        FX_TEST(4d6f78, 0);
        FX_TEST(4e2cd4, 0);
        FX_ARGS(v, at, 0, 0);
        FX_TEST(4d70e4, 0);
        FX_TEST(4d8c90, 0);
        FX_TEST(4e6250, 0);
        FX_ARGS(at, 0, 0, 0);
        FX_TEST(4f6474, 64);
        FX_TEST(3b445c, 32);
        FX_ARGS((int)fx_rnd(3) - 1, 0, 0, 0);
        FX_TEST(3b5528, 32);
        M8(v + 0x12a) = count;
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4ce09c, 0);
        FX_ARGS(fx_rnd(8), 0, 0, 0);
        FX_TEST(3b4bc8, 32);
        FX_TEST(3b4b10, 32);
        FX_ARGS(fx_rnd(200), fx_rnd(8), 0, 0);
        load_counts[fx.x[1]] = fx_rnd(20);
        FX_TEST(3b4c20, 0);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(3b5504, 32);
        fx.s[0] = fx_rnd(4) ? fx_anyf(-400.0f, -200.0f) : -342.0f, fx.s[1] = fx_rnd(4) ? fx_anyf(-700.0f, -500.0f) : -580.0f;
        FX_TEST(3bd4e4, 32);
        FX_ARGS(v, fx_rnd(2), 0, 0);
        FX_TEST(3bd3e0, 0);
        FX_TEST(3b4db4, 0);
        FX_ARGS(zone, 0, 0, 0);
        FX_TEST(3b49dc, 32);
        M8(v + 0x1c6) = fx_rnd(8) ? fx_rnd(20) : fx_rnd(256);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(3b5b78, 32);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    for (int i = 0; i < N; i++) GOT_(moved[i]) = keep[i];
    rt_log("porttest: 3000 rounds of the vehicle ports, batch 2, done, %d failures\n", fx.failures - failures);
}
