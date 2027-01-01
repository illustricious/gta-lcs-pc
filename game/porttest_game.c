/* Port tests for CDamageManager, CCullZones, CWanted and CWeather (engine/src/damage.rs, cullzones.rs, wanted.rs,
 * weather.rs), run once at start-up. Every case runs the original and the port on the same random memory. */
#include "porttest_fx.h"

static int on; /* this file's test is running: porttest_game_fake answers the callees porttest.c also fakes */

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])

static void wf(uint64_t at, float v) { MF32(at) = v; }
static uint32_t bits_of(float v) { uint32_t u; memcpy(&u, &v, 4); return u; }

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

/* ---- fake objects --------------------------------------------------------------------------------------------- */
#define NPEDS 12
#define NVEHICLES 10
#define NBUILDINGS 12
static uint8_t ped_entries[NPEDS * 0xdc0], vehicle_entries[NVEHICLES * 0x7b0];
static uint8_t building_entries[NBUILDINGS * 0x90], treadable_entries[NBUILDINGS * 0x90];
static uint8_t pool_flags[4][16];
static struct { uint64_t entries, flags; uint32_t size, last; } pools[4];
static uint8_t cops[10][0x1000], wanted[0x300], focus[0x60], handling[0x100], cycle[0x3000], zones[40 * 16], arena[0x3840];
static uint64_t fake_vehicle;

