/* Port tests for the small gameplay systems (engine/src/accident.rs, restart.rs, pacman.rs, trafficlights.rs), run once
 * at start-up. Every case runs the original and the port on the same random memory. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])
#define COUNT_OF(a) ((int)(sizeof(a) / sizeof *(a)))

static void wf(uint64_t at, float v) { MF32(at) = v; }

/* ---- memory that the tests overwrite -------------------------------------------------------------------------- */
static struct { uint64_t at; int n; size_t off; } saved[160];
static uint8_t saved_bytes[0x8000];
static int nsaved;
static size_t saved_total;
static void keep(uint64_t at, int n) {
    if (nsaved == 160 || saved_total + n > sizeof saved_bytes) { rt_log("porttest: keep overflow\n"); abort(); }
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

FAKE(333a80, /* CEventList::GetEvent */
     fx_note(W(0));
     { uint32_t a = fx_next(), b = fx_next(); M32(c->x[1]) = a % 4; c->x[0] = b % 4 != 0; })
FAKE(333ad8, fx_note(W(0));) /* CEventList::ClearEvent */

/* ---- CAccidentManager ----------------------------------------------------------------------------------------- */
#define NPEDS 12
static uint8_t peds[NPEDS * 0xdc0], manager[0x140], ref_nodes[4][16], events[4 * 0x30], ped_flags[16];
static uint64_t ped_pool[2];

static void fill_accidents(void) {
    for (int k = 0; k < NPEDS; k++) {
        uint64_t p = AT(peds) + k * 0xdc0;
        M32(p + 0x650) = fx_rnd(4); /* 0: the player */
        M8(p + 0x1d8) = fx_rnd(6) == 0 ? 2 : 1;
        M8(p + 0x5a) = fx_rnd(8) == 0 ? 0x20 : (uint8_t)fx_rnd(32);
        M64(p + 0x1c0) = fx_rnd(8) ? 1ull << 49 : ((uint64_t)fx_rnd(2) << 21) | ((uint64_t)fx_rnd(2) << 49) | fx_rnd(1000);
        M16(p + 0x182) = fx_rnd(8) == 0 ? 0x10 : 0;
        M64(p + 0x5d8) = fx_rnd(8) == 0 ? 1 : 0;
        M64(p + 0x58) = (M64(p + 0x58) & ~0xffull) | (fx_rnd(8) == 0 ? 2 : 6);
        M64(p + 0x60) = 0;
        M64(p + 0x648) = 0;
        for (int i = 0; i < 4; i++) wf(p + 0x40 + 4 * i, fx_anyf(-20.0f, 20.0f));
        wf(p + 0x5a0, fx_rnd(3) == 0 ? 100.0f : 0.0f);
    }
    for (int i = 0; i < 20; i++) {
        uint64_t e = AT(manager) + i * 16;
        M64(e) = fx_rnd(3) == 0 ? AT(peds) + fx_rnd(NPEDS) * 0xdc0 : 0;
        M32(e + 8) = fx_rnd(4), M32(e + 12) = fx_rnd(3);
    }
    if (fx_rnd(8) == 0)
        for (int i = 0; i < 20; i++) M64(AT(manager) + i * 16) = AT(peds) + fx_rnd(NPEDS) * 0xdc0;
    for (int i = 0; i < 16; i++) ped_flags[i] = fx_rnd(3) == 0 ? 0x80 : (uint8_t)fx_rnd(64);
    for (int i = 0; i < 4; i++) {
        unsigned index = fx_rnd(NPEDS);
        M32(AT(events) + i * 0x30 + 8) = fx_rnd(6) == 0 ? fx_rnd(300) : (index << 8) | ped_flags[index];
    }
    M64(VAR(0x7fa1f8)) = fx_rnd(8) == 0 ? 0 : AT(ref_nodes); /* the free reference list */
    memset(ref_nodes, 0, sizeof ref_nodes);
    M64(AT(ref_nodes)) = AT(ref_nodes[1]);
}

static void accident_tests(CPU *c) {
    static uint8_t vec[16], distance[8];
    keep(VAR(0x7f9a38), 8), keep(VAR(0x7fa1f8), 8), keep(VAR(0x7f9320), 8);
    ped_pool[0] = AT(peds), ped_pool[1] = AT(ped_flags);
    M64(VAR(0x7f9a38)) = AT(ped_pool);
    M64(VAR(0x7f9320)) = AT(events);
    for (int it = 0; it < 4000; it++) {
        fill_accidents();
        for (int i = 0; i < 4; i++) wf(AT(vec) + 4 * i, fx_anyf(-20.0f, 20.0f));
        uint64_t m = AT(manager), e = m + fx_rnd(20) * 16;
        fx_reset_ranges();
        fx_watch(AT(manager), sizeof manager);
        fx_watch(AT(peds), sizeof peds);
        fx_watch(AT(ref_nodes), sizeof ref_nodes);
        fx_watch(VAR(0x7fa1f8), 8);
        fx_watch(AT(distance), sizeof distance);
        FX_ARGS(m, AT(peds) + fx_rnd(NPEDS) * 0xdc0, 0, 0);
        FX_TEST(311764, 0);
        FX_ARGS(m, 0, 0, 0);
        FX_TEST(311a0c, 0);
        FX_ARGS(m, AT(vec), AT(distance), 0);
        FX_TEST(311a98, 64);
        FX_ARGS(m, e, 0, 0);
        FX_TEST(31165c, 64);
        FX_TEST(3119c4, 32);
        FX_TEST(311c10, 32);
        FX_TEST(311db8, 32);
        FX_TEST(311654, 0);
        if (it % 8 == 0) {
            FX_TEST(311620, 0);
            FX_TEST(311650, 0);
        }
    }
}

/* ---- CRestart ------------------------------------------------------------------------------------------------- */
static const struct { uint32_t slot; int n; } restart_vars[] = {
    { 0x7fb1e0, 128 }, { 0x7fb1d8, 32 }, { 0x7fb200, 2 }, { 0x7fafd8, 1 }, { 0x7fb1f0, 128 }, { 0x7fb1e8, 32 },
    { 0x7fb1f8, 2 }, { 0x7fafe0, 1 }, { 0x7fb208, 1 }, { 0x7fb210, 16 }, { 0x7fb218, 4 }, { 0x7faff8, 1 }, { 0x7fb000, 1 },
};

static void restart_tests(CPU *c) {
    static uint8_t vec[16], out[16], heading[8], block[0x170], size[8];
    static uint8_t zones[0x100], elements[6 * 0x48], paths[0x3e000], nodes[64 * 0x14];
    for (int i = 0; i < COUNT_OF(restart_vars); i++) keep(VAR(restart_vars[i].slot), restart_vars[i].n);
    keep(VAR(0x7f9310), 8), keep(VAR(0x7f9338), 8), keep(VAR(0x7f9a10), 4);
    M64(VAR(0x7f9310)) = AT(zones);
    M64(VAR(0x7f9338)) = AT(paths);
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(zones), sizeof zones), fx_noise(AT(elements), sizeof elements);
        M64(AT(zones) + 0x28) = AT(elements);
        M16(AT(zones) + 0x78) = fx_rnd(7);
        for (int i = 0; i < 6; i++) {
            uint64_t z = AT(elements) + i * 0x48;
            for (int k = 0; k < 3; k++) {
                float low = fx_anyf(-60.0f, 10.0f);
                wf(z + 8 + 4 * k, low), wf(z + 0x14 + 4 * k, low + fx_anyf(0.0f, 90.0f));
            }
            M32(z + 0x24) = fx_rnd(5);
        }
        M32(VAR(0x7f9a10)) = fx_rnd(5);
        /* a path network without sectors: the node search finds nothing and answers -1 */
        memset(paths, 0, 0x40);
        for (int i = 0; i < 100 * 100; i++) { /* every grid cell: two empty lists */
            static uint16_t no_nodes[4];
            M64(AT(paths) + 0x2848 + i * 0x18) = AT(no_nodes), M64(AT(paths) + 0x2850 + i * 0x18) = AT(no_nodes);
        }
        fx_noise(AT(nodes), sizeof nodes);
        M64(AT(paths)) = AT(nodes) + 2 * 0x14;

        for (int i = 0; i < COUNT_OF(restart_vars); i++) fx_noise(VAR(restart_vars[i].slot), restart_vars[i].n);
        for (int i = 0; i < 8; i++)
            for (int k = 0; k < 4; k++) {
                wf(VAR(0x7fb1e0) + 16 * i + 4 * k, fx_anyf(-50.0f, 50.0f));
                wf(VAR(0x7fb1f0) + 16 * i + 4 * k, fx_anyf(-50.0f, 50.0f));
            }
        M16(VAR(0x7fb200)) = fx_rnd(9), M16(VAR(0x7fb1f8)) = fx_rnd(9);
        M8(VAR(0x7fafd8)) = fx_rnd(3) ? 0 : fx_rnd(5), M8(VAR(0x7fafe0)) = fx_rnd(3) ? 0 : fx_rnd(5);
        M8(VAR(0x7fb208)) = fx_rnd(6) == 0;
        for (int i = 0; i < 4; i++) wf(AT(vec) + 4 * i, fx_anyf(-50.0f, 50.0f));
        fx_noise(AT(block), sizeof block);
        M16(AT(block) + 0x148) = fx_rnd(9), M16(AT(block) + 0x14a) = fx_rnd(9);

        fx_reset_ranges();
        for (int i = 0; i < COUNT_OF(restart_vars); i++) fx_watch(VAR(restart_vars[i].slot), restart_vars[i].n);
        fx_watch(AT(out), sizeof out), fx_watch(AT(heading), sizeof heading);
        fx_watch(AT(block), sizeof block), fx_watch(AT(size), sizeof size);
        FX_ARGS(AT(vec), AT(out), AT(heading), 0);
        FX_TEST(3d9e0c, 0);
        FX_TEST(3da0fc, 0);
        FX_ARGS(AT(vec), 0, 0, 0);
        fx.s[0] = fx_anyf(-7.0f, 7.0f);
        if (M16(VAR(0x7fb200)) < 8) FX_TEST(3d9d6c, 0);
        if (M16(VAR(0x7fb1f8)) < 8) FX_TEST(3d9dbc, 0);
        FX_TEST(3da3e4, 0);
        FX_ARGS(AT(block), AT(size), 0, 0);
        FX_TEST(3da424, 0);
        FX_TEST(3da790, 0);
        FX_TEST(3da414, 0);
        if (it % 8 == 0) FX_TEST(3d9ca4, 0);
    }
}

