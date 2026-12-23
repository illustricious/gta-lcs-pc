/* Port tests for CDarkel (engine/src/darkel.rs), run once at start-up. Every case runs the original and the port on the
 * same random memory, with the player, weapon, audio and text callees replaced by recorders. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])
#define COUNT_OF(a) ((int)(sizeof(a) / sizeof *(a)))

static int on; /* this file's test is running: porttest_darkel_fake answers the callees porttest.c also fakes */
static uint8_t ped[0xdc0], vehicle[0x200], handling[0x100], models[16][0x80], instance[0x40];
static uint64_t model_ptrs[16];
static int32_t model_count = 16;
static int in_car;

int porttest_darkel_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    if (addr == 0x354150) { fx_note(addr); c->x[0] = AT(ped); return 1; }
    if (addr == 0x354114) { fx_note(addr); c->x[0] = in_car ? AT(vehicle) : 0; return 1; }
    return 0;
}

FAKE(42cce4, fx_note(c->x[0]); fx_note(W(1));)                               /* CPed::RemoveWeaponModel */
FAKE(42cdc0, fx_note(c->x[0]); fx_note(W(1));)                               /* CPed::SetCurrentWeapon(int) */
FAKE(42cf04, fx_note(c->x[0]); fx_note(W(1));)                               /* CPed::SetCurrentWeapon(eWeaponType) */
FAKE(460934, fx_note(c->x[0]); fx_note(W(1)); M8(c->x[0] + 0x7cc) = fx_next() % 10;) /* MakeChangesForNewWeapon */
FAKE(448480, fx_note(c->x[0]);)                                              /* RemoveDrivebyAnims */
FAKE(457154, fx_note(c->x[0]); fx_note(W(1)); fx_note((uint32_t)c->v[0].d[0]);) /* RemoveWeaponAnims */
FAKE(419ca0, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note(W(3) & 1);) /* GiveWeapon */
FAKE(42cff8, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2));)                /* SetAmmo */
FAKE(45cc5c, fx_note(c->x[0]);)                                              /* ClearWeaponTarget */
FAKE(44d724, fx_note(c->x[0]);)                                              /* ClearPointGunAt */
FAKE(327eb0, fx_note(c->x[0]);)                                              /* ClearPlayerWeaponMode */
FAKE(469fd8, fx_note(c->x[0]);)                                              /* AddRef */
FAKE(469ff0, fx_note(c->x[0]);)                                              /* RemoveRef */
FAKE(4c3974, fx_note(c->x[0]);)                                              /* CText::CText */

static struct { uint64_t at; int n; size_t off; } saved[64];
static uint8_t saved_bytes[0x1000];
static int nsaved;
static size_t saved_total;
static void keep(uint64_t at, int n) {
    if (nsaved == 64 || saved_total + n > sizeof saved_bytes) { rt_log("porttest: darkel keep overflow\n"); abort(); }
    saved[nsaved].at = at, saved[nsaved].n = n, saved[nsaved].off = saved_total;
    memcpy(saved_bytes + saved_total, (void *)at, n);
    saved_total += n;
    nsaved++;
}
static void put_back(void) {
    while (nsaved) {
        nsaved--;
        memcpy((void *)saved[nsaved].at, saved_bytes + saved[nsaved].off, saved[nsaved].n);
    }
    saved_total = 0;
}

/* every global the class touches */
static const struct { uint32_t slot; int n; } vars[] = {
    { 0x7fa818, 2 }, { 0x7faf28, 4 }, { 0x7faf30, 4 }, { 0x7faf38, 1 }, { 0x7faf40, 4 }, { 0x7faf48, 4 },
    { 0x7faf50, 4 }, { 0x7faf58, 1 }, { 0x7faf60, 4 }, { 0x7faf68, 4 }, { 0x7faf70, 4 }, { 0x7faf78, 4 },
    { 0x7faf80, 8 }, { 0x7faf88, 4 }, { 0x7faf90, 4 }, { 0x7faf98, 4 }, { 0x7fafa0, 4 }, { 0x7fafa8, 4 },
    { 0x7fafb0, 1 }, { 0x7fafb8, 0x1e0 }, { 0x7f9208, 4 }, { 0x7f91e0, 8 }, { 0x7fa340, 4 }, { 0x7fa348, 4 },
    { 0x7fa368, 0x80 }, { 0x7fa3a0, 4 }, { 0x7fa570, 4 }, { 0x7fa458, 4 },
};

static uint32_t a_weapon(void) {
    static const uint32_t special[] = { 0, 0x0f, 0x17, 0x1f, 0x24, 0x25, 0x27, 0x28, 0x29, 0x2a };
    return fx_rnd(3) ? special[fx_rnd(COUNT_OF(special))] : fx_rnd(0x2c);
}

static uint64_t learn(CPU *c, void (*fake)(CPU *), uint64_t x0) {
    CPU t = *c;
    t.x[0] = x0;
    fx.on = 1;
    fx.n = 0;
    fake(&t);
    fx.on = 0;
    return t.x[0];
}

