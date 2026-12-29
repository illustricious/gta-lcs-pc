/* Port tests for engine/src/vehicles_4.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(n) ((uint32_t)c->x[n])
#define S(n) ((uint32_t)c->v[n].d[0])

#define NPOOL 8
static uint8_t pool_entries[NPOOL * 0x7b0], pool_flags[16], this_[0x1000], players_car[0x1000], ped[0x1000], peds[4][0x1000], node[4][0x20],
    sectors_[100 * 100 * 0x58], model[0x100], col[0x100], handling[0x100], target[0x100], players[4 * 0x1a0], settings[0x40], objects[0x80];
static uint64_t pool[4], vtable[64], models[256], models_ptr, pool_ptr, list, sectors_ptr, objects_ptr;
static uint32_t timer, step_bits, emergency, car_count, scan;
static uint8_t cars_off, start_delay, fill_delay, focus;
static float speed_[4];
static uint8_t touch[0x40], swap_flag, pad_keep[0x200];
static uint64_t touch_ptr, paths[2], paths_var;
static uint8_t links[64 * 12];
static int on;

FAKE(4663b4, fx_note(c->x[0]); fx_note(W(1) & 1); c->x[0] = AT(&peds[fx_next() % 4]);) /* AddPedInCar */
FAKE(552930, fx_note(1); c->x[0] = AT(settings);)                    /* GetLODSettings */
FAKE(3b25e8, )                                                       /* GenerateOneRandomCar */
FAKE(3b3ff0, )                                                       /* GenerateEmergencyServicesCar */
FAKE(3b67d0, fx_note(c->x[0]); fx_note(c->x[1]); for (int i = 0; i < 5; i++) fx_note(S(i)); if (fx_next() % 3 == 0) MF32(c->x[2]) *= 0.5f;)
FAKE(3b1e14, fx_note(c->x[0]);)                                      /* CarHasReasonToStop */
FAKE(3af3f8, fx_note(c->x[0]); fx_note(S(0));)                       /* CAutoPilot::ModifySpeed */
FAKE(460e38, fx_note(c->x[0]); fx_note(W(1));)                       /* SetWantedLevelNoDrop */
FAKE(44ce58, fx_note(c->x[0]); fx_note(W(1) & 0xffff);)              /* CPed::Say */
FAKE(3545e8, c->x[0] = AT(target);)                                  /* FindPlayerEntity */

int porttest_vehicles_4_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x354114: fx_note(addr); c->x[0] = fx_next() % 3 == 0 ? AT(this_) : fx_next() % 4 ? AT(players_car) : 0; if (!c->x[0]) c->x[0] = AT(players_car); return 1;
    case 0x354150: fx_note(addr); c->x[0] = fx_next() % 2 ? AT(peds[3]) : AT(ped); return 1;
    case 0x354174: fx_note(addr); for (int k = 0; k < 3; k++) MF32(c->x[8] + 4 * k) = (float)(fx_next() % 401) * 0.25f - 50.0f; return 1;
    case 0x3545a8: fx_note(addr); c->x[0] = AT(speed_); return 1;
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next() >> (fx_next() % 2 ? 1 : 25); return 1;
    case 0x2e0b40: fx_note(addr); c->v[0].f[0] = (float)(fx_next() % 100001) / 100000.0f; return 1;
    case 0x43614c: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); fx_note(c->x[2]); return 1; /* SetObjective */
    case 0x514034: fx_note(addr); fx_note(c->x[0]); return 1;
    }
    return 0;
}

static void v18(CPU *c) { fx_note(0x18); fx_note(c->x[0]); }
static float small_float(void) { return (fx_rnd(2) ? 1.0f : -1.0f) * (float)(1 + fx_rnd(30000)) / 9973.0f; }

