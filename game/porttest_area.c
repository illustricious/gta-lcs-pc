/* CWorld: what acts on an area (fire, gas, clearing, calling off a chase), fallen peds and cars, the detonator and the
 * ground height (LCS_PORT_TEST=1). */
#include "porttest_fx.h"

#define AT(p) ((uint64_t)(uintptr_t)(p))
#define VAR(slot) M64(G_BASE + (slot))
#define COUNT_OF(a) (int)(sizeof(a) / sizeof(a[0]))
#define W(n) ((uint32_t)c->x[n])
#define S(n) (*(uint32_t *)&c->v[n].f[0])

FAKE(3c78e8, fx_note(W(0)); c->x[0] = fx_next() % 4 == 0;)          /* CGarages::IsModelIndexADoor */
FAKE(464a98, fx_note(c->x[0]);)                                      /* CPopulation::RemovePed */
FAKE(339d28, for (int i = 0; i < 3; i++) fx_note(c->x[i]); fx_note(W(3) & 1); fx_note(W(4) & 1); fx_note(S(0));)
FAKE(452b20, fx_note(c->x[0]); fx_note(c->x[1]); for (int i = 2; i < 5; i++) fx_note(W(i)); fx_note(S(0));)
FAKE(425418, fx_note(c->x[0]); fx_bytes(c->x[1], 8); fx_note(W(2));) /* CPed::SetFlee */
FAKE(40f94c, fx_note(c->x[0]); fx_note(c->x[1]);)                    /* CEntity::AddSteamsFromGround */
FAKE(37c468, fx_note(c->x[0]);)                                      /* CWorld::RepositionOneObject */
FAKE(3571e4, fx_note(c->x[0]);)                                      /* CPtrList::Flush */
FAKE(4f9d94, fx_note(c->x[0]);)                                      /* CVehicle::ExtinguishCarFire */
FAKE(4f7218, fx_note(c->x[0]); c->x[0] = (fx_next() % 4 != 0) | 0x300;) /* CVehicle::CanBeDeleted: only the low byte */
FAKE(415cec, fx_note(c->x[0]);)                                      /* CCopPed::ClearPursuit */
FAKE(41b988, fx_note(c->x[0]);)                                      /* CPed::SetIdle */
FAKE(435ff0, fx_note(c->x[0]); fx_note(W(1));)                       /* CPed::SetObjective */

#define N 12
static uint8_t peds[N][0xdc0], vehicles[N][0x7b0], objects[N][0x270], dummies[N][0x90], marks[4][N];
static uint8_t entities[24][0x100], cols[4][0x60], spheres[4][4 * 0x20], modelinfo[4][0x40], players[2 * 0x1a0], focus;
static uint8_t sectors[100 * 100 * 0x58], paths[0x40], pathnodes[8 * 0x14], found;
static uint64_t pools[4][3], pool_ptrs[4], nodes[256][3], info_ptrs[4], info_table, sector_ptr, paths_ptr, list_head;
static uint64_t vtable[64];
static uint32_t time_ms;
static uint16_t scan_code;
static float area[6], centre[4], point[3];
static int nnodes;

static void v_delete(CPU *c) { fx_note(0x18); fx_note(c->x[0]); }
static void v_teleport(CPU *c) { fx_note(0x68); fx_note(c->x[0]); fx_bytes(c->x[1], 16); }
static void v_forget(CPU *c) { fx_note(0x110); fx_note(c->x[0]); fx_note(c->x[1]); }

/* the searches: their results, the arguments that do not fit in registers, a box and its matrix */
static uint64_t found_list[64], guest_stack[0x1000] __attribute__((aligned(16)));
#define stack_args (guest_stack + 0xc00) /* room below for the frames of the originals */
static uint16_t found_count;
static float low[4], high[4], box[8], matrix[16], at[4];