/* ---- CTrafficLights and CPacManPickups ------------------------------------------------------------------------ */
static void light_tests(CPU *c) {
    static uint8_t paths[0x20], links[32 * 12], vehicle[0x200], entity[0x40];
    keep(VAR(0x7f9338), 8), keep(VAR(0x7f9208), 4), keep(VAR(0x7f9238), 4), keep(VAR(0x7f9ba0), 1);
    M64(AT(paths) + 8) = AT(links);
    M64(VAR(0x7f9338)) = AT(paths);
    for (int it = 0; it < 20000; it++) {
        M32(VAR(0x7f9208)) = fx_rnd(2) ? fx_rnd(200000) : (uint32_t)rand() * 3u;
        wf(VAR(0x7f9238), fx_rnd(8) == 0 ? (fx_rnd(2) ? 1.1f : NAN) : fx_anyf(0.0f, 1.3f));
        M8(VAR(0x7f9ba0)) = fx_rnd(8) == 0;
        fx_noise(AT(links), sizeof links), fx_noise(AT(vehicle), sizeof vehicle);
        for (int i = 0; i < 32; i++) {
            uint64_t l = AT(links) + i * 12;
            M16(l) = (uint16_t)((int)fx_rnd(161) - 80), M16(l + 2) = (uint16_t)((int)fx_rnd(161) - 80);
            M16(l + 4) = fx_rnd(3);
            M8(l + 6) = (uint8_t)((int)fx_rnd(201) - 100), M8(l + 7) = (uint8_t)((int)fx_rnd(201) - 100);
        }
        for (int i = 0; i < 3; i++) M32(AT(vehicle) + 0x1ac + 4 * i) = fx_rnd(40) == 0 ? 0xdac + fx_rnd(100) : fx_rnd(32);
        for (int i = 0; i < 3; i++) M32(AT(vehicle) + 0x198 + 4 * i) = fx_rnd(3);
        for (int i = 0; i < 3; i++) M8(AT(vehicle) + 0x1c0 + i) = fx_rnd(2) ? 0xff : 1;
        M64(AT(vehicle) + 0x58) = fx_rnd(2) ? 0x36 : fx_rnd(512);
        for (int i = 0; i < 2; i++) wf(AT(vehicle) + 0x40 + 4 * i, fx_anyf(-14.0f, 14.0f));
        for (int i = 0; i < 2; i++) wf(AT(entity) + 0x20 + 4 * i, fx_anyf(-1.0f, 1.0f));

        fx_reset_ranges();
        FX_ARGS(fx_rnd(50) == 0 ? 0 : AT(vehicle), fx_rnd(2), 0, 0);
        FX_TEST(408b30, 32);
        FX_ARGS(AT(vehicle), 0, 0, 0);
        if (M32(AT(vehicle) + 0x1b0) < 32 && M32(AT(vehicle) + 0x1ac) < 32) FX_TEST(40a488, 32);
        FX_ARGS(AT(entity), 0, 0, 0);
        FX_TEST(408a98, 32);
        FX_TEST(408f90, 32);
        FX_TEST(409004, 32);
        FX_TEST(40908c, 32);
        FX_TEST(40911c, 32);
        FX_TEST(4091c0, 32);
    }
    FX_TEST(3d8e30, 32);
    FX_TEST(3d8e44, 32);
    FX_TEST(3d8e08, 0);
    FX_TEST(3d8e0c, 0);
    FX_TEST(3d8e10, 0);
    FX_TEST(3d8e14, 0);
    FX_TEST(3d8e18, 0);
    FX_TEST(3d8e1c, 0);
    FX_TEST(3d8e20, 0);
    FX_TEST(3d8e28, 0);
    FX_TEST(3d8e2c, 0);
    FX_TEST(3d8e38, 0);
    FX_TEST(3d8e3c, 0);
    FX_TEST(3d8e40, 0);
    FX_TEST(3d8e4c, 0);
}

void porttest_small(CPU *c) {
    accident_tests(c);
    put_back();
    restart_tests(c);
    put_back();
    light_tests(c);
    put_back();
    rt_log("porttest: small done, %d mismatches so far\n", fx.failures);
}