/* ---- recorders ------------------------------------------------------------------------------------------------ */
int porttest_darkel_fake(uint32_t addr, CPU *c);
int porttest_batch1_fake(uint32_t addr, CPU *c);
int porttest_batch3_fake(uint32_t addr, CPU *c);
int porttest_gangfire_fake(uint32_t addr, CPU *c);
int porttest_garplane_fake(uint32_t addr, CPU *c);
int porttest_pedstate_fake(uint32_t addr, CPU *c);
int porttest_pedwork_fake(uint32_t addr, CPU *c);
int porttest_peds_4_fake(uint32_t addr, CPU *c);
int porttest_core_2_fake(uint32_t addr, CPU *c);
int porttest_core_3_fake(uint32_t addr, CPU *c);
int porttest_peds_3_fake(uint32_t addr, CPU *c);
int porttest_peds_2_fake(uint32_t addr, CPU *c);
int porttest_peds_1_fake(uint32_t addr, CPU *c);
int porttest_playerveh_fake(uint32_t addr, CPU *c);
int porttest_vehicles_4_fake(uint32_t addr, CPU *c);
int porttest_vehicles_3_fake(uint32_t addr, CPU *c);
int porttest_vehicles_2_fake(uint32_t addr, CPU *c);
int porttest_vehicles_1_fake(uint32_t addr, CPU *c);
int porttest_world_4_fake(uint32_t addr, CPU *c);
int porttest_world_3_fake(uint32_t addr, CPU *c);
int porttest_world_2_fake(uint32_t addr, CPU *c);
int porttest_world_1_fake(uint32_t addr, CPU *c);
int porttest_models_fake(uint32_t addr, CPU *c); /* porttest_models.c */
int porttest_game_fake(uint32_t addr, CPU *c) {
    if (porttest_models_fake(addr, c)) return 1;
    if (porttest_core_3_fake(addr, c)) return 1;
    /* ported functions that other tests record */
    if (fx.on && addr == 0x43709c) { fx_note(addr); fx_note(c->x[0]); return 1; } /* CPed::ClearObjective */
    if (fx.on && addr == 0x4f7218) { /* CVehicle::CanBeDeleted: only the low byte */
        fx_note(addr); fx_note(c->x[0]); c->x[0] = (fx_next() % 4 != 0) | 0x300; return 1;
    }
    if (porttest_core_2_fake(addr, c)) return 1;
    if (porttest_peds_4_fake(addr, c)) return 1;
    if (porttest_peds_3_fake(addr, c)) return 1;
    if (porttest_peds_2_fake(addr, c)) return 1;
    if (porttest_peds_1_fake(addr, c)) return 1;
    if (porttest_darkel_fake(addr, c)) return 1;
    if (porttest_batch1_fake(addr, c)) return 1;
    if (porttest_batch3_fake(addr, c)) return 1;
    if (porttest_gangfire_fake(addr, c)) return 1;
    if (porttest_garplane_fake(addr, c)) return 1;
    if (porttest_playerveh_fake(addr, c)) return 1;
    if (porttest_vehicles_4_fake(addr, c)) return 1;
    if (porttest_vehicles_3_fake(addr, c)) return 1;
    if (porttest_vehicles_2_fake(addr, c)) return 1;
    if (porttest_vehicles_1_fake(addr, c)) return 1;
    if (porttest_world_4_fake(addr, c)) return 1;
    if (porttest_world_3_fake(addr, c)) return 1;
    if (porttest_world_2_fake(addr, c)) return 1;
    if (porttest_world_1_fake(addr, c)) return 1;
    if (porttest_pedwork_fake(addr, c)) return 1;
    if (porttest_pedstate_fake(addr, c)) return 1;
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x354114: fx_note(addr); c->x[0] = fake_vehicle; return 1;
    case 0x354150: fx_note(addr); c->x[0] = AT(cops[0]); return 1;
    case 0x354174: /* FindPlayerCoors: the result goes through x8 */
        fx_note(addr);
        for (int k = 0; k < 3; k++) MF32(c->x[8] + 4 * k) = (float)(fx_next() % 41) - 20.0f;
        return 1;
    case 0x2e0ae8: c->x[0] = fx_next() >> 1; return 1; /* base::Random */
    case 0x2e1d20: fx_note(addr); fx_note(W(0)); c->x[0] = AT(arena); return 1;
    case 0x2d2eb8:
        fx_note(addr);
        for (int k = 0; k < 6; k++) fx_note(k < 2 ? c->x[k] : W(k));
        return 1;
    }
    return 0;
}
FAKE(41b6c8, fx_note(c->x[0]); fx_note(W(1) & 0xff);) /* CPed::SetWanderPath */
FAKE(426f10, fx_note(c->x[0]); c->x[0] = fx_next() & 1;) /* CPed::CheckIfInTheAir */
FAKE(48e0d4, fx_note(W(0));)                          /* CParticle::RemovePSystem */
FAKE(30f924, fx_note(W(1)); c->x[0] = (uint32_t)((int)(fx_next() % 7) - 2);) /* cDMAudio::CreateEntity */
FAKE(30f948, fx_note(W(1)); fx_note(W(2) & 0xff);)    /* SetEntityStatus */
FAKE(30f954, fx_note(W(1)); fx_note(W(2) & 0xffff); fx_note(c->v[0].d[0] & 0xffffffffu);) /* PlayOneShot */
FAKE(30f9e8, fx_note(W(1)); fx_note(c->x[2]);)        /* ReportCrime */
FAKE(3438b8, fx_note(c->x[0]); fx_note(W(1) & 0xffff); fx_note(W(2) & 0xff);) /* CPad::StartShake */
FAKE(48be80, /* CParticle::AddParticle with a colour */
     fx_note(W(0)); fx_bytes(c->x[1], 16); fx_bytes(c->x[2], 16); fx_note(c->x[3]); fx_note(c->v[0].d[0] & 0xffffffffu);
     fx_bytes(c->x[4], 4);
     for (int i = 5; i < 8; i++) fx_note(W(i));
     fx_note(M32(c->x[31]));)

