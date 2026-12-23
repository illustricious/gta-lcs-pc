/* Port tests for engine/src/{weapon_effects,projectile,gamelogic,playerinfo}.rs, run once at start-up. Every case runs
 * the original and the port on the same random memory, with the world, streaming, explosion and audio callees replaced by
 * recorders. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])
#define COUNT_OF(a) ((int)(sizeof(a) / sizeof *(a)))

static int on; /* this file's test is running: porttest_batch1_fake answers the callees porttest.c also fakes */
static uint8_t ped[0xdc0], car[0xdc0], info[0x1a0], out[0x200], sprites[2][0x100];
static uint8_t objects[33][0x240], rsl[33][0x40], owners[4][0xdc0], cars[8][0x400], models[16][0x40], cols[16][0x20];
static uint8_t nodes[2][8][0x20], sectors[100 * 100 * 0x58], pool_flags[64], matrix[0x40], velocity[0x10];
static uint64_t model_ptrs[16], vtable[0x30], pool[4];

int porttest_batch1_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    if (addr == 0x354150) { fx_note(addr); c->x[0] = AT(ped); return 1; }
    if (addr == 0x354174) {
        fx_note(addr);
        for (int k = 0; k < 3; k++) MF32(c->x[8] + 4 * k) = (float)(fx_next() % 41) - 20.0f;
        return 1;
    }
    return 0;
}

FAKE(32e93c, fx_note(W(0) & 0xff); fx_note(W(1) & 0xff);)          /* CClock::SetGameClock */
FAKE(35b898, fx_note(W(0)); fx_note(W(1));)                        /* CRadar::ClearBlipForEntity */
FAKE(370d54, )                                                     /* CTimer::Stop */
FAKE(3bc890, fx_note(c->x[0]);)                                    /* JoinCarWithRoadSystem; also vtable add */
FAKE(3d9bd8, fx_note(W(0) & 1);)                                   /* TakeRemoteControlledCarFromPlayer */
FAKE(40c0f0, fx_note(W(0)); c->x[0] = AT(objects[32]); /* never null: the game writes to it unchecked */) /* CObject::operator new */
FAKE(412ac8, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2) & 1);   /* CProjectile::CProjectile */
     if (c->x[0]) M64(c->x[0]) = AT(vtable);)
FAKE(43f820, fx_note(c->x[0]);)                                    /* QuitEnteringCar; also vtable remove */
FAKE(4a695c, )                                                     /* FlushRequestList */
FAKE(4a7df8, fx_note(c->x[0]);)                                    /* DeleteRslObjectsAfterDeath */
FAKE(4ea560, fx_note(c->x[0]); c->x[0] = fx_next() % 5 == 0;)      /* IsThisCarBeingCarried; also vtable delete */
FAKE(505b24, for (int k = 0; k < 3; k++) fx_note(c->x[k]); fx_bytes(c->x[3], 12);
     fx_note(W(4)); fx_note(W(5) & 0xff); fx_note(W(6) & 1); fx_note(W(7) & 1);) /* AddExplosion */
FAKE(540844, fx_note(c->x[0]); fx_note(W(1) & 1); c->x[0] = fx_next();) /* CreateSprite */

/* globals the four classes touch, through their GOT slots */
static const struct { uint32_t slot; int n; } vars[] = {
    { 0x7fafc0, 1 }, { 0x7fafc8, 1 }, { 0x7f9ec0, 8 }, { 0x7fafd0, 4 }, { 0x7fafe8, 1 }, { 0x7fb010, 16 },
    { 0x7fb008, 4 }, { 0x7fb020, 16 }, { 0x7fb028, 4 }, { 0x7fb038, 0x100 }, { 0x7fb040, 0x40 }, { 0x7fb048, 16 },
    { 0x7fb050, 4 }, { 0x7f9770, 1 }, { 0x7f9788, 1 }, { 0x7f97b0, 4 }, { 0x7faea8, 4 }, { 0x7f9ef8, 4 },
    { 0x7f9720, 8 }, { 0x7f9118, 1 }, { 0x7f9208, 4 }, { 0x7f91f0, 2 }, { 0x7f91e0, 8 }, { 0x7f9e10, 2 },
    { 0x7f9ed0, 4 }, { 0x7f9ed8, 4 }, { 0x7f9120, 0x1a0 }, { 0x7f9250, 0x100 }, { 0x7fcf70, 4 }, { 0x7fcf78, 8 },
    { 0x7fcf80, 8 },
};