static float near_of(float v, float r) {
    unsigned k = fx_rnd(8);
    return k == 0 ? v + r : k == 1 ? v - r : v + fx_anyf(-1.5f * r - 1, 1.5f * r + 1);
}

static uint64_t some_entity(void) {
    unsigned k = fx_rnd(3);
    return k == 0 ? AT(peds[fx_rnd(N)]) : k == 1 ? AT(vehicles[fx_rnd(N)]) : AT(entities[fx_rnd(24)]);
}

/* what every entity has: vtable, position, velocity, flags, matrix */
static void fill_entity(uint64_t e) {
    M64(e) = AT(vtable);
    for (int i = 0; i < 12; i++) MF32(e + 0x10 + 4 * i) = fx_anyf(-2, 2);
    MF32(e + 0x40) = near_of(point[0], 30), MF32(e + 0x44) = near_of(point[1], 30);
    MF32(e + 0x48) = fx_rnd(8) == 0 ? -100.0f - fx_anyf(-1, 50) : near_of(point[2], 5);
    MF32(e + 0x4c) = fx_anyf(0, 1);
    M16(e + 0x7c) = fx_rnd(4); /* model: one of the four fake ones */
    /* who created it: 2 is a mission script */
    M8(e + 0x1f4) = fx_rnd(3);
}

static void fill_ped(uint64_t e) {
    fx_noise(e, 0xdc0);
    fill_entity(e);
    M64(e + 0x58) = (M64(e + 0x58) & ~(0xeull | 1ull << 34 | 8ull << 24)) | 6 | (fx_rnd(6) == 0 ? 1ull << 34 : 0);
    M8(e + 0x5b) = fx_rnd(5) == 0 ? 8 : 0;
    M16(e + 0x78) = fx_rnd(3) == 0 ? scan_code : (uint16_t)rand();
    MF32(e + 0x90) = fx_anyf(-1, 1), MF32(e + 0x94) = fx_anyf(-1, 1);
    M8(e + 0x1d8) = fx_rnd(3);
    M32(e + 0x270) = fx_rnd(3) == 0 ? fx_rnd(40) : (uint32_t[]){8, 9, 18}[fx_rnd(3)];
    M64(e + 0x278) = fx_rnd(2) ? AT(peds[0]) : some_entity();
    M64(e + 0x280) = fx_rnd(3) == 0 ? 0 : fx_rnd(2) ? AT(vehicles[0]) : some_entity();
    M64(e + 0x2a0) = fx_rnd(5) == 0 ? AT(peds[0]) : 0;
    M32(e + 0x3dc) = fx_rnd(4) == 0 ? 0x36 + fx_rnd(3) : fx_rnd(64);
    M8(e + 0x618) = fx_rnd(5) == 0;
    M32(e + 0x650) = fx_rnd(3) == 0 ? 0 : fx_rnd(8);
    M64(e + 0x7f8) = fx_rnd(5) == 0 ? AT(entities[0]) : 0;
}

static void fill_vehicle(uint64_t e) {
    fx_noise(e, 0x7b0);
    fill_entity(e);
    uint64_t flags = M64(e + 0x58) & ~(0x1f0ull | 0x8000000ull | 1ull << 34);
    M64(e + 0x58) = flags | (fx_rnd(4) == 0 ? 0x50 : 0x40) | (fx_rnd(5) == 0 ? 0x8000000 : 0) | (fx_rnd(3) ? 0 : 1ull << 21);
    M16(e + 0x78) = fx_rnd(3) == 0 ? scan_code : (uint16_t)rand();
    MF32(e + 0x90) = fx_anyf(-1, 1), MF32(e + 0x94) = fx_anyf(-1, 1);
    M8(e + 0x1c6) = fx_rnd(8);
    M64(e + 0x248) = fx_rnd(3) == 0 ? 0 : AT(peds[fx_rnd(N)]);
    for (int i = 0; i < 8; i++) M64(e + 0x250 + 8 * i) = fx_rnd(3) == 0 ? 0 : AT(peds[fx_rnd(N)]);
    M8(e + 0x290) = fx_rnd(9);
    M8(e + 0x294) = fx_rnd(9);
    M64(e + 0x2b8) = fx_rnd(4) == 0 ? AT(entities[0]) : 0;
    M8(e + 0x2cc) = fx_rnd(4);
    M8(e + 0x2cd) = (fx_rnd(4) ? 1 : 0) | (fx_rnd(5) == 0 ? 8 : 0);
    M16(e + 0x2fe) = fx_rnd(4) == 0 ? 0 : fx_rnd(3) == 0 ? 499 + fx_rnd(4) : fx_rnd(800);
    M32(e + 0x3a8) = fx_rnd(4) == 0 ? rand() : 0;
    M16(e + 0x6a5) = (rand() & ~7) | (fx_rnd(3) == 0 ? rand() & 7 : 3);
    M64(e + 0x6a8) = fx_rnd(3) == 0 ? some_entity() : AT(peds[0]);
}