/* ---- CDamageManager ------------------------------------------------------------------------------------------- */
static void damage_tests(CPU *c) {
    static uint8_t m[0x20];
    static uint32_t group[2];
    static uint8_t index[8];
    uint64_t table = VAR(0x7fcc60);
    keep(table, 32);
    for (int it = 0; it < 4000; it++) {
        fx_noise(AT(m), sizeof m);
        for (int i = 6; i < 0x10; i++) M8(AT(m) + i) = fx_rnd(5);
        M8(AT(m) + 4) = fx_rnd(2);
        for (int i = 0; i < 8; i++) wf(table + 4 * i, fx_anyf(0.0f, 3.0f));
        unsigned component = fx_rnd(20), door = fx_rnd(6), wheel = fx_rnd(4), light = fx_rnd(4), panel = fx_rnd(8);
        fx_reset_ranges();
        fx_watch(AT(m), sizeof m);
        fx_watch(AT(group), sizeof group), fx_watch(AT(index), sizeof index);
        FX_ARGS(AT(m), component - (it % 16 == 0 ? 40 : 0), AT(group), AT(index));
        FX_TEST(4eaafc, 32);
        FX_ARGS(AT(m), component, 0, 0);
        fx.s[0] = fx_anyf(0.0f, 400.0f), fx.s[1] = fx_anyf(0.0f, 400.0f);
        FX_TEST(4ead0c, 32);
        FX_ARGS(AT(m), light, fx_rnd(8), 0);
        FX_TEST(4eab88, 0); FX_TEST(4eabac, 32);
        FX_ARGS(AT(m), panel, fx_rnd(32), 0);
        FX_TEST(4eabc0, 0); FX_TEST(4eabe4, 32); FX_TEST(4eaca8, 32);
        FX_ARGS(AT(m), wheel, fx_rnd(4), 0);
        FX_TEST(4eabf8, 0); FX_TEST(4eac04, 32); FX_TEST(4eace8, 32);
        FX_ARGS(AT(m), door, fx_rnd(5), 0);
        FX_TEST(4eac10, 0); FX_TEST(4eac38, 32); FX_TEST(4eac60, 32);
        FX_ARGS(AT(m), fx_rnd(600), 0, 0);
        FX_TEST(4eac44, 0); FX_TEST(4eac58, 32); FX_TEST(4eaca0, 32);
        FX_TEST(4eab78, 0); FX_TEST(4eae98, 0);
    }
}