static struct { uint64_t at; int n; size_t off; } saved[64];
static uint8_t saved_bytes[0x3000];
static int nsaved;
static size_t saved_total;
static void keep(uint64_t at, int n) {
    if (nsaved == 64 || saved_total + n > sizeof saved_bytes) { rt_log("porttest: batch1 keep overflow\n"); abort(); }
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

static void vec(uint64_t at, float spread) {
    for (int k = 0; k < 4; k++) MF32(at + 4 * k) = fx_anyf(-spread, spread);
}

static void test_weapon_effects(CPU *c) {
    const uint64_t state = G_BASE + 0x9ce9a0;
    for (int it = 0; it < 3000; it++) {
        fx_noise(state, 0x40);
        fx_noise(AT(out), 16);
        vec(AT(out), 100);
        M64(state + 0x28) = fx_rnd(3) ? AT(ped) : 0;
        M64(AT(car) + 0x58) = fx_rnd(2) ? 6 : fx_rnd(16);
        MF32(AT(car) + 0x5a0) = fx_anyf(0, 200), MF32(AT(car) + 0x91c) = fx_anyf(0, 200);
        MF32(VAR(0x7fcf70)) = fx_rnd(10) == 0 ? NAN : fx_anyf(-100, 100);
        fx_reset_ranges();
        fx_watch(state, 0x40);
        fx_watch(VAR(0x7fcf70), 4);
        fx_watch(AT(out), 0x40);
        FX_ARGS(AT(out), rand(), rand(), rand());
        fx.x[4] = rand();
        fx.x[5] = fx_rnd(4) == 0 ? 0 : fx_rnd(4) == 0 ? AT(ped) : AT(car);
        fx.s[0] = fx_anyf(0, 10);
        FX_TEST(514678, 0);
        FX_ARGS(AT(out), 0, 0, 0);
        FX_TEST(514574, 0);
        FX_TEST(514584, 0);
        FX_TEST(514d88, 0);
        FX_TEST(5150a4, 64);
        FX_TEST(51477c, 0);
        fx.s[0] = fx_rnd(10) == 0 ? NAN : fx_anyf(-50, 100), fx.s[1] = fx_anyf(-7, 7);
        FX_TEST(515050, 0);
        FX_TEST(515090, 0);
        if (it % 16 == 0) {
            fx_reset_ranges();
            fx_watch(state, 0x40);
            fx_watch(VAR(0x7fcf70), 4);
            fx_watch(VAR(0x7fcf78), 8), fx_watch(VAR(0x7fcf80), 8);
            FX_TEST(514588, 0);
            memset(sprites, 0, sizeof sprites);
            M64(VAR(0x7fcf78)) = fx_rnd(3) ? AT(sprites[0]) : 0;
            M64(VAR(0x7fcf80)) = fx_rnd(3) ? AT(sprites[1]) : 0;
            fx_watch(AT(sprites), sizeof sprites);
            FX_TEST(514618, 0);
        }
    }
}

static void random_projectiles(void) {
    const uint64_t infos = G_BASE + 0x81a798, table = VAR(0x7f9250);
    static const uint32_t kinds[] = { 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11, 0x20, 2 };
    fx_noise(infos, 0x600);
    for (int i = 0; i < 4; i++) {
        fx_noise(AT(owners[i]), 0x700);
        M64(AT(owners[i]) + 0x58) = i == 0 ? 6 : i == 1 ? 4 : fx_rnd(16);
        M64(AT(owners[i]) + 0x690) = fx_rnd(2) ? 0 : AT(ped);
    }
    int full = fx_rnd(8) == 0;
    for (int i = 0; i < 32; i++) {
        uint64_t e = infos + 0x30 * i, obj = AT(objects[i]);
        M32(e) = kinds[fx_rnd(COUNT_OF(kinds))];
        M64(e + 8) = AT(owners[fx_rnd(4)]);
        M8(e + 0x14) = full || fx_rnd(3) == 0;
        M32(e + 0x2c) = fx_rnd(4);
        fx_noise(obj, 0x240);
        M64(obj) = AT(vtable);
        M64(obj + 0x58) = 2; /* a type CWorld keeps out of the moving list */
        M64(obj + 0x120) = 0;
        M64(obj + 0x50) = fx_rnd(2) ? AT(rsl[i]) : 0;
        M8(obj + 0x23a) = fx_rnd(2);
        vec(obj + 0x40, 10);
        M64(table + 8 * i) = fx_rnd(8) ? obj : 0;
        if (M8(e + 0x14)) M64(table + 8 * i) = obj;
    }
    fx_noise(AT(objects[32]), 0x240);
    M64(AT(objects[32]) + 0x58) = 2;
    M64(AT(objects[32]) + 0x120) = 0;
    M64(AT(objects[32]) + 0x50) = fx_rnd(2) ? AT(rsl[32]) : 0;
}

static void watch_projectiles(void) {
    fx_reset_ranges();
    fx_watch(G_BASE + 0x81a798, 0x600);
    fx_watch(VAR(0x7f9250), 0x100);
    fx_watch(AT(objects), sizeof objects);
    fx_watch(AT(rsl), sizeof rsl);
    fx_watch(AT(owners), sizeof owners);
}

static void test_projectiles(CPU *c) {
    uint64_t sp = c->x[31];
    for (int it = 0; it < 1500; it++) {
        random_projectiles();
        watch_projectiles();
        FX_ARGS(0, 0, 0, 0);
        if (it % 8 == 0) {
            FX_TEST(50723c, 0);
            FX_TEST(50729c, 0);
        }
        FX_ARGS((int)fx_rnd(40) - 4, 0, 0, 0);
        FX_TEST(5072a0, 64);

        fx_noise(AT(matrix), sizeof matrix), fx_noise(AT(velocity), sizeof velocity);
        uint32_t weapon = fx_rnd(5) ? 0x0c + fx_rnd(5) : fx_rnd(0x20);
        FX_ARGS(weapon, fx_rnd(4) ? AT(owners[fx_rnd(4)]) : 0, AT(matrix), AT(velocity));
        fx.x[4] = rand(), fx.x[5] = rand(), fx.x[6] = rand(), fx.x[7] = rand();
        fx.s[0] = fx_anyf(0, 3);
        M8(sp) = rand(), M32(sp + 8) = rand();
        FX_TEST(507b5c, 32);

        random_projectiles(); /* each remover needs live entries */
        FX_ARGS(fx_rnd(3) ? fx_rnd(4) : (uint32_t)-1, 0, 0, 0);
        FX_TEST(507e6c, 0);
        random_projectiles();
        uint32_t i = fx_rnd(32);
        FX_ARGS(G_BASE + 0x81a798 + 0x30 * i, AT(objects[i]), 0, 0);
        FX_TEST(507f34, 0);
        FX_ARGS(AT(owners[0]), 0x0c + fx_rnd(6), AT(matrix), 0);
        FX_TEST(50802c, 0);
        for (int k = 0; k < 6; k += 2) {
            fx.s[k] = fx_anyf(-12, 8);
            fx.s[k + 1] = fx.s[k] + fx_anyf(-2, 16);
        }
        FX_ARGS(fx_rnd(2), 0, 0, 0);
        FX_TEST(508600, 32);
        random_projectiles();
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(508734, 0);
        random_projectiles();
        FX_ARGS(fx_rnd(4) ? AT(objects[fx_rnd(32)]) : AT(ped), 0, 0, 0);
        FX_TEST(5087ac, 32);
        random_projectiles();
        FX_ARGS(AT(owners[fx_rnd(4)]), 0, 0, 0);
        FX_TEST(508854, 0);
    }
}

static void random_globals(void) {
    for (int i = 0; i < COUNT_OF(vars); i++) fx_noise(VAR(vars[i].slot), vars[i].n);
    M8(VAR(0x7f9118)) = 0; /* CWorld::Players holds one player; PlayerInFocus follows it */
    M32(VAR(0x7fafd0)) = fx_rnd(5) == 0 ? 15 + fx_rnd(3) : fx_rnd(6);
    M16(VAR(0x7f91f0)) = fx_rnd(4) ? 0 : rand();
    M16(VAR(0x7f9e10)) = fx_rnd(0xfffe);
    M64(VAR(0x7f91e0)) = fx_rnd(6) == 0 ? 0 : AT(out);
    for (int i = 0; i < 16; i++) vec(VAR(0x7fb038) + 16 * i, 60);
}

static void watch_globals(void) {
    fx_reset_ranges();
    for (int i = 0; i < COUNT_OF(vars); i++)
        if (vars[i].slot != 0x7f9250) fx_watch(VAR(vars[i].slot), vars[i].n);
}

/* a taxi in our vehicle pool, maybe with a driver */
static void random_taxi(void) {
    fx_noise(AT(car), sizeof car), fx_noise(AT(owners[2]), 0x400), fx_noise(AT(pool_flags), sizeof pool_flags);
    pool[0] = AT(car) - 0xbd0ull * fx_rnd(8);
    pool[1] = AT(pool_flags);
    M32(AT(pool) + 0x10) = fx_rnd(16);
    M64(VAR(0x7f9720)) = AT(pool);
    M8(AT(car) + 0x2cc) = fx_rnd(4);
    M64(AT(car) + 0x248) = fx_rnd(3) ? AT(owners[2]) : 0;
    M32(AT(owners[2]) + 0x3dc) = fx_rnd(2) ? 0x28 + fx_rnd(20) : fx_rnd(2) ? 0x20 : (uint32_t)rand();
    M32(AT(owners[2]) + 0x270) = fx_rnd(3) ? fx_rnd(40) : 0x26;
    MF32(AT(car) + 0x2e0) = fx_rnd(10) == 0 ? NAN : fx_anyf(500, 1500);
    vec(AT(car) + 0x40, 250);
    M64(VAR(0x7f9ec0)) = fx_rnd(5) ? AT(car) : 0;
}

static void watch_taxi(void) {
    watch_globals();
    fx_watch(AT(car), sizeof car);
    fx_watch(AT(ped), sizeof ped);
    fx_watch(AT(info), sizeof info);
}

static void test_game_logic(CPU *c) {
    extern void G_343870(CPU *);
    CPU t = *c;
    t.x[0] = 0;
    G_343870(&t);
    uint64_t pad = t.x[0];
    keep(pad + 0xa0, 8);
    for (int it = 0; it < 3000; it++) {
        random_globals();
        M64(VAR(0x7f9120)) = AT(ped); /* CancelPlayerEnteringCars follows the player to the ped */
        random_taxi();
        fx_noise(AT(ped), sizeof ped), fx_noise(AT(out), sizeof out);
        vec(AT(out), 500);
        watch_taxi();
        fx_watch(AT(out), sizeof out);
        fx_watch(pad + 0xa0, 8);
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(3c0484, 0);
        random_taxi();
        FX_TEST(3c0680, 0);
        random_taxi();
        FX_TEST(3c0b2c, 0);
        random_taxi();
        FX_TEST(3c0cc8, 0);
        FX_TEST(3c0670, 0);
        fx.s[0] = fx_anyf(-7, 7), fx.s[1] = fx_anyf(-7, 7);
        random_taxi();
        FX_ARGS(AT(out), AT(out) + 16, 0, 0);
        FX_TEST(3c09f8, 0);
        FX_TEST(3c0e2c, 0);
        FX_TEST(3c0e84, 0);
        uint32_t minutes = fx_rnd(3) == 0 ? fx_rnd(100000) : fx_rnd(3000);
        FX_ARGS(minutes, 0, 0, 0);
        FX_TEST(3c092c, 0);
        if (it % 16 == 0) {
            FX_TEST(3c0064, 0); /* CPickups::PassTime runs for real */
            FX_TEST(3bf078, 0);
            /* CTimer::Update runs for real and moves the clock: only the calls are compared */
            fx_reset_ranges();
            FX_ARGS(AT(out), 0, 0, 0);
            FX_TEST(3c0458, 0);
            watch_taxi();
            fx_watch(AT(out), sizeof out);
            fx_watch(pad + 0xa0, 8);
        }
        FX_ARGS(AT(out), AT(out) + 0x180, 0, 0);
        FX_TEST(3c0eb4, 0);
        FX_ARGS(AT(out), 0x104, 0, 0);
        FX_TEST(3c0f4c, 0);
    }
}

static int cell(float v) { return (int)(v / 40.0f + 50.0f); }

static void random_street(float x, float y, float z) {
    memset(nodes, 0, sizeof nodes);
    fx_noise(AT(cars), sizeof cars);
    for (int i = 0; i < 16; i++) {
        M64(AT(models[i]) + 0x30) = AT(cols[i]);
        vec(AT(cols[i]), 2);
        model_ptrs[i] = AT(models[i]);
    }
    for (int i = 0; i < 8; i++) {
        uint64_t v = AT(cars[i]);
        M64(v + 0x58) = fx_rnd(6) ? 0x204 | (fx_rnd(12) << 4) : fx_rnd(0x400);
        M32(v + 0x3a8) = fx_rnd(7);
        MF32(v + 0x38) = fx_anyf(0, 1);
        M16(v + 0x7c) = fx_rnd(16);
        M16(v + 0x78) = fx_rnd(3) ? 0 : (uint16_t)(M16(VAR(0x7f9e10)) + 1);
        M64(v + 0x248) = fx_rnd(2) ? AT(ped) : 0;
        for (int k = 0; k < 12; k++) MF32(v + 0x10 + 4 * k) = fx_anyf(-1, 1);
        MF32(v + 0x40) = x + fx_anyf(-9, 9), MF32(v + 0x44) = y + fx_anyf(-9, 9), MF32(v + 0x48) = z + fx_anyf(-3, 3);
    }
    /* chain each car into a list of a cell near the player */
    for (int l = 0; l < 2; l++)
        for (int i = 0; i < 8; i++) {
            if (fx_rnd(3) == 0) continue;
            int cx = cell(x) + (int)fx_rnd(3) - 1, cy = cell(y) + (int)fx_rnd(3) - 1;
            if (cx < 0 || cy < 0 || cx > 99 || cy > 99) continue;
            uint64_t head = AT(sectors) + (uint64_t)(cx + 100 * cy) * 0x58 + (l ? 0x30 : 0x28), n = AT(nodes[l][i]);
            M64(n) = AT(cars[i]);
            M64(n + 0x10) = M64(head);
            M64(head) = n;
        }
}

static void test_player_info(CPU *c) {
    memset(sectors, 0, sizeof sectors);
    M64(VAR(0x7f9838)) = AT(sectors);
    M64(VAR(0x7f8fb0)) = AT(model_ptrs);
    for (int it = 0; it < 3000; it++) {
        random_globals();
        fx_noise(AT(info), sizeof info), fx_noise(AT(ped), sizeof ped), fx_noise(AT(car), sizeof car);
        fx_noise(AT(out), sizeof out);
        M64(AT(info)) = AT(ped);
        M64(AT(info) + 8) = fx_rnd(2) ? AT(car) : 0;
        M64(AT(info) + 0x90) = fx_rnd(2) ? AT(car) : 0;
        M8(AT(info) + 0x110) = fx_rnd(2) ? 0 : fx_rnd(5);
        M8(AT(info) + 0x118) = fx_rnd(2);
        M8(AT(car) + 0x5c) = rand();
        M64(AT(car)) = AT(vtable);
        M8(AT(ped) + 0x618) = fx_rnd(2);
        M64(AT(ped) + 0x610) = fx_rnd(3) ? AT(car) : 0;
        M32(AT(ped) + 0x3dc) = fx_rnd(2) ? 0x36 + fx_rnd(8) : (uint32_t)rand();
        M32(AT(ped) + 0x270) = fx_rnd(24);
        uint64_t focus = VAR(0x7f9120);
        M64(focus) = fx_rnd(5) ? AT(ped) : 0;
        watch_globals();
        fx_watch(AT(info), sizeof info);
        fx_watch(AT(ped), sizeof ped);
        fx_watch(AT(car), sizeof car);
        fx_watch(AT(out), sizeof out);

        FX_ARGS(AT(info), 0, 0, 0);
        FX_TEST(352814, 0);
        M64(AT(info)) = AT(ped); /* Clear drops the ped and the car */
        M64(AT(info) + 8) = fx_rnd(2) ? AT(car) : 0;
        FX_TEST(3541d4, 32);
        FX_TEST(354844, 32);
        FX_TEST(354854, 32);
        FX_TEST(354864, 32);
        M8(AT(info) + 0x110) = fx_rnd(4) ? 0 : 1;
        M16(VAR(0x7f91f0)) = fx_rnd(4) ? 0 : 1;
        FX_TEST(354874, 0);
        M8(AT(info) + 0x110) = fx_rnd(4) ? 0 : 1;
        M16(VAR(0x7f91f0)) = fx_rnd(4) ? 0 : 1;
        FX_TEST(354970, 0);
        M8(AT(info) + 0x110) = fx_rnd(4) ? 0 : 1;
        M16(VAR(0x7f91f0)) = fx_rnd(4) ? 0 : 1;
        FX_TEST(354a70, 0);
        FX_ARGS(AT(info), fx_rnd(2) ? AT(car) : fx_rnd(2) ? 0 : AT(ped), 0, 0);
        FX_TEST(354a98, 0);
        FX_ARGS(AT(info), rand(), 0, 0);
        FX_TEST(354db4, 0);
        c->x[8] = AT(out) + 0x100;
        FX_ARGS(AT(info), 0, 0, 0);
        FX_TEST(354528, 0);
        FX_TEST(354568, 0);
        FX_ARGS(AT(info), AT(out), AT(out) + 0xc0, 0);
        FX_TEST(3541f4, 0);
        FX_ARGS(AT(info), AT(out), 0xa8, 0);
        FX_TEST(35434c, 0);

        /* cars around the player */
        float x = fx_anyf(-1990, 1990), y = fx_anyf(-1990, 1990), z = fx_anyf(-20, 20);
        M64(AT(info)) = AT(ped);
        MF32(AT(ped) + 0x40) = x, MF32(AT(ped) + 0x44) = y, MF32(AT(ped) + 0x48) = z;
        vec(AT(ped) + 0x20, 1);
        random_street(x, y, z);
        M64(AT(ped) + 0x5d8) = fx_rnd(3) ? 0 : AT(cars[fx_rnd(8)]);
        watch_globals();
        fx_watch(AT(info), sizeof info);
        fx_watch(AT(cars), sizeof cars);
        fx_watch(AT(out), sizeof out);
        FX_ARGS(AT(info), 0, 0, 0);
        FX_TEST(3528b8, 32);
        MF32(AT(out)) = fx_anyf(0, 5);
        uint64_t list = AT(out) + 0x20;
        int n = fx_rnd(8);
        M64(list) = AT(nodes[0][n]);
        M64(AT(nodes[0][n])) = AT(cars[n]), M64(AT(nodes[0][n]) + 0x10) = 0;
        FX_ARGS(AT(info), list, AT(ped), AT(out));
        fx.x[4] = AT(out) + 8;
        FX_TEST(352b08, 0);
        fx.s[0] = fx_anyf(0, 12);
        FX_ARGS(AT(info), AT(cars[n]), AT(ped), AT(out));
        fx.x[4] = AT(out) + 8;
        FX_TEST(354464, 0);
        for (int l = 0; l < 2; l++)
            for (int cy = cell(y) - 1; cy <= cell(y) + 1; cy++)
                for (int cx = cell(x) - 1; cx <= cell(x) + 1; cx++)
                    if (cx >= 0 && cy >= 0 && cx < 100 && cy < 100) M64(AT(sectors) + (uint64_t)(cx + 100 * cy) * 0x58 + (l ? 0x30 : 0x28)) = 0;
    }
}

void porttest_batch1(CPU *c) {
    vtable[0] = G_BASE + 0x3bc890;          /* add to sectors */
    vtable[1] = G_BASE + 0x43f820;          /* remove from sectors */
    vtable[3] = G_BASE + 0x4ea560;          /* deleting destructor */
    vtable[0x118 / 8] = G_BASE + 0x43f820;  /* the RC car's blow up */
    for (int i = 0; i < COUNT_OF(vars); i++) keep(VAR(vars[i].slot), vars[i].n);
    keep(VAR(0x7f8fb0), 8), keep(VAR(0x7f9838), 8);
    keep(G_BASE + 0x9ce9a0, 0x40);
    keep(G_BASE + 0x81a798, 0x600);
    uint64_t sp = c->x[31], x8 = c->x[8];
    keep(sp, 16);
    on = 1;
    test_weapon_effects(c);
    test_projectiles(c);
    test_game_logic(c);
    test_player_info(c);
    on = 0;
    c->x[8] = x8;
    put_back();
    rt_log("porttest: batch1 done, %d mismatches so far\n", fx.failures);
}