static uint64_t make_list(int most) {
    uint64_t head = 0;
    for (int n = fx_rnd(most + 1); n > 0 && nnodes < COUNT_OF(nodes); n--, nnodes++) {
        nodes[nnodes][0] = some_entity();
        nodes[nnodes][2] = head;
        head = AT(nodes[nnodes]);
    }
    return head;
}

static int sector_at(float v) {
    int s = (int)(v / 40.0f + 50.0f);
    return s < 0 ? 0 : s > 99 ? 99 : s;
}

static void fill(void) {
    static const int lists[] = {0, 8, 0x10, 0x18, 0x20, 0x28, 0x30, 0x38, 0x40, 0x48, 0x50};
    point[0] = fx_anyf(-2100, 2100), point[1] = fx_anyf(-2100, 2100), point[2] = fx_anyf(-50, 200);
    scan_code = fx_rnd(12) == 0 ? 0xffff : rand();
    time_ms = (uint32_t)rand() * 3u;
    focus = fx_rnd(2);
    M64(AT(players) + 0x1a0 * focus) = AT(peds[0]);
    for (int i = 0; i < N; i++) {
        fill_ped(AT(peds[i]));
        fill_vehicle(AT(vehicles[i]));
        fx_noise(AT(objects[i]), 0x270), fill_entity(AT(objects[i]));
        fx_noise(AT(dummies[i]), 0x90), fill_entity(AT(dummies[i]));
        for (int p = 0; p < 4; p++) marks[p][i] = fx_rnd(5) == 0 ? 0x80 : 1;
    }
    /* the player, half of the time in a car */
    M32(AT(peds[0]) + 0x650) = 0;
    M64(AT(peds[0]) + 0x610) = AT(vehicles[0]);
    M8(AT(peds[0]) + 0x618) = fx_rnd(2);
    for (int i = 0; i < 24; i++) {
        fx_noise(AT(entities[i]), 0x100), fill_entity(AT(entities[i]));
        M16(AT(entities[i]) + 0x78) = fx_rnd(3) == 0 ? scan_code : (uint16_t)rand();
    }
    for (int p = 0; p < 4; p++) pools[p][2] = fx_rnd(N + 1);
    for (int m = 0; m < 4; m++) {
        M64(AT(modelinfo[m]) + 0x30) = AT(cols[m]);
        info_ptrs[m] = AT(modelinfo[m]);
        M16(AT(cols[m]) + 0x30) = fx_rnd(5);
        M64(AT(cols[m]) + 0x40) = AT(spheres[m]);
        MF32(AT(cols[m]) + 0xc) = fx_anyf(0, 12);
        for (int k = 0; k < 4; k++) {
            for (int j = 0; j < 3; j++) MF32(AT(spheres[m]) + 0x20 * k + 4 * j) = fx_anyf(-3, 3);
            MF32(AT(spheres[m]) + 0x20 * k + 0xc) = fx_anyf(0, 6);
        }
    }
    fx_noise(AT(pathnodes), sizeof pathnodes);
    M64(AT(paths)) = AT(pathnodes);
    /* sector lists: a few everywhere, more around the point */
    memset(sectors, 0, sizeof sectors);
    nnodes = 0;
    int px = sector_at(point[0]), py = sector_at(point[1]);
    for (int i = 0; i < 90; i++) {
        int x = i < 50 ? px - 2 + (int)fx_rnd(5) : (int)fx_rnd(100), y = i < 50 ? py - 2 + (int)fx_rnd(5) : (int)fx_rnd(100);
        if (x < 0 || x > 99 || y < 0 || y > 99) continue;
        M64(AT(sectors) + (y * 100 + x) * 0x58 + lists[fx_rnd(11)]) = make_list(3);
    }
    list_head = make_list(10);
    for (int i = 0; i < 4; i++) centre[i] = i < 3 ? near_of(point[i], 20) : 0;
    for (int i = 0; i < 3; i++) {
        float a = near_of(point[i], 20), b = near_of(point[i], 20);
        area[i] = a < b || fx_rnd(10) == 0 ? a : b, area[i + 3] = a < b ? b : a;
    }
    /* sometimes an entity exactly on an edge */
    if (fx_rnd(2)) { uint64_t e = some_entity(); int i = fx_rnd(3); MF32(e + 0x40 + 4 * i) = area[i + 3 * fx_rnd(2)]; }
    found = 0xaa;
}

