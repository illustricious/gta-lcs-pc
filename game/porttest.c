/* LCS_PORT_TEST=1 together with LCS_RS_VERIFY=1: feed random records to Rust ports that a scripted session does not
 * reach (animation playback), once at start-up. Each call goes through the port, which runs the recompiled original on
 * the same memory and counts any difference ("engine: verified ..." in the log). Paths that call back into the game
 * (key frame lookup, delete, callbacks) are left out. */
#include <math.h>
#include "rt.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define G_BASE 0x200000000ull

static uint8_t assoc[0x60], other[0x60], hier[0x30], hier2[0x30], node[0x30], seq[0x10], frames[16 * 16];
static uint8_t nodes[3 * 0x30];

static unsigned rnd(unsigned n) { return (unsigned)((((unsigned)rand() << 15) ^ (unsigned)rand()) % n); }
static float frnd(float lo, float hi) { return lo + (hi - lo) * (float)rnd(100000) / 100000.0f; }
static float pick(float lo, float hi) {
    unsigned k = rnd(12);
    return k == 0 ? 0.0f : k == 1 ? 1.0f : k == 2 ? hi : frnd(lo, hi);
}

static void fill_assoc(uint8_t *a, uint8_t *h) {
    memset(a, 0, 0x60);
    memset(h, 0, 0x30);
    float total = frnd(0.1f, 3.0f);
    MF32((uint64_t)h + 0x24) = total;
    M16((uint64_t)a + 0x10) = (uint16_t)(rnd(64) & ~4u);
    MF32((uint64_t)a + 0x14) = pick(0.0f, 0.2f);
    MF32((uint64_t)a + 0x18) = pick(-0.5f, 1.5f);
    M32((uint64_t)a + 0x20) = rnd(4);
    M64((uint64_t)a + 0x28) = (uint64_t)nodes; /* all without a sequence */
    M64((uint64_t)a + 0x30) = (uint64_t)h;
    MF32((uint64_t)a + 0x38) = pick(-8.0f, 8.0f);
    MF32((uint64_t)a + 0x3c) = rnd(8) == 0 ? total : pick(0.0f, total * 3.0f);
    MF32((uint64_t)a + 0x40) = pick(-1.0f, 3.0f) + 0.01f;
    M32((uint64_t)a + 0x48) = 0;
}

static void call(CPU *c, uint64_t entry, uint64_t x0, uint64_t x1, float s0, float s1) {
    CPU keep = *c;
    c->x[0] = x0;
    c->x[1] = x1;
    c->v[0].f[0] = s0;
    c->v[1].f[0] = s1;
    rt_call(c, G_BASE + entry);
    *c = keep;
}

static void callx(CPU *c, uint64_t entry, uint64_t x0, uint64_t x1, uint64_t x2, uint64_t x3, uint64_t x4, uint64_t x8, float s0) {
    CPU keep = *c;
    c->x[0] = x0;
    c->x[1] = x1;
    c->x[2] = x2;
    c->x[3] = x3;
    c->x[4] = x4;
    c->x[8] = x8;
    c->v[0].f[0] = s0;
    rt_call(c, G_BASE + entry);
    *c = keep;
}

static void callv(CPU *c, uint64_t entry, const uint64_t *x, int n, float s0) {
    CPU keep = *c;
    for (int i = 0; i < n; i++) c->x[i] = x[i];
    c->v[0].f[0] = s0;
    rt_call(c, G_BASE + entry);
    *c = keep;
}

/* CWorld::ProcessLineOfSight: passed through, except while the gravity test fakes its answer (the world is not loaded
 * at start-up, so no real probe could hit anything) */
extern void G_3749dc_orig(CPU *c);
static int los_fake, los_hit;
static float los_normal[3];
void G_3749dc(CPU *c) {
    if (!los_fake) { G_3749dc_orig(c); return; }
    /* the answer depends on the arguments, so that a wrong end point, flag or initial col point shows up */
    const float *from = (const float *)c->x[0], *to = (const float *)c->x[1];
    float *col = (float *)c->x[2];
    int bad = (c->x[4] & 0xff) != 1 || ((c->x[5] | c->x[6] | c->x[7]) & 0xff) != 0;
    for (int k = 0; k < 5; k++) bad |= M8(c->x[31] + 8 * k) != 0;
    float off = col[3] + col[8] - 2.0f + (float)bad;
    if (los_hit)
        for (int k = 0; k < 3; k++) col[5 + k] = los_normal[k] + 0.1f * (to[k] - from[k]) + off;
    c->x[0] = (uint64_t)los_hit;
}

/* CPhysical::ProcessCollision (engine/src/physics6.rs): its callees are replaced while the test runs. Each call is folded
 * into a trace with the state of the object, the time step and the scan code at that moment. */
static struct { int on; uint32_t script; int calls, ran[8]; uint64_t trace; uint8_t *obj; } pc;
static uint32_t pc_note(int what, uint64_t arg) {
    uint64_t h = pc.trace ^ (uint64_t)what ^ (arg << 8);
    for (int k = 0; k < 0x800; k += 8) h = (h ^ M64((uint64_t)pc.obj + k)) * 0x100000001b3ull;
    h = (h ^ M32(M64(G_BASE + 0x7f91e8)) ^ ((uint64_t)M16(M64(G_BASE + 0x7f9e10)) << 32)) * 0x100000001b3ull;
    pc.trace = h;
    pc.calls++;
    pc.ran[what]++;
    pc.script = pc.script * 1664525u + 1013904223u;
    return pc.script >> 29; /* 0..7 */
}
extern void G_34a278_orig(CPU *c), G_34c0e4_orig(CPU *c), G_347e48_orig(CPU *c), G_3b75c8_orig(CPU *c);
void G_34a278(CPU *c) {
    if (!pc.on) { G_34a278_orig(c); return; }
    uint64_t p = c->x[0];
    uint32_t r = pc_note(1, c->x[1]);
    /* a real collision moves the entity and changes its speeds: the port must keep or undo exactly what the original does */
    MF32(p + 0x48) += 0.25f * (float)(r & 3);
    MF32(p + 0x90 + 4 * (r % 3)) *= 0.5f;
    MF32(p + 0xa0 + 4 * (r % 3)) += 0.01f;
    if (r == 3) M64(p + 0x58) ^= 0x600;
    c->x[0] = r == 0;
}
void G_34c0e4(CPU *c) {
    if (!pc.on) { G_34c0e4_orig(c); return; }
    c->x[0] = pc_note(2, c->x[1]) < 2;
}
void G_347e48(CPU *c) {
    if (!pc.on) { G_347e48_orig(c); return; }
    pc_note(3, 0);
}
void G_3b75c8(CPU *c) {
    if (!pc.on) { G_3b75c8_orig(c); return; }
    pc_note(4, 0);
}
/* vtable slots 0xa0 and 0xa8: move by the speeds over the current time step */
static void pc_move(CPU *c) {
    uint64_t p = c->x[0];
    pc_note(5, 0);
    float ts = MF32(M64(G_BASE + 0x7f91e8));
    for (int k = 0; k < 3; k++) MF32(p + 0x40 + 4 * k) += ts * MF32(p + 0x90 + 4 * k);
}
static void pc_turn(CPU *c) {
    uint64_t p = c->x[0];
    pc_note(6, 0);
    float ts = MF32(M64(G_BASE + 0x7f91e8));
    for (int k = 0; k < 8; k++) MF32(p + 0x10 + 4 * k) += 0.05f * ts * MF32(p + 0xa0 + 4 * (k % 3));
}

static float pc_speed(void) {
    static const float mags[] = {0.0f, 0.0f, 0.002f, 0.02f, 0.1f, 0.3f, 1.0f, 4.0f};
    return mags[rnd(8)] * frnd(-1.0f, 1.0f);
}

static void process_collision_test(CPU *c) {
    extern void G_348ff8_orig(CPU *);
    static uint8_t obj[0x800], start[0x800], theirs[0x800], rsl[0x40], rsl_theirs[0x40], col[0x40], info[0x40],
        handling[0x100], nodes[3][0x28], vtable[0x100];
    static uint64_t table[4];
    uint64_t tableVar = M64(G_BASE + 0x7f8fb0), keepTable = M64(tableVar);
    uint64_t tsVar = M64(G_BASE + 0x7f91e8), scanVar = M64(G_BASE + 0x7f9e10);
    float keepTs = MF32(tsVar), *ped_scale = (float *)M64(G_BASE + 0x7f9e18), *car_scale = (float *)M64(G_BASE + 0x7f9e20);
    float keepPed = *ped_scale, keepCar = *car_scale;
    uint16_t keepScan = M16(scanVar);
    M64((uint64_t)vtable + 0xa0) = rt_thunk(pc_move, "pc_move");
    M64((uint64_t)vtable + 0xa8) = rt_thunk(pc_turn, "pc_turn");
    M64((uint64_t)info + 0x30) = (uint64_t)col;
    for (int k = 0; k < 4; k++) table[k] = (uint64_t)info;
    M64(tableVar) = (uint64_t)table;
    int bad = 0, rounds = 20000;
    memset(&pc, 0, sizeof pc);
    pc.obj = obj;
    for (int i = 0; i < rounds; i++) {
        memset(obj, 0, sizeof obj);
        M64((uint64_t)obj) = (uint64_t)vtable;
        for (int k = 0x10; k < 0x50; k += 4) MF32((uint64_t)obj + k) = frnd(-1.0f, 1.0f);
        M64((uint64_t)obj + 0x50) = rnd(2) ? (uint64_t)rsl : 0;
        uint64_t flags = ((uint64_t)rnd(1 << 16) << 48) | ((uint64_t)rnd(1 << 16) << 32) | ((uint64_t)rnd(1 << 16) << 16) | rnd(1 << 16);
        static const uint64_t types[] = {2, 4, 4, 4, 6, 6, 8, 8, 0xc};
        static const uint64_t status[] = {0, 0, 0x10, 0x20, 0x30, 0x1f0};
        flags = (flags & ~0x3feull) | types[rnd(9)] | status[rnd(6)] | (rnd(8) ? 0x200 : 0);
        M64((uint64_t)obj + 0x58) = flags;
        for (int k = 0x90; k < 0xd0; k += 4) MF32((uint64_t)obj + k) = pc_speed();
        if (!rnd(5)) for (int k = 0x90; k < 0xac; k += 4) MF32((uint64_t)obj + k) = 0.0f;
        if (!rnd(3)) MF32((uint64_t)obj + 0x98) = 0.0f;
        M16((uint64_t)obj + 0x7c) = (uint16_t)rnd(4);
        MF32((uint64_t)obj + 0x100) = frnd(0.0f, 2.0f);
        int n = (int)rnd(4);
        M64((uint64_t)obj + 0x118) = n ? (uint64_t)nodes[0] : 0;
        for (int k = 0; k < n; k++) {
            M64((uint64_t)nodes[k] + 0x10) = 100 + k;
            M64((uint64_t)nodes[k] + 0x20) = k + 1 < n ? (uint64_t)nodes[k + 1] : 0;
        }
        M16((uint64_t)obj + 0x182) = (uint16_t)(rnd(65536) | (rnd(8) ? 0x200 : 0));
        M64((uint64_t)obj + 0x188) = (uint64_t)handling;
        M64((uint64_t)obj + 0x1c0) = rnd(4);
        M8((uint64_t)obj + 0x1f4) = (uint8_t)(rnd(2) ? 3 : rnd(5));
        M8((uint64_t)obj + 0x201) = (uint8_t)rnd(7);
        M8((uint64_t)obj + 0x2cd) = (uint8_t)rnd(2);
        M16((uint64_t)obj + 0x2d2) = (uint16_t)rnd(65536);
        M32((uint64_t)obj + 0x3a8) = rnd(3) == 0 ? 5 : rnd(2) ? 0 : 3;
        M64((uint64_t)obj + 0x5d8) = rnd(2);
        M32((uint64_t)obj + 0x650) = rnd(2); /* 0: the player */
        M16((uint64_t)handling + 0xce) = (uint16_t)(rnd(2) ? 1 : rnd(16)); /* 1: the appearance that counts 1.5 times */
        for (int k = 0; k < 3; k++) {
            MF32((uint64_t)col + 0x10 + 4 * k) = -frnd(0.1f, 3.0f);
            MF32((uint64_t)col + 0x20 + 4 * k) = frnd(0.1f, 3.0f);
        }
        for (int k = 0; k < 0x40; k += 4) MF32((uint64_t)rsl + k) = frnd(-1.0f, 1.0f);
        float ts = rnd(6) ? frnd(0.2f, 3.0f) : frnd(0.0f, 0.2f);
        *ped_scale = frnd(0.5f, 2.0f);
        *car_scale = frnd(0.5f, 2.0f);
        /* not 0xffff: ClearScanCodes walks the pools, which do not exist yet at start-up */
        uint16_t scan = (uint16_t)rnd(1000);
        uint32_t script = (uint32_t)rnd(1u << 30);
        memcpy(start, obj, sizeof obj);
        uint8_t rsl_start[0x40];
        memcpy(rsl_start, rsl, sizeof rsl);

        uint64_t trace[2];
        uint32_t ts_after[2];
        uint16_t scan_after[2];
        int calls[2];
        for (int side = 0; side < 2; side++) {
            memcpy(obj, start, sizeof obj);
            memcpy(rsl, rsl_start, sizeof rsl);
            MF32(tsVar) = ts;
            M16(scanVar) = scan;
            pc.script = script;
            pc.trace = 0;
            pc.calls = 0;
            pc.on = 1;
            CPU t = *c;
            t.x[0] = (uint64_t)obj;
            if (side == 0) G_348ff8_orig(&t);
            else rt_call(&t, G_BASE + 0x348ff8);
            pc.on = 0;
            trace[side] = pc.trace;
            calls[side] = pc.calls;
            ts_after[side] = M32(tsVar);
            scan_after[side] = M16(scanVar);
            if (side == 0) {
                memcpy(theirs, obj, sizeof obj);
                memcpy(rsl_theirs, rsl, sizeof rsl);
            }
        }
        if (trace[0] != trace[1] || calls[0] != calls[1] || ts_after[0] != ts_after[1] || scan_after[0] != scan_after[1] ||
            memcmp(obj, theirs, sizeof obj) || memcmp(rsl, rsl_theirs, sizeof rsl)) {
            if (bad++ < 5) {
                int at = 0;
                while (at < 0x800 && obj[at] == theirs[at]) at++;
                rt_log("porttest: ProcessCollision differs in round %d (type %d, calls %d/%d, first byte 0x%x)\n", i,
                       (int)(flags & 0xe), calls[0], calls[1], at);
            }
        }
    }
    M64(tableVar) = keepTable;
    MF32(tsVar) = keepTs;
    *ped_scale = keepPed;
    *car_scale = keepCar;
    M16(scanVar) = keepScan;
    rt_log("porttest: ProcessCollision, %d differing of %d rounds (calls: list %d, simple %d, relink %d, wake %d, move %d, turn %d)\n",
           bad, rounds, pc.ran[1], pc.ran[2], pc.ran[3], pc.ran[4], pc.ran[5], pc.ran[6]);
}

/* stands in for the entity's virtual GetBoundRect: four floats stored in the test entity */
static void test_bound_rect(CPU *c) {
    for (int i = 0; i < 4; i++) {
        c->v[i].d[0] = 0;
        c->v[i].f[0] = MF32(c->x[0] + 0x200 + 4 * i);
    }
}

/* stands in for a kind-2 entity's virtual collision notice (vtable slot 0xa0) */
static void test_notice(CPU *c) { (void)c; }

static uint16_t half_of(float f) {
    uint32_t w;
    memcpy(&w, &f, 4);
    uint32_t e = (w >> 23) & 0xff, sign = (w >> 16) & 0x8000;
    if (e < 0x71) return (uint16_t)sign;
    if (e >= 0x8f) return (uint16_t)(sign | 0x7c00);
    return (uint16_t)(sign | ((e - 112) << 10) | ((w & 0x7fffff) >> 13));
}

/* Small pure ports (engine/src/small.rs): CStats conversions, CClock distances, CRange2D, door and sphere tests. */
static float special(void) {
    static const uint32_t bits[] = {0x7fc00000, 0xffc00000, 0x7f800000, 0xff800000, 0x80000000, 0, 0x3f000000, 0xbf000000};
    uint32_t b = bits[rnd(8)];
    float f;
    memcpy(&f, &b, 4);
    return f;
}
static float anyf(float lo, float hi) { return rnd(10) == 0 ? special() : pick(lo, hi); }

static void test_small(CPU *c) {
    static uint8_t range[16], door[16], sa[16], sb[16];
    uint64_t hp = M64(G_BASE + 0x7f9770), mp = M64(G_BASE + 0x7f9788);
    uint8_t keep_h = M8(hp), keep_m = M8(mp);
    static const int edges[] = {0, 1, 58, 59, 60, 61, 118, 119, 120, 121, 179, 180, 3599, 3600, -1, -60, 0x7fffffff, (int)0x80000000};
    for (int i = 0; i < 20000; i++) {
        int n = rnd(4) == 0 ? edges[rnd(sizeof edges / sizeof *edges)] : (int)rnd(8000) - (rnd(8) == 0 ? 4000 : 0);
        call(c, 0x368d28, (uint32_t)n, 0, 0, 0);
        call(c, 0x368d64, (uint32_t)n, 0, 0, 0);
        M8(hp) = (uint8_t)(rnd(8) == 0 ? rnd(256) : rnd(24));
        M8(mp) = (uint8_t)(rnd(8) == 0 ? rnd(256) : rnd(60));
        uint64_t h = rnd(8) == 0 ? rnd(256) : rnd(24), m = rnd(8) == 0 ? rnd(256) : rnd(60);
        if (rnd(4) == 0) h |= (uint64_t)rnd(1000) << 8; /* the upper bits are ignored (uxtb) */
        call(c, 0x32e9ac, h, m, 0, 0);
        call(c, 0x32e9ec, h, m, 0, 0);
        for (int k = 0; k < 4; k++) MF32((uint64_t)range + 4 * k) = anyf(-10.0f, 10.0f);
        call(c, 0x35d8c4, (uint64_t)range, 0, anyf(-12.0f, 12.0f), anyf(-12.0f, 12.0f));
        for (int k = 0; k < 4; k++) MF32((uint64_t)door + 4 * k) = anyf(-2.0f, 2.0f);
        call(c, 0x4eb270, (uint64_t)door, 0, 0, 0);
        call(c, 0x4eb310, (uint64_t)door, 0, 0, 0);
        call(c, 0x4eb40c, (uint64_t)door, 0, 0, 0);
        for (int k = 0; k < 4; k++) {
            MF32((uint64_t)sa + 4 * k) = anyf(-20.0f, 20.0f);
            MF32((uint64_t)sb + 4 * k) = rnd(4) == 0 ? MF32((uint64_t)sa + 4 * k) : anyf(-20.0f, 20.0f);
        }
        call(c, 0x3aaf88, (uint64_t)sa, (uint64_t)sb, 0, 0);
    }
    M8(hp) = keep_h;
    M8(mp) = keep_m;
    rt_log("porttest: 20000 rounds of the small ports done\n");
}

/* CPad getters without bindings (engine/src/padraw.rs): random pad states, both d-pad modes. */
static void test_padraw(CPU *c) {
    static const uint32_t fns[] = {0x343898, 0x3451b4, 0x3451f8, 0x34523c, 0x345280, 0x34545c, 0x345540, 0x345574, 0x3455a8, 0x3455dc, 0x34563c, 0x345660, 0x3456e0, 0x3457dc, 0x34587c, 0x3458a0, 0x345af8, 0x345b34, 0x345ce8, 0x345eac, 0x345ef8, 0x345f3c, 0x345f88, 0x345fe0, 0x3465b4, 0x3465e0, 0x346628, 0x346780, 0x3467f0, 0x34689c, 0x3468e8, 0x346948, 0x3469f8, 0x346a60, 0x346b10, 0x346b78, 0x346c28, 0x346c90, 0x346d40, 0x346e08, 0x346ed4, 0x346f1c, 0x347328, 0x3473a8, 0x347428, 0x347474, 0x3474c0, 0x34750c, 0x45d3f8, 0x45d450};
    static const int16_t edges[] = {0, 0, 0, 1, -1, 5, -5, 6, -6, 15, -15, 16, -16, 20, -20, 21, -21, 25, -25, 26, -26,
                                    127, -127, 255, 32767, -32768};
    uint64_t pads = M64(G_BASE + 0x7f9280), touch = M64(G_BASE + 0x7f9bd8), inv = M64(G_BASE + 0x7f9da8);
    uint64_t scale = M64(G_BASE + 0x7f9da0), clock = M64(G_BASE + 0x7f9208);
    static const uint64_t last[] = {0x855424, 0x855428, 0x85542c, 0x855430, 0x855434, 0x855438};
    static uint8_t keep_pad[0xe0], keep_last[6][2];
    uint8_t keep_touch = M8(touch), keep_inv = M8(inv);
    float keep_scale = MF32(scale);
    uint32_t keep_clock = M32(clock);
    memcpy(keep_pad, (void *)pads, sizeof keep_pad);
    for (int k = 0; k < 6; k++) memcpy(keep_last[k], (void *)(G_BASE + last[k]), 2);
#define EDGE() ((uint16_t)(rnd(3) ? edges[rnd(sizeof edges / sizeof *edges)] : (int)rnd(65536)))
    for (int i = 0; i < 6000; i++) {
        /* the menu and look functions always read the first pad, so the test uses it */
        for (int k = 0; k < 0xe0; k += 2) M16(pads + k) = EDGE();
        M16(pads + 0x9e) = (uint16_t)rnd(6);
        M16(pads + 0xa2) = (uint16_t)(rnd(4) == 0);
        for (int k = 0xdd; k < 0xe0; k++) M8(pads + k) = (uint8_t)(rnd(4) == 0);
        M32(clock) = 100000 + rnd(1000);
        M32(pads + 0xcc) = M32(clock) - rnd(1200);
        M32(pads + 0xd0) = M32(clock) - rnd(400);
        M8(touch) = (uint8_t)rnd(2);
        M8(inv) = (uint8_t)rnd(2);
        MF32(scale) = anyf(-3.0f, 300.0f);
        for (int k = 0; k < 6; k++) M16(G_BASE + last[k]) = EDGE();
        for (unsigned f = 0; f < sizeof fns / sizeof *fns; f++) call(c, fns[f], pads, rnd(2), 0, 0);
        call(c, 0x343870, rnd(3), 0, 0, 0);
        if (i % 8 == 0) call(c, 0x3437c0, pads, rnd(2), 0, 0);
    }
#undef EDGE
    memcpy((void *)pads, keep_pad, sizeof keep_pad);
    for (int k = 0; k < 6; k++) memcpy((void *)(G_BASE + last[k]), keep_last[k], 2);
    M8(touch) = keep_touch;
    M8(inv) = keep_inv;
    MF32(scale) = keep_scale;
    M32(clock) = keep_clock;
    rt_log("porttest: 6000 rounds of the pad ports done\n");
}

/* cAudioManager and CGarage ports (engine/src/audio.rs, garage.rs): a made-up audio manager, random garages and car pool. */
static uint64_t ag_x[5];
static float ag_s[4];
static void ag(CPU *c, uint64_t entry) {
    CPU keep = *c;
    for (int i = 0; i < 5; i++) c->x[i] = ag_x[i];
    for (int i = 0; i < 4; i++) c->v[i].f[0] = ag_s[i];
    rt_call(c, G_BASE + entry);
    *c = keep;
}
#define CALL(entry, a0, a1, a2, a3, a4) \
    (ag_x[0] = (uint64_t)(a0), ag_x[1] = (uint64_t)(a1), ag_x[2] = (uint64_t)(a2), ag_x[3] = (uint64_t)(a3), ag_x[4] = (uint64_t)(a4), ag(c, entry))
static void floats(uint64_t at, int n, float lo, float hi) {
    for (int i = 0; i < n; i++) MF32(at + 4 * i) = anyf(lo, hi);
}
static void noise(uint64_t at, int n) {
    for (int i = 0; i < n; i++) M8(at + i) = (uint8_t)rnd(256);
}
struct kept { uint64_t at; int n; };
static uint8_t ag_save[0x10000];
static void keep_all(const struct kept *k, int count, int restore) {
    int off = 0;
    for (int i = 0; i < count; i++) {
        if (restore) memcpy((void *)k[i].at, ag_save + off, k[i].n);
        else memcpy(ag_save + off, (void *)k[i].at, k[i].n);
        off += k[i].n;
    }
}
#define GOT_(slot) M64(G_BASE + (slot))

