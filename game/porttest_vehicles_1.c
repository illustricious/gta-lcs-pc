/* Port tests for engine/src/vehicles_1.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(n) ((uint32_t)c->x[n])

static uint8_t this_[0x1000], ped[0x1000], node[0x100], matrix[0x80], store[0x3000], camera[0x1000], ents[4][0x200], mdl[0x80], helis[32], bytes_[16];
static uint64_t lists[4][3], head[2], vtable[64], models[256], models_ptr, store_ptr;
static uint32_t words[8];
static uint8_t info[0x100];
static int on;

FAKE(51c40c, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(W(2));)
FAKE(4bd75c, fx_note(c->x[0]); c->x[0] = fx_next() % 4 ? (uint32_t)((int)(fx_next() % 300) - 20) : fx_next();)
FAKE(4bdcd4, fx_note(c->x[0]); fx_note(W(1));)
FAKE(514034, fx_note(c->x[0]);) /* CVehicle::FireFixedMachineGuns */
FAKE(4eb234, fx_note(c->x[0]); c->v[0].f[0] = (float)(fx_next() % 9) * 0.5f - 1.0f;)
FAKE(4fc354, fx_note(c->x[0]); fx_note(W(1)); fx_note(c->v[0].d[0] & 0xffffffffu); fx_note(c->v[1].d[0] & 0xffffffffu);)
FAKE(493074, fx_note(c->x[0]); fx_note(W(1));)
FAKE(4ee3f4, fx_note(c->x[0]);) /* CHeli::PreRenderAlways */

int porttest_vehicles_1_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x48ffb8: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x4ba328: fx_note(addr);  return 1;
    case 0x4ba408: fx_note(addr);  return 1;
    case 0x4ba3bc: fx_note(addr);  return 1;
    case 0x32fdc4: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); return 1;
    case 0x354150: fx_note(addr); c->x[0] = fx_next() % 3 ? AT(ped) : AT(node); return 1;
    case 0x354174: fx_note(addr); for (int k = 0; k < 3; k++) MF32(c->x[8] + 4 * k) = (float)(fx_next() % 401) * 0.25f - 50.0f; return 1;
    case 0x30f954: fx_note(addr); fx_note(W(1)); fx_note(W(2)); fx_note(c->v[0].d[0] & 0xffffffffu); return 1;
    case 0x419ca0: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note(W(3) & 1); return 1;
    case 0x4eb24c: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next() % 2; return 1;
    case 0x4c7db4: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); c->x[0] = fx_next(); return 1;
    case 0x519ce8: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); return 1;
    case 0x4f71cc: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); return 1;
    case 0x51594c: fx_note(addr); fx_note(W(0)); c->x[0] = AT(info); return 1; /* CWeaponInfo::GetWeaponInfo */
    case 0x46c0f8: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); return 1;
    }
    return 0;
}

static void call148(CPU *c) { fx_note(0x148); fx_note(c->x[0]); }
static void call118(CPU *c) { fx_note(0x118); fx_note(c->x[0]); fx_note(c->x[1]); }

