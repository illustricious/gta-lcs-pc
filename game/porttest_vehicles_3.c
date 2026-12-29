/* Port tests for engine/src/vehicles_3.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(n) ((uint32_t)c->x[n])
#define S(n) ((uint32_t)c->v[n].d[0])

#define NPOOL 8
static uint8_t pool_entries[NPOOL * 0x7b0], pool_flags[16], this_[0x1000], ped[0x1000], peds[4][0x1000], node[4][0x20], sectors[100 * 100 * 0x58];
static uint8_t model[0x100], col[0x100], handling[0x100], drag[0x100], matrix[0x100], target[0x100], camera[0x100];
static uint64_t pool[3], vtable[64], models[256], models_ptr, pool_ptr, list, interesting[2], sectors_ptr;
static uint32_t timer, frame, lighting, no_draw, scan;
static int on;

FAKE(4ba3d0, )                                                     /* ActivateDirectional */
FAKE(4ba480, )                                                     /* SetAmbientColoursForPedsCarsAndObjects */
FAKE(48fdec, fx_bytes(c->x[0], 16); c->v[0].f[0] = fx_next() % 2 ? 1.0f : (float)(fx_next() % 100) / 50.0f;) /* GenerateLightsAffectingObject */
FAKE(4ba144, fx_note(S(0));)                                        /* SetAmbientAndDirectionalColours */
FAKE(4b9fe8, fx_note(S(0));)                                        /* WorldReplaceNormalLightsWithScorched */
FAKE(4b3230, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2));)       /* CVehicleModelInfo::SetVehicleColour */
FAKE(4d7b00, fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = fx_next() % 8 == 0;) /* RcbanditCheck1CarWheels */
FAKE(4ea5d0, fx_note(c->x[0]); c->x[0] = fx_next() % 4 == 0;)      /* IsThisCarBeingTargettedByAnyCrane */
FAKE(3b6f78, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); fx_note(S(0));) /* SlowCarDownForOtherCar */
FAKE(4f92a4, fx_note(c->x[0]); fx_note(c->x[1]);)                   /* KillPedsInVehicle */
FAKE(42b444, fx_note(c->x[0]); fx_note(c->x[1]);)                   /* CPed::PedSetOutCarCB */
FAKE(422fd4, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note(W(3));) /* CPed::SetFall */

int porttest_vehicles_3_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x327df8: fx_note(addr); fx_note(c->x[0]); for (int i = 0; i < 4; i++) fx_note(S(i)); return 1;
    case 0x354150: fx_note(addr); c->x[0] = fx_next() % 2 ? AT(peds[0]) : AT(ped); return 1;
    case 0x2ea8e0: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note(S(0)); c->x[0] = 0; return 1; /* BlendAnimation */
    case 0x35244c: fx_note(addr); fx_note(c->x[0]); fx_note(S(0)); return 1; /* SetHeading */
    case 0x3be868: fx_note(addr); fx_note(c->x[0]); return 1;
    }
    return 0;
}

static void v18(CPU *c) { fx_note(0x18); fx_note(c->x[0]); }
static void vf8(CPU *c) { fx_note(0xf8); fx_note(W(1)); c->x[0] = fx_next() % 2; }
static void v100(CPU *c) { fx_note(0x100); fx_note(W(1)); c->x[0] = fx_next() % 2; }
static void vd8(CPU *c) { fx_note(0xd8); fx_note(W(1)); fx_note(W(2)); fx_note(S(0)); }
static void v130(CPU *c) { fx_note(0x130); fx_note(W(1)); c->x[0] = fx_next() % 2; }

static float small_float(void) { return (fx_rnd(2) ? 1.0f : -1.0f) * (float)(1 + fx_rnd(30000)) / 9973.0f; }
static void body(uint64_t e) { /* finite values where the physics ports compare */
    for (int i = 0x10; i < 0x4c; i += 4) MF32(e + i) = small_float();
    for (int i = 0x80; i < 0x128; i += 4) if (i != 0x84) MF32(e + i) = small_float();
    MF32(e + 0xf0) = (float)(1 + fx_rnd(3000)), MF32(e + 0xf4) = (float)(1 + fx_rnd(3000));
}