static void test_audio_garage(CPU *c) {
    static uint8_t am_[0x7000], veh_[0x800], vec_[64], trans_[0x80], pool_[0x40], cars_[8 * 0x7b0], flags_[8];
    uint64_t am = (uint64_t)am_, veh = (uint64_t)veh_, vec = (uint64_t)vec_, trans = (uint64_t)trans_, pool = (uint64_t)pool_;
    uint64_t gar = GOT_(0x7f9268), cam = GOT_(0x7f9190), poolptr = GOT_(0x7f9720);
    const struct kept kept[] = {
        {gar, 32 * 0xe0}, {cam, 0x40}, {poolptr, 8}, {G_BASE + 0x84aec0, 1}, {G_BASE + 0x8115b8, 40}, {G_BASE + 0x850610, 4},
        {G_BASE + 0x8115e0, 1}, {GOT_(0x7f92f0), 1}, {GOT_(0x7f92f8), 0x50}, {GOT_(0x7f9300), 1}, {GOT_(0x7f9308), 4},
        {GOT_(0x7fb058), 4}, {GOT_(0x7fb060), 4}, {GOT_(0x7fb0a0), 4}, {GOT_(0x7fb078), 4}, {GOT_(0x7f9248) + 0x3a0, 1},
        {GOT_(0x7f91f8) + 0x10, 1}, {GOT_(0x7f9208), 4}};
    const int nkept = sizeof kept / sizeof *kept;
    keep_all(kept, nkept, 0);
    M64(poolptr) = pool;
    M64(pool) = (uint64_t)cars_;
    M64(pool + 8) = (uint64_t)flags_;
    for (int i = 0; i < 4000; i++) {
        /* audio */
        noise(am, 0x40);
        noise(am + 0x4800, 0x40);
        noise(am + 0x55c0, 0x120);
        M8(am) = (uint8_t)(rnd(5) != 0);
        M8(am + 3) = (uint8_t)rnd(30);
        for (int k = 0; k < 5; k++) {
            M32(am + 0x5620 + 4 * k) = rnd(4) == 0 ? 0x161e : rnd(4) == 0 ? 0x8ed : M32(G_BASE + 0x7e5d48 + 16 * rnd(20) + 8);
            M8(am + 0x5634 + k) = (uint8_t)rnd(3);
            M8(am + 0x5639 + k) = (uint8_t)rnd(4);
        }
        int full = rnd(20) == 0;
        for (int k = 0; k < 250; k++) M8(am + 0x1458 + 0x30 * k) = (uint8_t)(full || rnd(3));
        M32(am + 0x4710) = rnd(250);
        for (int k = 0; k < 10; k++) {
            M32(am + 0x4e58 + 0x18 * k) = rnd(3);
            M16(am + 0x4e6c + 0x18 * k) = (uint16_t)(rnd(4) ? 896 + rnd(8) : rnd(65536));
        }
        M32(am + 0x56a8) = rnd(1000);
        floats(am + 0x30, 1, 0.0f, 500.0f);
        /* finite only: GetDistanceSquared and TranslateEntity pick a different NaN sign than the original when both
         * signs go in, which depends on the operand order the compiler chose */
        for (int k = 0; k < 16; k++) MF32(cam + 4 * k) = pick(-5.0f, 5.0f);
        for (int k = 0; k < 8; k++) MF32(vec + 4 * k) = pick(-500.0f, 500.0f);
        floats(veh + 0x694, 1, -1.0f, 1.0f);
        floats(veh + 0x798, 1, -1.0f, 1.0f);
        floats(veh + 0x2c4, 1, -1.0f, 1.0f);
        floats(veh + 0xa8, 1, -0.2f, 0.2f);
        floats(trans + 0x54, 1, 0.1f, 4.0f);
        M32(G_BASE + 0x850610) = rnd(100000);
        M8(G_BASE + 0x8115e0) = (uint8_t)rnd(2);
        M8(GOT_(0x7f9248) + 0x3a0) = (uint8_t)(rnd(6) == 0);
        M8(GOT_(0x7f91f8) + 0x10) = (uint8_t)rnd(2);
        M8(GOT_(0x7f9300)) = (uint8_t)rnd(3);
        M32(GOT_(0x7f9208)) = rnd(1000000);
        for (int k = 0; k < 4; k++) ag_s[k] = anyf(-1.0f, 2.0f);
        uint32_t slot = rnd(5) | (rnd(8) == 0 ? 0x100 : 0), id = rnd(8) == 0 ? 249 + rnd(4) : rnd(250);
        CALL(0x2f1338, am, 0, 0, 0, 0);
        CALL(0x2f135c, am, 0, 0, 0, 0);
        CALL(0x2f192c, am, vec, 0, 0, 0);
        vec_[60] = (uint8_t)rnd(2);
        CALL(0x2f1970, am, vec + 60, 0, 0, 0);
        CALL(0x2f6230, am, veh, rnd(8), 0, 0);
        CALL(0x2f76d4, am, rnd(64), 0, 0, 0);
        CALL(0x2f7828, am, rnd(64), 0, 0, 0);
        CALL(0x2f905c, am, 0, 0, 0, 0);
        CALL(0x2f933c, am, veh, rnd(5), trans, 0);
        CALL(0x2f9440, am, veh, rnd(5), trans, 0);
        CALL(0x2fac0c, am, 0, 0, 0, 0);
        CALL(0x2fc5d4, am, rnd(8), rnd(5000), 0, 0);
        M32(vec + 32) = rnd(12);
        M32(vec + 36) = rnd(12);
        CALL(0x308d7c, am, vec + 32, vec + 36, rnd(8), rnd(6));
        CALL(0x30b2a8, am, slot, 0, 0, 0);
        CALL(0x30bcb0, am, slot, 0, 0, 0);
        CALL(0x30bcec, am, slot, 0, 0, 0);
        CALL(0x30bd6c, am, slot & 7, 0, 0, 0);
        CALL(0x30be14, am, slot & 7, 0, 0, 0);
        CALL(0x30be70, am, slot & 7, 0, 0, 0);
        CALL(0x30d0b0, am, id, 0, 0, 0);
        CALL(0x30d0f4, am, id, rnd(256), 0, 0);
        CALL(0x30d324, am, id, 0, 0, 0);
        CALL(0x30cf4c, am, rnd(20), rnd(8) ? veh : 0, 0, 0);
        ag_s[0] = anyf(-10.0f, 200.0f);
        ag_s[1] = anyf(0.0f, 250.0f);
        CALL(0x30e604, am, rnd(512), 0, 0, 0);
        CALL(0x30e670, am, vec, vec + 16, 0, 0);
        ag_s[0] = frnd(1.0f, 200.0f); /* a range of 0 crashes the original too */
        floats(vec, 2, -300.0f, 300.0f);
        for (int k = 0; k < 2; k++)
            if (MF32(vec + 4 * k) > 1e6f || MF32(vec + 4 * k) < -1e6f) MF32(vec + 4 * k) = 0.0f;
        CALL(0x30e6e0, am, vec, 0, 0, 0);
        CALL(0x30e73c, am, vec, 0, 0, 0);
        CALL(0x30e860, am, rnd(10), 0, 0, 0);
        CALL(0x310060, am, rnd(10000), 0, 0, 0);
        CALL(0x31090c, am, 0, 0, 0, 0);
        if (i % 16 == 0) {
            CALL(0x30c7bc, am, 0, 0, 0, 0);
            CALL(0x30ff3c, am, 0, 0, 0, 0);
        }

        /* garages */
        for (int k = 0; k < 32; k++) {
            uint64_t g = gar + 0xe0 * k;
            float a = pick(-3.2f, 3.2f);
            M64(g) = rnd(2);
            M64(g + 8) = rnd(2);
            floats(g + 0x64, 2, -6.0f, 6.0f);
            MF32(g + 0x6c) = anyf(-3.0f, 0.0f);
            MF32(g + 0x70) = cosf(a);
            MF32(g + 0x74) = sinf(a);
            MF32(g + 0x78) = -sinf(a);
            MF32(g + 0x7c) = cosf(a);
            MF32(g + 0x80) = anyf(0.0f, 4.0f);
            floats(g + 0x88, 2, 0.0f, 10.0f);
            floats(g + 0x90, 4, -8.0f, 8.0f);
            floats(g + 0xac, 4, -20.0f, 20.0f);
            M8(g + 0xc8) = (uint8_t)(rnd(3) == 0 ? 0 : rnd(40));
            M8(g + 0xc9) = (uint8_t)rnd(7);
            M8(g + 0xd6) = (uint8_t)rnd(256);
            M8(g + 0xce) = (uint8_t)rnd(2);
        }
        floats(vec, 3, -8.0f, 8.0f);
        uint32_t cars = rnd(9);
        M32(pool + 0x10) = cars;
        for (uint32_t k = 0; k < 8; k++) {
            flags_[k] = (uint8_t)(rnd(5) == 0 ? 0x80 : rnd(128));
            floats((uint64_t)cars_ + 0x7b0 * k + 0x40, 3, -8.0f, 8.0f);
        }
        M32(GOT_(0x7fb0a0)) = rnd(65536);
        M32(GOT_(0x7fb078)) = rnd(4);
        uint64_t n = rnd(32), g = gar + 0xe0 * n;
        uint32_t model = rnd(3) == 0 ? rnd(200) : rnd(2) ? M32(GOT_(0x7fb0c0) + 4 * rnd(16)) : M32(GOT_(0x7fb0f0) + 4 * rnd(5));
        for (int k = 0; k < 2; k++) ag_s[k] = anyf(-10.0f, 10.0f);
        CALL(0x3c4a38, n, 0, 0, 0, 0);
        M16(veh + 0x7c) = (uint16_t)(rnd(4) ? 0x80 + rnd(48) : rnd(65536));
        CALL(0x3c5984, veh, 0, 0, 0, 0);
        CALL(0x3c5af0, g, 0, 0, 0, 0);
        CALL(0x3c61a4, g, model, 0, 0, 0);
        CALL(0x3c8110, g, model, 0, 0, 0);
        CALL(0x3c8294, g, model, 0, 0, 0);
        CALL(0x3c8318, g, model, 0, 0, 0);
        CALL(0x3c83c0, g, model, 0, 0, 0);
        CALL(0x3c64e0, g, 0, 0, 0, 0);
        CALL(0x3c6874, g, rnd(4) ? 0 : (uint64_t)cars_ + 0x7b0 * rnd(8), 0, 0, 0);
        CALL(0x3c6d38, rnd(48), 0, 0, 0, 0);
        CALL(0x3c6d5c, 0x11 + rnd(16), 0, 0, 0, 0);
        ag_s[0] = rnd(2) ? 0.5f : pick(-1.0f, 3.0f);
        CALL(0x3c6ec0, g, vec, 0, 0, 0);
        CALL(0x3c7524, g, vec, 0, 0, 0);
        CALL(0x3c7f38, n, 0, 0, 0, 0);
        CALL(0x3c7f60, n, 0, 0, 0, 0);
        CALL(0x3c7f84, n, 0, 0, 0, 0);
        CALL(0x3c808c, n, 0, 0, 0, 0);
        CALL(0x3c80c0, n, 0, 0, 0, 0);
        CALL(0x3c80e8, n, rnd(8), 0, 0, 0);
        CALL(0x3c8378, g, 0, 0, 0, 0);
        CALL(0x3c83a4, g, 0, 0, 0, 0);
        CALL(0x3c8660, n, 0, 0, 0, 0);
        CALL(0x3c8708, rnd(4), 0, 0, 0, 0);
        CALL(0x3c8c08, vec, 0, 0, 0, 0);
        CALL(0x3c8f18, vec, 0, 0, 0, 0);
        CALL(0x3c8fe0, vec, 0, 0, 0, 0);
        CALL(0x3c5328, n, rnd(40), rnd(1000), 0, 0);
        CALL(0x3c8d98, g, 0, 0, 0, 0);
        if (i % 8 == 0) CALL(0x3c8cec, 0, 0, 0, 0, 0);
    }
    keep_all(kept, nkept, 1);
    rt_log("porttest: 4000 rounds of the audio and garage ports done\n");
}

/* CStats and CRadar ports (engine/src/stats.rs, radar.rs): random statistics, blips and entity pools. */
static void test_stats_radar(CPU *c) {
    static const uint32_t stats[] = {0x364410, 0x364438, 0x364458, 0x364478, 0x3644a0, 0x3644c0, 0x3644e0, 0x364508, 0x364530, 0x364558, 0x364750, 0x36476c, 0x364788, 0x365464, 0x365540, 0x36557c, 0x3655a0, 0x3655c4, 0x3655e0, 0x365604, 0x364708, 0x364720, 0x364738, 0x365294, 0x365564, 0x3652cc, 0x3652ec, 0x36530c, 0x36532c, 0x36534c, 0x365368, 0x365384, 0x3653c0, 0x3653a0, 0x364590, 0x36464c, 0x364ed0, 0x3653dc, 0x365414, 0x36544c, 0x365480, 0x3654b8, 0x3654fc};
    static const int stat_slots[] = {0x7fa360, 0x7fa370, 0x7fa380, 0x7fa388, 0x7fa420, 0x7fa428, 0x7fa430, 0x7fa438, 0x7fa440,
        0x7fa448, 0x7fa458, 0x7fa490, 0x7fa498, 0x7fa4a0, 0x7fa4a8, 0x7fa4c8, 0x7fa4d0, 0x7fa4d8, 0x7fa4e0, 0x7fa510,
        0x7fa518, 0x7fa520, 0x7fa528, 0x7fa538, 0x7fa540, 0x7fa548, 0x7fa550, 0x7fa558, 0x7fa560, 0x7fa568, 0x7fa570,
        0x7fa578, 0x7fa5a8, 0x7fa5b0, 0x7fa5b8, 0x7fa5c0, 0x7fa5c8, 0x7fa5d0, 0x7fa5d8, 0x7fa638, 0x7fa658, 0x7fa680,
        0x7fa688, 0x7fa690, 0x7fa6a0, 0x7fa6a8, 0x7fa6b8, 0x7f9ed0, 0x7f9ed8, 0x7f9b08};
    enum { NS = sizeof stat_slots / sizeof *stat_slots };
    static uint8_t saved[NS][64], keep_blips[75 * 0x3c], keep_glob[0x110], peds[8 * 0xdc0], cars[8 * 0x7b0], objs[8 * 0x270];
    static uint8_t pools[3][0x20], flags[3][8], vec[32], out[0x1000];
    static const int pool_slot[] = {0x7f9720, 0x7f9a38, 0x7f9a40};
    uint8_t *const storage[] = {cars, peds, objs};
    uint64_t blips = GOT_(0x7f9f48), money = GOT_(0x7f9120) + M8(GOT_(0x7f9118)) * 0x1a0 + 0xe0;
    uint64_t keep_pool[3], range = GOT_(0x7f9f50), dbg = GOT_(0x7f9b10), scale_flag = GOT_(0x7f92c0) + 0x11;
    uint32_t keep_money = M32(money), keep_range = M32(range);
    uint8_t keep_dbg = M8(dbg), keep_scale = M8(scale_flag);
    for (int k = 0; k < NS; k++) memcpy(saved[k], (void *)GOT_(stat_slots[k]), 64);
    memcpy(keep_blips, (void *)blips, sizeof keep_blips);
    memcpy(keep_glob, (void *)(G_BASE + 0x857800), sizeof keep_glob);
    for (int k = 0; k < 3; k++) {
        keep_pool[k] = M64(GOT_(pool_slot[k]));
        M64(GOT_(pool_slot[k])) = (uint64_t)pools[k];
        M64(pools[k]) = (uint64_t)storage[k];
        M64(pools[k] + 8) = (uint64_t)flags[k];
    }
    for (int i = 0; i < 4000; i++) {
        /* statistics: small values so that equal and zero records come up */
        for (int k = 0; k < NS; k++) {
            uint64_t at = GOT_(stat_slots[k]);
            for (int j = 0; j < 16; j++) M32(at + 4 * j) = rnd(3) == 0 ? 0 : rnd(3) == 0 ? rnd(8) : rnd(2000) - 500;
        }
        for (int j = 0; j < 11; j++) MF32(GOT_(0x7fa5b0) + 4 * j) = rnd(3) == 0 ? (float)rnd(3) : anyf(0.0f, 1000.0f);
        MF32(GOT_(0x7fa6b8)) = anyf(0.0f, 200.0f);
        MF32(GOT_(0x7fa388)) = anyf(0.0f, 200.0f);
        MF32(GOT_(0x7fa4d8)) = anyf(0.0f, 100.0f);
        for (int j = 0; j < 64; j++) M8(GOT_(0x7fa5a8) + j) = (uint8_t)rnd(2);
        for (int j = 0; j < 64; j++) M8(GOT_(0x7fa5c8) + j) = (uint8_t)rnd(2);
        M32(money) = rnd(2000000) - 500000;
        M8(dbg) = (uint8_t)(rnd(6) == 0);
        for (unsigned f = 0; f < sizeof stats / sizeof *stats; f++) {
            uint32_t a0 = rnd(3) == 0 ? rnd(2000) - 500 : rnd(16);
            /* array indices and station flags stay inside the saved bytes */
            if (stats[f] != 0x364750 && stats[f] != 0x36476c && stats[f] != 0x364788 && (stats[f] < 0x3652cc || stats[f] > 0x3653c0)
                && (stats[f] < 0x365464 || stats[f] > 0x365604 || stats[f] == 0x3654b8)) a0 = rnd(16);
            CALL(stats[f], a0, rnd(3) == 0 ? 0 : rnd(12) - 2, 0, 0, 0);
        }

        /* radar */
        for (int k = 0; k < 3; k++)
            for (int j = 0; j < 8; j++) flags[k][j] = (uint8_t)rnd(4);
        int full = rnd(10) == 0;
        for (int k = 0; k < 75; k++) {
            uint64_t b = blips + 0x3c * k;
            noise(b, 0x3c);
            M32(b + 4) = rnd(6);
            M32(b + 8) = rnd(4) == 0 ? rnd(512) - 4 : rnd(8) << 8 | rnd(4);
            M16(b + 0x28) = (uint16_t)(rnd(5) == 0 ? 0xfffd + rnd(3) : rnd(4));
            M8(b + 0x2b) = (uint8_t)(full || rnd(4));
        }
        uint32_t n = rnd(75), handle = rnd(8) == 0 ? 0xffffffffu : (uint32_t)M16(blips + 0x3c * n + 0x28) << 16 | n;
        if (rnd(5) == 0) handle += 0x10000;
        for (int k = 0; k < 4; k++) MF32((uint64_t)vec + 4 * k) = pick(-3000.0f, 3000.0f);
        MF32(G_BASE + 0x857900) = pick(-1.0f, 1.0f);
        MF32(G_BASE + 0x857904) = pick(-1.0f, 1.0f);
        MF32(G_BASE + 0x8577a8) = pick(-3000.0f, 3000.0f);
        MF32(G_BASE + 0x8577ac) = pick(-3000.0f, 3000.0f);
        MF32(range) = pick(1.0f, 500.0f);
        M8(scale_flag) = (uint8_t)rnd(2);
        CALL(0x357460, n, rnd(4), 0, 0, 0);
        CALL(0x357e64, n, 0, 0, 0, 0);
        CALL(0x357e98, handle, 0, 0, 0, 0);
        uint64_t src = (uint64_t)vec, dst = rnd(4) == 0 ? (uint64_t)vec : (uint64_t)vec + 16;
        CALL(0x35b4f4, dst, src, 0, 0, 0);
        CALL(0x35b55c, dst, src, rnd(16) - 2, rnd(16) - 2, 0);
        CALL(0x35b5c0, rnd(6), vec, rnd(1000), rnd(4), 0);
        CALL(0x35b67c, vec, 0, 0, 0, 0);
        CALL(0x35b748, rnd(6), vec, rnd(1000), rnd(4), 0);
        CALL(0x35b80c, rnd(6), rnd(2000), rnd(1000), rnd(4), 0);
        CALL(0x35b9cc, handle, rnd(1000), 0, 0, 0);
        CALL(0x35ba08, handle, rnd(3), 0, 0, 0);
        CALL(0x35ba4c, handle, rnd(10), 0, 0, 0);
        CALL(0x35ba9c, handle, rnd(4), 0, 0, 0);
        CALL(0x35bcb0, handle, rnd(4), 0, 0, 0);
        if (i % 8 == 0) CALL(0x35ce04, out, out + 0xf80, 0, 0, 0);
    }
    for (int k = 0; k < NS; k++) memcpy((void *)GOT_(stat_slots[k]), saved[k], 64);
    memcpy((void *)blips, keep_blips, sizeof keep_blips);
    memcpy((void *)(G_BASE + 0x857800), keep_glob, sizeof keep_glob);
    for (int k = 0; k < 3; k++) M64(GOT_(pool_slot[k])) = keep_pool[k];
    M32(money) = keep_money;
    M32(range) = keep_range;
    M8(dbg) = keep_dbg;
    M8(scale_flag) = keep_scale;
    rt_log("porttest: 4000 rounds of the stats and radar ports done\n");
}

/* CDebug, CTheZones, CPhoneInfo and CSprite2d ports (engine/src/debug.rs, zones.rs, phone.rs, sprite.rs): random counters,
 * a made-up zone tree, phone list and object pool, and random sprite rectangles. */
static uint64_t rg_x[8];
static float rg_s[8];
static uint8_t rg_stack[256];
static void rg(CPU *c, uint64_t entry) {
    CPU keep = *c;
    for (int i = 0; i < 8; i++) c->x[i] = rg_x[i], c->v[i].f[0] = rg_s[i];
    c->x[31] = ((uint64_t)rg_stack + 128) & ~15ull; /* stack arguments of SetZonePedInfo */
    rt_call(c, G_BASE + entry);
    *c = keep;
}
#define RG(entry, a0, a1, a2) (rg_x[0] = (uint64_t)(a0), rg_x[1] = (uint64_t)(a1), rg_x[2] = (uint64_t)(a2), rg(c, entry))