void porttest_vehicles_1(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    extern uint64_t porttest_ltm;
    static const uint32_t moved[] = { 0x7fa2e8, 0x7f91e8, 0x7f9190, 0x7f9208, 0x7f9060, 0x7f8fa0, 0x7f8fb0,
                                      0x7fcca0, 0x7fcca8, 0x7fccb0, 0x7fccb8, 0x7fccc0, 0x7f9348 };
    uint64_t keep[13], keep_ltm = porttest_ltm, heli_data = AT(node);
    for (int i = 0; i < 13; i++) keep[i] = GOT_(moved[i]);
    GOT_(0x7fa2e8) = AT(bytes_), GOT_(0x7f91e8) = AT(&words[0]), GOT_(0x7f9190) = AT(camera), GOT_(0x7f9208) = AT(&words[1]);
    GOT_(0x7f9060) = AT(&store_ptr), GOT_(0x7f8fa0) = AT(&words[2]), GOT_(0x7f8fb0) = AT(&models_ptr);
    GOT_(0x7fcca0) = AT(&words[3]), GOT_(0x7fcca8) = AT(helis), GOT_(0x7fccb0) = AT(bytes_ + 1);
    GOT_(0x7fccb8) = AT(bytes_ + 2), GOT_(0x7fccc0) = AT(&words[4]), GOT_(0x7f9348) = AT(&heli_data);
    store_ptr = AT(store), models_ptr = AT(models), porttest_ltm = AT(matrix);
    for (int i = 0; i < 64; i++) vtable[i] = 0;
    vtable[0x148 / 8] = rt_thunk(call148, "porttest_vehicles_1_148");
    vtable[0x118 / 8] = rt_thunk(call118, "porttest_vehicles_1_118");
    extern void G_343870(CPU *);
    CPU t = *c;
    t.x[0] = 0;
    G_343870(&t); /* CPad::GetPad(0), whose car gun state is randomised */
    uint64_t pad = t.x[0];
    static uint8_t keep_pad[0x200];
    memcpy(keep_pad, (void *)pad, sizeof keep_pad);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(ped), sizeof ped);
        fx_noise(AT(node), sizeof node);
        fx_noise(AT(matrix), sizeof matrix);
        fx_noise(pad, sizeof keep_pad);
        uint64_t v = AT(this_);
        M64(v) = AT(vtable);
        M64(v + 0x70) = AT(ped);
        M32(v + 0x3a8) = fx_rnd(3);
        M8(v + 0x294) = fx_rnd(9);
        uint64_t who = fx_rnd(2) ? AT(ped) : AT(node);
        for (int i = 0; i < 8; i++) M64(v + 0x250 + 8 * i) = fx_rnd(3) == 0 ? who : fx_rnd(2) ? 0 : AT(matrix);
        M16(AT(ped) + 0x5d4) = fx_rnd(8);
        M32(AT(info) + 0x60) = fx_rnd(10);
        M16(v + 0x2fe) = fx_rnd(3) == 0 ? 0 : fx_rnd(1500);
        M16(v + 0x6a5) = fx_rnd(2) ? 4 : fx_rnd(8);
        M64(v + 0x248) = fx_rnd(3) ? AT(ped) : 0;
        M16(v + 0x7c) = fx_rnd(2) ? 0x9d : fx_rnd(200);
        M8(AT(store) + 0x22b8) = fx_rnd(3) != 0;
        M8(AT(camera) + 0x8f) = fx_rnd(3);
        for (int i = 0; i < 3; i++) M32(AT(camera) + i * 0x298 + 0x1d8) = fx_rnd(2) ? 3 : fx_rnd(6);
        M32(v + 0x2f4) = fx_rnd(5000), words[1] = fx_rnd(8000);
        MF32(AT(&words[0])) = fx_anyf(0.0f, 4.0f);
        words[2] = fx_rnd(3) ? 200 + fx_rnd(9) : fx_rnd(200);
        models[199] = fx_rnd(4) ? AT(mdl) : 0;
        fx_noise(AT(mdl), sizeof mdl);
        M8(AT(mdl) + 0x28) = fx_rnd(2) ? 6 : 5, M32(AT(mdl) + 0x5c) = 2 + fx_rnd(2);
        static float rotation[4], position[4];
        for (int i = 0; i < 3; i++) rotation[i] = fx_anyf(-400.0f, 400.0f), position[i] = fx_anyf(-500.0f, 500.0f);
        for (int i = 0; i < 8; i++) M64(v + 0x3b0 + 8 * i) = AT(node), M64(v + 0x4c0 + 8 * i) = AT(node);
        for (int i = 0; i < 8; i++) M64(v + 0x3c0 + 8 * i) = AT(node);
        for (int i = 0; i < 32; i++) MF32(v + 0x588 + 4 * i) = fx_rnd(5) ? fx_anyf(0.0f, 100.0f) : fx_anyf(-1.0f, 4.0f);
        MF32(v + 0x6e8) = fx_rnd(2) ? 0.0f : fx_anyf(-4.0f, 8.0f);
        MF32(v + 0x3d8) = fx_anyf(-2.0f, 2.0f);
        M8(v + 0x3b0 + 9) = fx_rnd(4); /* some door statuses */
        for (int i = 0; i < 4; i++) {
            fx_noise(AT(ents[i]), sizeof ents[i]);
            MF32(AT(ents[i]) + 0x48) = fx_anyf(-3.0f, 3.0f);
            lists[i][0] = fx_rnd(5) ? AT(ents[i]) : v;
            lists[i][2] = i < 3 && fx_rnd(3) ? AT(lists[i + 1]) : 0;
        }
        head[0] = fx_rnd(5) ? AT(lists[0]) : 0;
        MF32(v + 0x48) = fx_anyf(-3.0f, 3.0f);
        for (int i = 0; i < 4; i++) M64(AT(helis) + 8 * i) = fx_rnd(2) ? AT(ents[i]) : 0;

        fx_reset_ranges();
        fx_watch(v, sizeof this_);
        fx_watch(AT(ped), sizeof ped);
        fx_watch(AT(node), sizeof node);
        fx_watch(AT(ents), sizeof ents);
        fx_watch(AT(mdl), sizeof mdl);
        fx_watch(AT(helis), sizeof helis);
        fx_watch(AT(bytes_), sizeof bytes_);
        fx_watch(AT(words), sizeof words);
        fx_watch(AT(position), sizeof position);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(v, fx_rnd(2), 0, 0);
        FX_TEST(35fcc4, 0);
        M64(AT(node) + 0x28) = AT(matrix);
        FX_ARGS(v, node, rand() - 100, 0);
        FX_TEST(4fbea4, 0);
        M64(AT(node) + 0x28) = 0;
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4fbec8, 0);
        FX_TEST(4f8844, 0);
        FX_TEST(4f8ddc, 0);
        FX_TEST(513fa8, 0);
        FX_TEST(4cf0dc, 64);
        FX_TEST(4deeec, 0);
        FX_TEST(4ee320, 0);
        FX_ARGS(v, who, 0, 0);
        FX_TEST(4f8b24, 0);
        FX_ARGS(v, ped, 0, 0);
        FX_TEST(4f6374, 0);
        for (int i = 0; i < 8; i++) M64(v + 0x3b0 + 8 * i) = AT(node); /* floats above lie in this array */
        FX_ARGS(v, fx_rnd(8), rotation, 0);
        FX_TEST(4c5a1c, 0);
        FX_TEST(4d9974, 0);
        FX_ARGS(v, fx_rnd(6), 0, 0);
        FX_TEST(4c64a4, 32);
        for (int i = 0; i < 3; i++) fx.s[i] = fx_anyf(-900.0f, 900.0f);
        FX_ARGS(v, rand(), 0, 0);
        FX_TEST(4c7c54, 0);
        FX_TEST(4c7d18, 0);
        FX_TEST(4c7d04, 0);
        FX_TEST(4c7d0c, 0);
        FX_TEST(4d8dd0, -32);
        FX_TEST(4e37d0, -32);
        FX_TEST(4e37a8, 32);
        FX_TEST(4e37b0, 32);
        FX_TEST(4e37b8, 32);
        FX_TEST(4e37c0, 32);
        FX_TEST(4e3ba0, 32);
        FX_TEST(4e3b18, 0);
        FX_TEST(4ee2ec, 0);
        FX_TEST(4f3c88, 0);
        FX_ARGS(v, fx_rnd(8), position, 0);
        FX_TEST(4e3b68, 0);
        FX_ARGS(v, 0, 0, 0);
        FX_TEST(4e6200, 0);
        FX_TEST(4f00b4, 0);
        FX_TEST(4f1848, 0);
        FX_ARGS(v, position, 0, 0);
        FX_TEST(4e6574, 0);
        FX_ARGS(v, head, 0, 0);
        FX_TEST(4f6318, 0);
        FX_ARGS(fx_rnd(2), 0, 0, 0);
        FX_TEST(4f0f14, 0);
        {
            /* the result goes through x8 */
            extern void G_4f0068_orig(CPU *), G_4f0068(CPU *);
            uint32_t i = fx_rnd(6) - 1;
            float out[2][4];
            for (int k = 0; k < 2; k++) {
                t = *c;
                t.x[0] = i, t.x[8] = AT(out[k]);
                (k ? G_4f0068 : G_4f0068_orig)(&t);
            }
            if (memcmp(out[0], out[1], 16) && fx.failures++ < 20) rt_log("porttest: MISMATCH 0x4f0068 i %d\n", (int)i);
        }
    }
    on = porttest_area_active = porttest_ped_active = 0;
    porttest_ltm = keep_ltm;
    for (int i = 0; i < 13; i++) GOT_(moved[i]) = keep[i];
    memcpy((void *)pad, keep_pad, sizeof keep_pad);
    rt_log("porttest: 3000 rounds of the vehicle ports, batch 1, done, %d failures\n", fx.failures - failures);
}