/* ---- CCullZones ----------------------------------------------------------------------------------------------- */
static void zone_box(uint64_t z) {
    for (int i = 0; i < 3; i++) {
        int low = (int)fx_rnd(50) - 30, high = low + (int)fx_rnd(40);
        M16(z + 4 * i) = (uint16_t)low, M16(z + 4 * i + 2) = (uint16_t)high;
    }
    M16(z + 12) = (uint16_t)(rand() & rand()), M16(z + 14) = (uint16_t)((int)fx_rnd(12) - 3);
    if (fx_rnd(4) == 0) M16(z + 12) |= 0x80;
}
static void fill_pool(int k, uint8_t *entries, int count) {
    pools[k].entries = AT(entries), pools[k].flags = AT(pool_flags[k]);
    pools[k].size = fx_rnd(count + 1);
    for (int i = 0; i < 16; i++) pool_flags[k][i] = fx_rnd(3) == 0 ? 0x80 : (uint8_t)fx_rnd(64);
}
static void zone_tests(CPU *c) {
    static const uint32_t words[] = { 0x7fc8a0, 0x7fc8b0, 0x7fc8b8, 0x7fc8c0, 0x7fc8d8 };
    static const uint32_t flags[] = { 0x4b8964, 0x4b8978, 0x4b898c, 0x4b89a0, 0x4b89b4, 0x4b89c8, 0x4b89dc, 0x4b89f0,
                                      0x4b8a04, 0x4b8a18, 0x4b8a2c };
    static float pos[4];
    static int32_t drop_out[2];
    uint64_t count = VAR(0x7fc8a0), list = VAR(0x7fc8a8), camera = VAR(0x7f9190), frame = VAR(0x7f96c0);
    uint64_t invisible = VAR(0x7fc8c8), beach = VAR(0x7fc8d0);
    for (int i = 0; i < 5; i++) keep(VAR(words[i]), 4);
    keep(list, 8), keep(invisible, 1), keep(beach, 1), keep(frame, 4);
    keep(VAR(0x7f9ee8), 8), keep(VAR(0x7f9ef0), 8), keep(VAR(0x7f9720), 8);
    M64(VAR(0x7f9ee8)) = AT(&pools[0]), M64(VAR(0x7f9ef0)) = AT(&pools[1]), M64(VAR(0x7f9720)) = AT(&pools[2]);
    for (int it = 0; it < 3000; it++) {
        for (int i = 0; i < 40; i++) zone_box(AT(zones) + 16 * i);
        M32(count) = fx_rnd(33), M64(list) = AT(zones);
        M32(VAR(0x7fc8b0)) = fx_rnd(10), M32(VAR(0x7fc8d8)) = fx_rnd(100);
        M32(VAR(0x7fc8b8)) = (uint32_t)rand() & (uint32_t)rand(), M32(VAR(0x7fc8c0)) = (uint32_t)rand() & (uint32_t)rand();
        M8(invisible) = fx_rnd(2), M8(beach) = fx_rnd(2);
        M32(frame) = it & 1 ? fx_rnd(1000) : (fx_rnd(100) * 8 + 2 * (1 + fx_rnd(3)));
        for (int i = 0; i < 4; i++) wf(camera + 0x30 + 4 * i, fx_rnd(3) ? fx_anyf(-25.0f, 25.0f) : fx_anyf(-2000.0f, 2000.0f));
        M8(camera + 0x78) = fx_rnd(2);
        fill_pool(0, building_entries, NBUILDINGS), fill_pool(1, treadable_entries, NBUILDINGS);
        fill_pool(2, vehicle_entries, NVEHICLES);
        for (int i = 0; i < NBUILDINGS; i++) {
            M64(AT(building_entries) + 0x90 * i + 0x58) = ((uint64_t)rand() << 32) ^ (uint64_t)rand();
            M64(AT(treadable_entries) + 0x90 * i + 0x58) = ((uint64_t)rand() << 32) ^ (uint64_t)rand();
        }
        for (int i = 0; i < NVEHICLES; i++) {
            uint64_t v = AT(vehicle_entries) + 0x7b0 * i;
            M64(v + 0x58) = ((uint64_t)rand() << 32) ^ (uint64_t)rand();
            M32(v + 0x3a8) = 1 + fx_rnd(3), M8(v + 0x3c4) = fx_rnd(2);
        }
        for (int i = 0; i < 3; i++) pos[i] = fx_anyf(-30.0f, 30.0f);
        fx_reset_ranges();
        for (int i = 0; i < 5; i++) fx_watch(VAR(words[i]), 4);
        fx_watch(list, 8), fx_watch(invisible, 1), fx_watch(beach, 1);
        fx_watch(AT(zones), sizeof zones), fx_watch(AT(drop_out), sizeof drop_out);
        fx_watch(AT(building_entries), sizeof building_entries);
        fx_watch(AT(treadable_entries), sizeof treadable_entries);
        for (int i = 0; i < NVEHICLES; i++) fx_watch(AT(vehicle_entries) + 0x7b0 * i + 0x58, 8);
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(4b7c10, 0);
        FX_TEST(4b85f4, 0);
        FX_TEST(4b8728, 64);
        FX_ARGS(AT(pos), it & 1 ? AT(drop_out) : 0, 0, 0);
        FX_TEST(4b837c, 32);
        FX_ARGS(fx_rnd(2), 0, 0, 0);
        FX_TEST(4b8494, 0);
        for (int k = 0; k < 11; k++) {
            FX_ARGS(0, 0, 0, 0);
            switch (flags[k]) {
            case 0x4b8964: FX_TEST(4b8964, 32); break;
            case 0x4b8978: FX_TEST(4b8978, 32); break;
            case 0x4b898c: FX_TEST(4b898c, 32); break;
            case 0x4b89a0: FX_TEST(4b89a0, 32); break;
            case 0x4b89b4: FX_TEST(4b89b4, 32); break;
            case 0x4b89c8: FX_TEST(4b89c8, 32); break;
            case 0x4b89dc: FX_TEST(4b89dc, 32); break;
            case 0x4b89f0: FX_TEST(4b89f0, 32); break;
            case 0x4b8a04: FX_TEST(4b8a04, 32); break;
            case 0x4b8a18: FX_TEST(4b8a18, 32); break;
            default: FX_TEST(4b8a2c, 32); break;
            }
        }
        FX_ARGS(0x1234, 0, 0, 0);
        FX_TEST(4b8af0, 32);
        FX_ARGS(0, fx_rnd(65536), fx_rnd(65536), 0);
        for (int i = 0; i < 6; i++) fx.s[i] = fx_anyf(-40000.0f, 40000.0f);
        M32(count) = fx_rnd(39);
        FX_TEST(4b8830, 0);
        FX_ARGS(fx_rnd(40), it % 3 ? AT(zones) : 0, 0, 0);
        FX_TEST(4b7ba0, 0);
    }
}