void porttest_vehicles_4(CPU *c) {
    static const uint32_t moved[] = { 0x7f8fb0, 0x7f9118, 0x7f9120, 0x7f9208, 0x7f91e8, 0x7f9608, 0x7f9720, 0x7f9838, 0x7f9e10, 0x7f9010, 0x7f9e68, 0x7f9ef8, 0x7fae90, 0x7fae98, 0x7f9210, 0x7f9bd8, 0x7f9338 };
    uint64_t values[] = { AT(&models_ptr), AT(&focus), AT(players), AT(&timer), AT(&step_bits), AT(&objects_ptr), AT(&pool_ptr), AT(&sectors_ptr),
                          AT(&scan), AT(&cars_off), AT(&emergency), AT(&car_count), AT(&start_delay), AT(&fill_delay), AT(&touch_ptr), AT(&swap_flag), AT(&paths_var) };
    enum { N = sizeof moved / sizeof moved[0] };
    uint64_t keep[N];
    extern int porttest_area_active, porttest_ped_active;
    for (int i = 0; i < N; i++) keep[i] = GOT_(moved[i]), GOT_(moved[i]) = values[i];
    models_ptr = AT(models), pool_ptr = AT(pool), sectors_ptr = AT(sectors_), objects_ptr = AT(objects);
    pool[0] = AT(pool_entries), pool[1] = AT(pool_flags);
    for (int i = 0; i < 256; i++) models[i] = AT(model);
    M64(AT(model) + 0x30) = AT(col);
    for (int i = 0; i < 0x40; i += 2) M16(AT(objects) + i) = 100 + i / 2;
    vtable[0x18 / 8] = rt_thunk(v18, "porttest_vehicles_4_18");
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    uint64_t v = AT(this_);
    touch_ptr = AT(touch), touch[8] = 1, swap_flag = 1; /* the pad reads its own state, not the touch screen */
    extern void G_343870(CPU *);
    CPU t = *c;
    t.x[0] = 0;
    G_343870(&t); /* CPad::GetPad(0) */
    uint8_t *pad = (uint8_t *)(uintptr_t)t.x[0];
    memcpy(pad_keep, pad, sizeof pad_keep);
    for (int it = 0; it < 3000; it++) {
        fx_noise(v, sizeof this_);
        fx_noise(AT(ped), sizeof ped);
        fx_noise(AT(players_car), sizeof players_car);
        M64(v) = AT(vtable);
        M64(v + 0x188) = AT(handling);
        for (int i = 0x10; i < 0x4c; i += 4) MF32(v + i) = small_float(), MF32(AT(target) + i) = small_float(), MF32(AT(players_car) + i) = small_float();
        for (int i = 0x90; i < 0x9c; i += 4) MF32(v + i) = fx_rnd(3) ? small_float() * 0.1f : 0.0f;
        if (fx_rnd(5) == 0) MF32(v + 0x20) = MF32(v + 0x24) = 0.0f;
        if (fx_rnd(5) == 0) MF32(v + 0x10) = MF32(v + 0x14) = 0.0f;
        MF32(v + 0x1cc) = fx_rnd(3) ? fx_anyf(0.0f, 2.0f) : 0.05f;
        MF32(v + 0x1d4) = fx_anyf(0.0f, 2.0f);
        M8(v + 0x1d0) = fx_rnd(2) ? fx_rnd(40) : fx_rnd(256);
        M8(v + 0x1c5) = fx_rnd(6);
        M8(v + 0x1c6) = fx_rnd(3) == 0 ? 0x10 : fx_rnd(5);
        MF32(v + 0x45c) = fx_anyf(0.0f, 1.0f), MF32(v + 0x460) = fx_anyf(-1.0f, 1.0f);
        MF32(AT(handling) + 0xa4) = fx_anyf(0.0f, 40.0f);
        M16(v + 0x244) = fx_rnd(3) == 0 ? 0 : fx_rnd(3) == 0 ? 0xffff : fx_rnd(100);
        M64(v + 0x58) = (M64(v + 0x58) & ~0x1f0ull) | (fx_rnd(4) == 0 ? 0x50 : fx_rnd(3) ? 0x20 : 0x10);
        M16(AT(players_car) + 0x244) = fx_rnd(3) == 0 ? 0 : fx_rnd(3) == 0 ? 0xffff : fx_rnd(100);
        M64(AT(players_car) + 0x58) = fx_rnd(4) ? 0 : 0x50;
        M32(AT(players_car) + 0x3a8) = fx_rnd(3) == 0;
        M32(v + 0x32c) = fx_rnd(3) == 0, M8(v + 0x332) = fx_rnd(3) == 0 ? 2 : 0;
        M8(v + 0x2cc) = fx_rnd(4) != 0, M32(v + 0x3a8) = fx_rnd(3);
        M16(v + 0x7c) = fx_rnd(4) == 0 ? 0xc4 : fx_rnd(3) == 0 ? 0x9d + fx_rnd(48) : fx_rnd(50);
        M8(v + 0x294) = fx_rnd(8);
        M64(v + 0x248) = fx_rnd(3) ? AT(peds[fx_rnd(4)]) : 0;
        for (int i = 0; i < 8; i++) M64(v + 0x250 + 8 * i) = fx_rnd(3) ? AT(peds[fx_rnd(4)]) : 0;
        for (int i = 0; i < 4; i++) {
            uint64_t e = AT(peds[i]);
            fx_noise(e, sizeof peds[i]);
            M8(e + 0x1d8) = fx_rnd(4);
            M32(e + 0x270) = fx_rnd(3) == 0 ? 8 : fx_rnd(3) == 0 ? 0x10 : fx_rnd(40);
            M32(e + 0x650) = fx_rnd(2) ? 4 + fx_rnd(20) : 6;
            M32(e + 0x948) = (int)fx_rnd(4) - 1;
            M32(e + 0x3dc) = fx_rnd(2) ? 0xb : fx_rnd(20);
            M32(e + 0x1c8) = fx_next() & (fx_rnd(3) ? ~0x1000000u : ~0u);
            M64(e + 0x448) = fx_rnd(2) ? AT(target) : 0;
            M64(e + 0x278) = fx_rnd(2) ? AT(peds[fx_rnd(4)]) : 0;
            for (int k = 0x10; k < 0x4c; k += 4) MF32(e + k) = small_float();
            for (int k = 0x90; k < 0x9c; k += 4) MF32(e + k) = small_float() * 0.1f;
            M16(e + 0x7c) = fx_rnd(4) == 0 ? 100 + fx_rnd(34) : fx_rnd(10);
            M16(e + 0x78) = fx_rnd(3);
            M8(e + 0x59) = fx_rnd(4) ? 2 : 0;
        }
        paths_var = AT(paths), paths[1] = AT(links);
        fx_noise(AT(links), sizeof links);
        for (int i = 0x1ac; i < 0x1b8; i += 4) M32(v + i) = fx_rnd(8) ? fx_rnd(64) : 0xfff;
        focus = fx_rnd(3);
        M64(AT(players) + focus * 0x1a0) = AT(ped), M64(AT(players) + focus * 0x1a0 + 8) = fx_rnd(2) ? AT(ped) : 0;
        for (int i = 0; i < 4; i++) speed_[i] = small_float() * 0.2f;
        for (int i = 0; i < 16; i++) MF32(AT(col) + 4 * i) = small_float();
        for (int i = 0; i < 4; i++) M64(AT(node[i])) = fx_rnd(6) ? AT(peds[i]) : v, M64(AT(node[i]) + 0x10) = i < 3 && fx_rnd(5) ? AT(node[i + 1]) : 0;
        list = fx_rnd(5) ? AT(node[0]) : 0;
        scan = fx_rnd(16) == 0 ? 0xffff : fx_rnd(3);
        timer = fx_rnd(20000), emergency = timer ^ (fx_rnd(2) ? fx_rnd(0x2000) : 0x1000);
        MF32(AT(&step_bits)) = fx_anyf(0.0f, 3.0f);
        cars_off = fx_rnd(4) == 0, start_delay = fx_rnd(3), car_count = fx_rnd(20), M32(AT(settings) + 0x28) = fx_rnd(20);
        M32(AT(pool) + 0x10) = NPOOL, M32(AT(pool) + 0x14) = fx_rnd(NPOOL);
        for (int i = 0; i < 16; i++) pool_flags[i] = fx_rnd(64);
        static float left, right;
        left = small_float(), right = small_float();
        static float outs[4];

        fx_reset_ranges();
        fx_watch(v, sizeof this_);
        fx_watch(AT(peds), sizeof peds);
        fx_watch(AT(pool), sizeof pool);
        fx_watch(AT(pool_flags), sizeof pool_flags);
        fx_watch(AT(&scan), 4);
        fx_watch(AT(&start_delay), 1);
        fx_watch(AT(&fill_delay), 1);
        fx_watch(AT(&left), 4);
        fx_watch(AT(&right), 4);
        fx_watch(AT(outs), sizeof outs);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(AT(pool_entries) + fx_rnd(NPOOL) * 0x7b0, 0, 0, 0);
        FX_TEST(4f6fd0, 0);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4f8ea0, 64);
        FX_TEST(4fbf1c, 32);
        FX_TEST(4cd4ac, 0);
        FX_TEST(4d762c, 0);
        FX_TEST(4e2f58, 0);
        FX_ARGS(v, fx_rnd(2) ? fx_rnd(2) : fx_rnd(256), 0, 0);
        fx.x[1] &= ~0xffull; /* pad 0 */

        memcpy(pad, pad_keep, sizeof pad_keep);
        for (int i = 0; i < 0x40; i += 2) if (fx_rnd(2)) M16(AT(pad) + i) = fx_rnd(3) ? (int)fx_rnd(511) - 255 : 0;
        M16(AT(pad) + 0xa2) = fx_rnd(8) == 0;
        FX_TEST(4e4074, 0);
        memcpy(pad, pad_keep, sizeof pad_keep);
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(3b2508, 0);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(3b6348, -32);
        FX_TEST(3b6d38, 0);
        for (int i = 0; i < 4; i++) fx.s[i] = (i < 2 ? -1.0f : 1.0f) * (float)(1 + fx_rnd(400)) / 100.0f;
        FX_ARGS(&list, v, AT(peds[3]), &left);
        fx.x[4] = AT(&right);
        FX_TEST(3b7c44, 0);
        memset(fx.s, 0, sizeof fx.s);
        M16(v + 0x7c) = fx_rnd(10); /* needs the car's model */
        if (fx_rnd(8) == 0) M64(v + 0x238) = AT(peds[0]);
        FX_ARGS(AT(peds[0]), v, &left, &right);
        FX_TEST(3b80a0, 0);
        FX_TEST(3b843c, 0);
        fx.s[0] = small_float() * 20.0f, fx.s[1] = small_float() * 20.0f;
        FX_ARGS(v, &outs[0], &outs[1], &outs[2]);
        FX_TEST(3bc160, 0);
        memset(fx.s, 0, sizeof fx.s);
        M16(v + 0x7c) = fx_rnd(3) == 0 ? 0xc4 : fx_rnd(10);
        FX_ARGS(v, &outs[0], &outs[1], &outs[2]);
        fx.x[4] = AT(&outs[3]);
        FX_TEST(3bc2c0, 0);
        FX_TEST(3bc500, 0);
        FX_ARGS(v, 0, 0, 0);
        M16(v + 0x7c) = fx_rnd(10);
        for (int i = 0x1ac; i < 0x1b8; i += 4) M32(v + i) = fx_rnd(64);
        FX_TEST(3b5a98, 0);
        M16(v + 0x7c) = fx_rnd(3) == 0 ? 0x9d + fx_rnd(48) : fx_rnd(50);
        FX_ARGS(v, fx_rnd(2) ? AT(ped) : AT(peds[3]), 0, 0);
        FX_TEST(4f8564, 0);
        FX_ARGS(v, AT(peds[0]), AT(peds[1]), &outs[0]);
        fx.x[4] = AT(&outs[2]);
        if (fx_rnd(2)) M64(AT(peds[1]) + 0x278) = AT(peds[0]), M32(AT(peds[1]) + 0x650) = fx_rnd(2) ? 6 : 5;
        FX_TEST(4fc028, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    for (int i = 0; i < N; i++) GOT_(moved[i]) = keep[i];
    rt_log("porttest: 3000 rounds of the vehicle ports, batch 4, done, %d failures\n", fx.failures - failures);
}