void porttest_vehicles_3(CPU *c) {
    static const uint32_t moved[] = { 0x7f8fa0, 0x7f8fb0, 0x7f9190, 0x7f9208, 0x7f9b58, 0x7fa2e8, 0x7f96c0, 0x7f9720, 0x7f9838, 0x7f9e10, 0x7faf00 };
    static uint32_t count = 200;
    uint64_t values[] = { AT(&count), AT(&models_ptr), AT(camera), AT(&timer), AT(&no_draw), AT(&lighting), AT(&frame), AT(&pool_ptr), AT(&sectors_ptr), AT(&scan), AT(interesting) };
    enum { N = sizeof moved / sizeof moved[0] };
    uint64_t keep[N];
    extern int porttest_area_active, porttest_ped_active;
    for (int i = 0; i < N; i++) keep[i] = GOT_(moved[i]), GOT_(moved[i]) = values[i];
    models_ptr = AT(models), pool_ptr = AT(pool), sectors_ptr = AT(sectors);
    pool[0] = AT(pool_entries), pool[1] = AT(pool_flags);
    for (int i = 0; i < 256; i++) models[i] = AT(model);
    M64(AT(model) + 0x30) = AT(col);
    vtable[0x18 / 8] = rt_thunk(v18, "porttest_vehicles_3_18");
    vtable[0xf8 / 8] = rt_thunk(vf8, "porttest_vehicles_3_f8");
    vtable[0x100 / 8] = rt_thunk(v100, "porttest_vehicles_3_100");
    vtable[0xd8 / 8] = rt_thunk(vd8, "porttest_vehicles_3_d8");
    vtable[0x130 / 8] = rt_thunk(v130, "porttest_vehicles_3_130");
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    uint64_t v = AT(this_), p = AT(ped);
    for (int it = 0; it < 3000; it++) {
        fx_noise(v, sizeof this_);
        fx_noise(p, sizeof ped);
        body(v), body(p);
        M64(v) = AT(vtable);
        M64(v + 0x70) = p;
        M64(v + 0x188) = AT(handling);
        M64(v + 0x428) = AT(drag);
        M64(v + 0x440) = fx_rnd(2) ? AT(matrix) : 0;
        MF32(AT(handling) + 0xb4) = small_float();
        for (int i = 0x24; i < 0x30; i += 4) MF32(AT(drag) + i) = 0.5f + (float)fx_rnd(1000) / 2000.0f;
        MF32(v + 0x46c) = small_float();
        MF32(v + 0x38) = fx_rnd(2) ? (float)(fx_rnd(41) - 20.0f) / 100.0f : small_float();
        if (fx_rnd(4) == 0) MF32(v + 0x20) = MF32(v + 0x24) = 0.0f;
        for (int i = 0x90; i < 0xac; i += 4) if (fx_rnd(2)) MF32(v + i) = (float)(fx_rnd(41) - 20.0f) / 1000.0f;
        M32(v + 0x3a8) = fx_rnd(3);
        M16(v + 0x7c) = (int)fx_rnd(12) - 1;
        M8(v + 0x290) = fx_rnd(4), M8(v + 0x294) = fx_rnd(5);
        M8(v + 0x292) = fx_rnd(2) ? 0 : fx_rnd(16), M8(v + 0x293) = fx_rnd(2) ? 0 : fx_rnd(16);
        for (int i = 0; i < 4; i++) {
            uint64_t e = AT(peds[i]);
            fx_noise(e, sizeof peds[i]);
            M32(e + 0x1c8) = fx_next(), M16(e + 0x1cc) = fx_rnd(4) ? 0 : fx_rnd(16) << 8;
            for (int k = 0x10; k < 0x4c; k += 4) MF32(e + k) = small_float();
            M16(e + 0x7c) = fx_rnd(10);
            M16(e + 0x78) = fx_rnd(3);
            M64(e + 0x5f0) = fx_rnd(4) ? 0 : v, M64(e + 0x8a8) = fx_rnd(4) ? 0 : v;
        }
        for (int i = 0; i < 3; i++) M64(v + 0x250 + 8 * i) = fx_rnd(2) ? AT(peds[i]) : 0;
        M32(v + 0x6b4) = fx_rnd(3000), M32(v + 0x6b8) = fx_rnd(2), timer = fx_rnd(3000);
        M8(v + 0x1c6) = fx_rnd(5);
        M8(v + 0x2cf) = fx_rnd(4) ? 0x40 : 0;
        if (fx_rnd(3) == 0) M64(v + 0x58) = (M64(v + 0x58) & ~0x1f0ull) | 0x50;
        M32(p + 0x3dc) = fx_rnd(2) ? 0xb : fx_rnd(20);
        memset(target, 0, sizeof target);
        M64(p + 0x448) = fx_rnd(2) ? AT(target) : 0;
        M64(p + 0x70) = AT(target);

        fx_noise(AT(camera), sizeof camera);
        for (int i = 0x30; i < 0x3c; i += 4) MF32(AT(camera) + i) = small_float();
        for (int i = 0; i < 3; i++) MF32(AT(col) + 4 * i) = small_float();
        MF32(AT(col) + 0x20) = small_float();
        scan = fx_rnd(16) == 0 ? 0xffff : fx_rnd(3);
        frame = fx_rnd(4) ? 2 : fx_rnd(16);
        no_draw = fx_rnd(2), lighting = fx_rnd(256);
        fx_noise(AT(pool_entries), sizeof pool_entries);
        M32(AT(pool) + 0x10) = fx_rnd(NPOOL + 1);
        for (int i = 0; i < 16; i++) pool_flags[i] = fx_rnd(8) == 0 ? 0x80 : fx_rnd(64);
        for (int i = 0; i < NPOOL; i++) {
            uint64_t e = AT(pool_entries) + i * 0x7b0;
            M64(e) = AT(vtable);
            for (int k = 0x40; k < 0x4c; k += 4) MF32(e + k) = small_float();
            M8(e + 0x2cd) = fx_rnd(4) ? 0 : 8;
        }
        interesting[0] = fx_rnd(2) ? AT(pool_entries) + 0x7b0 : 0, interesting[1] = fx_rnd(2) ? AT(pool_entries) + 2 * 0x7b0 : 0;
        for (int i = 0; i < 4; i++) M64(AT(node[i])) = fx_rnd(6) ? AT(peds[i]) : v, M64(AT(node[i]) + 0x10) = i < 3 && fx_rnd(5) ? AT(node[i + 1]) : 0;
        list = fx_rnd(5) ? AT(node[0]) : 0;
        for (int i = 0; i < 4; i++) M8(AT(peds[i]) + 0x59) = fx_rnd(4) ? 2 : 0;
        static float left, right;
        left = small_float(), right = small_float();

        fx_reset_ranges();
        fx_watch(v, sizeof this_);
        fx_watch(p, sizeof ped);
        fx_watch(AT(peds), sizeof peds);
        fx_watch(AT(&scan), 4);
        fx_watch(AT(&lighting), 4);
        fx_watch(AT(&left), 4);
        fx_watch(AT(&right), 4);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4e2254, 0);
        FX_TEST(4e3d7c, 0);
        FX_TEST(4f407c, 0);
        FX_TEST(35fc10, 32);
        FX_TEST(4c5e7c, 0);
        FX_TEST(4cd2c4, 0);
        FX_ARGS(v, fx_rnd(2), 0, 0);
        FX_TEST(4f9598, 32);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4f9bbc, 32);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4cd570, 32);
        FX_ARGS(v, fx_rnd(3) ? fx_rnd(48) : fx_next(), fx_next(), fx_rnd(8) ? p : 0);
        fx.x[1] = fx_rnd(2) ? (fx_rnd(2) ? 6 : 39 + 5 * fx_rnd(2)) : (fx_rnd(2) ? 45 * fx_rnd(2) : fx_rnd(50));
        FX_TEST(4c7a48, 64);
        FX_TEST(3b52e0, 0);
        for (int i = 0; i < 4; i++) fx.s[i] = (i < 2 ? -1.0f : 1.0f) * (float)(1 + fx_rnd(400)) / 100.0f;
        fx.s[4] = small_float();
        M16(v + 0x7c) = fx_rnd(10); /* these need the car's model */
        FX_ARGS(&list, v, &left, 0);
        FX_TEST(3b6660, 0);
        FX_ARGS(&list, v, AT(peds[3]), &left);
        fx.x[4] = AT(&right);
        FX_TEST(3b7e70, 0);
        memset(fx.s, 0, sizeof fx.s);
        FX_ARGS(AT(peds[0]), v, &left, &right);
        FX_TEST(3b8300, 0);
        FX_ARGS(v, p, 0, 0);
        FX_TEST(4e291c, 0);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4e6378, 0);
        FX_TEST(4ee2a4, 0);
        FX_TEST(4ee2b8, 0);
        FX_TEST(4d983c, 0);
        FX_TEST(4d9884, 0);
        FX_TEST(4f3c60, 0);
        FX_TEST(4f3c64, 0);
        FX_TEST(4e3af0, 0);
        FX_TEST(4e3af4, 0);
        FX_TEST(4c4b10, 0);
        FX_TEST(4c4b14, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    for (int i = 0; i < N; i++) GOT_(moved[i]) = keep[i];
    rt_log("porttest: 3000 rounds of the vehicle ports, batch 3, done, %d failures\n", fx.failures - failures);
}