/* ---- CWanted -------------------------------------------------------------------------------------------------- */
static void wanted_case(CPU *c, int it) {
    uint64_t w = AT(wanted), time = VAR(0x7f9208);
    uint32_t now = 100000 + fx_rnd(100000);
    M32(time) = now;
    M32(VAR(0x7f9f00)) = fx_rnd(7), M32(VAR(0x7f9f08)) = fx_rnd(3) ? 100000 : fx_rnd(8000);
    M16(VAR(0x7fa818)) = fx_rnd(3);
    fx_noise(w, sizeof wanted);
    M32(w) = fx_rnd(9000), M32(w + 4) = fx_rnd(2) ? 0 : fx_rnd(3000);
    M32(w + 8) = now - fx_rnd(2500), M32(w + 0x10) = now - fx_rnd(40000);
    wf(w + 0x14, fx_anyf(0.0f, 3.0f));
    M8(w + 0x18) = fx_rnd(11), M8(w + 0x1e) = rand() & rand();
    M32(w + 0x20) = fx_rnd(7), M32(w + 0x24) = fx_rnd(7);
    for (int k = 0; k < 16; k++) {
        uint64_t crime = w + 0x28 + 0x28 * k;
        M32(crime) = fx_rnd(3) == 0 ? 0 : fx_rnd(22);
        M64(crime + 8) = fx_rnd(4);
        M32(crime + 0x10) = now - (fx_rnd(2) ? fx_rnd(1200) : fx_rnd(20000));
        M8(crime + 0x24) = fx_rnd(2), M8(crime + 0x25) = fx_rnd(2);
    }
    for (int k = 0; k < 10; k++) {
        M64(w + 0x2a8 + 8 * k) = fx_rnd(3) == 0 ? AT(cops[k]) : 0;
        M32(AT(cops[k]) + 0x3dc) = fx_rnd(4) == 0 ? 0x36 + fx_rnd(2) : fx_rnd(100);
    }
    fill_pool(0, ped_entries, NPEDS), fill_pool(1, vehicle_entries, NVEHICLES);
    for (int i = 0; i < NPEDS; i++) {
        uint64_t p = AT(ped_entries) + 0xdc0 * i;
        M16(p + 0x7c) = fx_rnd(it % 3 ? 9 : 2);
        for (int k = 0; k < 3; k++) wf(p + 0x40 + 4 * k, fx_anyf(-30.0f, 30.0f));
    }
    for (int i = 0; i < NVEHICLES; i++) {
        uint64_t v = AT(vehicle_entries) + 0x7b0 * i;
        M8(v + 0x2cd) = rand() & rand();
        M16(v + 0x7c) = 0x98 + fx_rnd(0x38);
        M64(v + 0x58) = fx_rnd(16) << 5;
        for (int k = 0; k < 3; k++) wf(v + 0x40 + 4 * k, fx_anyf(-30.0f, 30.0f));
    }
    fake_vehicle = fx_rnd(3) ? 0 : AT(vehicle_entries) + 0x7b0 * fx_rnd(NVEHICLES);

    fx_reset_ranges();
    fx_watch(w, sizeof wanted);
    fx_watch(VAR(0x7f9f00), 4), fx_watch(VAR(0x7f9f08), 4);
    fx_watch(VAR(0x7fa3a8), 4), fx_watch(VAR(0x7fa3b0), 4);
    for (int k = 0; k < 10; k++) fx_watch(AT(cops[k]) + 0x270, 8), fx_watch(AT(cops[k]) + 0x3dc, 8),
                                 fx_watch(AT(cops[k]) + 0x934, 0x30);
}
static void wanted_tests(CPU *c) {
    static float pos[4];
    uint64_t w = AT(wanted);
    keep(VAR(0x7f9208), 4), keep(VAR(0x7f9f00), 4), keep(VAR(0x7f9f08), 4), keep(VAR(0x7fa818), 2);
    keep(VAR(0x7fa3a8), 4), keep(VAR(0x7fa3b0), 4), keep(VAR(0x7f9a38), 8), keep(VAR(0x7f9720), 8);
    M64(VAR(0x7f9a38)) = AT(&pools[0]), M64(VAR(0x7f9720)) = AT(&pools[1]);
    for (int it = 0; it < 6000; it++) {
        wanted_case(c, it);
        for (int i = 0; i < 4; i++) pos[i] = fx_anyf(-30.0f, 30.0f);
        uint32_t crime = fx_rnd(22), id = fx_rnd(4), level = fx_rnd(10) - (fx_rnd(8) == 0 ? 3 : 0);
        FX_ARGS(w, 0, 0, 0);
        switch (it % 12) {
        case 0: FX_TEST(371434, 0); break;
        case 1: FX_ARGS(AT(pos), 0, 0, 0); fx.s[0] = fx_anyf(0.0f, 50.0f); FX_TEST(371878, 32); break;
        case 2: FX_TEST(371a50, 0); FX_TEST(371bbc, 0); break;
        case 3: FX_ARGS(w, crime, id, AT(pos)); fx.x[4] = fx_rnd(2), fx.x[5] = fx_rnd(2); FX_TEST(371c88, 32); break;
        case 4: FX_ARGS(w, crime, AT(pos), id); fx.x[4] = fx_rnd(2); FX_TEST(371c70, 32); FX_TEST(372050, 0); break;
        case 5: FX_ARGS(w, crime, AT(pos), fx_rnd(2)); FX_TEST(3720b8, 0); break;
        case 6: FX_ARGS(w, level, 0, 0); FX_TEST(3723ec, 0); break;
        case 7: FX_ARGS(w, level, 0, 0); FX_TEST(37260c, 0); break;
        case 8: FX_ARGS(w, level, 0, 0); FX_TEST(3727ec, 0); FX_ARGS(level, 0, 0, 0); FX_TEST(3727bc, 0); break;
        case 9: FX_TEST(3712b8, 0); FX_TEST(3713b0, 0); break;
        case 10: FX_ARGS(w, fx_rnd(5) ? AT(cops[fx_rnd(10)]) : 0, 0, 0); FX_TEST(3728dc, 0); break;
        default:
            FX_TEST(3711f8, 0); FX_TEST(371274, 0); FX_TEST(372844, 32); FX_TEST(372854, 32);
            FX_TEST(372874, 32); FX_TEST(372894, 32); FX_TEST(3728b4, 32);
            break;
        }
    }
}