static void watch(void) {
    fx_reset_ranges();
    fx_watch(AT(peds), sizeof peds);
    fx_watch(AT(vehicles), sizeof vehicles);
    fx_watch(AT(objects), sizeof objects);
    fx_watch(AT(entities), sizeof entities);
    fx_watch(AT(&scan_code), 2);
    fx_watch(AT(&found), 1);
    fx_watch(AT(found_list), sizeof found_list);
    fx_watch(AT(&found_count), 2);
}

static void floats(float a, float b, float c, float d) { fx.s[0] = a, fx.s[1] = b, fx.s[2] = c, fx.s[3] = d; }

/* x0..x7 of a search, its flags on the guest stack */
#define SEARCH(addr, s0, a0, a1, a2, a3, a4, a5, a6, a7) \
    do { \
        uint64_t args[8] = {(uint64_t)(a0), (uint64_t)(a1), (uint64_t)(a2), (uint64_t)(a3), \
                            (uint64_t)(a4), (uint64_t)(a5), (uint64_t)(a6), (uint64_t)(a7)}; \
        for (int i = 0; i < 8; i++) fx.x[i] = args[i]; \
        fx.s[0] = (s0); \
        watch(); \
        porttest_real = 0x##addr; \
        FX_TEST(addr, 0); \
    } while (0)

#define FLAG (fx_rnd(3) != 0 ? 1 | (rand() << 1) : rand() << 1) /* only bit 0 counts */