static void test_debug_zones(CPU *c) {
    static const int dbg_slots[] = {0x7f97e0, 0x7f97e8, 0x7f97f0, 0x7f97f8, 0x7f9800};
    static const uint32_t add[] = {0x32ed54, 0x32ed7c, 0x32eda4, 0x32edcc, 0x32edf4};
    static const uint32_t get[] = {0x32ee1c, 0x32ef38, 0x32f054, 0x32f170, 0x32f208, 0x32f324, 0x32f440, 0x32f460};
    static uint8_t keep[5][120], tz[0x80], nav[72 * 0x48], info[8 * 0x48], infos[8 * 0x44], point[16];
    static uint16_t groups[2][16];
    uint64_t index = GOT_(0x7f97d8), t = (uint64_t)tz;
    uint32_t keep_index = M32(index);
    for (int k = 0; k < 5; k++) memcpy(keep[k], (void *)GOT_(dbg_slots[k]), 120);
    for (int i = 0; i < 4000; i++) {
        for (int k = 0; k < 5; k++)
            for (int j = 0; j < 30; j++) M32(GOT_(dbg_slots[k]) + 4 * j) = rnd(3) ? rnd(100000) : (uint32_t)rand() << 1 ^ (uint32_t)rand();
        M32(index) = rnd(30);
        for (unsigned f = 0; f < 5; f++) RG(add[f], rnd(2000000) - 1000000, 0, 0);
        for (unsigned f = 0; f < 8; f++) RG(get[f], 0, 0, 0);
        RG(0x32ecf4, 0, 0, 0);

        /* zones */
        int n = 1 + rnd(30);
        memset(nav, 0, sizeof nav);
        for (int k = 0; k < n; k++) {
            uint64_t z = (uint64_t)nav + 0x48 * k;
            for (int j = 0; j < 3; j++) MF32(z + 8 + 4 * j) = anyf(-20.0f, 1.0f), MF32(z + 0x14 + 4 * j) = anyf(-1.0f, 20.0f);
            M32(z + 0x20) = rnd(3);
            if (!k) continue;
            uint64_t parent = (uint64_t)nav + 0x48 * rnd(k);
            M64(z + 0x38) = parent;
            M64(z + 0x40) = M64(parent + 0x30);
            M64(parent + 0x30) = z;
        }
        for (int k = 0; k < 8; k++) M16((uint64_t)info + 0x48 * k + 0x28) = rnd(8), M16((uint64_t)info + 0x48 * k + 0x2a) = rnd(8);
        noise((uint64_t)infos, sizeof infos);
        noise(t, sizeof tz);
        M64(t + 8) = (uint64_t)nav;
        M64(t + 0x10) = (uint64_t)info;
        M64(t + 0x18) = (uint64_t)infos;
        M16(t + 0x7a) = rnd(6);
        for (int j = 0; j < 6; j++) M16(t + 0x30 + 2 * j) = rnd(n);
        for (int j = 0; j < 3; j++) MF32((uint64_t)point + 4 * j) = anyf(-15.0f, 15.0f);
        uint64_t zone = (uint64_t)nav + 0x48 * rnd(n);
        RG(0x38124c, t, point, 0);
        RG(0x38009c, t, point, zone);
        rg_x[3] = rnd(2);
        RG(0x38065c, t, point, rnd(2));
        RG(0x3812f8, t, rnd(8) ? zone : 0, 0);
        RG(0x381320, t, (int)rnd(40) - 1, 0);
        RG(0x381200, t, zone, 0);
        RG(0x37fe9c, t, 0, 0);
        for (int k = 0; k < 2; k++)
            for (int j = 0; j < 16; j++) groups[k][j] = rnd(65536);
        for (int k = 0; k < 8; k++) rg_x[k] = rnd(65536), M16((((uint64_t)rg_stack + 128) & ~15ull) + 8 * k) = rnd(65536);
        rg_x[0] = t, rg_x[1] = rnd(8), rg_x[2] = rnd(3);
        rg(c, 0x38091c);
        rg_x[3] = rnd(65536), rg_x[4] = rnd(65536), rg_x[5] = (uint64_t)groups[0];
        RG(0x3807c4, t, rnd(8), rnd(3));
        rg_x[3] = (uint64_t)groups[0], rg_x[4] = (uint64_t)groups[1];
        RG(0x38086c, t, rnd(8), rnd(3));
        rg_x[3] = rnd(65536);
        RG(0x3809bc, t, rnd(8), rnd(3));
        rg_x[3] = rnd(65536);
        RG(0x3809f0, t, rnd(8), rnd(3));
        rg_x[3] = rnd(65536);
        RG(0x380a28, t, rnd(8), rnd(3));
    }
    for (int k = 0; k < 5; k++) memcpy((void *)GOT_(dbg_slots[k]), keep[k], 120);
    M32(index) = keep_index;
}

static void test_phone(CPU *c) {
    static uint8_t ph[0x14a8], saved[0x14a8], objs[16 * 0x90], flags[16], pool[0x20], model[0x80], vec[16], keep_info[0x14a8], keep_glob[0x1c];
    uint64_t poolptr = GOT_(0x7f9ee8), modelptr = GOT_(0x7f9608), global = GOT_(0x7f9a18);
    uint64_t keep_pool = M64(poolptr), keep_model = M64(modelptr), p = (uint64_t)ph;
    uint32_t size_word = 0;
    memcpy(keep_info, (void *)global, sizeof keep_info);
    memcpy(keep_glob, (void *)(G_BASE + 0x890614), sizeof keep_glob);
    M64(poolptr) = (uint64_t)pool;
    M64(modelptr) = (uint64_t)model;
    M64(pool) = (uint64_t)objs;
    M64(pool + 8) = (uint64_t)flags;
    for (int i = 0; i < 4000; i++) {
        uint32_t size = rnd(14), count = rnd(61), id = rnd(60);
        M32(pool + 0x10) = size;
        noise((uint64_t)objs, sizeof objs);
        M16((uint64_t)model + 0x54) = rnd(2);
        for (int k = 0; k < 16; k++) flags[k] = rnd(4) ? rnd(128) : 128 + rnd(128), M16((uint64_t)objs + 0x90 * k + 0x7c) = rnd(2);
        noise(p, sizeof ph);
        M32(p) = count;
        for (int k = 0; k < 60; k++) {
            uint64_t at = p + 8 + 0x58 * k;
            MF32(at) = pick(-50.0f, 50.0f), MF32(at + 4) = pick(-50.0f, 50.0f);
            M64(at + 0x48) = rnd(3) && size ? (uint64_t)objs + 0x90 * rnd(size) : 0;
            M32(at + 0x50) = rnd(10);
            M32(global + 0x58 + 0x58 * k) = rnd(3) == 0;
        }
        uint32_t k = rnd(60);
        for (int j = 0; j < 3; j++) MF32((uint64_t)vec + 4 * j) = anyf(-60.0f, 60.0f);
        if (rnd(2)) memcpy(vec, ph + 8 + 0x58 * k, 8);
        M8(G_BASE + 0x890614) = rnd(2);
        M64(G_BASE + 0x890618) = rnd(2) ? p + 0x58 * id + 8 : 0;
        RG(0x3d3ac8, p, vec, 0);
        RG(0x3d4224, p, vec, 0);
        RG(0x3d442c, p, id, 0);
        RG(0x3d445c, p, id, 0);
        for (int j = 3; j < 8; j++) rg_x[j] = rnd(1000);
        RG(0x3d43bc, p, id, rnd(3) ? rnd(1000) + 1 : 0);
        for (int j = 3; j < 8; j++) rg_x[j] = rnd(1000);
        RG(0x3d43f4, p, id, rnd(3) ? rnd(1000) + 1 : 0);
        RG(0x3d447c, p, saved, &size_word);
        /* a save written by the game: 0 or pool index + 1 */
        noise((uint64_t)saved, sizeof saved);
        for (int j = 0; j < 60; j++) M64((uint64_t)saved + 8 + 0x58 * j + 0x48) = rnd(3) && size ? rnd(size) + 1 : 0;
        RG(0x3d453c, p, saved, 0);
        if (i % 4 == 0) RG(0x3d386c, p, 0, 0);
        RG(0x3d39c4, p, 0, 0);
    }
    M64(poolptr) = keep_pool;
    M64(modelptr) = keep_model;
    memcpy((void *)global, keep_info, sizeof keep_info);
    memcpy((void *)(G_BASE + 0x890614), keep_glob, sizeof keep_glob);
}

static void test_sprite(CPU *c) {
    static const int words[] = {0x7fc588, 0x7fc590, 0x7fc598, 0x7fc5a0, 0x7fc578, 0x7fc580};
    static uint8_t keep[0x400];
    static float rect[4], pos[128], uv[128];
    static uint32_t colours[64];
    uint64_t vb = GOT_(0x7fa1e8), narrow = GOT_(0x7fa1b8), wide = GOT_(0x7f9698);
    uint32_t keep_words[6];
    uint8_t keep_narrow = M8(narrow), keep_wide = M8(wide);
    for (int k = 0; k < 6; k++) keep_words[k] = M32(GOT_(words[k]));
    memcpy(keep, (void *)vb, sizeof keep);
    for (int i = 0; i < 4000; i++) {
        noise(vb, 0x400);
        for (int k = 0; k < 4; k++) rect[k] = anyf(-40000.0f, 40000.0f);
        for (int k = 0; k < 128; k++) pos[k] = anyf(-40000.0f, 40000.0f), uv[k] = anyf(-0.5f, 1.5f);
        for (int k = 0; k < 64; k++) colours[k] = (uint32_t)rand() << 1 ^ (uint32_t)rand();
        for (int k = 0; k < 3; k++) MF32(GOT_(words[k])) = anyf(-3.0f, 3.0f);
        MF32(GOT_(0x7fc590)) = anyf(-40000.0f, 40000.0f);
        M32(GOT_(0x7fc578)) = rnd(4) == 0 ? 0 : rnd(800) - 20;
        M32(GOT_(0x7fc580)) = rnd(2000) - 20;
        M8(narrow) = rnd(2), M8(wide) = rnd(2);
        for (int k = 0; k < 8; k++) rg_s[k] = anyf(-40000.0f, 40000.0f);
        RG(0x4a36f0, 0, 0, 0);
        RG(0x4a37bc, 0, 0, 0);
        RG(0x4a3278, 0, 0, 0);
        rg_x[3] = (uint64_t)&colours[2], rg_x[4] = (uint64_t)&colours[3], rg_x[5] = rnd(2);
        RG(0x4a3afc, rect, &colours[0], &colours[1]);
        rg_x[3] = (uint64_t)&colours[3];
        RG(0x4a4858, &colours[0], &colours[1], &colours[2]);
        int n = (int)rnd(36) - 2;
        rg_x[3] = (uint64_t)colours;
        RG(0x4a4e58, n, pos, uv);
        RG(0x4a4f54, n, pos, colours);
        RG(0x4a5004, n, pos, 0);
        rg_x[3] = (uint64_t)&colours[2], rg_x[4] = (uint64_t)&colours[3];
        RG(0x4a5ab8, rect, &colours[0], &colours[1]);
        rg_s[0] = pick(1.0f, 2048.0f), rg_s[1] = pick(1.0f, 2048.0f);
        RG(0x4a5c28, 0, 0, 0);
        RG(0x4a3220, 0, 0, 0);
    }
    memcpy((void *)vb, keep, sizeof keep);
    for (int k = 0; k < 6; k++) M32(GOT_(words[k])) = keep_words[k];
    M8(narrow) = keep_narrow, M8(wide) = keep_wide;
    rt_log("porttest: 4000 rounds of the debug, zone, phone and sprite ports done\n");
}

/* The functions of those four classes that call other functions, and the rest: each one runs as the original and as the
 * port on the same memory, with the callees replaced by recorders. What they were called with, the memory ranges and
 * the result have to agree. */