/* ---- CWeather ------------------------------------------------------------------------------------------------- */
static const uint32_t weather_words[] = { 0x7fc790, 0x7fc798, 0x7fc7c0, 0x7fc818, 0x7fc820, 0x7fc7a0, 0x7f9278,
                                          0x7f9230, 0x7fb580, 0x7fb960, 0x7fb968, 0x7fb980, 0x7fc800, 0x7fbaa8,
                                          0x7f9238, 0x7fc810, 0x7fb500, 0x7fc828, 0x7fc7f8, 0x7fa6f8, 0x7fc858,
                                          0x7fc860, 0x7fc878, 0x7fc830, 0x7f9220, 0x7fc7d0 };
static const uint32_t weather_halves[] = { 0x7fa6e8, 0x7fa6f0, 0x7fc788, 0x7fc850, 0x7fc868 };
static const uint32_t weather_bytes[] = { 0x7fc7b0, 0x7fc7b8, 0x7fa788, 0x7fc870, 0x7f9010, 0x7f9498 };
#define COUNT_OF(a) ((int)(sizeof(a) / sizeof *(a)))

static void weather_case(void) {
    uint64_t camera = VAR(0x7f9190), time = VAR(0x7f9208);
    for (int i = 0; i < COUNT_OF(weather_words); i++) M32(VAR(weather_words[i])) = bits_of(fx_anyf(0.0f, 2.0f));
    uint32_t now = 100000 + fx_rnd(100000);
    M32(time) = now;
    M32(VAR(0x7fc798)) = fx_rnd(3) ? now - fx_rnd(2000) + 500 : 0;
    M32(VAR(0x7fc7c0)) = fx_rnd(30);
    M32(VAR(0x7fc818)) = now - fx_rnd(100);
    M32(VAR(0x7f96c0)) = fx_rnd(2) ? fx_rnd(1000) * 10 : fx_rnd(1000) * 8;
    M32(VAR(0x7fc820)) = M32(VAR(0x7f96c0)) - fx_rnd(40);
    M32(VAR(0x7fc790)) = fx_rnd(64);
    M32(VAR(0x7fc828)) = (int)fx_rnd(900) - 3;
    M32(VAR(0x7fc830)) = fx_rnd(4);
    M32(VAR(0x7f9220)) = fx_rnd(4) == 0;
    M32(VAR(0x7fc7a0)) = fx_rnd(100);
    M32(VAR(0x7fc7d0)) = (uint32_t)rand() ^ (uint32_t)rand() << 16;
    wf(VAR(0x7f9230), fx_rnd(3) ? fx_anyf(0.0f, 1.0f) : 0.0f);
    wf(VAR(0x7fb580), fx_rnd(3) ? fx_anyf(0.0f, 1.0f) : 0.0f);
    wf(VAR(0x7f9238), fx_anyf(0.0f, 1.6f));
    wf(VAR(0x7fa6f8), fx_anyf(0.0f, 1.0f));
    M8(VAR(0x7f9790)) = fx_rnd(60), M8(VAR(0x7f9788)) = fx_rnd(60), M8(VAR(0x7f9770)) = fx_rnd(24);
    M16(VAR(0x7fa6e8)) = fx_rnd(3) ? fx_rnd(8) : 2, M16(VAR(0x7fa6f0)) = fx_rnd(3) ? fx_rnd(8) : 2;
    M16(VAR(0x7fc788)) = fx_rnd(3) ? 0xffff : fx_rnd(8);
    M16(VAR(0x7fc850)) = fx_rnd(8), M16(VAR(0x7fc868)) = fx_rnd(8);
    for (int i = 0; i < 64; i++) M16(VAR(0x7fc7a8) + 2 * i) = fx_rnd(8);
    for (int i = 0; i < 8; i++) wf(VAR(0x7fc808) + 4 * i, fx_anyf(0.0f, 2.0f));
    for (int i = 0; i < COUNT_OF(weather_bytes); i++) M8(VAR(weather_bytes[i])) = fx_rnd(4) == 0;
    M8(VAR(0x7fc7c8) + 0x3d) = fx_rnd(2);
    for (int i = 0; i < 4; i++) M32(VAR(0x7fc7d8 + 8 * i) + 0x4c) = fx_rnd(256);
    M8(G_BASE + 0x9bedf0) = fx_rnd(2), M8(G_BASE + 0x9c1374) = fx_rnd(2);
    M32(VAR(0x7fc8c0)) = fx_rnd(6) == 0 ? 8 : 0, M32(VAR(0x7fc8b8)) = fx_rnd(6) == 0 ? 8 : 0;

    M32(AT(cycle) + 0x2bd8) = fx_rnd(8);
    for (int i = 0; i < 8; i++) wf(AT(cycle) + 16 * i + 8, fx_anyf(-0.5f, 0.5f));
    wf(AT(cycle) + 0x2be8, fx_rnd(4) ? 0.0f : fx_anyf(-1.0f, 1.0f));

    for (int i = 0; i < 4; i++) wf(camera + 0x30 + 4 * i, fx_anyf(-500.0f, 500.0f));
    wf(camera + 0x160, fx_anyf(-7.0f, 7.0f));
    M64(camera + 0xae8) = fx_rnd(2) ? AT(focus) : 0;
    for (int i = 0; i < 4; i++) wf(AT(focus) + 0x40 + 4 * i, fx_anyf(-500.0f, 500.0f));
    M8(camera + 0x8f) = 0, M16(camera + 0x1bc) = fx_rnd(2) ? 0x10 : 4, M32(camera + 0x1d8) = fx_rnd(4);
    fake_vehicle = fx_rnd(3) ? 0 : AT(vehicle_entries);
    M64(AT(vehicle_entries) + 0x188) = AT(handling);
    M8(AT(handling) + 0xcd) = fx_rnd(2) ? 0x20 : 0;
    M8(AT(vehicle_entries) + 0x242) = fx_rnd(2), M8(AT(vehicle_entries) + 0x243) = fx_rnd(2);

    fx_reset_ranges();
    for (int i = 0; i < COUNT_OF(weather_words); i++) fx_watch(VAR(weather_words[i]), 4);
    for (int i = 0; i < COUNT_OF(weather_halves); i++) fx_watch(VAR(weather_halves[i]), 2);
    for (int i = 0; i < COUNT_OF(weather_bytes); i++) fx_watch(VAR(weather_bytes[i]), 1);
    fx_watch(VAR(0x7fa790), 16);
    fx_watch(G_BASE + 0x9bedf0, 1), fx_watch(G_BASE + 0x9c1374, 1);
}
static void weather_tests(CPU *c) {
    static const uint32_t tables[] = { 0x7f96b8, 0x7f96b0 };
    uint64_t camera = VAR(0x7f9190);
    for (int i = 0; i < COUNT_OF(weather_words); i++) keep(VAR(weather_words[i]), 4);
    for (int i = 0; i < COUNT_OF(weather_halves); i++) keep(VAR(weather_halves[i]), 2);
    for (int i = 0; i < COUNT_OF(weather_bytes); i++) keep(VAR(weather_bytes[i]), 1);
    keep(VAR(0x7fa790), 16), keep(G_BASE + 0x9bedf0, 1), keep(G_BASE + 0x9c1374, 1);
    keep(VAR(0x7f9208), 4), keep(VAR(0x7f96c0), 4), keep(VAR(0x7f9790), 1), keep(VAR(0x7f9788), 1), keep(VAR(0x7f9770), 1);
    keep(VAR(0x7fc7a8), 128), keep(VAR(0x7fc808), 32), keep(VAR(0x7fc7c8) + 0x3d, 1);
    for (int i = 0; i < 4; i++) keep(VAR(0x7fc7d8 + 8 * i) + 0x4c, 4);
    keep(VAR(0x7fc8b8), 4), keep(VAR(0x7fc8c0), 4);
    keep(VAR(0x7f90a0), 8);
    keep(camera + 0x30, 16), keep(camera + 0x8f, 1), keep(camera + 0x160, 4), keep(camera + 0x1bc, 2);
    keep(camera + 0x1d8, 4), keep(camera + 0xae8, 8);
    for (int k = 0; k < 2; k++) keep(VAR(tables[k]), 0x1000);
    M64(VAR(0x7f90a0)) = AT(cycle); /* pTimeCycle */
    for (int i = 0; i < 1024; i++)
        wf(VAR(tables[0]) + 4 * i, fx_anyf(-1.0f, 1.0f)), wf(VAR(tables[1]) + 4 * i, fx_anyf(-1.0f, 1.0f));

    /* the debug keys of the second pad */
    CPU t = *c;
    t.x[0] = 1;
    extern void G_343870(CPU *);
    G_343870(&t);
    uint64_t pad = t.x[0];
    keep(pad, 0x100);

    for (int it = 0; it < 6000; it++) {
        weather_case();
        M16(pad + 0x30) = fx_rnd(3) == 0, M16(pad + 0x64) = fx_rnd(4) == 0, M8(pad + 0xdd) = fx_rnd(3) == 0;
        M16(pad + 0x2a) = fx_rnd(2), M16(pad + 0x5e) = fx_rnd(4) == 0;
        FX_ARGS(fx_rnd(8), 0, 0, 0);
        switch (it % 10) {
        case 0:
        case 1:
        case 2: FX_TEST(4b5a40, 0); break;
        case 3: FX_TEST(4b62a4, 0); break;
        case 4: FX_TEST(4b6774, 0); break;
        case 5: FX_TEST(4b699c, 0); break;
        case 6: FX_TEST(4b65e0, 0); break;
        case 7: FX_TEST(4b6b9c, 0); break;
        case 8: FX_TEST(4b5988, 0); break;
        default:
            FX_TEST(4b758c, 0); FX_TEST(4b7618, 0); FX_TEST(4b6728, 0); FX_TEST(4b6738, 0); FX_TEST(4b6760, 0);
            FX_TEST(4b65dc, 0);
            break;
        }
    }
}

void porttest_game(CPU *c) {
    on = 1;
    damage_tests(c);
    put_back();
    zone_tests(c);
    put_back();
    wanted_tests(c);
    put_back();
    weather_tests(c);
    put_back();
    on = 0;
    rt_log("porttest: game done, %d mismatches so far\n", fx.failures);
}