static void search(CPU *c) {
    uint64_t sp = c->x[31];
    c->x[31] = AT(stack_args);
    fill();
    for (int i = 0; i < 8; i++) stack_args[i] = FLAG;
    for (int i = 0; i < 3; i++) {
        at[i] = near_of(point[i], 20);
        float a = near_of(point[i], 30), b = near_of(point[i], 30);
        low[i] = a < b ? a : b, high[i] = a < b ? b : a;
        float u = fx_anyf(-30, 30), v = fx_anyf(-30, 30);
        box[i] = u < v ? u : v, box[4 + i] = u < v ? v : u;
    }
    for (int i = 0; i < 16; i++) matrix[i] = fx_rnd(3) == 0 ? (float)(i % 5 == 0) : fx_anyf(-1, 1);
    float r = fx_anyf(0, 60);
    uint64_t most = fx_rnd(4) == 0 ? fx_rnd(3) : 1 + fx_rnd(60), out = fx_rnd(6) == 0 ? 0 : AT(found_list);
    uint32_t model = fx_rnd(5);
    /* sometimes an entity exactly on the edge */
    if (fx_rnd(3) == 0 && nnodes) {
        uint64_t e = nodes[fx_rnd(nnodes)][0];
        MF32(e + 0x40) = (float)(int)at[0] + 3, MF32(e + 0x44) = (float)(int)at[1] + 4, MF32(e + 0x48) = (float)(int)at[2];
        for (int i = 0; i < 3; i++) at[i] = (float)(int)at[i];
        r = 5;
    }
    SEARCH(3790e4, r, AT(at), FLAG, AT(&found_count), most, out, FLAG, FLAG, FLAG);
    SEARCH(379a04, r, model, AT(at), FLAG, AT(&found_count), most, out, FLAG, FLAG);
    SEARCH(37a3a8, r, AT(at), FLAG, AT(&found_count), most, out, FLAG, FLAG, FLAG);
    SEARCH(37a934, 0, AT(low), AT(high), AT(&found_count), most, out, FLAG, FLAG, FLAG);
    SEARCH(37b464, 0, AT(low), AT(high), AT(&found_count), most, out, FLAG, FLAG, FLAG);
    watch();
    for (int i = 0; i < 4; i++) fx.s[i] = i < 2 ? low[i] : high[i - 2];
    porttest_real = 0x37aebc;
    FX_ARGS(AT(box), AT(matrix), AT(at), AT(&found_count));
    fx.x[4] = most, fx.x[5] = out, fx.x[6] = FLAG, fx.x[7] = FLAG;
    FX_TEST(37aebc, 0);
    /* the lists themselves, with a result that already holds something */
    for (int k = 0; k < 4; k++) {
        found_count = fx_rnd(4);
        uint64_t flat = FLAG;
        scan_code++; /* or the search before has seen them all */
        SEARCH(37a80c, r, AT(&list_head), AT(at), flat, AT(&found_count), most, out, 0, 0);
        scan_code++; /* or the search before has seen them all */
        SEARCH(37ad14, 0, AT(&list_head), AT(low), AT(high), AT(&found_count), most, out, 0, 0);
        scan_code++; /* or the search before has seen them all */
        SEARCH(37b7e0, 0, AT(&list_head), AT(low), AT(high), AT(&found_count), most, out, FLAG, FLAG);
        scan_code++; /* or the search before has seen them all */
        SEARCH(37b2bc, 0, AT(&list_head), AT(box), AT(matrix), AT(at), AT(&found_count), most, out, 0);
    }
    SEARCH(379a00, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    SEARCH(37bc98, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    SEARCH(37d59c, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    SEARCH(37d5a0, 0, AT(&list_head), 0, 0, 0, 0, 0, 0, 0);
    SEARCH(37e8a0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    SEARCH(37e8a4, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    /* a deleted entity that some still point at */
    uint64_t gone = some_entity();
    for (int i = 0; i < N; i++)
        if (fx_rnd(3) == 0) M64(AT(peds[i]) + 0x5d8) = gone;
    SEARCH(37bc9c, 0, gone, 0, 0, 0, 0, 0, 0, 0);
    c->x[31] = sp;
}

void porttest_area(CPU *c) {
    static const uint32_t slots[] = {0x7f9a38, 0x7f9720, 0x7f9a40, 0x7f9830, 0x7f9838, 0x7f9e10,
                                     0x7f9338, 0x7f9208, 0x7f8fb0, 0x7f9118, 0x7f9120};
    uint64_t values[COUNT_OF(slots)], old[COUNT_OF(slots)];
    uint64_t arrays[4] = {AT(peds), AT(vehicles), AT(objects), AT(dummies)};
    sector_ptr = AT(sectors), paths_ptr = AT(paths), info_table = AT(info_ptrs);
    for (int p = 0; p < 4; p++) pools[p][0] = arrays[p], pools[p][1] = AT(marks[p]), pool_ptrs[p] = AT(pools[p]);
    for (int p = 0; p < 4; p++) values[p] = AT(&pool_ptrs[p]);
    values[4] = AT(&sector_ptr), values[5] = AT(&scan_code), values[6] = AT(&paths_ptr), values[7] = AT(&time_ms);
    values[8] = AT(&info_table), values[9] = AT(&focus), values[10] = AT(players);
    for (int i = 0; i < COUNT_OF(slots); i++) old[i] = VAR(slots[i]), VAR(slots[i]) = values[i];
    vtable[3] = rt_thunk(v_delete, "area_delete");
    vtable[13] = rt_thunk(v_teleport, "area_teleport");
    vtable[34] = rt_thunk(v_forget, "area_forget");
    int before = fx.failures;
    porttest_area_active = 1;

#define RUN(addr, bits, a0, a1) \
    do { watch(); porttest_real = 0x##addr; FX_ARGS(a0, a1, 0, 0); FX_TEST(addr, bits); } while (0)
    for (int it = 0; it < 1500; it++) {
        fill();
        RUN(376384, 32, some_entity(), 0);
        RUN(378a3c, 0, some_entity(), 0);
        RUN(378abc, 0, 0, 0);
        fill();
        RUN(378ca0, 0, 0, 0);
        floats(point[0], point[1], point[2], fx_anyf(0, 40));
        RUN(37be18, 0, some_entity(), 0);
        RUN(37bf7c, 0, some_entity(), 0);
        RUN(37c11c, 0, some_entity(), 0);
        RUN(37c270, 0, 0, 0);
        RUN(37c3f4, 0, 0, 0);
        RUN(37c848, 0, fx_rnd(8) == 0 ? 0 : AT(peds[0]), 0);
        floats(fx_anyf(0, 40), 0, 0, 0);
        if (fx_rnd(4) == 0) { /* a car exactly on the radius: a 3-4-5 triangle of whole numbers */
            uint64_t car = AT(vehicles[1]);
            for (int i = 0; i < 3; i++) MF32(car + 0x40 + 4 * i) = (float)(int)point[i];
            centre[0] = MF32(car + 0x40) + 3, centre[1] = MF32(car + 0x44) + 4, centre[2] = MF32(car + 0x48);
            fx.s[0] = 5;
        }
        RUN(37daf4, 0, AT(centre), 0);
        for (int i = 0; i < 6; i++) fx.s[i] = area[i];
        RUN(37dbb8, 0, 0, 0);
        fill();
        for (int i = 0; i < 6; i++) fx.s[i] = area[i];
        RUN(37dd44, 0, 0, 0);
        fill();
        floats(area[0], area[1], area[3], area[4]);
        for (int i = 4; i < 8; i++) fx.s[i] = fx.s[i - 4] + (i < 6 ? -20.0f : 20.0f);
        RUN(37e188, 0, AT(&list_head), 0);
        fill();
        floats(area[0], area[1], area[3], area[4]);
        RUN(37e414, 0, AT(&list_head), 0);
        floats(area[0], area[1], area[3], area[4]);
        RUN(37ded0, 0, 0, 0);
        floats(point[0], point[1], point[2], 0);
        RUN(37b9c8, -32, 0, 0);
        RUN(37ba70, -32, fx_rnd(4) ? AT(&found) : 0, 0);
        RUN(37bb30, -32, fx_rnd(4) ? AT(&found) : 0, 0);
        RUN(37bbf0, -32, 0, 0);
        search(c);
        if (it % 50 == 0) { /* these walk every sector */
            RUN(37c334, 0, 0, 0);
            RUN(37d468, 0, 0, 0);
        }
    }
    porttest_real = 0;
    porttest_area_active = 0;
    for (int i = 0; i < COUNT_OF(slots); i++) VAR(slots[i]) = old[i];
    rt_log("porttest: world areas done, %d mismatches\n", fx.failures - before);
}