static struct { int on; uint32_t seed; int n; uint64_t log[2048]; } fx;
static uint8_t fx_arena[0x10000];
static size_t fx_used;
static uint64_t fx_ped, fx_vehicle, fx_assoc;
int porttest_fx_on(void);             /* game/porttest_fx.c: a test of another file is recording */
void porttest_fx_note(uint64_t v);
static void fx_note(uint64_t v) { if (porttest_fx_on()) porttest_fx_note(v); else if (fx.n < 2048) fx.log[fx.n++] = v; }
static uint32_t fx_next(void) { fx.seed ^= fx.seed << 13; fx.seed ^= fx.seed >> 17; fx.seed ^= fx.seed << 5; return fx.seed; }
static void fx_bytes(uint64_t at, int n) {
    uint64_t h = 1469598103934665603ull;
    for (int i = 0; i < n; i++) h = (h ^ M8(at + i)) * 1099511628211ull;
    fx_note(h);
}
static void fx_text(uint64_t at) { fx_bytes(at, (int)strlen((const char *)at)); }
int porttest_game_fake(uint32_t addr, CPU *c); /* game/porttest_game.c: answers callees it shares with this file */
#define FAKE(addr, ...) \
    extern void G_##addr##_orig(CPU *c); \
    void G_##addr(CPU *c) { \
        if (porttest_game_fake(0x##addr, c)) return; \
        if (!fx.on) { G_##addr##_orig(c); return; } \
        fx_note(0x##addr); \
        __VA_ARGS__ \
    }
/* also records for the porttest_*.c tests: these callees change render state, which must not happen at start-up */
#define FAKE_ALL(addr, ...) \
    extern void G_##addr##_orig(CPU *c); \
    void G_##addr(CPU *c) { \
        if (!fx.on && !porttest_fx_on()) { G_##addr##_orig(c); return; } \
        fx_note(0x##addr); \
        __VA_ARGS__ \
    }
#define W(n) ((uint32_t)c->x[n])
FAKE_ALL(515b50, fx_note(W(0)); fx_note(c->x[1]);)
FAKE_ALL(57dd64, fx_note(c->x[0]); fx_note(W(1) & 1); fx_note(W(2) & 1); fx_note(W(3) & 1);)
FAKE(516a40, fx_note(W(0)); fx_note(W(2)); fx_bytes(c->x[1], 16 * W(2));)
FAKE(516cc8, fx_note(W(0)); fx_note(W(2)); fx_note(W(4)); fx_bytes(c->x[1], 16 * W(2)); fx_bytes(c->x[3], 2 * W(4));)
FAKE(59df94, for (int k = 0; k < 4; k++) fx_note(c->x[k]); fx_note(W(4) & 1);)
FAKE(51980c, fx_note(c->x[0]); c->v[0].f[0] = 0.1f + (float)(fx_next() % 100) / 37.0f;)
FAKE_ALL(5181f8, fx_note(c->x[0]); c->x[0] = 1;)
FAKE(5187f8, fx_text(c->x[0]); fx_note(c->x[1]); fx_note(W(2)); c->x[0] = fx_next();)
FAKE(518718, fx_note(c->x[0]); c->x[0] = (uint64_t)fx_arena + 0x100;)
FAKE(555728, fx_text(c->x[0]); fx_text(c->x[1]); fx_text(c->x[2]); fx_note(W(3) & 1); fx_note(W(4) & 1);
     c->x[0] = fx_next() % 3 ? 0 : (uint64_t)fx_arena + 0x8000;)
FAKE(2e1d20, uint32_t size = W(0); fx_note(size); c->x[0] = (uint64_t)fx_arena + fx_used; fx_used += (size + 15) & ~15u;)
FAKE(354150, c->x[0] = fx_ped;)
FAKE(354114, c->x[0] = fx_vehicle;)
FAKE(354afc, fx_note(c->x[0]); fx_note(W(1) & 1);)
FAKE(2ef998, fx_note(c->x[0]); fx_note(W(1)); c->x[0] = fx_next() % 3 ? fx_assoc : 0;)
FAKE(2ea8e0, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note((uint32_t)c->v[0].d[0]); c->x[0] = fx_next() % 3 ? fx_assoc : 0;)
FAKE(2e0ae8, c->x[0] = fx_next();)
FAKE(30f808, fx_note(W(0) & 0xff); fx_note(c->x[1]);)
FAKE(3308cc, fx_note(c->x[0]);)
FAKE(35244c, fx_note(c->x[0]); fx_note((uint32_t)c->v[0].d[0]);)
FAKE(3d3660, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(354174, for (int k = 0; k < 3; k++) MF32(c->x[8] + 4 * k) = (float)(fx_next() % 41) - 20.0f;)
FAKE(32ea2c, fx_note(W(0) & 0xff); fx_note(W(1) & 0xff); c->x[0] = fx_next() & 1;)
FAKE(2d2eb8, for (int k = 0; k < 6; k++) fx_note(k < 2 ? c->x[k] : W(k));)
FAKE(2d2ddc, fx_note(c->x[0]); fx_note(c->x[1]);)
#undef W

/* a range of n bytes; n == -1 names a std::string (compared by content, emptied before each run) */
struct range { uint64_t at; int n; };
static uint8_t fx_before[0x20000], fx_first[0x20000], fx_second[0x20000];
static struct range fx_ranges[64];
static int fx_nranges, fx_failures;
static void watch(uint64_t at, int n) { fx_ranges[fx_nranges].at = at; fx_ranges[fx_nranges++].n = n; }
static void ranges_save(uint8_t *to) {
    size_t off = 0;
    for (int i = 0; i < fx_nranges; i++) {
        uint64_t at = fx_ranges[i].at;
        if (fx_ranges[i].n < 0) {
            int big = M8(at) & 1;
            uint64_t len = big ? M64(at + 8) : M8(at) >> 1, data = big ? M64(at + 16) : at + 1;
            memset(to + off, 0, 256);
            memcpy(to + off, &len, 8);
            memcpy(to + off + 8, (void *)data, len < 248 ? len : 248);
            off += 256;
        } else {
            memcpy(to + off, (void *)at, fx_ranges[i].n);
            off += fx_ranges[i].n;
        }
    }
}
static void ranges_restore(void) {
    size_t off = 0;
    for (int i = 0; i < fx_nranges; i++) {
        if (fx_ranges[i].n < 0) {
            memset((void *)fx_ranges[i].at, 0, 24);
            off += 256;
        } else {
            memcpy((void *)fx_ranges[i].at, fx_before + off, fx_ranges[i].n);
            off += fx_ranges[i].n;
        }
    }
}
static const uint64_t fx_rare[5] = {0x35244c, 0x30f808, 0x3d3660, 0x516cc8, 0x2d2ddc};
static unsigned fx_seen[5];
static void twice(CPU *c, void (*orig)(CPU *), void (*port)(CPU *), uint32_t entry, int bits) {
    static uint64_t first_log[2048];
    uint32_t seed = (uint32_t)rand() | 1;
    uint64_t result[2];
    size_t total = 0;
    int first_n = 0;
    for (int i = 0; i < fx_nranges; i++) total += fx_ranges[i].n < 0 ? 256 : fx_ranges[i].n;
    ranges_save(fx_before);
    for (int run = 0; run < 2; run++) {
        CPU t = *c;
        for (int i = 0; i < 8; i++) t.x[i] = rg_x[i], t.v[i].f[0] = rg_s[i];
        ranges_restore();
        fx.on = 1;
        fx.seed = seed;
        fx.n = 0;
        fx_used = 0x200;
        (run ? port : orig)(&t);
        fx.on = 0;
        result[run] = bits == 64 ? t.x[0] : bits == 32 ? (uint32_t)t.x[0] : 0;
        ranges_save(run ? fx_second : fx_first);
        if (!run) memcpy(first_log, fx.log, 8 * fx.n), first_n = fx.n;
        for (int i = 0; !run && i < fx.n; i++)
            for (int k = 0; k < 5; k++) fx_seen[k] += fx.log[i] == fx_rare[k];
    }
    int calls = first_n != fx.n || memcmp(first_log, fx.log, 8 * fx.n) != 0;
    int memory = memcmp(fx_first, fx_second, total) != 0;
    if ((calls || memory || result[0] != result[1]) && fx_failures++ < 20)
        rt_log("porttest: MISMATCH 0x%x calls %d memory %d result %llx/%llx\n", entry, calls, memory,
               (unsigned long long)result[0], (unsigned long long)result[1]);
}
#define T(addr, bits) \
    do { \
        extern void G_##addr##_orig(CPU *), G_##addr(CPU *); \
        twice(c, G_##addr##_orig, G_##addr, 0x##addr, bits); \
    } while (0)
#define A(a0, a1, a2) (rg_x[0] = (uint64_t)(a0), rg_x[1] = (uint64_t)(a1), rg_x[2] = (uint64_t)(a2))
static void floats8(float lo, float hi) { for (int k = 0; k < 8; k++) rg_s[k] = anyf(lo, hi); }

static void test_sprite_draw(CPU *c) {
    static uint8_t sprite[16], texture[0x100], owner[0x100], raster[0x100], copy[0x80], text[64];
    static float rect[4];
    static uint32_t colour[4];
    static const int words[] = {0x7fc578, 0x7fc580, 0x7fc588, 0x7fc590, 0x7fc598, 0x7fc5a0, 0x7fc5a8};
    static const int shaders[] = {0x7fc550, 0x7fc568, 0x7fc570};
    static const int bytes[] = {0x7fc548, 0x7fa1b8, 0x7f9698, 0x7fc560};
    static uint8_t keep_vb[0x40], keep_list[0x1900], keep_index[0x800], keep_string[6][24];
    uint32_t keep_words[7];
    uint8_t keep_bytes[4];
    uint64_t vb = GOT_(0x7fa1e8), list = GOT_(0x7fa330), index = GOT_(0x7fba88);
    for (int k = 0; k < 7; k++) keep_words[k] = M32(GOT_(words[k]));
    for (int k = 0; k < 4; k++) keep_bytes[k] = M8(GOT_(bytes[k]));
    for (int k = 0; k < 6; k++) memcpy(keep_string[k], (void *)(GOT_(shaders[k / 2]) + 0x70 + 0x18 * (k % 2)), 24);
    memcpy(keep_vb, (void *)vb, sizeof keep_vb);
    memcpy(keep_list, (void *)list, sizeof keep_list);
    memcpy(keep_index, (void *)index, sizeof keep_index);
    for (int i = 0; i < 1500; i++) {
        for (int k = 2; k < 7; k++) MF32(GOT_(words[k])) = anyf(-3.0f, 3.0f);
        MF32(GOT_(0x7fc590)) = anyf(-40000.0f, 40000.0f);
        M32(GOT_(0x7fc578)) = rnd(4) == 0 ? rnd(2) : rnd(3) == 0 ? 0x178 + rnd(5) : rnd(0x170);
        M32(GOT_(0x7fc580)) = rnd(4) == 0 ? 0x3f0 + rnd(11) : rnd(0x3d0);
        for (int k = 0; k < 3; k++) M8(GOT_(bytes[k])) = rnd(2);
        noise(vb, 0x40);
        for (int k = 0; k < 4; k++) rect[k] = anyf(-40000.0f, 40000.0f);
        for (int k = 0; k < 4; k++) colour[k] = (uint32_t)rand() << 1 | (rnd(2) ? 0xff000000u : 0);
        floats8(-40000.0f, 40000.0f);
        if (rnd(2)) floats8(-0.5f, 1.5f);
        M64(sprite) = rnd(4) ? (uint64_t)texture : 0;
        M64(texture + 0x68) = rnd(4) ? (uint64_t)owner : 0;
        M64(owner + 0xf0) = rnd(4) ? (uint64_t)raster : 0;
        uint64_t s = (uint64_t)sprite, r = (uint64_t)rect, col = (uint64_t)&colour[0];
        #define C_(k) ((uint64_t)&colour[k])

        fx_nranges = 0;
        watch(vb, 0x40);
        A(s, col, 0); T(4a38c4, 0);
        A(s, r, col); T(4a3e18, 0);
        A(s, r, col); T(4a3fa4, 0);
        A(s, col, 0); T(4a45f4, 0);
        rg_x[3] = C_(2), rg_x[4] = C_(3); A(s, C_(0), C_(1)); T(4a4998, 0);
        A(col, 0, 0); T(4a4c18, 0);
        A(r, col, rnd(2)); T(4a50a0, 0);
        A(r, col, 0); T(4a5180, 0);
        rg_x[3] = C_(2), rg_x[4] = C_(3); A(r, C_(0), C_(1)); T(4a52f4, 0);
        rg_x[3] = C_(2), rg_x[4] = C_(3); A(r, C_(0), C_(1)); T(4a54a4, 0);
        rg_x[3] = C_(3); A(C_(0), C_(1), C_(2)); T(4a5678, 0);
        rg_x[3] = C_(2), rg_x[4] = C_(3); A(r, C_(0), C_(1)); T(4a58b8, 0);
        rg_x[3] = C_(2), rg_x[4] = C_(3); A(r, C_(0), C_(1)); T(4a4250, 0);
        watch((uint64_t)copy, 0x40);
        rg_x[3] = C_(1), rg_x[4] = C_(2), rg_x[5] = C_(3); A(copy, r, C_(0)); T(4a3540, 0);
        A(s, 0, 0); T(4a3c20, 0);
        A(s, 0, 0); T(4a2814, 0);
        T(4a28b0, 0);

        /* the vertex list */
        fx_nranges = 0;
        watch(list, 0x1900);
        watch(index, 0x800);
        watch(GOT_(0x7fc578), 4);
        watch(GOT_(0x7fc580), 4);
        watch((uint64_t)fx_arena + 0x200, 0x3000);
        A(r, col, 0); T(4a3294, 0);
        T(4a3720, 0);
        A(0, 0, 0); T(4a37d4, 0);

        /* textures */
        for (int k = 0; k < 8; k++) text[k] = rnd(3) ? 'a' + rnd(26) : 'A' + rnd(26);
        text[rnd(9)] = 0, text[9] = 0;
        memcpy(text + 16, "dict", 5);
        fx_nranges = 0;
        noise((uint64_t)fx_arena + 0x100, 0x80);
        watch(s, 8);
        watch((uint64_t)fx_arena + 0x100, 0x80);
        watch((uint64_t)raster, 0x40);
        uint64_t name = rnd(4) ? (uint64_t)text : 0;
        /* each call starts from a real texture or none */
        uint64_t held = rnd(4) ? (uint64_t)texture : 0;
        M64(s) = held; A(s, 0, 0); T(4a281c, 0);
        M64(s) = held; A(s, 0, 0); T(4a2868, 0);
        M64(s) = held; A(s, name, 0); T(4a28b4, 0);
        M64(s) = held; A(s, rnd(4) ? text + 16 : 0, name); T(4a2918, 0);
        M64(s) = held; A(s, name, 0); T(4a2950, 0);
        M64(s) = held; rg_x[3] = (uint64_t)(text + 16); A(s, text + 16, name); T(4a2df0, 0);

        /* per frame set-up */
        fx_nranges = 0;
        M8(GOT_(0x7fc560)) = rnd(2);
        for (int k = 0; k < 6; k++) memset((void *)(GOT_(shaders[k / 2]) + 0x70 + 0x18 * (k % 2)), 0, 24), watch(GOT_(shaders[k / 2]) + 0x70 + 0x18 * (k % 2), -1);
        for (int k = 0; k < 7; k++) watch(GOT_(words[k]), 4);
        watch(GOT_(0x7fc560), 1);
        A(0, 0, 0); T(4a2ea0, 0);
        #undef C_
    }
    for (int k = 0; k < 7; k++) M32(GOT_(words[k])) = keep_words[k];
    for (int k = 0; k < 4; k++) M8(GOT_(bytes[k])) = keep_bytes[k];
    for (int k = 0; k < 6; k++) memcpy((void *)(GOT_(shaders[k / 2]) + 0x70 + 0x18 * (k % 2)), keep_string[k], 24);
    memcpy((void *)vb, keep_vb, sizeof keep_vb);
    memcpy((void *)list, keep_list, sizeof keep_list);
    memcpy((void *)index, keep_index, sizeof keep_index);
}

static void test_phone_update(CPU *c) {
    static uint8_t big[0x14a8 + 0x200], objects[8 * 0x200], matrices[8 * 0x40], ped[0x800], vehicle[0x200], assoc[0x80], other[0x800], keep_glob[0x40];
    uint64_t p = (uint64_t)big + 0x100, camera = GOT_(0x7f9190), time = GOT_(0x7f9208), bell = GOT_(0x7f9e68), frame = GOT_(0x7f96c0);
    CPU probe = *c;
    probe.x[0] = 0;
    rt_call(&probe, G_BASE + 0x343870);
    uint64_t pad = probe.x[0];
    uint16_t keep_pad = M16(pad + 0xa2);
    uint32_t keep_time = M32(time), keep_bell = M32(bell), keep_frame = M32(frame), keep_cx = M32(camera + 0x30), keep_cy = M32(camera + 0x34);
    memcpy(keep_glob, (void *)(G_BASE + 0x890610), 0x30);
    fx_ped = (uint64_t)ped, fx_assoc = (uint64_t)assoc;
    for (int i = 0; i < 6000; i++) {
        noise((uint64_t)big, sizeof big);
        float px = frnd(-50.0f, 50.0f), py = frnd(-50.0f, 50.0f);
        memset(ped, 0, sizeof ped), memset(vehicle, 0, sizeof vehicle), memset(other, 0, sizeof other);
        MF32((uint64_t)ped + 0x40) = px, MF32((uint64_t)ped + 0x44) = py, MF32((uint64_t)ped + 0x48) = frnd(-8.0f, 8.0f);
        MF32((uint64_t)vehicle + 0x40) = px, MF32((uint64_t)vehicle + 0x44) = py;
        M64((uint64_t)ped + 0x70) = 0x1234;
        MF32((uint64_t)ped + 0x5a0) = rnd(5) ? 100.0f : 0.0f;
        M32((uint64_t)ped + 0x3dc) = rnd(2) ? 1 : rnd(2) ? 0xb : 0x13;
        M64((uint64_t)ped + 0x448) = rnd(3) ? 0 : (uint64_t)other;
        fx_vehicle = rnd(4) ? 0 : (uint64_t)vehicle;
        MF32((uint64_t)assoc + 0x18) = pick(0.0f, 1.0f);
        uint32_t count = rnd(7), now = rnd(200000);
        M32(p) = count, M32(p + 4) = count;
        M32(time) = now, M32(bell) = rnd(200000), M32(frame) = rnd(64);
        MF32(camera + 0x30) = px + frnd(-120.0f, 120.0f), MF32(camera + 0x34) = py + frnd(-120.0f, 120.0f);
        noise((uint64_t)objects, sizeof objects);
        for (int k = 0; k < 7; k++) {
            uint64_t ph = p + 8 + 0x58 * k, o = (uint64_t)objects + 0x200 * k;
            float spread = rnd(2) ? 1.2f : 150.0f;
            MF32(ph) = px + frnd(-spread, spread), MF32(ph + 4) = py + frnd(-spread, spread);
            M32(ph + 0x40) = rnd(2) ? now - 0xea60 - rnd(3) + 1 : rnd(200000);
            M64(ph + 0x48) = o;
            M32(ph + 0x50) = rnd(11);
            M8(ph + 0x54) = rnd(4) != 0;
            for (int j = 0x20; j < 0x28; j += 4) MF32(o + j) = frnd(-1.0f, 1.0f);
            MF32(o + 0x40) = MF32(ph), MF32(o + 0x44) = MF32(ph + 4);
            if (rnd(2)) MF32(o + 0x40) = px + frnd(-2.0f, 2.0f), MF32(o + 0x44) = py + frnd(-2.0f, 2.0f);
            M64(o + 0x50) = rnd(3) ? (uint64_t)matrices + 0x40 * k : 0;
        }
        M32(G_BASE + 0x890610) = rnd(200000);
        M8(G_BASE + 0x890614) = rnd(2);
        M8(G_BASE + 0x890620) = rnd(3) == 0;
        fx_nranges = 0;
        watch((uint64_t)big, sizeof big);
        watch((uint64_t)ped, sizeof ped);
        watch((uint64_t)objects, sizeof objects);
        watch((uint64_t)matrices, sizeof matrices);
        watch((uint64_t)assoc, sizeof assoc);
        watch((uint64_t)other, sizeof other);
        watch(G_BASE + 0x890610, 0x30);
        watch(pad + 0xa2, 2);
        A(p, 0, 0); T(3d3b5c, 0);

        /* grabbing a phone: sometimes none is near enough, which writes in front of the list */
        fx_nranges = 0;
        watch((uint64_t)big, sizeof big);
        uint32_t n = rnd(12);
        M32(p) = n, M32(p + 4) = rnd(n + 2);
        rg_s[0] = px, rg_s[1] = py;
        A(p, 0, 0); T(3d4288, 32);
        A(p, 0, 0); T(3d39ac, 0);
        T(3d3ac0, 0);
    }
    M16(pad + 0xa2) = keep_pad;
    M32(time) = keep_time, M32(bell) = keep_bell, M32(frame) = keep_frame;
    M32(camera + 0x30) = keep_cx, M32(camera + 0x34) = keep_cy;
    memcpy((void *)(G_BASE + 0x890610), keep_glob, 0x30);
}

static void zone_box(uint64_t z) {
    for (int j = 0; j < 3; j++) {
        float lo = (float)((int)rnd(9) - 6), size = (float)rnd(9);
        MF32(z + 8 + 4 * j) = lo, MF32(z + 0x14 + 4 * j) = lo + size;
    }
}
static void test_zone_tree(CPU *c) {
    static const char *labels[] = {"AB", "ABC", "X", "PORT", "LONGEST"};
    static uint8_t tz[0x80], nav[72 * 0x48], info[32 * 0x48], data[64 * 0x44], map[32 * 0x48], out[0x80], point[16], label[32], player[2][0x300], writer[16];
    uint64_t t = (uint64_t)tz, global = GOT_(0x7f9310), players = GOT_(0x7f9120) + M8(GOT_(0x7f9118)) * 0x1a0;
    uint64_t current = GOT_(0x7f9a10), hour = GOT_(0x7f9770), text = GOT_(0x7f97d0);
    uint64_t keep_global = M64(global), keep_player = M64(players), keep_vehicle = M64(players + 8);
    uint32_t keep_current = M32(current);
    uint8_t keep_hour = M8(hour);
    uint16_t keep_text = M16(text);
    for (int i = 0; i < 2000; i++) {
        uint32_t n = 1 + rnd(24), nm = rnd(20), ni = rnd(20);
        noise(t, sizeof tz), noise((uint64_t)data, sizeof data);
        memset(nav, 0, sizeof nav), memset(info, 0, sizeof info), memset(map, 0, sizeof map);
        M64(t + 8) = (uint64_t)nav, M64(t + 0x10) = (uint64_t)info, M64(t + 0x18) = (uint64_t)data, M64(t + 0x28) = (uint64_t)map;
        M16(t + 4) = rnd(8), M16(t + 0x20) = n, M16(t + 0x22) = ni, M16(t + 0x24) = rnd(20), M16(t + 0x78) = nm, M16(t + 0x7a) = 0;
        for (int k = 0; k < 32; k++) {
            uint64_t z[3] = {(uint64_t)nav + 0x48 * k, (uint64_t)info + 0x48 * k, (uint64_t)map + 0x48 * k};
            for (int a = 0; a < 3; a++) {
                strcpy((char *)z[a], labels[rnd(5)]);
                zone_box(z[a]);
                M32(z[a] + 0x20) = rnd(3);
                M32(z[a] + 0x24) = rnd(6);
                M16(z[a] + 0x28) = rnd(64), M16(z[a] + 0x2a) = rnd(64);
            }
        }
        for (int j = 0; j < 3; j++) MF32((uint64_t)nav + 8 + 4 * j) = -100.0f, MF32((uint64_t)nav + 0x14 + 4 * j) = 100.0f;
        for (int j = 0; j < 3; j++) MF32((uint64_t)point + 4 * j) = rnd(8) ? (float)((int)rnd(9) - 4) : anyf(-200.0f, 200.0f);
        M32(current) = rnd(6);
        M8(hour) = rnd(24);
        for (int k = 0; k < 10; k++) label[k] = rnd(2) ? 'a' + rnd(26) : "A1_ {@"[rnd(6)];
        label[rnd(10)] = 0, label[10] = 0;
        strcpy((char *)label + 16, labels[rnd(5)]);
        uint64_t zone = (uint64_t)nav + 0x48 * rnd(n), outer = (uint64_t)nav + 0x48 * rnd(n), pt = (uint64_t)point;

        /* the tree: the original inserts the first zones, then each way of inserting is compared */
        uint32_t built = 1 + rnd(n);
        fx_nranges = 0;
        watch((uint64_t)nav, sizeof nav);
        watch(t, sizeof tz);
        A(t, 0, 0); T(37fd2c, 0);
        for (uint32_t k = 1; k < n; k++) M64((uint64_t)nav + 0x48 * k + 0x30) = 0, M64((uint64_t)nav + 0x48 * k + 0x38) = 0, M64((uint64_t)nav + 0x48 * k + 0x40) = 0;
        M64((uint64_t)nav + 0x30) = 0;
        for (uint32_t k = 1; k < built; k++) {
            extern void G_37fe8c_orig(CPU *);
            CPU keep = *c;
            c->x[0] = t, c->x[1] = (uint64_t)nav + 0x48 * k;
            G_37fe8c_orig(c);
            *c = keep;
        }
        if (built < n) {
            A(t, (uint64_t)nav + 0x48 * built, nav); T(37ff90, 32);
            A(t, (uint64_t)nav + 0x48 * built, 0); T(37fe8c, 32);
        }
        A(t, zone, outer); T(37fafc, 32);
        A(t, 0, 0); T(37f9ec, 0);

        /* searches */
        fx_nranges = 0;
        watch(t, sizeof tz);
        uint32_t type = rnd(5);
        A(t, label + 16, type); T(380100, 64);
        A(t, label + 16, type); T(380268, 32);
        M16(t + 4) = rnd(12);
        A(t, label + 16, type); T(3803ac, 32);
        A(t, rnd(20), 0); T(38022c, 64);
        A(t, rnd(20), 0); T(380240, 64);
        A(t, rnd(20), 0); T(380254, 64);
        A(t, pt, 0); T(3804fc, 64);
        A(t, pt, rnd(2)); T(380774, 64);
        A(t, pt, 0); T(37f37c, 32);
        fx_nranges = 0;
        noise((uint64_t)out, sizeof out);
        watch((uint64_t)out, sizeof out);
        A(t, pt, out); T(380a60, 0);
        A(t, pt, 0); T(381194, 32);

        /* the player's level */
        noise((uint64_t)player[0], 0x10);
        M64(players) = rnd(4) ? (uint64_t)player[0] : 0;
        M64(players + 8) = rnd(2) ? (uint64_t)player[1] : 0;
        M8((uint64_t)player[1] + 0x2cd) = rnd(16);
        for (int j = 0; j < 4; j++) MF32((uint64_t)player[1] + 0x40 + 4 * j) = (float)((int)rnd(9) - 4);
        fx_nranges = 0;
        watch(t, sizeof tz);
        A(t, 0, 0); T(37f2d4, 0);

        /* saving */
        A(t, writer, 0); T(381340, 0);

        /* creating a zone */
        for (int k = 0; k < 6; k++) rg_s[k] = anyf(-9.0f, 9.0f);
        fx_nranges = 0;
        watch((uint64_t)label, 16);
        watch(t, sizeof tz);
        watch((uint64_t)nav, sizeof nav), watch((uint64_t)info, sizeof info), watch((uint64_t)map, sizeof map);
        rg_x[3] = rnd(6);
        A(t, label, rnd(5)); T(37f510, 0);

        /* a fresh set-up over garbage */
        M64(global) = t;
        fx_nranges = 0;
        noise(t, sizeof tz);
        noise((uint64_t)fx_arena + 0x200, 0xc000);
        watch(t, sizeof tz);
        watch((uint64_t)fx_arena + 0x200, 0xc000);
        A(t, 0, 0); T(37ecb8, 0);

        fx_nranges = 0;
        watch(text, 2);
        T(32ecdc, 0);
        T(32ecec, 0);
        T(32ecf0, 0);
    }
    M64(global) = keep_global, M64(players) = keep_player, M64(players + 8) = keep_vehicle;
    M32(current) = keep_current;
    M8(hour) = keep_hour;
    M16(text) = keep_text;
    rt_log("porttest: coverage answer %u ring %u pickup %u indexed %u patch %u\n", fx_seen[0], fx_seen[1], fx_seen[2], fx_seen[3], fx_seen[4]);
    rt_log("porttest: callee ports of the four classes done, %d mismatches\n", fx_failures);
}
#undef A
#undef T

void porttest_collision(CPU *c);
void porttest_path(CPU *c);
void porttest_model(CPU *c);
void porttest_models(CPU *c);
void porttest_game(CPU *c);
void porttest_small(CPU *c);
void porttest_darkel(CPU *c);
void porttest_batch1(CPU *c);
void porttest_batch2(CPU *c);
void porttest_batch3(CPU *c);
void porttest_gangfire(CPU *c);
void porttest_garplane(CPU *c);
void porttest_vehpad(CPU *c);
void porttest_pedstate(CPU *c);
void porttest_pedwork(CPU *c);
void porttest_playerveh(CPU *c);
void porttest_vehicles_1(CPU *c);
void porttest_vehicles_2(CPU *c);
void porttest_vehicles_3(CPU *c);
void porttest_vehicles_4(CPU *c);
void porttest_world_4(CPU *c);
void porttest_world_3(CPU *c);
void porttest_world_2(CPU *c);
void porttest_world_1(CPU *c);
void porttest_peds_1(CPU *c);
void porttest_peds_2(CPU *c);
void porttest_peds_3(CPU *c);
void porttest_peds_4(CPU *c);
void porttest_misc_1(CPU *c);
void porttest_misc_2(CPU *c);
void porttest_misc_3(CPU *c);
void porttest_misc_4(CPU *c);
void porttest_misc_5(CPU *c);
void porttest_misc_6(CPU *c);
void porttest_misc_7(CPU *c);
void porttest_misc_8(CPU *c);
void porttest_misc_9(CPU *c);
void porttest_core_1(CPU *c);
void porttest_core_2(CPU *c);
void porttest_core_3(CPU *c);
void porttest_stream(CPU *c);
void porttest_world(CPU *c);
void porttest_rsl(CPU *c);
void porttest_area(CPU *c);

void port_test(CPU *c) {
    static int done, waited;
    if (done) return;
    const char *at = getenv("LCS_PORT_TEST_AT"); /* calls to wait first, for the tests that need a loaded world */
    if (at && ++waited < atoi(at)) return;
    done = 1;
    const char *e = getenv("LCS_PORT_TEST");
    if (!e || *e != '1') return;
    srand(1);
    test_small(c);
    test_padraw(c);
    test_audio_garage(c);
    test_stats_radar(c);
    test_debug_zones(c);
    test_phone(c);
    test_sprite(c);
    test_sprite_draw(c);
    test_phone_update(c);
    test_zone_tree(c);
    porttest_collision(c);
    porttest_path(c);
    porttest_model(c);
    porttest_models(c);
    porttest_game(c);
    porttest_small(c);
    porttest_darkel(c);
    porttest_batch1(c);
    porttest_batch2(c);
    porttest_batch3(c);
    porttest_gangfire(c);
    porttest_garplane(c);
    porttest_vehpad(c);
    porttest_pedstate(c);
    porttest_pedwork(c);
    porttest_playerveh(c);
    porttest_vehicles_1(c);
    porttest_vehicles_2(c);
    porttest_vehicles_3(c);
    porttest_vehicles_4(c);
    porttest_world_4(c);
    porttest_world_3(c);
    porttest_world_2(c);
    porttest_world_1(c);
    porttest_peds_1(c);
    porttest_peds_2(c);
    porttest_peds_3(c);
    porttest_peds_4(c);
    porttest_misc_1(c);
    porttest_misc_2(c);
    porttest_misc_3(c);
    porttest_misc_4(c);
    porttest_misc_5(c);
    porttest_misc_6(c);
    porttest_misc_7(c);
    porttest_misc_8(c);
    porttest_misc_9(c);
    porttest_core_1(c);
    porttest_core_2(c);
    porttest_core_3(c);
    porttest_stream(c);
    porttest_world(c);
    porttest_rsl(c);
    porttest_area(c);
    for (int i = 0; i < 4000; i++) {
        memset(nodes, 0, sizeof nodes);
        fill_assoc(assoc, hier);
        fill_assoc(other, hier2);
        call(c, 0x2e91d4, (uint64_t)assoc, 0, pick(0.0f, 0.5f), 0);
        fill_assoc(assoc, hier);
        call(c, 0x2e973c, (uint64_t)assoc, 0, pick(0.0f, 1.0f), pick(0.0f, 2.0f));
        fill_assoc(assoc, hier);
        call(c, 0x2e6d64, (uint64_t)assoc, 0, pick(0.0f, 8.0f), 0);
        fill_assoc(assoc, hier);
        call(c, 0x2e6e0c, (uint64_t)assoc, (uint64_t)other, 0, 0);
        fill_assoc(assoc, hier);
        call(c, 0x2e6ed8, (uint64_t)assoc, 0, pick(0.0f, 8.0f), 0);
        call(c, 0x2e6f84, (uint64_t)assoc, 0, pick(-1.0f, 1.0f), pick(-8.0f, 8.0f));
        call(c, 0x2e6f98, (uint64_t)assoc, 0, pick(-1.0f, 1.0f), pick(-8.0f, 8.0f));
        /* key frame node: playing with time left, or stopped */
        fill_assoc(assoc, hier);
        memset(node, 0, sizeof node);
        M64((uint64_t)node + 0x28) = (uint64_t)assoc;
        MF32((uint64_t)assoc + 0x14) = frnd(0.0f, 0.2f); /* never past the frame while playing */
        MF32((uint64_t)node + 0x18) = rnd(2) ? frnd(0.5f, 2.0f) : 0.0f;
        if (MF32((uint64_t)node + 0x18) == 0.0f) M16((uint64_t)assoc + 0x10) &= ~1u;
        call(c, 0x2e762c, (uint64_t)node, 0, 0, 0);
        /* advance through packed key frames */
        fill_assoc(assoc, hier);
        int count = (int)rnd(8);
        uint16_t flags = rnd(2) ? 2 : 0;
        unsigned stride = flags ? 16 : 10;
        for (unsigned k = 0; k < 16; k++) M16((uint64_t)frames + k * stride % 240 + 8) = (uint16_t)(0x2c00 + rnd(0x1000));
        memset(seq, 0, sizeof seq);
        M16((uint64_t)seq) = flags;
        M16((uint64_t)seq + 2) = (uint16_t)count;
        M64((uint64_t)seq + 8) = (uint64_t)frames;
        memset(node, 0, sizeof node);
        M64((uint64_t)node + 8) = count > 0 ? rnd((unsigned)count) * stride : 0;
        MF32((uint64_t)node + 0x18) = pick(-3.0f, 0.5f);
        M64((uint64_t)node + 0x20) = (uint64_t)seq;
        M64((uint64_t)node + 0x28) = (uint64_t)assoc;
        call(c, 0x2e765c, (uint64_t)node, 0, 0, 0);
    }
    /* the per-frame skeleton update: a chain of associations on a clump without bones */
    {
        static uint8_t chain[12 * 0x60], hiers[12 * 0x30], group[0x40], frame[0xc0], sub[8], clump[0x30], bones[0x20];
        for (int i = 0; i < 4000; i++) {
            int n = (int)rnd(13);
            memset(group, 0, sizeof group); memset(frame, 0, sizeof frame); memset(sub, 0, sizeof sub);
            memset(clump, 0, sizeof clump); memset(bones, 0, sizeof bones);
            M64((uint64_t)group + 8) = (uint64_t)frame;
            M64((uint64_t)group + 0x30) = (uint64_t)clump;
            M64((uint64_t)frame + 0xb0) = (uint64_t)sub;
            M64((uint64_t)clump) = n ? (uint64_t)chain : 0;
            M64((uint64_t)clump + 0x20) = (uint64_t)bones;
            for (int k = 0; k < n; k++) {
                uint8_t *a = chain + k * 0x60, *h = hiers + k * 0x30;
                fill_assoc(a, h);
                M64((uint64_t)a) = k + 1 < n ? (uint64_t)(a + 0x60) : 0;
                M64((uint64_t)h) = rnd(5) ? 1 : 0; /* without it the association takes no part */
                if (!rnd(4)) M16((uint64_t)a + 0x10) |= 0x21;
            }
            call(c, 0x2e8e20, (uint64_t)group, 0, pick(-0.1f, 0.5f), 0);
        }
    }
    rt_log("porttest: 4000 rounds of the animation ports done\n");
    /* matrix and angle ports (engine/src/math.rs) */
    {
        static float a[20], b[20], rsl[16], roots[2];
        for (int i = 0; i < 4000; i++) {
            for (int k = 0; k < 16; k++) { a[k] = pick(-50.0f, 50.0f); b[k] = pick(-50.0f, 50.0f); }
            M64((uint64_t)a + 0x40) = rnd(2) ? (uint64_t)rsl : 0; /* with and without an attached RslMatrix */
            M64((uint64_t)b + 0x40) = 0;
            call(c, 0x34a1d0, (uint64_t)a, (uint64_t)b, 0, 0);
            call(c, 0x351de8, (uint64_t)a, (uint64_t)b, 0, 0);
            call(c, 0x351de8, (uint64_t)a, (uint64_t)a, 0, 0); /* in place */
            float keep = c->v[2].f[0];
            c->v[2].f[0] = pick(-7.0f, 7.0f);
            call(c, 0x5079c8, (uint64_t)a, 0, pick(-7.0f, 7.0f), pick(-7.0f, 7.0f));
            c->v[2].f[0] = pick(-20.0f, 20.0f);
            call(c, 0x33ca3c, (uint64_t)&roots[0], (uint64_t)&roots[1], pick(-20.0f, 20.0f), pick(-20.0f, 20.0f));
            c->v[2].f[0] = keep;
            call(c, 0x33c8b8, 0, 0, pick(-2000.0f, 2000.0f), 0);
            call(c, 0x33c9c0, 0, 0, pick(-50.0f, 50.0f), pick(-50.0f, 50.0f));
        }
        rt_log("porttest: 4000 rounds of the math ports done\n");
    }
    /* CPhysical ports (engine/src/physics.rs) on a made-up object */
    {
        static uint8_t ped[0x200];
        static float force[4], point[4], out[4];
        for (int i = 0; i < 4000; i++) {
            for (unsigned k = 0; k < sizeof ped / 4; k++) MF32((uint64_t)ped + 4 * k) = pick(-6.0f, 6.0f);
            MF32((uint64_t)ped + 0xf0) = frnd(0.5f, 3000.0f);
            MF32((uint64_t)ped + 0xf4) = frnd(0.5f, 3000.0f);
            MF32((uint64_t)ped + 0xfc) = rnd(2) ? frnd(0.0f, 0.1f) : frnd(0.1f, 1.0f);
            M64((uint64_t)ped + 0x58) = rnd(2) ? 0x10000 : 0;
            M8((uint64_t)ped + 0x12a) = (uint8_t)rnd(7);
            for (int k = 0; k < 6; k++) M64((uint64_t)ped + 0x130 + 8 * k) = 1 + rnd(8);
            for (int k = 0; k < 4; k++) { force[k] = pick(-900.0f, 900.0f); point[k] = pick(-5.0f, 5.0f); }
            CPU keep = *c;
            for (int k = 2; k < 6; k++) c->v[k].f[0] = pick(-5.0f, 5.0f);
            call(c, 0x348c4c, (uint64_t)ped, 0, pick(-900.0f, 900.0f), pick(-900.0f, 900.0f));
            call(c, 0x348c80, (uint64_t)ped, 0, pick(-900.0f, 900.0f), pick(-900.0f, 900.0f));
            call(c, 0x34e374, (uint64_t)ped, (uint64_t)force, 0, 0);
            c->x[2] = (uint64_t)point;
            call(c, 0x34e3d8, (uint64_t)ped, (uint64_t)force, 0, 0);
            call(c, 0x350064, (uint64_t)ped, (uint64_t)force, 0, 0);
            c->x[8] = (uint64_t)out;
            call(c, 0x34a078, (uint64_t)ped, (uint64_t)point, 0, 0);
            call(c, 0x348b4c, (uint64_t)ped, 0, 0, 0);
            call(c, 0x348afc, (uint64_t)ped, 0, 0, 0);
            call(c, 0x34de44, (uint64_t)ped, 1 + rnd(8), 0, 0);
            /* a real time step (the game is not running yet, so the global is still about zero) */
            float *tsp = (float *)M64(G_BASE + 0x7f91e8), tskeep = *tsp;
            *tsp = rnd(4) ? frnd(0.2f, 2.5f) : frnd(2.5f, 5.0f);
            /* spring and multiplayer forces (physics3.rs): draw every flag bit, both signs of dot and the clamp ends */
            {
                static float dir[4], normal[4], rel[4], spout[4];
                M16((uint64_t)ped + 0x182) = (uint16_t)rnd(0x10000);
                for (int k = 0; k < 4; k++) {
                    dir[k] = pick(-3.0f, 3.0f); normal[k] = pick(-3.0f, 3.0f); rel[k] = pick(-60.0f, 60.0f);
                }
                callx(c, 0x348688, (uint64_t)ped, (uint64_t)force, (uint64_t)point, 0, 0, 0, 0.0f);
                c->v[1].f[0] = pick(-0.5f, 1.5f); c->v[2].f[0] = pick(-4.0f, 4.0f);
                callx(c, 0x3506fc, (uint64_t)ped, (uint64_t)dir, (uint64_t)point, (uint64_t)spout, 0, 0, pick(-8.0f, 8.0f));
                c->v[1].f[0] = pick(-0.5f, 1.5f); c->v[2].f[0] = pick(-4.0f, 4.0f);
                callx(c, 0x3508d0, (uint64_t)ped, (uint64_t)dir, (uint64_t)point, (uint64_t)normal, (uint64_t)spout, 0, pick(-8.0f, 8.0f));
                c->v[1].f[0] = pick(-3.0f, 3.0f);
                callx(c, 0x350af0, (uint64_t)ped, (uint64_t)dir, (uint64_t)point, (uint64_t)rel, 0, 0, pick(-3.0f, 3.0f));
            }
            /* ApplyFriction(float, CColPoint&): surfaces that throw sparks (table at 0x23a920 returns 1) are left out, the
               port would call AddParticle on a world that is not set up yet */
            {
                static uint8_t colp[0x40];
                static const uint8_t quiet[] = {0, 1, 2, 3, 5, 17, 18, 19, 20, 21, 22, 23, 25, 26, 29, 30, 33, 34, 200};
                for (int k = 0; k < 0x24; k += 4) MF32((uint64_t)colp + k) = pick(-5.0f, 5.0f);
                for (int k = 0x14; k < 0x20; k += 4) MF32((uint64_t)colp + k) = pick(-1.0f, 1.0f);
                M8((uint64_t)colp + 0x24) = quiet[rnd(sizeof quiet)];
                M8((uint64_t)colp + 0x26) = (uint8_t)rnd(6);
                M8((uint64_t)ped + 0x59) = (uint8_t)rnd(256);
                /* the earlier calls of the round clear the friction speeds: draw all of them again, also very small ones and
                   a light object so the stopping impulse (-mass * speed) is the one that is picked */
                for (int k = 0x90; k < 0xd0; k += 4) MF32((uint64_t)ped + k) = pick(-6.0f, 6.0f) * (rnd(3) == 0 ? 0.02f : 1.0f);
                if (rnd(3) == 0) MF32((uint64_t)ped + 0xf0) = frnd(0.5f, 4.0f);
                callx(c, 0x350e70, (uint64_t)ped, (uint64_t)colp, 0, 0, 0, 0, pick(-1.0f, 2.0f));
            }
            /* CSurfaceTable lookups (surface.rs): every byte value, also with junk above it, and a random wetness */
            {
                static uint8_t colp[0x40];
                /* the tables are not loaded this early: point both at our own storage for the duration */
                static float matrix[512];
                uint64_t wslot = M64(G_BASE + 0x7f9278), mslot = M64(G_BASE + 0x7fa6d8);
                float wkeep = MF32(wslot); uint64_t mkeep = M64(mslot);
                for (int k = 0; k < 512; k++) matrix[k] = pick(-2.0f, 2.0f);
                MF32(wslot) = pick(-1.0f, 1.5f);
                M64(mslot) = (uint64_t)matrix;
                M8((uint64_t)colp + 0x24) = (uint8_t)(rnd(3) ? rnd(0x23) : rnd(256));
                M8((uint64_t)colp + 0x26) = (uint8_t)(rnd(3) ? rnd(0x23) : rnd(256));
                callx(c, 0x36a3f8, (uint64_t)colp, 0, 0, 0, 0, 0, 0.0f);
                uint32_t sv = rnd(3) ? (uint32_t)rnd(0x24) : (uint32_t)rnd(0x10000) | ((uint32_t)rnd(0x10000) << 16);
                callx(c, 0x36a450, sv, 0, 0, 0, 0, 0, 0.0f);
                callx(c, 0x36a478, sv, 0, 0, 0, 0, 0, 0.0f);
                callx(c, 0x36a530, sv, 0, 0, 0, 0, 0, 0.0f);
                MF32(wslot) = wkeep; M64(mslot) = mkeep;
            }
            /* ApplyCollision(CColPoint&, float&) against something fixed (physics10.rs): both forms, steep and flat normals */
            {
                static uint8_t colp[0x40], body[0x400];
                static float imp[1];
                uint64_t flag = M64(G_BASE + 0x7f9e28), flagkeep = M8(flag);
                memcpy(body, ped, sizeof ped);
                M8(flag) = (uint8_t)rnd(2);
                M64((uint64_t)body + 0x58) = (M64((uint64_t)body + 0x58) & ~0xffull) | (rnd(2) ? 4u : (unsigned)(rnd(4) * 2));
                M8((uint64_t)body + 0x59) = (uint8_t)(rnd(256) & (rnd(3) ? ~0x20u : ~0u));
                M16((uint64_t)body + 0x182) = (uint16_t)(rnd(0x10000) & (rnd(3) ? ~4u : ~0u));
                MF32((uint64_t)body + 0x100) = pick(-0.5f, 1.0f);
                float scale = rnd(3) == 0 ? 0.3f : 6.0f;
                for (int k = 0; k < 3; k++) MF32((uint64_t)body + 0x90 + 4 * k) = frnd(-1.0f, 1.0f) * scale;
                for (int k = 0xa0; k < 0xd0; k += 4) MF32((uint64_t)body + k) = pick(-3.0f, 3.0f);
                for (int k = 0; k < 0x24; k += 4) MF32((uint64_t)colp + k) = pick(-5.0f, 5.0f);
                for (int k = 0x14; k < 0x20; k += 4) MF32((uint64_t)colp + k) = pick(-1.0f, 1.0f);
                if (rnd(3) == 0) MF32((uint64_t)colp + 0x1c) = frnd(0.0f, 0.9f);
                callx(c, 0x34dfb8, (uint64_t)body, (uint64_t)colp, (uint64_t)imp, 0, 0, 0, 0.0f);
                M8(flag) = (uint8_t)flagkeep;
            }
            /* GetSpeed and GetBoundRect (physics11.rs) */
            {
                static uint8_t body[0x400], info[0x40], sphere[0x20], matrix[0x40];
                static uint64_t table[8];
                uint64_t var = M64(G_BASE + 0x7f8fb0), keep = M64(var);
                memcpy(body, ped, sizeof ped);
                for (int k = 0x90; k < 0xd0; k += 4) MF32((uint64_t)body + k) = pick(-6.0f, 6.0f);
                for (int k = 0x10; k < 0x50; k += 4) MF32((uint64_t)body + k) = pick(-4.0f, 4.0f);
                M16((uint64_t)body + 0x7c) = (uint16_t)(1 + rnd(5));
                table[M16((uint64_t)body + 0x7c)] = (uint64_t)info;
                M64((uint64_t)info + 0x30) = (uint64_t)sphere;
                for (int k = 0; k < 16; k += 4) MF32((uint64_t)sphere + k) = pick(-20.0f, 20.0f);
                M64(var) = (uint64_t)table;
                (void)matrix;
                c->v[1].f[0] = pick(-5.0f, 5.0f); c->v[2].f[0] = pick(-5.0f, 5.0f);
                callx(c, 0x54b9ac, (uint64_t)body, 0, 0, 0, 0, (uint64_t)matrix, pick(-5.0f, 5.0f));
                callx(c, 0x347a44, (uint64_t)body, 0, 0, 0, 0, 0, 0.0f);
                M64(var) = keep;
            }
            /* CCarCtrl pure helpers (carctrl.rs) */
            {
                static uint8_t body[0x400], nodes[40 * 0x14];
                static uint64_t holder;
                uint64_t var = M64(G_BASE + 0x7f9338), keep = M64(var);
                for (int k = 0; k < 40; k++) {
                    int16_t x = (int16_t)(rnd(2000) - 1000), y = (int16_t)(rnd(2000) - 1000);
                    if (rnd(8) == 0) { x = (int16_t)M16((uint64_t)nodes + 4); y = (int16_t)M16((uint64_t)nodes + 6); }
                    M16((uint64_t)nodes + k * 0x14 + 4) = (uint16_t)x; M16((uint64_t)nodes + k * 0x14 + 6) = (uint16_t)y;
                }
                holder = (uint64_t)nodes;
                M64(var) = (uint64_t)&holder;
                callx(c, 0x3b9bf8, rnd(40), rnd(40), rnd(40), 0, 0, 0, 0.0f);
                M64(var) = keep;
                M16((uint64_t)body + 0x7c) = rnd(2) ? 0x9e : (uint16_t)rnd(300);
                callx(c, 0x3bc788, (uint64_t)body, 0, 0, 0, 0, 0, 0.0f);
                c->v[1].f[0] = frnd(0.0f, 1.0f); c->v[2].f[0] = c->v[1].f[0] + frnd(0.0f, 2.0f); c->v[3].f[0] = pick(-0.5f, 1.5f);
                callx(c, 0x3ba214, 0, 0, 0, 0, 0, 0, pick(-40.0f, 40.0f));
            }
            /* CCarCtrl steering towards a point (carctrl.rs 0x3bab9c); the branch that calls 0x3b75e8 (state 2) is left to the street run */
            {
                static uint8_t veh[0x400]; static float outs[3]; static uint8_t hand[1];
                for (int k = 0x20; k < 0x28; k += 4) MF32((uint64_t)veh + k) = rnd(10) == 0 ? 0.0f : pick(-1.0f, 1.0f);
                for (int k = 0x40; k < 0x48; k += 4) MF32((uint64_t)veh + k) = pick(-50.0f, 50.0f);
                for (int k = 0x90; k < 0x9c; k += 4) MF32((uint64_t)veh + k) = rnd(4) == 0 ? 0.0f : pick(-1.0f, 1.0f);
                M16((uint64_t)veh + 0x7c) = rnd(2) ? 0x9e : (uint16_t)rnd(300);
                M8((uint64_t)veh + 0x1c5) = (uint8_t)(rnd(2) ? 0 : 1 + rnd(1) * 2 + (rnd(2) ? 4 : 0));
                M8((uint64_t)veh + 0x1d0) = (uint8_t)(rnd(3) ? rnd(60) : 256 - rnd(30));
                c->v[1].f[0] = pick(-60.0f, 60.0f);
                c->x[5] = (uint64_t)hand;
                callx(c, 0x3bab9c, (uint64_t)veh, 0, (uint64_t)&outs[0], (uint64_t)&outs[1], (uint64_t)&outs[2], 0, pick(-60.0f, 60.0f));
            }
            /* CCarCtrl reset, head-to-point and ramming (carctrl.rs); the car has nobody aboard, so ending a mission does nothing */
            {
                static const int slots[] = {0x7f90c0, 0x7f9ef8, 0x7faea0, 0x7faea8, 0x7faeb0, 0x7faf08, 0x7fae80, 0x7fae78, 0x7fae90, 0x7faf00, 0x7faec8};
                static uint8_t fake[11][0x40]; uint64_t saved[11];
                for (int k = 0; k < 11; k++) { saved[k] = M64(G_BASE + slots[k]); M64(G_BASE + slots[k]) = (uint64_t)fake[k]; for (int j = 0; j < 0x30; j++) fake[k][j] = (uint8_t)rnd(256); }
                callx(c, 0x3ba14c, 0, 0, 0, 0, 0, 0, 0.0f);
                for (int k = 0; k < 11; k++) M64(G_BASE + slots[k]) = saved[k];

                static uint8_t veh[0x400]; static float outs[3]; static uint8_t hand[1];
                memset(veh, 0, sizeof veh);
                for (int k = 0x20; k < 0x28; k += 4) MF32((uint64_t)veh + k) = pick(-1.0f, 1.0f);
                for (int k = 0x40; k < 0x48; k += 4) MF32((uint64_t)veh + k) = pick(-8.0f, 8.0f);
                float speed = rnd(2) ? 0.001f : rnd(2) ? 0.03f : 1.0f;
                for (int k = 0x90; k < 0x9c; k += 4) MF32((uint64_t)veh + k) = frnd(-speed, speed);
                MF32((uint64_t)veh + 0x38) = pick(-1.0f, 1.0f);
                M16((uint64_t)veh + 0x7c) = rnd(2) ? 0x9e : (uint16_t)rnd(300);
                M8((uint64_t)veh + 0x1c6) = (uint8_t)(rnd(2) ? 0x12 + rnd(2) : rnd(32));
                M8((uint64_t)veh + 0x1d0) = (uint8_t)rnd(60);
                M8((uint64_t)veh + 0x2cd) = (uint8_t)rnd(4);
                M16((uint64_t)veh + 0x2fc) = (uint16_t)(rnd(3) == 0 ? 0x9c0 + rnd(10) : rnd(3) ? rnd(3000) : 0xfff0 + rnd(16));
                callx(c, 0x4f9468, (uint64_t)veh, 0, 0, 0, 0, 0, 0.0f);
                float px = pick(-12.0f, 12.0f), py = pick(-12.0f, 12.0f);
                c->v[1].f[0] = py; c->v[2].f[0] = frnd(-speed, speed); c->v[3].f[0] = frnd(-speed, speed);
                callx(c, 0x3baf08, (uint64_t)veh, (uint64_t)&outs[0], (uint64_t)&outs[1], (uint64_t)&outs[2], (uint64_t)hand, 0, px);
                c->v[1].f[0] = py; c->v[2].f[0] = frnd(-0.3f, 0.3f); c->v[3].f[0] = frnd(-0.3f, 0.3f);
                if (getenv("LCS_PORT_TEST_AT")) callx(c, 0x3bae38, (uint64_t)veh, (uint64_t)&outs[0], (uint64_t)&outs[1], (uint64_t)&outs[2], (uint64_t)hand, 0, px);
            }
            /* CCarCtrl bookkeeping (carctrl.rs): the two-slot recent list, the id test and the lane state */
            {
                static uint64_t list[2]; static uint32_t times[2], timer; static uint8_t info[0x200], obj[0x400];
                static uint64_t infoptr;
                uint64_t s_list = M64(G_BASE + 0x7faf00), s_times = M64(G_BASE + 0x7faf10), s_timer = M64(G_BASE + 0x7f9208), s_info = M64(G_BASE + 0x7f9608);
                M64(G_BASE + 0x7faf00) = (uint64_t)list; M64(G_BASE + 0x7faf10) = (uint64_t)times;
                M64(G_BASE + 0x7f9208) = (uint64_t)&timer; M64(G_BASE + 0x7f9608) = (uint64_t)&infoptr; infoptr = (uint64_t)info;
                static const uint64_t ptrs[4] = {0, 0x1000, 0x2000, 0x3000};
                list[0] = ptrs[rnd(4)]; list[1] = ptrs[rnd(4)]; times[0] = rnd(5); times[1] = rnd(5); timer = rnd(100000);
                callx(c, 0x3bc7a8, ptrs[rnd(4)], 0, 0, 0, 0, 0, 0.0f);
                callx(c, 0x3bc824, ptrs[rnd(4)], 0, 0, 0, 0, 0, 0.0f);
                list[0] = ptrs[rnd(4)]; list[1] = ptrs[rnd(4)];
                callx(c, 0x3bc854, 0, 0, 0, 0, 0, 0, 0.0f);
                M16((uint64_t)info + 0x106) = (uint16_t)rnd(4); M16((uint64_t)info + 0x10a) = (uint16_t)rnd(4);
                callx(c, 0x3ba1e4, rnd(5) | (rnd(8) == 0 ? 0x10000u : 0u), 0, 0, 0, 0, 0, 0.0f);
                static uint32_t out[1];
                M32((uint64_t)obj + 0x2cd) = rnd(0x10000);
                callx(c, 0x3bc864, (uint64_t)obj, (uint64_t)out, 0, 0, 0, 0, 0.0f);
                M64(G_BASE + 0x7faf00) = s_list; M64(G_BASE + 0x7faf10) = s_times; M64(G_BASE + 0x7f9208) = s_timer; M64(G_BASE + 0x7f9608) = s_info;
            }
            /* ApplyCollisionAlt (physics7.rs): every vehicle kind, resting and fast contacts, both normal forms */
            {
                static uint8_t colp[0x40], other[0x200], shared[0x200];
                static float imp[1], msum[4], tsum[4];
                uint64_t slot = M64(G_BASE + 0x7f9608), slotkeep = M64(slot);
                                static uint8_t body[0x400];
                memcpy(body, ped, sizeof ped);
                M16((uint64_t)shared + 0x1b8) = (uint16_t)rnd(4);
                M64(slot) = (uint64_t)shared;
                M16((uint64_t)body + 0x7c) = (uint16_t)rnd(4);
                M8((uint64_t)body + 0x203) = (uint8_t)(1 + rnd(200));
                static const uint32_t kinds[] = {0, 2, 4, 4, 4, 4, 6, 8};
                M64((uint64_t)body + 0x58) = (M64((uint64_t)body + 0x58) & ~0xffull) | kinds[rnd(8)] | (rnd(3) == 0 ? 0x40u : rnd(2) ? 0xc0u : 0u);
                M8((uint64_t)body + 0x59) = (uint8_t)(rnd(256) & (rnd(4) ? ~0x20u : ~0u));
                if (rnd(2)) M64((uint64_t)body + 0x58) |= 1ull << 33; else M64((uint64_t)body + 0x58) &= ~(1ull << 33);
                M32((uint64_t)body + 0x3a8) = rnd(3) == 0 ? 5 : rnd(2) ? 1 : rnd(8);
                M16((uint64_t)body + 0x182) = (uint16_t)(rnd(0x10000) & (rnd(4) ? ~0x10u : ~0u));
                MF32((uint64_t)body + 0x38) = pick(-1.0f, 0.4f);
                MF32((uint64_t)body + 0x100) = pick(-0.5f, 1.0f);
                /* speeds around the resting limits (time step times 0.008) and around 0.1 squared */
                float scale = rnd(3) == 0 ? *tsp * 0.008f * frnd(0.0f, 2.6f) : rnd(2) ? 0.3f : 1.0f;
                for (int k = 0; k < 3; k++) MF32((uint64_t)body + 0x90 + 4 * k) = frnd(-1.0f, 1.0f) * scale;
                for (int k = 0xa0; k < 0xd0; k += 4) MF32((uint64_t)body + k) = pick(-3.0f, 3.0f) * (scale < 0.1f ? 0.01f : 1.0f);
                for (int k = 0; k < 0x24; k += 4) MF32((uint64_t)colp + k) = pick(-5.0f, 5.0f);
                for (int k = 0x14; k < 0x20; k += 4) MF32((uint64_t)colp + k) = pick(-1.0f, 1.0f);
                M8((uint64_t)colp + 0x26) = rnd(2) ? 0x16 : (uint8_t)rnd(40);
                M64((uint64_t)other + 0x58) = rnd(8);
                M16((uint64_t)other + 0x182) = (uint16_t)rnd(16);
                for (int k = 0; k < 4; k++) { msum[k] = pick(-3.0f, 3.0f); tsum[k] = pick(-3.0f, 3.0f); }
                c->x[5] = (uint64_t)tsum;
                callx(c, 0x350148, (uint64_t)body, (uint64_t)other, (uint64_t)colp, (uint64_t)imp, (uint64_t)msum, 0, 0.0f);
                M64(slot) = slotkeep;
            }
            /* ApplyFriction between two bodies (physics8.rs): all four pairs of turning and rigid bodies */
            {
                static uint8_t colp[0x40], one[0x200], two[0x200];
                uint8_t *body[2] = {one, two};
                float scale = rnd(3) == 0 ? 0.02f : 1.0f;
                for (int k = 0; k < 0x24; k += 4) MF32((uint64_t)colp + k) = pick(-3.0f, 3.0f);
                for (int k = 0x14; k < 0x20; k += 4) MF32((uint64_t)colp + k) = pick(-1.0f, 1.0f);
                for (int b = 0; b < 2; b++) {
                    memcpy(body[b], ped, sizeof one);
                    for (int k = 0x10; k < 0x4c; k += 4) MF32((uint64_t)body[b] + k) = pick(-2.0f, 2.0f);
                    for (int k = 0x90; k < 0xd0; k += 4) MF32((uint64_t)body[b] + k) = pick(-6.0f, 6.0f) * scale;
                    for (int k = 0x108; k < 0x114; k += 4) MF32((uint64_t)body[b] + k) = pick(-1.0f, 1.0f);
                    MF32((uint64_t)body[b] + 0xf0) = rnd(3) ? frnd(0.5f, 3000.0f) : frnd(0.5f, 4.0f);
                    MF32((uint64_t)body[b] + 0xf4) = rnd(3) ? frnd(0.5f, 3000.0f) : frnd(0.5f, 4.0f);
                    M64((uint64_t)body[b] + 0x58) = (rnd(2) ? 0x2000u : 0u) | (rnd(4) == 0 ? 4u : rnd(8));
                }
                callx(c, 0x351264, (uint64_t)one, (uint64_t)two, (uint64_t)colp, 0, 0, 0, rnd(3) ? pick(0.0f, 3.0f) : pick(-0.2f, 0.05f));
            }
            /* ApplyCollision between two bodies (physics9.rs): the response only, with every pair of turning and rigid bodies.
               The standing-object part and flag bit 15 are left out, their callees need a loaded world. */
            {
                static uint8_t colp[0x40], one[0x800], two[0x800];
                static float ia[1], ib[1];
                uint8_t *body[2] = {one, two};
                uint64_t cheatg = M64(G_BASE + 0x7f9e28);
                uint8_t cheatkeep = *(uint8_t *)cheatg;
                *(uint8_t *)cheatg = (uint8_t)(rnd(3) == 0);
                float scale = rnd(3) == 0 ? (rnd(2) ? 0.03f : 0.006f) : 1.0f;
                for (int k = 0; k < 0x24; k += 4) MF32((uint64_t)colp + k) = pick(-3.0f, 3.0f);
                for (int k = 0x14; k < 0x20; k += 4) MF32((uint64_t)colp + k) = pick(-1.0f, 1.0f);
                static const uint32_t kinds[] = {2, 4, 4, 4, 6, 6, 8};
                for (int b = 0; b < 2; b++) {
                    uint8_t *o = body[b];
                    memcpy(o, ped, sizeof ped);
                    for (int k = 0x10; k < 0x4c; k += 4) MF32((uint64_t)o + k) = pick(-2.0f, 2.0f);
                    for (int k = 0x90; k < 0xd0; k += 4) MF32((uint64_t)o + k) = pick(-6.0f, 6.0f) * scale;
                    for (int k = 0x108; k < 0x114; k += 4) MF32((uint64_t)o + k) = pick(-1.0f, 1.0f);
                    MF32((uint64_t)o + 0xf0) = rnd(3) ? frnd(0.5f, 3000.0f) : rnd(2) ? frnd(0.5f, 4.0f) : frnd(1900.0f, 9000.0f);
                    MF32((uint64_t)o + 0xf4) = rnd(3) ? frnd(0.5f, 3000.0f) : frnd(0.5f, 4.0f);
                    MF32((uint64_t)o + 0x100) = pick(-0.5f, 1.0f);
                    uint64_t fl = kinds[rnd(7)] | (rnd(2) ? 0x2000u : 0u) | (rnd(3) == 0 ? 0x40u : rnd(3) == 0 ? 0x20u : 0u);
                    if (rnd(2)) fl |= 1ull << 33;
                    if (rnd(4) == 0) fl |= 0x10;
                    M64((uint64_t)o + 0x58) = fl; /* bit 15 (+0x59 bit 7) stays clear */
                    M16((uint64_t)o + 0x182) = (uint16_t)(rnd(16) & (rnd(3) ? ~4u : ~0u));
                    M16((uint64_t)o + 0x1f5) = (uint16_t)rnd(0x10000);
                    M32((uint64_t)o + 0x3dc) = rnd(2) ? 0xb : rnd(16);
                    M64((uint64_t)o + 0x5d8) = rnd(2) ? (uint64_t)body[!b] : 0;
                }
                /* the wheeled-contact flag of A, for the lighter-ped case */
                if (rnd(2)) M8((uint64_t)one + 0x5c) |= 2;
                *ia = pick(-3.0f, 3.0f); *ib = pick(-3.0f, 3.0f);
                c->x[4] = (uint64_t)ib;
                callx(c, 0x34e4e8, (uint64_t)one, (uint64_t)two, (uint64_t)colp, (uint64_t)ia, (uint64_t)ib, 0, 0.0f);
                *(uint8_t *)cheatg = cheatkeep;
            }
            /* ApplyGravity (physics5.rs): plain fall, and the gravity cheat with a faked ground probe */
            {
                static uint8_t driver[0x800];
                uint8_t *cheat = (uint8_t *)M64(G_BASE + 0x7f9b20), cheatkeep = *cheat;
                uint64_t slot = M64(G_BASE + 0x7f9120) + 0x1a0 * (uint64_t)M8(M64(G_BASE + 0x7f9118)), slotkeep = M64(slot);
                float *up = (float *)(G_BASE + 0x85543c), upkeep[3] = {up[0], up[1], up[2]};
                uint64_t g1 = M64(G_BASE + 0x855448), g2 = M64(G_BASE + 0x855450);
                M16((uint64_t)ped + 0x182) = (uint16_t)rnd(0x10000);
                for (int k = 0; k < 4; k++) MF32((uint64_t)ped + 0x30 + 4 * k) = pick(-1.0f, 1.0f);
                *cheat = (uint8_t)rnd(3);
                M64(slot) = rnd(8) ? (uint64_t)driver : 0;
                M8((uint64_t)driver + 0x618) = (uint8_t)(rnd(8) != 0);
                M64((uint64_t)driver + 0x610) = rnd(4) ? (uint64_t)ped : 1;
                for (int k = 0; k < 3; k++) { up[k] = pick(-1.0f, 1.0f); los_normal[k] = pick(-1.0f, 1.0f); }
                if (!rnd(4)) M64(G_BASE + 0x855448) = 0; /* the statics not yet constructed */
                if (!rnd(4)) M64(G_BASE + 0x855450) = 0;
                *tsp = rnd(4) ? frnd(0.02f, 2.5f) : frnd(0.0f, 0.12f);
                los_hit = (int)rnd(2);
                los_fake = 1;
                call(c, 0x348810, (uint64_t)ped, 0, 0, 0);
                los_fake = 0;
                *cheat = cheatkeep; M64(slot) = slotkeep;
                up[0] = upkeep[0]; up[1] = upkeep[1]; up[2] = upkeep[2];
                M64(G_BASE + 0x855448) = g1; M64(G_BASE + 0x855450) = g2;
            }
            *tsp = tskeep;
            *c = keep;
        }
        rt_log("porttest: 4000 rounds of the physics ports done\n");
    }
    /* vehicle queries (engine/src/vehicle.rs) that need no model data */
    {
        static uint8_t car[0x800], handling[0x100], peds[2][0x80];
        static const uint64_t reads[] = {0x4f71a0, 0x4f93a0, 0x4f93f4, 0x4f9430, 0x4f9b84, 0x4f9468, 0x4f9484, 0x4f94b8,
                                         0x4f94e0, 0x4f950c, 0x4f9728, 0x4f9764, 0x4f9dfc, 0x4c64d8, 0x4d65c4, 0x4e2908,
                                         0x4f97c0, 0x4c8354, 0x4dae74};
        for (int i = 0; i < 4000; i++) {
            memset(car, 0, sizeof car);
            for (int k = 0x10; k < 0xb0; k += 4) MF32((uint64_t)car + k) = pick(-1.0f, 1.0f) * (rnd(2) ? 1.0f : 0.3f);
            M64((uint64_t)car + 0x58) = rnd(512);
            M16((uint64_t)car + 0x7c) = (uint16_t)(rnd(4) ? 0x80 + rnd(0x60) : rnd(2) ? 0x85 : 0xa7);
            M64((uint64_t)car + 0x188) = (uint64_t)handling;
            M8((uint64_t)handling + 0xcd) = (uint8_t)rnd(256);
            M16((uint64_t)handling + 0xce) = (uint16_t)rnd(16);
            M8((uint64_t)car + 0x242) = (uint8_t)rnd(2);
            M8((uint64_t)car + 0x243) = (uint8_t)rnd(2);
            M16((uint64_t)car + 0x244) = (uint16_t)(rnd(3) == 0 ? 0xffff : rnd(200));
            for (int k = 0; k < 2; k++) M16((uint64_t)peds[k] + 0x7c) = (uint16_t)rnd(8);
            M64((uint64_t)car + 0x248) = rnd(2) ? (uint64_t)peds[0] : 0;
            for (int k = 0; k < 8; k++) M64((uint64_t)car + 0x250 + 8 * k) = rnd(6) ? 0 : (uint64_t)peds[rnd(2)];
            M8((uint64_t)car + 0x294) = (uint8_t)rnd(9);
            M32((uint64_t)car + 0x310) = rnd(14);
            M32((uint64_t)car + 0x32c) = rnd(4);
            M32((uint64_t)car + 0x3a8) = rnd(2) ? 5 : 0;
            M8((uint64_t)car + 0x692) = (uint8_t)rnd(3);
            M8((uint64_t)car + 0x795) = (uint8_t)rnd(3);
            for (unsigned k = 0; k < sizeof reads / sizeof *reads; k++) call(c, reads[k], (uint64_t)car, 0, 0, 0);
            uint64_t ped = rnd(3) ? (uint64_t)peds[rnd(2)] : 0;
            call(c, 0x4f9104, (uint64_t)car, ped, 0, 0);
            call(c, 0x4f9264, (uint64_t)car, ped, 0, 0);
            call(c, 0x4f917c, (uint64_t)car, rnd(8), 0, 0);
            call(c, 0x4f9280, (uint64_t)car, rnd(8), 0, 0);
            call(c, 0x4f80d8, (uint64_t)car, 0, pick(-5.0f, 5.0f), pick(-5.0f, 5.0f));
            unsigned part = rnd(8);
            M64((uint64_t)car + 0x4c0 + 8 * part) = rnd(2);
            call(c, 0x4c5a08, (uint64_t)car, part, 0, 0);
            M64((uint64_t)car + 0x3b0 + 8 * part) = rnd(2);
            call(c, 0x4d9960, (uint64_t)car, part, 0, 0);
        }
        rt_log("porttest: 4000 rounds of the vehicle ports done\n");
    }
    /* ped ports (engine/src/ped.rs) that need no weapon data */
    {
        static uint8_t ped[0xe00], mates[3][0x700], stats[0x40];
        static const uint64_t plain[] = {0x41a628, 0x41b178, 0x41b1ac, 0x41b3f0, 0x41b6a4, 0x41c24c, 0x41de58, 0x41e4e8,
                                         0x42b25c, 0x42b27c, 0x42cbe0, 0x42cc00, 0x434ab0, 0x457248, 0x41b1bc, 0x41b370,
                                         0x42a020, 0x433dd0, 0x435f34, 0x434700};
        uint32_t now = M32(M64(G_BASE + 0x7f9208));
        for (int i = 0; i < 6000; i++) {
            for (unsigned k = 0; k < sizeof ped; k++) ped[k] = (uint8_t)rnd(256);
            for (int k = 0x20; k < 0x50; k += 4) MF32((uint64_t)ped + k) = pick(-1.5f, 1.5f);
            M32((uint64_t)ped + 0x270) = rnd(0x3a);
            M32((uint64_t)ped + 0x274) = rnd(4) ? rnd(0x3a) : M32((uint64_t)ped + 0x270);
            M32((uint64_t)ped + 0x370) = rnd(0x40);
            M32((uint64_t)ped + 0x3dc) = rnd(3) ? rnd(0x48) : rnd(2) ? 0x32 : 5;
            M32((uint64_t)ped + 0x3e0) = rnd(2) ? 0 : rnd(8);
            M32((uint64_t)ped + 0x3e4) = rnd(6);
            M32((uint64_t)ped + 0x3ec) = rnd(6);
            M64((uint64_t)ped + 0x1c0) &= rnd(2) ? ~0ull : ~0x1000001880ull;
            MF32((uint64_t)ped + 0x5a0) = pick(-10.0f, 100.0f);
            M8((uint64_t)ped + 0x618) = (uint8_t)rnd(2);
            M8((uint64_t)ped + 0x1d8) = (uint8_t)rnd(4);
            M64((uint64_t)ped + 0x630) = rnd(2);
            M32((uint64_t)ped + 0x650) = rnd(2) ? 0 : rnd(20);
            M64((uint64_t)ped + 0x658) = (uint64_t)stats;
            M64((uint64_t)ped + 0x280) = rnd(2);
            M32((uint64_t)ped + 0x818) = now + rnd(3) - 1;
            M32((uint64_t)ped + 0x82c) = now + rnd(3) - 1;
            M16((uint64_t)ped + 0x898) = (uint16_t)rnd(4);
            for (int k = 0; k < 3; k++) {
                M32((uint64_t)mates[k] + 0x650) = rnd(2) ? M32((uint64_t)ped + 0x650) : 99;
                M32((uint64_t)mates[k] + 0x270) = rnd(2) ? 0x11 : 3;
                M64((uint64_t)mates[k] + 0x280) = rnd(2);
                M64((uint64_t)ped + 0x848 + 8 * k) = (uint64_t)mates[k];
            }
            M64((uint64_t)ped + 0x7d0) = rnd(4) ? (uint64_t)mates[0] : 0;
            for (int k = 0x40; k < 0x4c; k += 4) MF32((uint64_t)mates[0] + k) = MF32((uint64_t)ped + k) + pick(-1.5f, 1.5f);
            for (unsigned k = 0; k < sizeof plain / sizeof *plain; k++) call(c, plain[k], (uint64_t)ped, 0, 0, 0);
            call(c, 0x422058, (uint64_t)ped, rnd(5000), 0, 0);
            call(c, 0x435f04, (uint64_t)ped, rnd(3) ? rnd(5000) : 0, 0, 0);
            call(c, 0x435fbc, (uint64_t)ped, rnd(0x40), 0, 0);
            call(c, 0x448b80, (uint64_t)ped, (uint64_t)mates[1], 0, 0);
        }
        rt_log("porttest: 6000 rounds of the ped ports done\n");
    }
    /* player ped and weapon ports (engine/src/player.rs) that need no weapon data */
    {
        static uint8_t ped[0xe00], other[0x900], stats[0x40], weapon[0x20];
        static const uint64_t plain[] = {0x46086c, 0x461258, 0x4612c4, 0x461964, 0x461910, 0x45f640};
        for (int i = 0; i < 6000; i++) {
            for (unsigned k = 0; k < sizeof ped; k++) ped[k] = (uint8_t)rnd(256);
            for (unsigned k = 0; k < sizeof other; k++) other[k] = (uint8_t)rnd(256);
            for (unsigned k = 0; k < sizeof stats; k++) stats[k] = (uint8_t)rnd(256);
            for (unsigned k = 0; k < sizeof weapon; k++) weapon[k] = (uint8_t)rnd(256);
            for (int k = 0xc2c; k < 0xc38; k += 4) MF32((uint64_t)ped + k) = pick(-300.0f, 2100.0f);
            M32((uint64_t)ped + 0xc68) = rnd(3) ? rnd(100) : 0;
            M8((uint64_t)ped + 0xc6f) = (uint8_t)rnd(2);
            M64((uint64_t)ped + 0x658) = (uint64_t)stats;
            M64((uint64_t)ped + 0x7d0) = rnd(3) ? (uint64_t)other : 0;
            M64((uint64_t)ped + 0xda8) = rnd(2) ? M64((uint64_t)ped + 0x7d0) : rnd(2) ? (uint64_t)other : 0;
            M64((uint64_t)ped + 0x610) = rnd(2) ? (uint64_t)other : 0;
            M32((uint64_t)other + 0x3a8) = rnd(2);
            M32((uint64_t)other + 0x270) = rnd(12);
            M64((uint64_t)other + 0x278) = rnd(2) ? (uint64_t)ped : 0;
            M64((uint64_t)other + 0x7d0) = rnd(2) ? (uint64_t)ped : 0;
            M32((uint64_t)other + 0x3dc) = rnd(2) ? 0x27 : rnd(0x48);
            M32((uint64_t)weapon) = rnd(0x30);
            M32((uint64_t)weapon + 0xc) = rnd(2) ? 0 : rnd(100);
            CPU keep = *c;
            for (unsigned k = 0; k < sizeof plain / sizeof *plain; k++) call(c, plain[k], (uint64_t)ped, 0, 0, 0);
            c->v[0].f[0] = pick(-3.0f, 3.0f);
            call(c, 0x45cc28, (uint64_t)ped, 0, 0, 0);
            *c = keep;
            call(c, 0x460ca8, (uint64_t)ped, (uint64_t)other, 0, 0);
            call(c, 0x46128c, (uint64_t)ped, rnd(4), 0, 0);
            call(c, 0x513634, (uint64_t)weapon, 0, 0, 0);
            call(c, 0x514468, (uint64_t)weapon, 0, 0, 0);
        }
        rt_log("porttest: 6000 rounds of the player and weapon ports done\n");
    }
    /* CWorld sweeps (engine/src/world.rs): the original and the port run on two copies of random pools */
    {
        extern void G_37de54_orig(CPU *), G_37e8a8_orig(CPU *), G_378ef4_orig(CPU *);
        enum { SLOTS = 7, SECT = 10000 };
        static uint8_t objA[SLOTS * 0x7b0 + 16], objB[SLOTS * 0x7b0 + 16], flagA[SLOTS], flagB[SLOTS];
        static uint8_t secA[SECT * 0x58];
        static uint8_t ents[16][0x100], saved[16][0x100], after[16][0x100];
        static uint64_t nodes[128][3];
        static uint64_t poolA[3], poolB[3];
        uint64_t var = M64(G_BASE + 0x7f9720), secvar = M64(G_BASE + 0x7f9838);
        uint64_t keepPool = M64(var), keepSec = M64(secvar);
        int bad = 0;
        for (int i = 0; i < 300; i++) {
            for (unsigned k = 0; k < sizeof objA; k++) objA[k] = (uint8_t)rnd(256);
            memcpy(objB, objA, sizeof objA);
            for (int k = 0; k < SLOTS; k++) flagA[k] = flagB[k] = (uint8_t)(rnd(3) ? rnd(128) : 0x80 + rnd(128));
            poolA[0] = (uint64_t)objA; poolA[1] = (uint64_t)flagA; ((int32_t *)poolA)[4] = (int32_t)(rnd(5) ? SLOTS : rnd(4));
            poolB[0] = (uint64_t)objB; poolB[1] = (uint64_t)flagB; ((int32_t *)poolB)[4] = ((int32_t *)poolA)[4];
            uint64_t arg = rnd(4);
            for (int w = 0; w < 2; w++) {
                uint64_t entry = w == 0 ? 0x37de54 : 0x37e8a8;
                M64(var) = (uint64_t)poolA;
                CPU keep = *c;
                c->x[0] = arg;
                (w == 0 ? G_37de54_orig : G_37e8a8_orig)(c);
                *c = keep;
                M64(var) = (uint64_t)poolB;
                call(c, entry, arg, 0, 0, 0);
                if (memcmp(objA, objB, sizeof objA)) bad++;
            }
            /* scan codes: sectors with lists of nodes pointing to random entities; the port runs on a restored copy */
            memset(secA, 0, sizeof secA);
            for (int e = 0; e < 16; e++) for (int k = 0; k < 0x100; k++) ents[e][k] = (uint8_t)rnd(256);
            for (int k = 0; k < 40; k++) {
                static const int lists[] = {0x00, 0x28, 0x38, 0x18, 0x48};
                uint64_t *head = (uint64_t *)(secA + (size_t)rnd(SECT) * 0x58 + lists[rnd(5)]);
                for (int n = 0; n < 3; n++) {
                    uint64_t *nd = nodes[k * 3 + n];
                    nd[0] = (uint64_t)ents[rnd(16)]; nd[1] = 0; nd[2] = *head; *head = (uint64_t)nd;
                }
            }
            memcpy(saved, ents, sizeof ents);
            M64(secvar) = (uint64_t)secA;
            { CPU keep = *c; G_378ef4_orig(c); *c = keep; }
            memcpy(after, ents, sizeof ents);
            memcpy(ents, saved, sizeof ents);
            call(c, 0x378ef4, 0, 0, 0, 0);
            if (memcmp(after, ents, sizeof ents)) bad++;
        }
        M64(var) = keepPool;
        M64(secvar) = keepSec;
        rt_log("porttest: CWorld sweeps, %d differing runs of 300\n", bad);
    }
    /* CPathFind ports (engine/src/path.rs) on random nodes and link tables */
    {
        static uint8_t nodes[40][0x14], this_[0x40], pos[16], out[16], fx[8];
        static uint16_t links[256];
        static uint64_t list[16];
        static int16_t count;
        for (int i = 0; i < 6000; i++) {
            for (unsigned k = 0; k < sizeof nodes; k++) ((uint8_t *)nodes)[k] = (uint8_t)rnd(256);
            for (int k = 0; k < 256; k++) links[k] = (uint16_t)(rnd(5) ? (rnd(0x10) | (rnd(4) << 14)) : rnd(65536));
            for (int k = 0; k < 40; k++) {
                M16((uint64_t)nodes[k] + 0x10) = (uint16_t)((M16((uint64_t)nodes[k] + 0x10) & ~0xfu) | rnd(6));
                M16((uint64_t)nodes[k] + 0xc) = (uint16_t)(rnd(5) ? rnd(200) : rnd(65536));
                M8((uint64_t)nodes[k] + 0xe) = (uint8_t)rnd(40);
            }
            M64((uint64_t)this_) = (uint64_t)nodes;
            M64((uint64_t)this_ + 0x10) = (uint64_t)links;
            uint64_t a = (uint64_t)nodes[rnd(40)];
            uint64_t b = rnd(6) ? (uint64_t)nodes[rnd(40)] : (uint64_t)nodes[rnd(40)] + 1;
            callx(c, 0x3d1d08, (uint64_t)this_, a, b, 0, 0, 0, 0);
            callx(c, 0x3d1ea8, (uint64_t)this_, a, b, 0, 0, 0, 0);
            MF32((uint64_t)fx) = pick(-50.0f, 50.0f);
            MF32((uint64_t)fx + 4) = pick(-50.0f, 50.0f);
            callx(c, 0x3d2158, a, b, rnd(65536), (uint64_t)fx, (uint64_t)fx + 4, 0, 0);
            callx(c, 0x3d20d4, a, rnd(65536) | (rnd(2) ? rnd(65536) << 16 : 0), 0, 0, 0, (uint64_t)out, 0);
            MF32((uint64_t)pos) = pick(-600.0f, 600.0f);
            MF32((uint64_t)pos + 4) = pick(-600.0f, 600.0f);
            callx(c, 0x3cf754, 0, (uint64_t)pos, 0, (uint64_t)out, 0, 0, pick(0.0f, 150.0f));
            for (int k = 0; k < 16; k++) list[k] = (uint64_t)nodes[rnd(40)];
            for (int k = 0; k < 2; k++) {
                M16((uint64_t)nodes[k] + 4) = (uint16_t)(rnd(2) ? rnd(8000) : rnd(65536));
                M16((uint64_t)nodes[k] + 6) = (uint16_t)(rnd(2) ? rnd(8000) : rnd(65536));
            }
            MF32((uint64_t)pos) = pick(-1000.0f, 1000.0f);
            MF32((uint64_t)pos + 4) = pick(-1000.0f, 1000.0f);
            count = (int16_t)(rnd(8) - 1);
            list[0] = (uint64_t)nodes[0];
            list[1] = (uint64_t)nodes[1];
            callx(c, 0x3ce4d0, 0, (uint64_t)pos, (uint64_t)list, (uint64_t)&count, 0, 0, 0);
        }
        rt_log("porttest: 6000 rounds of the path ports done\n");
    }
    /* cWorldGeom::SetLodDistance / IsVisible (engine/src/worldgeom.rs) on a fake geometry map and model table */
    {
        static uint8_t geom[0x48000], mis[6][0x100], models[8][0x30], nodes[8][0x30], inst[0x40];
        static uint64_t table[6];
        uint64_t countVar = M64(G_BASE + 0x7f8fa0), tableVar = M64(G_BASE + 0x7f8fb0);
        uint32_t keepCount = M32(countVar);
        uint64_t keepTable = M64(tableVar);
        M32(countVar) = 6;
        M64(tableVar) = (uint64_t)table;
        for (int i = 0; i < 6000; i++) {
            memset(geom, 0, 64);
            for (int k = 0; k < 6; k++) {
                memset(mis[k], 0, 0x100);
                for (int d = 0; d < 3; d++) MF32((uint64_t)mis[k] + 0x48 + d * 4) = pick(0.0f, 600.0f);
                MF32((uint64_t)mis[k] + 0x50) = pick(0.0f, 300.0f);
                M8((uint64_t)mis[k] + 0x54) = (uint8_t)(1 + rnd(3));
                M16((uint64_t)mis[k] + 0x56) = (uint16_t)((rnd(2) ? 0x10 : 0) | rnd(4) | (rnd(2) ? 8 : 0));
                M64((uint64_t)mis[k] + 0x58) = 0; /* no related model: the original only queries it */
                table[k] = (uint64_t)mis[k];
            }
            /* a tree of three nodes: keys 10 < 20 < 30 */
            for (int k = 0; k < 3; k++) {
                memset(nodes[k], 0, 0x30);
                memset(models[k], 0, 0x30);
                M32((uint64_t)nodes[k] + 0x20) = 10u * (unsigned)(k + 1);
                M64((uint64_t)nodes[k] + 0x28) = (uint64_t)models[k];
                M32((uint64_t)models[k] + 0x20) = (uint32_t)rnd(6);
            }
            M64((uint64_t)nodes[1]) = (uint64_t)nodes[0];
            M64((uint64_t)nodes[1] + 8) = (uint64_t)nodes[2];
            M64((uint64_t)geom + 0x47e60) = (uint64_t)nodes[1];
            memset(inst, 0, sizeof inst);
            M32((uint64_t)inst + 0x18) = rnd(4);
            M16((uint64_t)inst + 0x32) = (uint16_t)(10 * (1 + rnd(3)));
            float scale = pick(0.1f, 3.0f);
            call(c, 0x3891fc, (uint64_t)geom, (uint64_t)inst, scale, 0);
            call(c, 0x38b9b8, (uint64_t)geom, (uint64_t)inst, pick(0.0f, 700.0f), scale);
        }
        M32(countVar) = keepCount;
        M64(tableVar) = keepTable;
        rt_log("porttest: 6000 rounds of the cWorldGeom ports done\n");
    }
    /* small vehicle, handling and animation manager ports (engine/src/vehx.rs, animmgr.rs) */
    {
        static uint8_t handling[0xb0], veh[0x900], mgr[0x100], blocks[8 * 0x28], anims[8 * 0x20], group[0x60], list[4][0x60], nodes[4 * 0x30], assoc[0x80];
        static uint64_t mgrPtr;
        uint64_t mgrVar = M64(G_BASE + 0x7f8fc0), taxiVar = M64(G_BASE + 0x7fcac0);
        uint64_t keepMgr = M64(mgrVar);
        uint8_t keepTaxi = M8(taxiVar);
        mgrPtr = (uint64_t)mgr;
        M64(mgrVar) = mgrPtr;
        for (int i = 0; i < 6000; i++) {
            for (unsigned k = 0; k < sizeof handling; k += 4) MF32((uint64_t)handling + k) = pick(0.0f, 4000.0f);
            M8((uint64_t)handling + 0x7c) = (uint8_t)(rnd(2) ? 0x34 : rnd(256));
            call(c, 0x4ec450, 0, (uint64_t)handling, 0, 0);
            call(c, 0x4ec7bc, (uint64_t)veh, rnd(2) ? 0x4b + rnd(8) : rnd(256), 0, 0);
            call(c, 0x4ec7e0, (uint64_t)veh, rnd(2) ? 0x48 + rnd(5) : rnd(256), 0, 0);
            for (unsigned k = 0; k < sizeof veh; k++) veh[k] = (uint8_t)rnd(256);
            call(c, 0x4cf0b4, (uint64_t)veh, 0, 0, 0);
            call(c, 0x4defa4, (uint64_t)veh, 0, 0, 0);
            call(c, 0x4e2f30, (uint64_t)veh, 0, 0, 0);
            callx(c, 0x4d85a0, (uint64_t)veh, rnd(3000), rnd(3), 0, 0, 0, 0);
            call(c, 0x4d75f8, (uint64_t)veh, rnd(256), 0, 0);
            M8(taxiVar) = (uint8_t)rnd(2);
            call(c, 0x4d761c, rnd(256), 0, 0, 0);
            /* animation manager: 8 blocks and animations */
            memset(mgr, 0, sizeof mgr);
            M64((uint64_t)mgr + 8) = (uint64_t)blocks;
            M64((uint64_t)mgr + 0x18) = (uint64_t)anims;
            for (unsigned k = 0; k < sizeof blocks; k++) blocks[k] = (uint8_t)rnd(256);
            for (unsigned k = 0; k < sizeof anims; k++) anims[k] = (uint8_t)rnd(256);
            unsigned b = rnd(8);
            call(c, 0x2ebd0c, b, 0, 0, 0);
            call(c, 0x2ebd78, rnd(8), 0, 0, 0);
            call(c, 0x2ebda4, rnd(8), 0, 0, 0);
            call(c, 0x2ebdc8, rnd(8), 0, 0, 0);
            (void)b;
            /* association callbacks and nodes */
            for (unsigned k = 0; k < sizeof assoc; k++) assoc[k] = (uint8_t)rnd(256);
            M64((uint64_t)assoc + 0x28) = (uint64_t)nodes;
            callx(c, 0x2e6ec8, (uint64_t)assoc, rnd(4), 0, 0, 0, 0, 0);
            callx(c, 0x2e6fa4, (uint64_t)assoc, rnd(1000), rnd(1000), 0, 0, 0, 0);
            callx(c, 0x2e6fb4, (uint64_t)assoc, rnd(1000), rnd(1000), 0, 0, 0, 0);
            /* a group whose playing list holds up to 4 entries with random states */
            memset(group, 0, sizeof group);
            int n = (int)rnd(5);
            M64((uint64_t)group + 0x30) = n ? (uint64_t)list[0] : 0;
            for (int k = 0; k < n; k++) {
                memset(list[k], 0, 0x60);
                M16((uint64_t)list[k] + 0x44) = (uint16_t)(rnd(3) ? 0 : rnd(65536));
                M64((uint64_t)list[k]) = k + 1 < n ? (uint64_t)list[k + 1] : 0;
            }
            call(c, 0x2ebde8, (uint64_t)group, rnd(100), 0, 0);
        }
        M64(mgrVar) = keepMgr;
        M8(taxiVar) = keepTaxi;
        rt_log("porttest: 6000 rounds of the small vehicle and anim manager ports done\n");
    }
    /* pool handles, sector list scans and state queries (engine/src/worldq.rs) */
    {
        enum { N = 20, E = 12 };
        static uint8_t peds[N * 0xdc0], vehs[N * 0x7b0], objs[N * 0x270], flags[3][32], physical[0x330];
        static uint64_t pools[3][3];
        static uint8_t ents[E][0x90], nodes[E][0x20], outBuf[16 * 8];
        static uint64_t head, outArr[16];
        static int16_t cnt;
        static const uint64_t slots[3] = {0x7f9a38, 0x7f9720, 0x7f9a40};
        static const uint64_t sizes[3] = {0xdc0, 0x7b0, 0x270};
        static const uint64_t getRef[3] = {0x355690, 0x355734, 0x3557d8}, getObj[3] = {0x3556e0, 0x355784, 0x355828};
        uint8_t *bases[3] = {peds, vehs, objs};
        uint64_t vars[3], keep[3];
        for (int k = 0; k < 3; k++) {
            vars[k] = M64(G_BASE + slots[k]);
            keep[k] = M64(vars[k]);
            M64(vars[k]) = (uint64_t)pools[k];
        }
        uint64_t areaVar = M64(G_BASE + 0x7f9220);
        uint32_t keepArea = M32(areaVar);
        uint64_t scanVar = M64(G_BASE + 0x7f9e10);
        for (int i = 0; i < 6000; i++) {
            for (int k = 0; k < 3; k++) {
                for (int f = 0; f < 32; f++) flags[k][f] = (uint8_t)rnd(256);
                pools[k][0] = (uint64_t)bases[k];
                pools[k][1] = (uint64_t)flags[k];
                M32((uint64_t)&pools[k][2]) = rnd(8) ? N : rnd(N + 1);
                uint64_t obj = (uint64_t)bases[k] + sizes[k] * rnd(N + 4) + (rnd(8) == 0 ? rnd(3) : 0);
                if (rnd(10) == 0) obj = rnd(2) ? 0 : (uint64_t)bases[k] - sizes[k] * (1 + rnd(3));
                call(c, getRef[k], obj, 0, 0, 0);
                unsigned idx = rnd(32);
                uint64_t handle = rnd(2) ? ((uint64_t)idx << 8 | flags[k][idx]) : rnd(3) ? ((uint64_t)idx << 8 | rnd(256)) : (rnd(2) ? rnd(0x300) : (uint32_t)(0u - rnd(500)));
                call(c, getObj[k], handle, 0, 0, 0);
            }
            M32(areaVar) = rnd(8);
            call(c, 0x33c7a0, 0, 0, 0, 0);
            call(c, 0x33c7c4, 0, 0, 0, 0);
            /* the reference list of a physical object */
            memset(physical, 0, sizeof physical);
            unsigned count = rnd(10) == 0 ? rnd(40) : rnd(7);
            M8((uint64_t)physical + 0x12a) = (uint8_t)count;
            for (unsigned k = 0; k < 40; k++) M64((uint64_t)physical + 0x130 + 8 * k) = 0x1000 + 8 * rnd(4);
            callx(c, 0x352168, (uint64_t)physical, 0x1000 + 8 * rnd(5), 0, 0, 0, 0, 0);
            /* scans over a list of up to 12 entities */
            uint16_t scan = M16(scanVar);
            for (int pass = 0; pass < 3; pass++) {
                int n = (int)rnd(E + 1);
                for (int k = 0; k < E; k++) {
                    memset(ents[k], 0, 0x90);
                    for (int f = 0; f < 3; f++) MF32((uint64_t)ents[k] + 0x40 + 4 * f) = pick(-50.0f, 50.0f);
                    M16((uint64_t)ents[k] + 0x78) = rnd(3) ? (uint16_t)rnd(65536) : scan;
                    M16((uint64_t)ents[k] + 0x7c) = (uint16_t)rnd(4);
                    M8((uint64_t)ents[k] + 0x59) = (uint8_t)rnd(256);
                    memset(nodes[k], 0, 0x20);
                    M64((uint64_t)nodes[k]) = (uint64_t)ents[k];
                    M64((uint64_t)nodes[k] + 0x10) = k + 1 < n ? (uint64_t)nodes[k + 1] : 0;
                }
                head = n ? (uint64_t)nodes[0] : 0;
                cnt = (int16_t)rnd(3);
                for (int k = 0; k < 16; k++) outArr[k] = 0;
                uint8_t centre[16];
                for (int f = 0; f < 3; f++) MF32((uint64_t)centre + 4 * f) = pick(-50.0f, 50.0f);
                uint64_t out = rnd(4) ? (uint64_t)outArr : 0;
                uint64_t x1[7] = {(uint64_t)&head, (uint64_t)centre, rnd(2), (uint64_t)&cnt, rnd(12), out, 0};
                if (pass == 0) callv(c, 0x379950, x1, 6, pick(0.0f, 70.0f));
                else if (pass == 1) {
                    uint64_t x2[8] = {rnd(4), (uint64_t)&head, (uint64_t)centre, rnd(2), (uint64_t)&cnt, rnd(12), out, 0};
                    callv(c, 0x37a2ec, x2, 7, pick(0.0f, 70.0f));
                } else {
                    uint64_t x3[1] = {(uint64_t)&head};
                    callv(c, 0x377cd4, x3, 1, 0);
                }
            }
        }
        M32(areaVar) = keepArea;
        for (int k = 0; k < 3; k++) M64(vars[k]) = keep[k];
        (void)outBuf;
        rt_log("porttest: 6000 rounds of the pool and world query ports done\n");
    }
    /* entity list ports (engine/src/worldadd.rs): the original and the port run on two copies of the same random
     * world, and the whole arena (lists, nodes, both pools) must come out byte for byte the same */
    {
        extern void G_34842c_orig(CPU *), G_348484_orig(CPU *), G_37359c_orig(CPU *), G_373250_orig(CPU *), G_347d78_orig(CPU *);
        enum { NE = 6, NP = 48, NN = 24 };
        static struct {
            uint8_t ents[NE][0x180];
            uint8_t ptrnodes[NP][0x18];
            int8_t ptrflags[NP];
            uint64_t ptrpool[3];
            uint8_t entnodes[NN][0x28];
            int8_t entflags[NN];
            uint64_t entpool[3];
            uint64_t big[4];
            uint64_t movinghead;
            uint64_t listfirst[4];
        } arena, snap, after;
        static uint64_t bigVar_, dummy;
        uint64_t ptrVar = M64(G_BASE + 0x7f9ee0), entVar = M64(G_BASE + 0x7f9960), bigVar = M64(G_BASE + 0x7fa850), movVar = M64(G_BASE + 0x7f9e08);
        uint64_t keepPtr = M64(ptrVar), keepEnt = M64(entVar), keepBig = M64(bigVar), keepMov = M64(movVar);
        (void)bigVar_; (void)dummy;
        int diff = 0;
        for (int i = 0; i < 3000; i++) {
            memset(&arena, 0, sizeof arena);
            arena.ptrpool[0] = (uint64_t)arena.ptrnodes; arena.ptrpool[1] = (uint64_t)arena.ptrflags;
            M32((uint64_t)&arena.ptrpool[2]) = NP; M32((uint64_t)&arena.ptrpool[2] + 4) = (uint32_t)rnd(NP);
            arena.entpool[0] = (uint64_t)arena.entnodes; arena.entpool[1] = (uint64_t)arena.entflags;
            M32((uint64_t)&arena.entpool[2]) = NN; M32((uint64_t)&arena.entpool[2] + 4) = 0;
            for (int k = 0; k < NP; k++) arena.ptrflags[k] = (int8_t)0x80;
            for (int k = 0; k < NN; k++) arena.entflags[k] = (int8_t)0x80;
            for (int k = 0; k < NE; k++) {
                uint64_t e = (uint64_t)arena.ents[k];
                uint64_t flags = (rnd(2) ? 0x800000ull : 0) | (rnd(3) == 0 ? 8 : rnd(2) ? 12 : 0) | (rnd(3) == 0 ? 2 : 0) | (rnd(4) == 0 ? 0x800 : 0) | (rnd(6) == 0 ? 0x100000000000ull : 0) | (rnd(3) == 0 ? ((uint64_t)rnd(4096) << 32) : 0) | (rnd(8) == 0 ? ((uint64_t)rnd(0x10000) << 48) : 0);
                M64(e + 0x58) = flags;
                M8(e + 0x5d) = (uint8_t)(rnd(3) == 0 ? 0x10 : 0);
                M8(e + 0x7e) = (uint8_t)rnd(4);
            }
            CPU cpu = *c;
            /* settle the world with the original functions */
            M64(ptrVar) = (uint64_t)arena.ptrpool; M64(entVar) = (uint64_t)arena.entpool; M64(bigVar) = (uint64_t)arena.big; M64(movVar) = arena.movinghead;
            for (int step = 0; step < 6; step++) {
                uint64_t e = (uint64_t)arena.ents[rnd(NE)];
                CPU t = cpu; t.x[0] = e;
                switch (rnd(3)) {
                case 0: if (M64(e + 0x58) & 0x800000) G_37359c_orig(&t); break; /* only entities of the big-building lists */
                case 1: G_34842c_orig(&t); break;
                default: break;
                }
                arena.movinghead = M64(movVar);
            }
            /* some physical objects in sector lists: entry nodes built by hand */
            for (int k = 0; k < NE && i % 3 == 0; k++) {
                uint64_t e = (uint64_t)arena.ents[k];
                int n = (int)rnd(3);
                uint64_t prevEntry = 0;
                for (int j = 0; j < n; j++) {
                    CPU t = cpu;
                    t.x[0] = 0;
                    extern void G_357104(CPU *);
                    G_357104(&t);
                    uint64_t node = t.x[0];
                    int li = (int)rnd(4);
                    M64(node) = e; M64(node + 8) = 0; M64(node + 0x10) = arena.listfirst[li];
                    if (arena.listfirst[li]) M64(arena.listfirst[li] + 8) = node;
                    arena.listfirst[li] = node;
                    int en = -1;
                    for (int q = 0; q < NN; q++) if (arena.entflags[q] < 0) { en = q; break; }
                    if (en < 0) break;
                    arena.entflags[en] = 0;
                    uint64_t ent = (uint64_t)arena.entnodes[en];
                    M64(ent) = (uint64_t)&arena.listfirst[li]; M64(ent + 8) = node; M64(ent + 0x18) = prevEntry; M64(ent + 0x20) = 0;
                    if (prevEntry) M64(prevEntry + 0x20) = ent; else M64(e + 0x118) = ent;
                    prevEntry = ent;
                }
            }
            arena.movinghead = M64(movVar);
            memcpy(&snap, &arena, sizeof arena);
            for (int op = 0; op < 5; op++) {
                uint64_t e = (uint64_t)arena.ents[rnd(NE)];
                uint64_t entry = op == 0 ? 0x34842c : op == 1 ? 0x348484 : op == 2 ? 0x37359c : op == 3 ? 0x373250 : 0x347d78;
                void (*orig)(CPU *) = op == 0 ? G_34842c_orig : op == 1 ? G_348484_orig : op == 2 ? G_37359c_orig : op == 3 ? G_373250_orig : G_347d78_orig;
                if ((op == 2 || op == 3) && !(M64(e + 0x58) & 0x800000)) continue; /* the other path is a virtual call */
                /* the original */
                memcpy(&arena, &snap, sizeof arena);
                M64(ptrVar) = (uint64_t)arena.ptrpool; M64(entVar) = (uint64_t)arena.entpool; M64(bigVar) = (uint64_t)arena.big; M64(movVar) = arena.movinghead;
                { CPU t = cpu; t.x[0] = e; orig(&t); }
                arena.movinghead = M64(movVar);
                memcpy(&after, &arena, sizeof arena);
                /* the port */
                memcpy(&arena, &snap, sizeof arena);
                M64(movVar) = arena.movinghead;
                { CPU t = cpu; t.x[0] = e; rt_call(&t, G_BASE + entry); }
                arena.movinghead = M64(movVar);
                if (memcmp(&arena, &after, sizeof arena)) { diff++; rt_log("porttest: entity list port 0x%llx differs in round %d\n", (unsigned long long)entry, i); }
                memcpy(&arena, &snap, sizeof arena);
            }
        }
        M64(ptrVar) = keepPtr; M64(entVar) = keepEnt; M64(bigVar) = keepBig; M64(movVar) = keepMov;
        rt_log("porttest: entity list ports, %d differing runs of 3000 rounds\n", diff);
    }
    /* CEntity::Add (engine/src/worldadd.rs): the original and the port on two copies of the same random world */
    {
        extern void G_3321bc_orig(CPU *);
        enum { NE = 4, NP = 400 };
        static struct {
            uint8_t ents[NE][0x240];
            uint64_t vtable[16];
            uint8_t ptrnodes[NP][0x18];
            int8_t ptrflags[NP];
            uint64_t ptrpool[3];
            uint64_t sectorVar;
            uint8_t sectors[10000][0x58];
        } arena, snap, after;
        uint64_t ptrVar = M64(G_BASE + 0x7f9ee0), secVar = M64(G_BASE + 0x7f9838);
        uint64_t keepPtr = M64(ptrVar), keepSec = M64(secVar);
        uint64_t thunk = rt_thunk(test_bound_rect, "test_bound_rect");
        int diff = 0, touched = 0, removed = 0;
        for (int i = 0; i < 1500; i++) {
            memset(&arena, 0, sizeof arena);
            arena.ptrpool[0] = (uint64_t)arena.ptrnodes; arena.ptrpool[1] = (uint64_t)arena.ptrflags;
            M32((uint64_t)&arena.ptrpool[2]) = NP; M32((uint64_t)&arena.ptrpool[2] + 4) = (uint32_t)rnd(NP);
            for (int k = 0; k < NP; k++) arena.ptrflags[k] = (int8_t)0x80;
            arena.vtable[9] = thunk;
            for (int k = 0; k < NE; k++) {
                uint64_t e = (uint64_t)arena.ents[k];
                M64(e) = (uint64_t)arena.vtable;
                M32(e + 0x58) = (uint32_t)(rnd(2000) << 4 | (1 + rnd(5)) << 1 | rnd(2));
                float x = pick(-3000.0f, 3000.0f), y = pick(-3000.0f, 3000.0f);
                float w = rnd(4) ? pick(0.0f, 60.0f) : pick(0.0f, 250.0f), h = rnd(4) ? pick(0.0f, 60.0f) : pick(0.0f, 250.0f);
                if (rnd(4) == 0) { x = pick(-60.0f, 60.0f); y = pick(-60.0f, 60.0f); }
                MF32(e + 0x200) = x; MF32(e + 0x204) = y + h; MF32(e + 0x208) = x + w; MF32(e + 0x20c) = y; /* s0..s3: min x, max y, max x, min y */
                if (rnd(25) == 0) { MF32(e + 0x20c) = y + h + 90.0f; } /* an empty rect */
                if (rnd(25) == 0) { MF32(e + 0x208) = x - 90.0f; }
            }
            CPU cpu = *c;
            M64(ptrVar) = (uint64_t)arena.ptrpool; M64(secVar) = (uint64_t)arena.sectors;
            for (int k = 0; k < (int)rnd(3); k++) { CPU t = cpu; t.x[0] = (uint64_t)arena.ents[rnd(NE)]; G_3321bc_orig(&t); }
            memcpy(&snap, &arena, sizeof arena);
            uint64_t e = (uint64_t)arena.ents[rnd(NE)];
            memcpy(&arena, &snap, sizeof arena);
            { CPU t = cpu; t.x[0] = e; G_3321bc_orig(&t); }
            memcpy(&after, &arena, sizeof arena);
            memcpy(&arena, &snap, sizeof arena);
            { CPU t = cpu; t.x[0] = e; rt_call(&t, G_BASE + 0x3321bc); }
            if (memcmp(&arena, &after, sizeof arena)) { diff++; rt_log("porttest: CEntity::Add differs in round %d\n", i); }
            if (memcmp(&snap, &after, sizeof arena)) touched++;
            /* CEntity::Remove: add the entity (sometimes twice), maybe move its rect, then remove it with the original and the port */
            {
                extern void G_332418_orig(CPU *);
                memcpy(&arena, &snap, sizeof arena);
                M64(ptrVar) = (uint64_t)arena.ptrpool; M64(secVar) = (uint64_t)arena.sectors;
                for (int k = 0; k < (int)(1 + rnd(2)); k++) { CPU t = cpu; t.x[0] = e; G_3321bc_orig(&t); }
                if (rnd(5) == 0) MF32(e + 0x200) += pick(-100.0f, 100.0f), MF32(e + 0x208) += pick(-100.0f, 100.0f);
                memcpy(&snap, &arena, sizeof arena);
                { CPU t = cpu; t.x[0] = e; G_332418_orig(&t); }
                memcpy(&after, &arena, sizeof arena);
                memcpy(&arena, &snap, sizeof arena);
                { CPU t = cpu; t.x[0] = e; rt_call(&t, G_BASE + 0x332418); }
                if (memcmp(&arena, &after, sizeof arena)) { diff++; rt_log("porttest: CEntity::Remove differs in round %d\n", i); }
                if (memcmp(&snap, &after, sizeof arena)) removed++;
            }
        }
        M64(ptrVar) = keepPtr; M64(secVar) = keepSec;
        rt_log("porttest: CEntity::Add and Remove, %d differing runs of 1500 rounds (%d added, %d removed something)\n", diff, touched, removed);
    }
    /* CPhysical ports (engine/src/physics2.rs): ProcessControl and AddCollisionRecord are shadow-verified by the port
     * itself; CheckCollision runs the original and the port on copies of the same entity */
    {
        extern void G_34a148_orig(CPU *), G_349ff0_orig(CPU *);
        static uint8_t obj[0x400], other[0x400], vtable[0x100], entries[4][0x28], sector[4][0x60];
        static const float fv[] = {0.0f, 0.0f, 1e-5f, 1e-4f, 0.001f, 0.01f, 0.1f, 1.0f, 5.0f, -0.0003f, -2.0f};
        uint64_t scanVar = M64(G_BASE + 0x7f9e10), timeVar = M64(G_BASE + 0x7f9208);
        uint64_t thunk = rt_thunk(test_notice, "test_notice");
        (void)timeVar;
        for (int k = 0; k < 0x20; k++) M64((uint64_t)vtable + 8 * k) = thunk;
        int bad = 0;
        for (int i = 0; i < 8000; i++) {
            /* ProcessControl */
            memset(obj, 0, sizeof obj);
            for (unsigned k = 0x90; k < 0x100; k += 4) MF32((uint64_t)obj + k) = fv[rnd(sizeof fv / sizeof fv[0])] * (rnd(4) ? 1.0f : 0.1f);
            MF32((uint64_t)obj + 0xfc) = rnd(2) ? pick(0.0f, 1.2f) : (rnd(2) ? 0.1f : 0.05f + 0.001f * (float)rnd(100));
            uint64_t flags = ((uint64_t)rnd(1 << 16) << 16 | rnd(1 << 16)) | ((uint64_t)rnd(1 << 16) << 32) | ((uint64_t)rnd(1 << 16) << 48);
            flags = (flags & ~0xeull) | (uint64_t)(rnd(8) << 1);
            if (rnd(4) == 0) flags = (flags & ~0x1f0ull) | 0x20;
            if (rnd(2)) flags = (flags & ~0xeull) | (rnd(2) ? 8 : 6);
            if (rnd(3)) flags &= ~0x4000ull;
            if (rnd(3)) flags &= ~0x2000ull;
            M64((uint64_t)obj + 0x58) = flags;
            M16((uint64_t)obj + 0x182) = (uint16_t)rnd(65536);
            M8((uint64_t)obj + 0x129) = (uint8_t)(rnd(3) ? rnd(14) : rnd(256));
            call(c, 0x348d74, (uint64_t)obj, 0, 0, 0);
            /* AddCollisionRecord and the treadable variant */
            memset(obj, 0, sizeof obj); memset(other, 0, sizeof other);
            M64((uint64_t)other) = (uint64_t)vtable;
            M64((uint64_t)obj + 0x58) = ((uint64_t)rnd(1 << 16) << 16) | (rnd(2) ? 0x10000 : 0) | (uint64_t)(rnd(8) << 1);
            M64((uint64_t)other + 0x58) = ((uint64_t)rnd(1 << 16) << 16) | (uint64_t)(rnd(8) << 1);
            M16((uint64_t)obj + 0x244) = (uint16_t)(rnd(3) ? 0xffff : rnd(65536));
            M16((uint64_t)other + 0x244) = (uint16_t)(rnd(3) ? 0xffff : rnd(65536));
            unsigned n = rnd(8);
            M8((uint64_t)obj + 0x12a) = (uint8_t)n;
            for (unsigned k = 0; k < 8; k++) M64((uint64_t)obj + 0x130 + 8 * k) = rnd(4) == 0 ? (uint64_t)other : 0x1000 + 8 * rnd(8);
            call(c, 0x34dd44, (uint64_t)obj, (uint64_t)other, 0, 0);
            call(c, 0x34dd20, (uint64_t)obj, (uint64_t)other, 0, 0);
        }
        /* CheckCollision on an entity standing in up to four empty sectors */
        for (int i = 0; i < 4000; i++) {
            int variant = i & 1;
            uint16_t keepScan = M16(scanVar);
            uint64_t before[2], after[2];
            CPU t0, t1;
            int n = variant ? (int)rnd(5) : 0; /* the plain variant needs a real model once it has a sector */
            memset(obj, 0, sizeof obj);
            M64((uint64_t)obj + 0x58) = (uint64_t)(rnd(2) ? 0x400 : 0) | (uint64_t)(rnd(8) << 1);
            memset(entries, 0, sizeof entries); memset(sector, 0, sizeof sector);
            for (int k = 0; k < n; k++) {
                M64((uint64_t)entries[k] + 0x10) = (uint64_t)sector[k];
                M64((uint64_t)entries[k] + 0x20) = k + 1 < n ? (uint64_t)entries[k + 1] : 0;
            }
            M64((uint64_t)obj + 0x118) = n ? (uint64_t)entries[0] : 0;
            uint16_t scanStart = (uint16_t)(rnd(4) ? rnd(65534) : 0xfffe); /* 0xffff would clear the world's scan codes, and there is no world yet */
            uint8_t saved[0x400]; memcpy(saved, obj, sizeof obj);
            M16(scanVar) = scanStart;
            t0 = *c; t0.x[0] = (uint64_t)obj;
            (variant ? G_349ff0_orig : G_34a148_orig)(&t0);
            before[0] = (uint32_t)t0.x[0]; before[1] = M64((uint64_t)obj + 0x58) | ((uint64_t)M16(scanVar) << 48);
            memcpy(obj, saved, sizeof obj);
            M16(scanVar) = scanStart;
            t1 = *c; t1.x[0] = (uint64_t)obj;
            rt_call(&t1, G_BASE + (variant ? 0x349ff0 : 0x34a148));
            after[0] = (uint32_t)t1.x[0]; after[1] = M64((uint64_t)obj + 0x58) | ((uint64_t)M16(scanVar) << 48);
            if (before[0] != after[0] || before[1] != after[1]) { bad++; rt_log("porttest: CheckCollision variant %d differs in round %d\n", variant, i); }
            M16(scanVar) = keepScan;
        }
        rt_log("porttest: 8000 rounds of the CPhysical control ports done, CheckCollision %d differing of 4000\n", bad);
    }
    process_collision_test(c);
    /* more CPed ports (engine/src/pedx.rs) on random peds, with fake object and stats pools */
    {
        static uint8_t ped[0xe00], veh[0x400], other[0x400], matrix[0x80], pos[16], mate[0x900], ent[0x400], objects[8 * 0x270], oflags[8];
        static uint64_t stats[16], pool[2];
        uint64_t statvar = M64(G_BASE + 0x7fb5d8), objvar = M64(G_BASE + 0x7f9a40);
        uint64_t keepStats = M64(statvar), keepObjs = M64(objvar);
        uint32_t now = M32(M64(G_BASE + 0x7f9208));
        for (int k = 0; k < 16; k++) stats[k] = 0x1000u * (unsigned)(k + 1);
        pool[0] = (uint64_t)objects;
        pool[1] = (uint64_t)oflags;
        M64(statvar) = (uint64_t)stats;
        M64(objvar) = (uint64_t)pool;
        for (int i = 0; i < 6000; i++) {
            for (unsigned k = 0; k < sizeof ped; k++) ped[k] = (uint8_t)rnd(256);
            for (unsigned k = 0; k < sizeof veh; k++) veh[k] = (uint8_t)rnd(256);
            for (unsigned k = 0; k < sizeof ent; k++) ent[k] = (uint8_t)rnd(256);
            for (unsigned k = 0; k < sizeof matrix; k++) matrix[k] = (uint8_t)rnd(256);
            for (int k = 0; k < 8; k++) oflags[k] = (uint8_t)rnd(256);
            M64((uint64_t)ped + 0x610) = rnd(4) ? (uint64_t)veh : 0;
            M32((uint64_t)veh + 0x3a8) = rnd(4) ? 5 : rnd(8);
            M16((uint64_t)veh + 0x7c) = (uint16_t)(rnd(4) ? 0xcb + rnd(10) : rnd(65536));
            M32((uint64_t)ped + 0x650) = rnd(2) ? (uint32_t[]){5, 0x14, 0x15}[rnd(3)] : rnd(0x20);
            M16((uint64_t)ped + 0x7c) = (uint16_t)(rnd(2) ? 0x1a : rnd(65536));
            M64((uint64_t)ped + 0x550) = rnd(3) ? (uint64_t)matrix : 0;
            M64((uint64_t)ped + 0x280) = rnd(2) ? (uint64_t)ent : 0;
            M64((uint64_t)ped + 0x8a8) = rnd(3) ? 0 : 1;
            M32((uint64_t)ped + 0x3dc) = rnd(3) ? rnd(0x40) : rnd(2) ? 0x36 : 0x37;
            M32((uint64_t)ped + 0x270) = rnd(0x40);
            M32((uint64_t)ped + 0x274) = rnd(4) ? rnd(0x40) : M32((uint64_t)ped + 0x270);
            M32((uint64_t)ped + 0x370) = rnd(2) ? (rnd(2) ? 0x2d : 0x30) : rnd(0x40);
            M32((uint64_t)ped + 0x818) = now + rnd(3) - 1;
            M32((uint64_t)ped + 0x8e0) = rnd(2) ? 0xffffffffu : rnd(100);
            MF32((uint64_t)ped + 0x40) = pick(-5.0f, 5.0f);
            MF32((uint64_t)ped + 0x44) = pick(-5.0f, 5.0f);
            MF32((uint64_t)ped + 0x288) = pick(-5.0f, 5.0f);
            MF32((uint64_t)ped + 0x28c) = pick(-5.0f, 5.0f);
            for (int k = 0; k < 4; k++) {
                static const unsigned slots[] = {0xc58, 0xc5c, 0xc60, 0xc64};
                M32((uint64_t)ped + slots[k]) = rnd(5) ? ((uint32_t)rnd(8) << 8) | (oflags[rnd(8)] & 0xff) : rnd(3) ? 0 : (uint32_t)(0 - rnd(5));
            }
            for (int k = 0; k < 6; k++) M64((uint64_t)ped + 0xd28 + 8 * k) = rnd(3) ? (uint64_t)mate + 0x10 * rnd(3) : 0;
            MF32((uint64_t)pos + 0) = pick(-5.0f, 5.0f);
            MF32((uint64_t)pos + 4) = pick(-5.0f, 5.0f);
            MF32((uint64_t)pos + 8) = pick(-5.0f, 5.0f);
            uint64_t P = (uint64_t)ped;
            callx(c, 0x41a610, P, rnd(16), 0, 0, 0, 0, 0);
            callx(c, 0x42c1e0, P, 0, 0, 0, 0, 0, 0);
            callx(c, 0x435538, P, rnd(65536), 0, 0, 0, 0, 0);
            callx(c, 0x435508, P, rnd(65536), rnd(5000), 0, 0, 0, 0);
            callx(c, 0x41c3e8, P, rnd(2), rnd(2), 0, 0, 0, pick(0.0f, 3.0f));
            callx(c, 0x435f78, P, rnd(2) ? 0x11 + rnd(2) : rnd(0x40), 0, 0, 0, 0, 0);
            callx(c, 0x436fc4, P, rnd(5) ? 0x2f : rnd(0x40), rnd(256), 0, 0, 0, 0);
            callx(c, 0x435730, P, 0, 0, 0, 0, 0, 0);
            callx(c, 0x43383c, P, (uint64_t)pos, 0, 0, 0, 0, 0);
            callx(c, 0x431dd0, 0, P, 0, 0, 0, 0, 0);
            callx(c, 0x460ef4, P, rnd(100), 0, 0, 0, 0, 0);
            uint64_t m = M64(P + 0xd28 + 8 * rnd(6));
            callx(c, 0x4617b0, P, m ? m : (uint64_t)mate, 0, 0, 0, 0, 0);
            callx(c, 0x43aa64, P, 0, 0, 0, 0, 0, pick(0.0f, 8.0f));
        }
        M64(statvar) = keepStats;
        M64(objvar) = keepObjs;
        rt_log("porttest: 6000 rounds of the more-ped ports done\n");
    }
    /* CQuaternion ports (engine/src/quat.rs) on random quaternions, including aliased operands and degenerate ones */
    {
        static float qa[4], qb[4], qo[4], qr[4], om, sc;
        static float special[] = {0.0f, 1.0f, -1.0f, 0.5f, 1e-30f, 1e-20f, -0.0f};
        for (int i = 0; i < 6000; i++) {
            for (int k = 0; k < 4; k++) {
                qa[k] = rnd(6) ? pick(-1.0f, 1.0f) : special[rnd(7)];
                qb[k] = rnd(6) ? pick(-1.0f, 1.0f) : special[rnd(7)];
                qo[k] = pick(-1.0f, 1.0f);
            }
            if (rnd(4) == 0) memcpy(qb, qa, sizeof qa);
            if (rnd(8) == 0) for (int k = 0; k < 4; k++) qb[k] = -qa[k];
            uint64_t A = (uint64_t)qa, B = (uint64_t)qb, O = (uint64_t)qo, R = (uint64_t)qr;
            callx(c, 0x3a5584, O, A, B, 0, 0, 0, 0);
            callx(c, 0x3a5584, A, A, B, 0, 0, 0, 0); /* result aliases an operand */
            for (int k = 0; k < 4; k++) qa[k] = pick(-1.0f, 1.0f);
            callx(c, 0x3a579c, O, B, 0, 0, 0, 0, 0);
            callx(c, 0x3a5a38, O, A, 0, 0, 0, 0, 0);
            callx(c, 0x3a59a0, O, A, B, 0, 0, 0, 0);
            callx(c, 0x3a59e4, O, A, B, 0, 0, 0, 0);
            callx(c, 0x3a5aec, O, A, 0, 0, 0, 0, 0);
            callx(c, 0x3a5b28, O, B, 0, 0, 0, 0, 0);
            callx(c, 0x3a5a28, O, 0, 0, 0, 0, 0, pick(-3.0f, 3.0f));
            callx(c, 0x3a5b64, O, 0, 0, 0, 0, 0, pick(-3.0f, 3.0f));
            callx(c, 0x3a5b74, O, 0, 0, 0, 0, 0, pick(0.5f, 3.0f));
            callx(c, 0x3a5b8c, A, B, 0, 0, 0, R, 0);
            callx(c, 0x3a5ba0, A, B, 0, 0, 0, R, 0);
            callx(c, 0x3a5bb4, A, 0, 0, 0, 0, R, pick(-3.0f, 3.0f));
            callx(c, 0x3a5a5c, O, 0, 0, 0, 0, 0, 0);
            if (qo[0] == qo[0] && qo[1] == qo[1] && qo[2] == qo[2] && qo[3] == qo[3]) /* NaN inputs: the sign of the result differs */
            callx(c, 0x3a5a94, O, 0, 0, 0, 0, 0, 0);
            callx(c, 0x3a5a78, A, 0, 0, 0, 0, 0, 0);
            callx(c, 0x3a5bc4, A, B, 0, 0, 0, 0, 0);
            float d = qa[0] * qb[0] + qa[1] * qb[1] + qa[2] * qb[2] + qa[3] * qb[3];
            if (d > 0.99999f || d < -0.99999f) continue; /* parallel quaternions give inf * 0 = NaN, whose sign depends on operand order */
            callx(c, 0x3a592c, A, B, (uint64_t)&om, (uint64_t)&sc, 0, 0, 0);
            float t = rnd(6) ? pick(0.0f, 1.0f) : rnd(2) ? 0.0f : 1.0f;
            {
                CPU keep = *c;
                c->v[1].f[0] = rnd(2) ? sc : pick(0.0f, 4.0f);
                c->v[2].f[0] = t;
                callx(c, 0x3a5668, O, A, B, 0, 0, 0, om);
                *c = keep;
            }
            callx(c, 0x3a57c0, O, A, B, 0, 0, 0, t);
        }
        rt_log("porttest: 6000 rounds of the quaternion ports done\n");
    }
    /* CAnimBlendNode key frame and pose ports (engine/src/anim2.rs) on random sequences */
    {
        static uint8_t frames[10 * 0x10 + 0x20], seq[0x20], node[0x40], assoc[0x40], va[8], vb[8], vout[8];
        static float tout[4], qout[4];
        for (int i = 0; i < 6000; i++) {
            int translation = rnd(2), rotation = rnd(4) != 0, count = rnd(8) == 0 ? rnd(2) : 1 + rnd(8);
            unsigned stride = translation ? 0x10 : 0xa;
            memset(frames, 0, sizeof frames);
            for (int k = 0; k < count + 1; k++) {
                uint8_t *f = frames + k * stride;
                for (int j = 0; j < 4; j++) M16((uint64_t)f + 2 * j) = half_of(pick(-1.0f, 1.0f));
                M16((uint64_t)f + 8) = half_of(frnd(0.02f, 0.4f));
                if (translation) for (int j = 0; j < 3; j++) M16((uint64_t)f + 0xa + 2 * j) = half_of(pick(-3.0f, 3.0f));
            }
            M16((uint64_t)seq) = (uint16_t)(rotation | (translation << 1));
            M16((uint64_t)seq + 2) = (uint16_t)count;
            M64((uint64_t)seq + 8) = rnd(30) ? (uint64_t)frames : 0;
            if (M64((uint64_t)seq + 8) == 0) M16((uint64_t)seq + 2) = (uint16_t)rnd(2);
            M64((uint64_t)node + 8) = (uint64_t)stride * (count ? rnd(count) : 0);
            M64((uint64_t)node + 0x10) = (uint64_t)stride * (count ? rnd(count) : 0);
            MF32((uint64_t)node + 0x18) = rnd(4) ? pick(-0.1f, 0.3f) : 0.0f;
            M64((uint64_t)node + 0x20) = (uint64_t)seq;
            M64((uint64_t)node + 0x28) = (uint64_t)assoc;
            M16((uint64_t)assoc + 0x10) = (uint16_t)rnd(0x40);
            MF32((uint64_t)assoc + 0x14) = pick(0.0f, 0.1f);
            MF32((uint64_t)assoc + 0x18) = rnd(5) ? pick(0.0f, 1.0f) : pick(-0.5f, 0.0f);
            uint64_t N = (uint64_t)node;
            if (M64((uint64_t)seq + 8) != 0) {
                callx(c, 0x2e7fa8, N, 0, 0, 0, 0, 0, 0);
                callx(c, 0x2e8534, N, 0, 0, 0, 0, 0, pick(0.0f, 1.5f));
                M64((uint64_t)node + 8) = (uint64_t)stride * (count ? rnd(count) : 0);
                MF32((uint64_t)node + 0x18) = rnd(2) ? pick(-0.3f, 0.0f) : pick(0.0f, 0.3f);
                callx(c, 0x2e7bc0, N, 0, 0, 0, 0, 0, 0);
                M64((uint64_t)node + 8) = (uint64_t)stride * (count ? rnd(count) : 0);
                M64((uint64_t)node + 0x10) = (uint64_t)stride * (count ? rnd(count) : 0);
                MF32((uint64_t)node + 0x18) = pick(-0.1f, 0.3f);
                callx(c, 0x2e81ac, N, (uint64_t)tout, 0, 0, 0, 0, pick(0.0f, 2.0f));
                callx(c, 0x2e8428, N, (uint64_t)tout, 0, 0, 0, 0, pick(0.0f, 2.0f));
                callx(c, 0x2e7760, N, (uint64_t)tout, (uint64_t)qout, 0, 0, 0, pick(0.0f, 2.0f));
            }
            for (int j = 0; j < 3; j++) {
                M16((uint64_t)va + 2 * j) = half_of(pick(-8.0f, 8.0f));
                M16((uint64_t)vb + 2 * j) = half_of(rnd(4) ? pick(-8.0f, 8.0f) : M16((uint64_t)va + 2 * j) ? pick(-1e-5f, 1e-5f) : 0.0f);
            }
            callx(c, 0x2e7d00, (uint64_t)va, (uint64_t)vb, 0, 0, 0, (uint64_t)vout, 0);
        }
        rt_log("porttest: 6000 rounds of the animation node ports done\n");
    }
    /* per-bone pose callbacks (engine/src/anim3.rs) on random skeleton updates */
    {
        extern void G_2e9288_orig(CPU *);
        enum { SLOTS = 3, BONES = 4 };
        static uint8_t fr[SLOTS][10 * 0x10 + 0x20], sq[SLOTS][0x20], nd[SLOTS][BONES][0x30], saved[SLOTS][BONES][0x30], after[SLOTS][BONES][0x30];
        static uint8_t as[SLOTS][0x40], bone[BONES][0x20], bframe[BONES][0x60], ud[0x70];
        for (int i = 0; i < 3000; i++) {
            int slots = 1 + rnd(SLOTS);
            memset(ud, 0, sizeof ud);
            M32((uint64_t)ud) = rnd(3) ? 1 : 0;
            for (int s = 0; s < slots; s++) {
                int translation = rnd(2), rotation = rnd(4) != 0, count = 1 + rnd(6);
                unsigned stride = translation ? 0x10 : 0xa;
                memset(fr[s], 0, sizeof fr[s]);
                for (int k = 0; k < count + 1; k++) {
                    uint8_t *f = fr[s] + k * stride;
                    for (int j = 0; j < 4; j++) M16((uint64_t)f + 2 * j) = half_of(pick(-1.0f, 1.0f));
                    M16((uint64_t)f + 8) = half_of(frnd(0.02f, 0.4f));
                    if (translation) for (int j = 0; j < 3; j++) M16((uint64_t)f + 0xa + 2 * j) = half_of(pick(-3.0f, 3.0f));
                }
                M16((uint64_t)sq[s]) = (uint16_t)(rotation | (translation << 1));
                M16((uint64_t)sq[s] + 2) = (uint16_t)count;
                M64((uint64_t)sq[s] + 8) = (uint64_t)fr[s];
                M16((uint64_t)as[s] + 0x10) = (uint16_t)(rnd(0x40) | (rnd(3) == 0 ? 0x10 : 0) | 1);
                MF32((uint64_t)as[s] + 0x14) = pick(0.0f, 0.1f);
                MF32((uint64_t)as[s] + 0x18) = rnd(5) ? frnd(0.0f, 0.6f) : 0.0f;
                MF32((uint64_t)as[s] + 0x3c) = pick(0.0f, 1.0f);
                for (int b = 0; b < BONES; b++) {
                    memset(nd[s][b], 0, 0x30);
                    M64((uint64_t)nd[s][b] + 8) = (uint64_t)stride * rnd(count);
                    M64((uint64_t)nd[s][b] + 0x10) = (uint64_t)stride * rnd(count);
                    MF32((uint64_t)nd[s][b] + 0x18) = rnd(4) ? pick(-0.1f, 0.3f) : 0.0f;
                    M64((uint64_t)nd[s][b] + 0x20) = rnd(8) ? (uint64_t)sq[s] : 0;
                    M64((uint64_t)nd[s][b] + 0x28) = (uint64_t)as[s];
                }
                M64((uint64_t)ud + 8 + 8 * s) = (uint64_t)nd[s][0];
            }
            for (int b = 0; b < BONES; b++) {
                for (unsigned k = 0; k < 0x20; k++) bone[b][k] = 0;
                M8((uint64_t)bone[b]) = (uint8_t)(rnd(8) & 6); /* flags 2 and 4 only */
                for (int k = 0; k < 3; k++) MF32((uint64_t)bone[b] + 4 + 4 * k) = pick(-2.0f, 2.0f);
                M64((uint64_t)bone[b] + 0x10) = (uint64_t)bframe[b];
                for (unsigned k = 0; k < 0x60; k++) bframe[b][k] = (uint8_t)rnd(256);
            }
            int skinned = rnd(2);
            for (int b = 0; b < BONES; b++) callx(c, skinned ? 0x2e9344 : 0x2e94e0, (uint64_t)bone[b], (uint64_t)ud, 0, 0, 0, 0, 0);
            /* velocity extraction callbacks (engine/src/velocity.rs): a fake clump with a velocity vector */
            {
                static uint8_t fakeClump[0x40], velocity[0x20];
                static const uint64_t entries[4] = {0x2e9a88, 0x2e97e4, 0x2ea0ac, 0x2e9dc8};
                int v = (int)rnd(4);
                uint64_t clumpVar = G_BASE + 0x847d20, keepClump = M64(clumpVar);
                M64(clumpVar) = (uint64_t)fakeClump;
                M64((uint64_t)fakeClump + 0x18) = (uint64_t)velocity;
                for (unsigned k = 0; k < sizeof velocity; k++) velocity[k] = (uint8_t)rnd(256);
                memset(ud, 0, sizeof ud);
                M32((uint64_t)ud) = rnd(3) ? 1 : 0;
                for (int sl = 0; sl < slots; sl++) {
                    M16((uint64_t)as[sl] + 0x10) |= (uint16_t)(rnd(4) << 6);
                    M64((uint64_t)ud + 8 + 8 * sl) = (uint64_t)nd[sl][0];
                    for (int b = 0; b < BONES; b++) M64((uint64_t)nd[sl][b] + 0x20) = rnd(8) ? (uint64_t)sq[sl] : 0;
                }
                if ((v == 0 || v == 2) && rnd(10) == 0) M64((uint64_t)ud + 8) = 0; /* no associations at all */
                for (int b = 0; b < BONES; b++) {
                    M8((uint64_t)bone[b]) = (uint8_t)(rnd(8) & 6);
                    for (unsigned k = 0; k < 0x60; k++) bframe[b][k] = (uint8_t)rnd(256);
                    callx(c, entries[v], (uint64_t)bone[b], (uint64_t)ud, 0, 0, 0, 0, 0);
                }
                M64(clumpVar) = keepClump;
            }
            /* UpdateKeyframes: original and port from the same saved node arrays */
            memset(ud, 0, sizeof ud);
            for (int s = 0; s < slots; s++) M64((uint64_t)ud + 8 + 8 * s) = (uint64_t)nd[s][0];
            memcpy(saved, nd, sizeof nd);
            { CPU keep = *c; c->x[0] = (uint64_t)bone; c->x[1] = (uint64_t)ud; c->x[2] = BONES; G_2e9288_orig(c); *c = keep; }
            memcpy(after, nd, sizeof nd);
            memcpy(nd, saved, sizeof nd);
            callx(c, 0x2e9288, (uint64_t)bone, (uint64_t)ud, BONES, 0, 0, 0, 0);
            if (memcmp(after, nd, sizeof nd)) rt_log("porttest: UpdateKeyframes differs in round %d\n", i);
        }
        rt_log("porttest: 3000 rounds of the bone callback ports done\n");
    }
}