void porttest_darkel(CPU *c) {
    extern void G_4c3728(CPU *), G_51594c(CPU *);
    uint64_t found = learn(c, G_4c3728, 0), info[8];
    for (int i = 0; i < 8; i++) info[i] = learn(c, G_51594c, i);
    for (int i = 0; i < COUNT_OF(vars); i++) keep(VAR(vars[i].slot), vars[i].n);
    keep(VAR(0x7f8fa0), 4), keep(VAR(0x7f8fb0), 8);
    for (int i = 0; i < 8; i++) keep(info[i], 0x80);
    uint64_t sp = c->x[31];
    keep(sp, 16);
    uint64_t counters[5];
    for (int i = 0; i < 5; i++) counters[i] = M64(G_BASE + 0x7edc98 + 8 * i), keep(counters[i], 4);
    /* point the game's model table at ours */
    M32(VAR(0x7f8fa0)) = model_count;
    for (int i = 0; i < 16; i++) model_ptrs[i] = AT(models[i]);
    M64(VAR(0x7f8fb0)) = AT(model_ptrs);
    keep(G_BASE + 0x9ce9a0, 0x40);
    on = 1;
    for (int it = 0; it < 6000; it++) {
        for (int i = 0; i < COUNT_OF(vars); i++) fx_noise(VAR(vars[i].slot), vars[i].n);
        M16(VAR(0x7fa818)) = fx_rnd(3) ? 1 : fx_rnd(4);
        uint32_t now = (uint32_t)rand(), limit = fx_rnd(5) == 0 ? 0xffffffffu : fx_rnd(200000);
        M32(VAR(0x7f9208)) = now;
        M32(VAR(0x7faf30)) = limit;
        M32(VAR(0x7faf28)) = fx_rnd(4) ? now - fx_rnd(220000) : (uint32_t)rand();
        M8(VAR(0x7faf38)) = fx_rnd(2), M8(VAR(0x7faf58)) = fx_rnd(2), M8(VAR(0x7fafb0)) = fx_rnd(2);
        M32(VAR(0x7faf48)) = fx_rnd(20);
        M32(VAR(0x7faf50)) = (uint32_t)((int)fx_rnd(5) - 1);
        M32(VAR(0x7faf60)) = a_weapon();
        M32(VAR(0x7faf68)) = fx_rnd(3) ? a_weapon() : 0;
        for (int i = 0; i < 4; i++)
            M32(VAR(0x7faf90 + 8 * i)) = fx_rnd(6) == 0 ? (uint32_t)-(int)(1 + fx_rnd(2)) : fx_rnd(12);
        M64(VAR(0x7f91e0)) = fx_rnd(8) == 0 ? 0 : AT(instance);

        for (int i = 0; i < 8; i++) {
            fx_noise(info[i], 0x80);
            M32(info[i] + 0x10) = fx_rnd(100);
            M32(info[i] + 0x58) = (uint32_t)((int)fx_rnd(20) - 2);
            M32(info[i] + 0x60) = fx_rnd(10);
        }
        fx_noise(AT(ped), sizeof ped);
        for (int i = 0; i < 10; i++) M32(AT(ped) + 0x6a8 + 0x1c * i) = a_weapon(), M32(AT(ped) + 0x6b4 + 0x1c * i) = fx_rnd(200);
        M8(AT(ped) + 0x7cc) = fx_rnd(10);
        M8(AT(ped) + 0xc38) = fx_rnd(10);
        M32(AT(ped) + 0x734) = fx_rnd(2);
        M16(AT(ped) + 0x7c) = fx_rnd(12);
        M32(AT(ped) + 0x650) = fx_rnd(24);
        M16(AT(vehicle) + 0x7c) = fx_rnd(12);
        M64(AT(vehicle) + 0x188) = AT(handling);
        M16(AT(handling) + 0xce) = fx_rnd(16);
        in_car = fx_rnd(2);
        M8(sp) = rand(), M8(sp + 8) = rand();

        fx_reset_ranges();
        for (int i = 0; i < COUNT_OF(vars); i++) fx_watch(VAR(vars[i].slot), vars[i].n);
        for (int i = 0; i < 5; i++) fx_watch(counters[i], 4);
        fx_watch(AT(ped), sizeof ped);
        fx_noise(G_BASE + 0x9ce9a0, 0x30);
        fx_watch(G_BASE + 0x9ce9a0, 0x30); /* the cross hair state ClearCrossHair writes */

        uint32_t weapon = a_weapon(), time = fx_rnd(8) == 0 ? (uint32_t)rand() * 3u : fx_rnd(200000);
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(3bd898, 0);
        FX_TEST(3bda48, 0);
        FX_TEST(3be65c, 0);
        FX_TEST(3be634, 32);
        FX_TEST(3be644, 32);
        FX_ARGS(AT(ped), fx_rnd(2) ? M32(VAR(0x7faf60)) : weapon, rand(), 0);
        FX_TEST(3be6a8, 0);
        FX_ARGS(AT(vehicle), 0, 0, 0);
        FX_TEST(3be868, 0);
        FX_ARGS(weapon, time, 0, 0);
        FX_TEST(3be968, 0);
        FX_ARGS(weapon, time, rand(), fx_rnd(12));
        fx.x[4] = fx_rnd(2) ? found : fx_rnd(2) ? 0 : AT(instance);
        fx.x[5] = fx_rnd(12), fx.x[6] = fx_rnd(12), fx.x[7] = fx_rnd(12);
        FX_TEST(3bec7c, 0);
        uint32_t from = fx_rnd(3000), to = from + fx_rnd(3000) - 500;
        FX_ARGS(from + fx_rnd(3600) - 300, from, to, 0);
        FX_TEST(3be2a4, 32);
        FX_ARGS(fx_rnd(240), 0, 0, 0);
        FX_TEST(3bf068, 32);
        if (it % 16 == 0) {
            FX_TEST(3bd888, 0);
            FX_TEST(3be850, 0);
            FX_TEST(3bf01c, 0);
        }
    }
    on = 0;
    put_back();
    rt_log("porttest: darkel done, %d mismatches so far\n", fx.failures);
}
