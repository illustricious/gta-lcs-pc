/* Port tests for CPathFind, CPickups and CFerry (LCS_PORT_TEST=1). Fake objects live in static arrays; every game
 * global that is pointed at them (or written) is saved first and put back at the end. The change! ports are compared
 * with their originals in the same way as the effect! ports. */
#include "porttest_fx.h"

#define A_(x) ((uint64_t)(uintptr_t)(x))
#define R(n) ((uint32_t)c->x[n])
/* GOT_(slot) is the address of a game global; VAR(slot) is the value of one that holds a pointer. */
#define VAR(slot) M64(GOT_(slot))

static uint32_t sbits(const CPU *c, int n) {
    uint32_t u;
    memcpy(&u, &c->v[n].f[0], 4);
    return u;
}
static float uni(float lo, float hi) { return lo + (hi - lo) * (float)fx_rnd(100000) / 100000.0f; }

/* ---- saving game state ----------------------------------------------------------------------------------------- */

static struct { uint64_t at; int n, off; } kept[64];
static int nkept, keptbytes;
static uint8_t keepbuf[0x10000];
static void keep(uint64_t at, int n) {
    if (nkept == 64 || keptbytes + n > (int)sizeof keepbuf) { rt_log("porttest: path keep overflow\n"); abort(); }
    kept[nkept].at = at, kept[nkept].n = n, kept[nkept].off = keptbytes;
    memcpy(keepbuf + keptbytes, (void *)at, n);
    keptbytes += n, nkept++;
}
static void put_back(void) {
    while (nkept) {
        nkept--;
        memcpy((void *)kept[nkept].at, keepbuf + kept[nkept].off, kept[nkept].n);
    }
    keptbytes = 0;
}
static void delete_array(const CPU *c, uint64_t p) {
    if (!p) return;
    CPU t = *c;
    t.x[0] = p;
    rt_call(&t, G_BASE + 0x2e1e24);
}

static uint64_t new_array(const CPU *c, uint64_t size) {
    CPU t = *c;
    t.x[0] = size;
    rt_call(&t, G_BASE + 0x2e1d20);
    return t.x[0];
}

/* ---- fake objects ---------------------------------------------------------------------------------------------- */

#define NN 240
#define NCAR 160
static uint8_t po[0x3d200] __attribute__((aligned(16))), po2[0x3d200] __attribute__((aligned(16)));
static uint8_t nd[(NN + 4) * 0x14] __attribute__((aligned(16)));
static uint16_t lk[NN * 8];
static uint8_t ln[NN * 8];
static uint16_t cellpool[NN];
static uint8_t bridges[64 * 0xc];

static uint8_t ent[4][0x500] __attribute__((aligned(16)));
static uint64_t vt[32];
static uint8_t fped[2][0x1000] __attribute__((aligned(16)));
static uint8_t pool[0x40], marks[64];
static uint8_t mindex[0x200];
static uint8_t infobuf[8][0x200] __attribute__((aligned(16)));
static uint64_t infos[0x100];
static uint8_t winfo[8][0x80];

static uint8_t mm[0x700] __attribute__((aligned(16)));
static uint8_t pathdata[0x20], pnodes[16 * 0x14];
static uint8_t fer[2][0x500] __attribute__((aligned(16)));
static uint8_t newfer[2][0x500] __attribute__((aligned(16)));
static uint8_t frames[5][0x80] __attribute__((aligned(16)));
static int fake_vtable_on_set_model;

/* ---- fakes ----------------------------------------------------------------------------------------------------- */

FAKE(30f270, /* DirectlyEnqueueSample */
     fx_note(c->x[0]); for (int i = 1; i < 8; i++) fx_note(R(i)); fx_note(M32(c->x[31]));)
FAKE(30fae8, fx_note(c->x[0]); fx_note(R(1)); fx_note(R(2));)
FAKE(32e4c4, fx_note(c->x[0]); fx_bytes(c->x[1], 16); fx_note(sbits(c, 0)); c->x[0] = fx_next() % 2;)
FAKE(32e54c, fx_note(c->x[0]); fx_bytes(c->x[1], 16); fx_note(c->x[2]); fx_note(sbits(c, 0)); c->x[0] = fx_next() % 2;)
FAKE(331874, fx_note(c->x[0]);)
FAKE(340ba0, c->x[0] = A_(infobuf[0]);)
FAKE(373668, /* GetIsLineOfSightClear */
     fx_bytes(c->x[0], 16); fx_bytes(c->x[1], 16); for (int i = 2; i < 8; i++) fx_note(R(i));
     c->x[0] = fx_next() & 0x101;)
FAKE(37ba70, /* FindGroundZFor3DCoord */
     for (int i = 0; i < 3; i++) fx_note(sbits(c, i));
     M8(c->x[0]) = fx_next() % 5 != 0;
     c->v[0].f[0] = c->v[2].f[0] + (float)((int)(fx_next() % 17) - 8) * 0.5f;)
FAKE(3cb768, /* SwapConnections */
     fx_note(c->x[0]); uint32_t r = fx_next(); M8(c->x[0] + r % 0xf0) = (uint8_t)(r >> 16);)
FAKE(3cbd6c, /* PreparePathDataForType: appends a ring of nodes */
     fx_note(R(1)); fx_note(c->x[3]); fx_note(c->x[4]); fx_note(R(5)); fx_note(sbits(c, 0));
     for (int j = 0; j < 2500; j += j < 16 ? 1 : 2483) { fx_bytes(c->x[2] + j * 0x38, 16); fx_bytes(c->x[2] + j * 0x38 + 0x1c, 16); }
     {
         uint64_t self = c->x[0], nodes = M64(self), links = M64(self + 0x10);
         int base = (int)M32(self + 0x28);
         int k = (int)(fx_next() % 50) + 2;
         for (int j = 0; j < k; j++) {
             int i = base + j;
             uint64_t n = nodes + 0x14 * i;
             M16(n) = 0xffff, M16(n + 2) = 0xffff;
             M16(n + 4) = (uint16_t)((int)(fx_next() % 3200) - 1600);
             M16(n + 6) = (uint16_t)((int)(fx_next() % 3200) - 1600);
             M16(n + 8) = 0;
             M16(n + 0xa) = 0x7ffe;
             M16(n + 0xc) = (uint16_t)(i * 2);
             M8(n + 0xf) = 0;
             M16(n + 0x10) = 2;
             M16(links + 4 * i) = (uint16_t)(base + (j + k - 1) % k);
             M16(links + 4 * i + 2) = (uint16_t)(base + (j + 1) % k);
         }
         M32(self + 0x28) = base + k;
     })
FAKE(3d499c, /* CPickup::Update */
     for (int i = 0; i < 4; i++) fx_note(c->x[i]);
     uint32_t r = fx_next();
     if (r % 7 == 0) M16(c->x[0] + 0x34) += 1;
     c->x[0] = (r >> 8) & 0x103;)
FAKE(3d594c, /* CPickup::GiveUsAPickUpObject */
     for (int i = 0; i < 3; i++) fx_note(c->x[i]);
     fx_note(R(3)); fx_note(R(4));
     M64(c->x[1]) = fx_next() % 4 ? A_(ent[0]) : 0;
     M64(c->x[2]) = fx_next() % 3 == 0 ? A_(ent[1]) : 0;)
FAKE(3d64a8, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]);)
FAKE(460e30, fx_note(c->x[0]); fx_note(R(1));)
FAKE(461960, fx_note(c->x[0]); fx_note(R(1));)
FAKE(462450, c->v[0].f[0] = (float)(fx_next() % 200);) /* radius of the ped population */
FAKE(469e3c, fx_note(c->x[0]); c->x[0] = fx_next();)    /* GetColModelPtr */
FAKE(46c0f8, /* FillNodeArray */
     fx_note(c->x[0]); fx_note(c->x[1]); M64(c->x[1] + 8) = fx_next();)
FAKE(46e070, /* RegisterCorona */
     fx_note(c->x[0]); for (int i = 1; i < 5; i++) fx_note(R(i) & 0xff); fx_bytes(c->x[5], 16);
     for (int i = 0; i < 4; i++) fx_note(sbits(c, i));
     fx_note(R(6) & 0xff); fx_note(R(7) & 0xff); for (int i = 0; i < 4; i++) fx_note(M8(c->x[31] + 8 * i));)
FAKE(4926e4, /* StoreStaticShadow */
     fx_note(c->x[0]); fx_note(R(1) & 0xff); fx_note(c->x[2]); fx_bytes(c->x[3], 16); fx_note(c->x[4]);
     for (int i = 5; i < 8; i++) fx_note(R(i) & 0xff);
     for (int i = 0; i < 8; i++) fx_note(sbits(c, i));
     fx_note(M8(c->x[31])); fx_note(M8(c->x[31] + 8)); fx_note(M32(c->x[31] + 0x10));)
FAKE(4ad86c, fx_note(R(0));) /* SetModelIsDeletable (also the fake ferry's Render) */
FAKE(4b5864, fx_note(c->x[0]); c->x[0] = fx_next() % 40;)
FAKE(4bfc30, fx_note(c->x[0]); fx_note(R(1)); fx_note(R(2));)
FAKE(4c3728, fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = A_(infobuf[1]);)
FAKE(4eb19c, /* CDoor::Open */
     fx_note(c->x[0]); fx_note(sbits(c, 0)); MF32(c->x[0] + 0xc) = (float)((int)(fx_next() % 600) - 300) / 100.0f;)
FAKE(4eb24c, fx_note(c->x[0]); c->x[0] = fx_next() & 1;)
FAKE(4f6b00, fx_note(c->x[0]); fx_note(R(1)); M32(c->x[0] + 0x40) = fx_next();) /* CVehicle::CVehicle */
FAKE(4f6e44, fx_note(c->x[0]);)
FAKE(4f703c, fx_note(c->x[0]);)
FAKE(4f708c, /* CVehicle::operator new: the two ferry buffers in turn */
     int made = 0; for (int i = 0; i < fx.n - 1; i++) made += fx.log[i] == 0x4f708c;
     fx_note(R(0));
     memset(newfer[made & 1], 0, sizeof newfer[0]);
     M64(newfer[made & 1] + 0x58) = 0x800;
     c->x[0] = A_(newfer[made & 1]);)
FAKE(4f71cc, /* CVehicle::SetModelIndex */
     fx_note(c->x[0]); fx_note(R(1)); M16(c->x[0] + 0x7c) = (uint16_t)c->x[1]; M64(c->x[0] + 0x70) = A_(infobuf[2]);
     if (fake_vtable_on_set_model) M64(c->x[0]) = A_(vt);)
FAKE(501990, fx_note(c->x[0]); VAR(0x7fb4c0) = A_(mm);) /* CFerry::Init */
FAKE(51594c, fx_note(c->x[0]); c->x[0] = A_(winfo[c->x[0] & 7]);) /* CWeaponInfo::GetWeaponInfo */

/* ---- path world ------------------------------------------------------------------------------------------------ */

static int degree[NN];
static void edge(int a, int b) {
    uint8_t len = 1 + fx_rnd(200);
    int ka = degree[a]++, kb = degree[b]++;
    lk[a * 8 + ka] = (uint16_t)(b | (fx_rnd(8) == 0 ? 0x4000 : 0) | (fx_rnd(8) == 0 ? 0x8000 : 0));
    lk[b * 8 + kb] = (uint16_t)(a | (fx_rnd(8) == 0 ? 0x4000 : 0) | (fx_rnd(8) == 0 ? 0x8000 : 0));
    ln[a * 8 + ka] = len;
    ln[b * 8 + kb] = len;
}

/* Cars and peds each form two flood fill groups; a group is a ring (so it is connected) plus chords, with symmetric
 * link lengths so that a path can always be traced back. */
static void build_world(int chords) {
    uint64_t p = A_(po);
    memset(po, 0, sizeof po);
    M64(p) = A_(nd), M64(p + 8) = A_(bridges), M64(p + 0x10) = A_(lk), M64(p + 0x18) = A_(ln);
    M32(p + 0x28) = NN, M32(p + 0x2c) = NCAR, M32(p + 0x30) = NN - NCAR, M32(p + 0x3c) = 64;
    for (int k = 0; k < 512; k++) M32(p + 0x46 + k * 0x14) = 0xffffffffu;
    int group[NN];
    memset(degree, 0, sizeof degree);
    for (int i = 0; i < NN; i++) group[i] = fx_rnd(2);
    for (int type = 0; type < 2; type++)
        for (int g = 0; g < 2; g++) {
            int first = -1, last = -1;
            for (int i = type ? NCAR : 0; i < (type ? NN : NCAR); i++) {
                if (group[i] != g) continue;
                if (first < 0) first = i;
                else edge(last, i);
                last = i;
            }
            if (first >= 0 && last != first) edge(last, first);
        }
    for (int k = 0; k < chords; k++) {
        int a = fx_rnd(NN), b = fx_rnd(NN);
        if (a == b || group[a] != group[b] || (a < NCAR) != (b < NCAR) || degree[a] >= 6 || degree[b] >= 6) continue;
        edge(a, b);
    }
    for (int i = 0; i < NN + 4; i++) {
        uint64_t n = A_(nd) + i * 0x14;
        M32(n) = 0xffffffffu;
        M16(n + 4) = (uint16_t)((int)fx_rnd(3201) - 1600);
        M16(n + 6) = (uint16_t)((int)fx_rnd(3201) - 1600);
        M16(n + 8) = (uint16_t)((int)fx_rnd(49) - 24);
        M16(n + 0xa) = 0x7ffe;
        int j = i < NN ? i : 0;
        M16(n + 0xc) = (uint16_t)(j * 8);
        M8(n + 0xe) = fx_rnd(4);
        M8(n + 0xf) = group[j];
        M16(n + 0x10) = (uint16_t)(degree[j] | (fx_rnd(10) == 0 ? 0x20 : 0) | (fx_rnd(10) == 0 ? 0x40 : 0) |
                                   (fx_rnd(5) == 0 ? 0x100 : 0) | (fx_rnd(5) == 0 ? 0x400 : 0));
    }
    int used = 0;
    for (int type = 0; type < 2; type++)
        for (int x = 44; x <= 56; x++)
            for (int y = 44; y <= 56; y++) {
                int start = used;
                for (int i = type ? NCAR : 0; i < (type ? NN : NCAR); i++) {
                    uint64_t n = A_(nd) + i * 0x14;
                    int cx = (int)((float)(int16_t)M16(n + 4) * 0.125f / 40.0f + 50.0f);
                    int cy = (int)((float)(int16_t)M16(n + 6) * 0.125f / 40.0f + 50.0f);
                    if (cx == x && cy == y) cellpool[used++] = i;
                }
                if (used == start) continue;
                uint64_t cell = p + x * 0x960 + y * 0x18;
                M64(cell + type * 8 + 0x2848) = A_(&cellpool[start]);
                M16(cell + 0x2858 + type * 2) = used - start;
            }
}

static void watch_nodes(void) { fx_watch(A_(nd), NN * 0x14); }
static void watch_search(void) {
    watch_nodes();
    fx_watch(A_(po) + 0x46, 512 * 0x14);
    fx_watch(G_BASE + 0x87d398, NN * 8);
}

static void rand_pos(float *p) {
    if (fx_rnd(8) == 0) {
        uint64_t n = A_(nd) + fx_rnd(NN) * 0x14;
        for (int i = 0; i < 3; i++) p[i] = (float)(int16_t)M16(n + 4 + 2 * i) * 0.125f;
    } else {
        p[0] = uni(-220, 220), p[1] = uni(-220, 220), p[2] = uni(-5, 5);
    }
    p[3] = 1.0f;
}
static float rand_radius(void) {
    switch (fx_rnd(7)) {
    case 0: return 0.0f;
    case 1: return uni(1, 20);
    case 2: return uni(20, 60);
    case 3: return 100.0f;
    case 4: return uni(101, 400);
    case 5: return 10000.0f;
    default: return uni(40, 120);
    }
}
static void clear_args(void) {
    for (int i = 0; i < 8; i++) fx.x[i] = 0, fx.s[i] = 0;
}

static float pos_a[4], pos_b[4];
static uint64_t outp[NN];
static uint32_t oi[8];
static float of[8];

static void test_searches(CPU *c) {
    uint64_t p = A_(po), sp = c->x[31];
    for (int it = 0; it < 500; it++) {
        if (it % 25 == 0) build_world(60);
        rand_pos(pos_a);
        uint32_t ty = fx_rnd(2);
        clear_args();
        fx_reset_ranges();
        FX_ARGS(p, pos_a, ty, fx_rnd(2));
        fx.x[4] = fx_rnd(2), fx.x[5] = fx_rnd(2), fx.x[6] = fx_rnd(2);
        fx.s[0] = rand_radius();
        FX_TEST(3cddc8, 32);

        fx_reset_ranges();
        watch_nodes();
        FX_ARGS(p, pos_a, ty, fx_rnd(2));
        fx.x[4] = fx_rnd(2), fx.x[5] = (uint32_t)((int)fx_rnd(6) - 1), fx.x[6] = fx_rnd(2);
        fx.s[0] = rand_radius();
        FX_TEST(3cf7dc, 32);

        clear_args();
        fx_reset_ranges();
        watch_nodes();
        fx_watch(A_(outp), sizeof outp);
        FX_ARGS(p, pos_a, ty, (uint32_t)((int)fx_rnd(9) - 1));
        fx.x[4] = A_(outp), fx.x[5] = fx_rnd(2), fx.x[6] = fx_rnd(2), fx.x[7] = fx_rnd(2);
        fx.s[0] = rand_radius();
        FX_TEST(3cf950, 0);

        fx_reset_ranges();
        fx_watch(A_(outp), sizeof outp);
        FX_ARGS(p, pos_a, ty, (uint32_t)(fx_rnd(3) ? fx_rnd(20) : fx_rnd(3) - 1));
        fx.x[4] = A_(outp), fx.x[5] = fx_rnd(4) == 0, fx.x[6] = fx_rnd(4) == 0, fx.x[7] = fx_rnd(4) == 0;
        M8(sp) = fx_rnd(4) == 0;
        fx.s[0] = uni(0, 150);
        FX_TEST(3cee48, 32);
        FX_TEST(3cfaa8, 32);

        clear_args();
        fx_reset_ranges();
        FX_ARGS(p, pos_a, ty, 0);
        fx.s[0] = uni(-1, 1), fx.s[1] = uni(-1, 1);
        FX_TEST(3cfd78, 32);

        fx_reset_ranges();
        fx_watch(A_(oi), 8);
        fx_watch(A_(of), 4);
        FX_ARGS(p, pos_a, ty, A_(&oi[0]));
        fx.x[4] = A_(&oi[1]), fx.x[5] = A_(of), fx.x[6] = fx_rnd(4) == 0, fx.x[7] = fx_rnd(4) == 0;
        M8(sp) = fx_rnd(3) == 0;
        fx.s[0] = fx_rnd(4) ? uni(0, 40) : 1000.0f, fx.s[1] = rand_radius();
        FX_TEST(3d002c, 0);

        clear_args();
        fx_reset_ranges();
        uint32_t node = fx_rnd(NN);
        FX_ARGS(p, node, 0, 0);
        FX_TEST(3d04a4, -32);
        FX_ARGS(p, node, fx_rnd(2), 0);
        fx.s[0] = uni(-220, 220), fx.s[1] = uni(-220, 220);
        if (fx_rnd(8) == 0) {
            uint64_t n = A_(nd) + node * 0x14;
            fx.s[0] = (float)(int16_t)M16(n + 4) * 0.125f, fx.s[1] = (float)(int16_t)M16(n + 6) * 0.125f;
        }
        FX_TEST(3d05a8, -32);

        clear_args();
        fx_reset_ranges();
        fx_watch(A_(of), 16);
        uint64_t x8 = c->x[8];
        c->x[8] = A_(of);
        FX_ARGS(p, (uint32_t)((int)fx_rnd(NN + 3) - 2), 0, 0);
        FX_TEST(3d1f9c, 0);
        c->x[8] = x8;
    }
}

static void test_lists(CPU *c) {
    uint64_t p = A_(po);
    static uint8_t listed[NN];
    build_world(40);
    memset(listed, 0, sizeof listed);
    for (int it = 0; it < 800; it++) {
        int i = fx_rnd(it & 64 ? 16 : NN);
        clear_args();
        fx_reset_ranges();
        watch_nodes();
        fx_watch(p + 0x46, 512 * 0x14);
        FX_ARGS(p, A_(nd) + i * 0x14, 0, 0);
        if (!listed[i]) {
            fx.x[2] = fx_rnd(3) ? fx_rnd(4) : fx_rnd(2000);
            FX_TEST(3ce0f8, 0);
            listed[i] = 1;
        } else {
            FX_TEST(3ce304, 0);
            listed[i] = 0;
        }
    }
    for (int it = 0; it < 40; it++) {
        build_world(it % 4 * 30);
        clear_args();
        fx_reset_ranges();
        watch_nodes();
        fx_watch(p + 0x44, 2);
        FX_ARGS(p, it & 1, 0, 0);
        FX_TEST(3cd69c, 0);
    }
}

static uint64_t path_list[80];
static uint16_t path_count;

static void test_path_search(CPU *c) {
    uint64_t p = A_(po), sp = c->x[31];
    int traced = 0;
    for (int it = 0; it < 600; it++) {
        if (it % 20 == 0) build_world(it % 3 * 50);
        uint32_t ty = fx_rnd(2);
        int lo = ty ? NCAR : 0, n = ty ? NN - NCAR : NCAR;
        int start = fx_rnd(4) == 0 ? -1 : lo + (int)fx_rnd(n);
        int target = fx_rnd(4) == 0 ? -1 : fx_rnd(10) == 0 && start >= 0 ? start : lo + (int)fx_rnd(n);
        rand_pos(pos_a);
        rand_pos(pos_b);
        M64(sp + 8) = fx_rnd(4) ? A_(of) : 0;
        M32(sp + 0x10) = (uint32_t)target;
        clear_args();
        fx_reset_ranges();
        watch_search();
        fx_watch(A_(path_list), sizeof path_list);
        fx_watch(A_(&path_count), 2);
        fx_watch(A_(of), 4);
        FX_ARGS(p, ty, pos_a, (uint32_t)start);
        fx.x[4] = A_(pos_b), fx.x[5] = A_(path_list), fx.x[6] = A_(&path_count);
        fx.x[7] = (uint32_t)((int)fx_rnd(70) - 2);
        fx.s[0] = fx_rnd(2) ? 1000.0f : uni(5, 100);
        FX_TEST(3cd8d8, 0);
        traced += path_count > 2;
    }
    rt_log("porttest: path search traced %d of 600\n", traced);
    for (int it = 0; it < 300; it++) {
        if (it % 20 == 0) build_world(40);
        uint32_t ty = fx_rnd(6) == 0;
        rand_pos(pos_a);
        rand_pos(pos_b);
        /* for peds the original has no node list: only the cases that do not write it can be run */
        if (ty || fx_rnd(8) == 0) memcpy(pos_b, pos_a, sizeof pos_a);
        clear_args();
        fx_reset_ranges();
        watch_search();
        fx_watch(G_BASE + 0x89050c, 4);
        fx_watch(G_BASE + 0x890510, 0x108);
        FX_ARGS(p, pos_a, ty, pos_b);
        FX_TEST(3cf644, 32);
    }
}

static void test_wander_and_spawn(CPU *c) {
    uint64_t p = A_(po);
    static uint64_t last, next;
    static uint8_t dir_out;
    for (int it = 0; it < 600; it++) {
        if (it % 20 == 0) build_world(120);
        int i = fx_rnd(NN);
        uint64_t n = A_(nd) + i * 0x14;
        for (int k = 0; k < 3; k++) pos_a[k] = (float)(int16_t)M16(n + 4 + 2 * k) * 0.125f + uni(-6, 6);
        pos_a[3] = 1.0f;
        if (fx_rnd(8) == 0) rand_pos(pos_a);
        last = fx_rnd(3) == 0 ? 0 : n;
        next = fx_next();
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(&next), 8);
        fx_watch(A_(&dir_out), 1);
        FX_ARGS(p, i >= NCAR, pos_a, fx_rnd(5) == 0 ? 0 : A_(&last));
        fx.x[4] = A_(&next), fx.x[5] = fx_rnd(10) == 0 ? fx_rnd(256) : fx_rnd(8), fx.x[6] = A_(&dir_out);
        FX_TEST(3ce578, 0);
    }

    uint64_t frame = GOT_(0x7f96c0);
    int cars = 0, peds = 0;
    static uint8_t matrix[0x40];
    for (int it = 0; it < 1500; it++) {
        if (it % 100 == 0) build_world(120);
        M32(frame) = fx_rnd(8) == 0 ? (fx_rnd(1000) << 5 | 0x1f) : fx_rnd(1000) << 5 | fx_rnd(31);
        M32(G_BASE + 0x8146b8) = fx_rnd(3) ? M32(frame) + 1 : M32(frame);
        for (int k = 0; k < 250; k++) M16(G_BASE + 0x890128 + 2 * k) = fx_rnd(NCAR);
        M32(G_BASE + 0x89031c) = fx_rnd(8) == 0 ? fx_rnd(3) : fx_rnd(NCAR);
        M32(G_BASE + 0x890320) = fx_rnd(250);
        float a = uni(0, 6.28f);
        clear_args();
        fx_reset_ranges();
        fx_watch(G_BASE + 0x8146b8, 4);
        fx_watch(G_BASE + 0x890128, 0x1fc);
        fx_watch(G_BASE + 0x80ee8c, 4);
        fx_watch(A_(of), 32);
        fx_watch(A_(oi), 8);
        FX_ARGS(p, fx_rnd(2), A_(of), A_(&oi[0]));
        fx.x[4] = A_(&oi[1]), fx.x[5] = A_(&of[4]), fx.x[6] = fx_rnd(3) == 0;
        fx.s[0] = uni(-150, 150), fx.s[1] = uni(-150, 150), fx.s[2] = cosf(a), fx.s[3] = sinf(a);
        fx.s[4] = fx_rnd(3) ? uni(10, 60) : uni(60, 180), fx.s[5] = uni(-1, 1);
        FX_TEST(3ce944, 32);
        cars += M32(A_(&of[3])) == 0x3f800000u;
        of[3] = 0;
    }
    for (int it = 0; it < 1500; it++) {
        if (it % 100 == 0) build_world(120);
        M32(frame) = fx_rnd(8) == 0 ? (fx_rnd(1000) << 6 | 0x3f) : fx_rnd(1000) << 6 | fx_rnd(63);
        uint32_t count = fx_rnd(8) == 0 ? fx_rnd(3) : 1 + fx_rnd(NN - NCAR);
        for (int k = 0; k < 240; k++)
            M16(G_BASE + 0x890324 + 2 * k) = fx_rnd(200) == 0 ? 0x25b2 + fx_rnd(100) : NCAR + fx_rnd(NN - NCAR);
        M32(G_BASE + 0x890504) = count;
        M32(G_BASE + 0x890508) = fx_rnd(count + 1);
        for (int k = 0; k < 16; k++) ((float *)matrix)[k] = uni(-1, 1);
        float min = uni(0, 40), min_hidden = uni(0, 30);
        clear_args();
        fx_reset_ranges();
        fx_watch(G_BASE + 0x890324, 0x1e8);
        fx_watch(G_BASE + 0x80ee8c, 4);
        fx_watch(A_(of), 32);
        fx_watch(A_(oi), 8);
        FX_ARGS(p, A_(of), A_(&oi[0]), A_(&oi[1]));
        fx.x[4] = A_(&of[4]), fx.x[5] = fx_rnd(2) ? A_(matrix) : 0;
        fx.s[0] = uni(-150, 150), fx.s[1] = uni(-150, 150), fx.s[2] = min, fx.s[3] = min + uni(10, 200),
        fx.s[4] = min_hidden, fx.s[5] = min_hidden + uni(10, 150);
        FX_TEST(3cf10c, 32);
        peds += M32(A_(&of[3])) == 0x3f800000u;
        of[3] = 0;
    }
    rt_log("porttest: path spawn cars %d peds %d of 1500\n", cars, peds);
}

static void test_switches(CPU *c) {
    uint64_t p = A_(po);
    for (int it = 0; it < 400; it++) {
        if (it % 8 == 0) build_world(it % 24 * 3);
        float box[7];
        if (fx_rnd(4) == 0) {
            box[0] = -300, box[1] = 300, box[2] = -300, box[3] = 300, box[4] = -50, box[5] = 50;
        } else {
            box[0] = uni(-220, 100), box[1] = box[0] + uni(0, 200);
            box[2] = uni(-220, 100), box[3] = box[2] + uni(0, 200);
            box[4] = uni(-5, 1), box[5] = box[4] + uni(0, 6);
        }
        clear_args();
        fx_reset_ranges();
        watch_nodes();
        FX_ARGS(p, fx_rnd(NN), fx_rnd(2), 0);
        FX_TEST(3d15d8, 0);
        FX_TEST(3d1b48, 0);
        FX_ARGS(p, fx_rnd(2), 0, 0);
        for (int k = 0; k < 6; k++) fx.s[k] = box[k];
        FX_TEST(3d14cc, 0);
        FX_TEST(3d16c0, 0);
        FX_TEST(3d1a50, 0);
        FX_TEST(3d1c0c, 0);
        FX_ARGS(p, fx_rnd(2), fx_rnd(2), 0);
        fx.s[0] = uni(-200, 200), fx.s[1] = uni(-200, 200), fx.s[2] = uni(-5, 5);
        fx.s[3] = fx_rnd(8) ? uni(-200, 200) : fx.s[0], fx.s[4] = fx_rnd(8) ? uni(-200, 200) : fx.s[1],
        fx.s[5] = uni(-5, 5), fx.s[6] = fx_rnd(8) ? uni(0, 150) : 0.0f;
        FX_TEST(3d17d0, 0);

        for (int k = 0; k < 64; k++) {
            uint64_t r = A_(bridges) + k * 0xc;
            fx_noise(r, 0xc);
            M16(r) = (uint16_t)((int)fx_rnd(3201) - 1600);
            M16(r + 2) = (uint16_t)((int)fx_rnd(3201) - 1600);
        }
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(bridges), sizeof bridges);
        FX_ARGS(p, fx_rnd(2), 0, 0);
        for (int k = 0; k < 4; k++) fx.s[k] = box[k];
        FX_TEST(3d1f08, 0);
    }
    clear_args();
    fx_reset_ranges();
    FX_TEST(3d14c8, 0);
    FX_TEST(3cf74c, -32);

    uint64_t map = GOT_(0x7fb100);
    keep(map, 16 * 8);
    static uint8_t treadable[0x40], object[0x80];
    for (int it = 0; it < 100; it++) {
        uint32_t slot = fx_rnd(16);
        M16(A_(treadable) + 0x34) = slot;
        clear_args();
        fx_reset_ranges();
        fx_watch(map, 16 * 8);
        fx_watch(A_(treadable) + 0x34, 2);
        FX_ARGS(A_(treadable), fx_next(), 0, 0);
        FX_TEST(3cb690, 0);

        for (int k = 0; k < 16; k++) ((float *)(object + 0x10))[k] = uni(-10, 10);
        M64(map + 8 * slot) = A_(object);
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(of), 16);
        FX_ARGS(p, slot, A_(of), 0);
        fx.s[0] = uni(-100, 100), fx.s[1] = uni(-100, 100), fx.s[2] = uni(-100, 100);
        FX_TEST(3cb6b0, 0);
    }
}

/* ---- building the path data ------------------------------------------------------------------------------------ */

static void fail(const char *what, uint32_t entry) {
    if (fx.failures++ < 20) rt_log("porttest: MISMATCH 0x%x %s\n", entry, what);
}

/* Node contents after reset_node, which keeps some bits of the old memory. */
static int same_reset_node(uint64_t a, uint64_t b) {
    return !memcmp((void *)a, (void *)b, 0x10) && !(M16(a + 0x10) & 0x1fff) && !(M16(b + 0x10) & 0x1fff) &&
           !(M8(a + 0x12) & 0xf) && !(M8(b + 0x12) & 0xf);
}

static void test_init(CPU *c) {
    extern void G_3cb514_orig(CPU *), G_3cb514(CPU *);
    uint64_t var = GOT_(0x7f9338), external = GOT_(0x7fb0f8);
    keep(external, 4);
    for (int fresh = 0; fresh < 2; fresh++) {
        uint64_t object[2];
        fx_noise(A_(po), sizeof po);
        memcpy(po2, po, sizeof po);
        for (int run = 0; run < 2; run++) {
            uint64_t prepared = run ? A_(po2) : A_(po);
            M64(var) = fresh ? 0 : prepared;
            M32(external) = fx_next();
            CPU t = *c;
            t.x[0] = prepared;
            (run ? G_3cb514 : G_3cb514_orig)(&t);
            object[run] = fresh ? M64(var) : prepared;
            if (M32(external) != 0) fail("external count", 0x3cb514);
            if (!fresh && M64(var) != prepared) fail("instance", 0x3cb514);
        }
        uint64_t a = object[0], b = object[1];
        if (!a || !b || a == b) {
            fail("no object", 0x3cb514);
            continue;
        }
        /* the counters Init clears; a new object has nothing defined in the ones it leaves alone */
        static const int at[] = { 0x28, 0x34, 0x38, 0x3c, 0x40 }, size[] = { 4, 4, 2, 4, 4 };
        for (int k = 0; k < 5; k++)
            if (memcmp((void *)(a + at[k]), (void *)(b + at[k]), size[k])) fail("counters", 0x3cb514);
        if (!fresh && memcmp((void *)(a + 0x28), (void *)(b + 0x28), 0x2848 - 0x28)) fail("fields", 0x3cb514);
        if (fresh)
            for (int k = 0; k < 512; k++)
                if (!same_reset_node(a + 0x46 + k * 0x14, b + 0x46 + k * 0x14)) {
                    fail("list heads", 0x3cb514);
                    break;
                }
        if (memcmp((void *)(a + 0x2848), (void *)(b + 0x2848), 0x3a980)) fail("grid", 0x3cb514);
        uint64_t na = M64(a), nb = M64(b);
        for (int k = 0; k < 0x2f1e8 / 0x14; k++) {
            if (!same_reset_node(na + k * 0x14, nb + k * 0x14)) {
                fail("nodes", 0x3cb514);
                break;
            }
        }
        static const int arrays[] = { 0, 8, 0x10, 0x18, 0x20 };
        for (int k = 0; k < 5; k++) {
            delete_array(c, M64(a + arrays[k]));
            delete_array(c, M64(b + arrays[k]));
        }
    }
    M64(var) = A_(po);
}

/* The grid as counts and list contents. */
static uint8_t grid_a[0x10000], grid_b[0x10000];
static int flatten_grid(uint8_t *to) {
    int n = 0;
    for (int x = 0; x < 100; x++)
        for (int y = 0; y < 100; y++) {
            uint64_t cell = A_(po) + x * 0x960 + y * 0x18;
            for (int type = 0; type < 2; type++) {
                uint64_t list = M64(cell + 0x2848 + 8 * type);
                int count = M16(cell + 0x2858 + 2 * type);
                if (!list && !count) continue;
                if (n + 8 + 2 * count > 0x10000) return -1;
                to[n++] = x, to[n++] = y, to[n++] = type, to[n++] = list != 0;
                memcpy(to + n, &count, 4), n += 4;
                if (list) memcpy(to + n, (void *)list, 2 * count), n += 2 * count;
            }
        }
    return n;
}
static void free_grid(const CPU *c) {
    for (int x = 0; x < 100; x++)
        for (int y = 0; y < 100; y++)
            for (int type = 0; type < 2; type++)
                delete_array(c, M64(A_(po) + x * 0x960 + y * 0x18 + 0x2848 + 8 * type));
    memset(po + 0x2848, 0, 0x3a980);
}

static void test_build(CPU *c) {
    extern void G_3cb938_orig(CPU *), G_3cb938(CPU *), G_3cbbbc_orig(CPU *), G_3cbbbc(CPU *);
    for (int it = 0; it < 6; it++) {
        build_world(20);
        int na, nb;
        CPU t = *c;
        t.x[0] = A_(po);
        G_3cb938_orig(&t);
        na = flatten_grid(grid_a);
        free_grid(c);
        t = *c;
        t.x[0] = A_(po);
        G_3cb938(&t);
        nb = flatten_grid(grid_b);
        free_grid(c);
        if (na <= 0 || na != nb || memcmp(grid_a, grid_b, na)) fail("grid", 0x3cb938);
    }

    /* PreparePathData: the per type step is a fake; delete[] is faked while recording, so the static inputs stay */
    static const int vars[] = { 0x7f99a8, 0x7f99b0, 0x7fb108, 0x7fb110, 0x7fb118 };
    uint64_t ncars = GOT_(0x7fb120), npeds = GOT_(0x7fb128);
    for (int k = 0; k < 5; k++) keep(GOT_(vars[k]), 8);
    keep(ncars, 4);
    keep(npeds, 4);
    static uint8_t nodes_a[sizeof nd], head_a[0x48];
    uint64_t dummy[5];
    for (int it = 0; it < 8; it++) {
        build_world(0);
        M32(A_(po) + 0x28) = 0;
        M32(ncars) = fx_rnd(100), M32(npeds) = fx_rnd(100);
        uint32_t seed = (uint32_t)rand() | 1;
        int missing = it == 7 ? (int)fx_rnd(5) : -1;
        static uint8_t po_before[0x2848], nd_before[sizeof nd];
        memcpy(po_before, po, sizeof po_before);
        memcpy(nd_before, nd, sizeof nd);
        static uint16_t lk_before[NN * 8];
        memcpy(lk_before, lk, sizeof lk);
        int na = 0, nb = 0, logged[2] = { 0, 0 };
        for (int run = 0; run < 2; run++) {
            memcpy(po, po_before, sizeof po_before);
            memset(po + 0x2848, 0, 0x3a980);
            memcpy(nd, nd_before, sizeof nd);
            memcpy(lk, lk_before, sizeof lk);
            /* real allocations, so that freeing them is harmless however delete[] behaves */
            for (int k = 0; k < 5; k++) dummy[k] = new_array(c, 16), VAR(vars[k]) = k == missing ? 0 : dummy[k];
            CPU t = *c;
            t.x[0] = A_(po);
            fx.on = 1, fx.n = 0, fx.seed = seed;
            (run ? G_3cbbbc : G_3cbbbc_orig)(&t);
            fx.on = 0;
            logged[run] = fx.n;
            for (int k = 0; k < 5; k++)
                if (VAR(vars[k]) != (missing < 0 || k == missing ? 0 : dummy[k])) fail("globals", 0x3cbbbc);
            if (!run) {
                memcpy(head_a, po + 0x28, 0x1e);
                memcpy(nodes_a, nd, sizeof nd);
                na = flatten_grid(grid_a);
            } else
                nb = flatten_grid(grid_b);
            free_grid(c);
        }
        if (logged[0] != logged[1]) fail("calls", 0x3cbbbc);
        if (memcmp(head_a, po + 0x28, 0x1e)) fail("counters", 0x3cbbbc);
        if (memcmp(nodes_a, nd, sizeof nd)) fail("nodes", 0x3cbbbc);
        if (na < 0 || na != nb || memcmp(grid_a, grid_b, na)) fail("grid", 0x3cbbbc);
    }

    /* AllocatePathFindInfoMem: fresh, over old buffers, fresh again; every buffer must come out zeroed */
    extern void G_3d07a0_orig(CPU *), G_3d07a0(CPU *);
    static const uint32_t sizes[] = { 0x11f1c0, 0x11f1c0, 0x3c000, 0x47220, 0x1af40 };
    for (int k = 0; k < 5; k++) VAR(vars[k]) = 0;
    for (int run = 0; run < 3; run++) {
        CPU t = *c;
        t.x[0] = A_(po);
        (run ? G_3d07a0 : G_3d07a0_orig)(&t);
        for (int k = 0; k < 5; k++) {
            uint64_t b = VAR(vars[k]);
            uint64_t any = 0;
            for (uint32_t i = 0; b && i < sizes[k]; i += 8) any |= M64(b + i);
            if (!b || any) fail("buffer", 0x3d07a0);
            if (b) memset((void *)b, 0xa5, sizes[k]);
        }
        if (run >= 1) {
            for (int k = 0; k < 5; k++) delete_array(c, VAR(vars[k])), VAR(vars[k]) = 0;
        }
    }
}

static uint8_t tile_buf[0x4c4 * 0xf0];
static uint8_t tile_buf2[0x40 * 0xf0];

static void rand_group(uint64_t group) {
    fx_noise(group, 0xf0);
    int used[12], n = 0;
    for (int k = 0; k < 12; k++) {
        M8(group + k * 0x14 + 0xc) = fx_rnd(3);
        if (M8(group + k * 0x14 + 0xc)) used[n++] = k;
    }
    for (int k = 0; k < 12; k++)
        if (M8(group + k * 0x14 + 0xc)) M8(group + k * 0x14 + 0xd) = fx_rnd(3) == 0 ? 0xff : used[fx_rnd(n)];
}

static void test_tiles(CPU *c) {
    uint64_t p = A_(po), sp = c->x[31];
    uint64_t cars = GOT_(0x7f99a8), peds = GOT_(0x7f99b0), dcars = GOT_(0x7fb108), dpeds = GOT_(0x7fb110);
    uint64_t ncars = GOT_(0x7fb120), npeds = GOT_(0x7fb128);
    for (int it = 0; it < 500; it++) {
        uint32_t tile = fx_rnd(16), slot = fx_rnd(3) == 0 ? 11 : fx_rnd(12);
        M64(cars) = A_(tile_buf2), M64(peds) = A_(tile_buf2);
        fx_noise(A_(tile_buf2) + tile * 0xf0, 0x100);
        fx_noise(sp, 0x40);
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(tile_buf2) + tile * 0xf0, 0x100);
        FX_ARGS(p, tile, slot, fx_next());
        for (int k = 4; k < 8; k++) fx.x[k] = fx_next();
        fx.s[0] = fx_rnd(12) == 0 ? nanf("") : fx_anyf(-2, 40);
        if (it & 1) FX_TEST(3d08f0, 0);
        else FX_TEST(3d0ad8, 0);

        int car = fx_rnd(2);
        uint32_t num = fx_rnd(4) == 0 ? (car ? 0x3fe : 0x4bc) + fx_rnd(4) : fx_rnd(16);
        M64(dcars) = A_(tile_buf), M64(dpeds) = A_(tile_buf);
        M32(car ? ncars : npeds) = num;
        fx_noise(A_(tile_buf) + num * 0xf0, 0x100);
        fx_noise(sp, 0x40);
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(tile_buf) + num * 0xf0, 0x100);
        fx_watch(car ? ncars : npeds, 4);
        FX_ARGS(p, slot, fx_next(), fx_next());
        for (int k = 4; k < 8; k++) fx.x[k] = fx_next();
        for (int k = 0; k < 4; k++) fx.s[k] = fx_anyf(-2000, 2000);
        fx.s[3] = fx_rnd(12) == 0 ? nanf("") : fx_anyf(-2, 40);
        if (car) FX_TEST(3d0f24, 0);
        else FX_TEST(3d0cac, 0);
    }
    for (int it = 0; it < 300; it++) {
        static uint8_t a[6 * 0xf0], b[6 * 0xf0];
        for (int g = 0; g < 6; g++) rand_group(A_(a) + g * 0xf0), rand_group(A_(b) + g * 0xf0);
        uint32_t n = (uint32_t)((int)fx_rnd(8) - 1);
        if ((int)n > 6) n = 6;
        M64(peds) = fx_rnd(10) == 0 ? 0 : A_(a);
        M64(cars) = A_(b);
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(a), sizeof a);
        fx_watch(A_(b), sizeof b);
        FX_ARGS(p, n, 0, 0);
        FX_TEST(3d1474, 0);
        /* A record moved into an empty slot keeps its old link (the original only renumbers slots that were in use),
         * so arranged data can point at table entries never set, which are read from what is left on the stack. With
         * several groups the two runs would see different leftovers: fresh data for those, arranged data with one. */
        for (int g = 0; g < 6; g++) rand_group(A_(a) + g * 0xf0);
        FX_ARGS(p, A_(a), n, 0);
        FX_TEST(3d11f0, 0);
        FX_ARGS(p, A_(a), 1, 0);
        FX_TEST(3d11f0, 0);
    }
}

static void test_paths(CPU *c) {
    uint64_t var = GOT_(0x7f9338);
    keep(var, 8);
    keep(G_BASE + 0x87d398, NN * 8);
    keep(G_BASE + 0x89050c, 0x10c);
    keep(G_BASE + 0x890128, 0x3e4);
    keep(G_BASE + 0x8146b8, 4);
    keep(G_BASE + 0x80ee8c, 4);
    keep(GOT_(0x7f96c0), 4);
    static const int vars[] = { 0x7f99a8, 0x7f99b0, 0x7fb108, 0x7fb110 };
    for (int k = 0; k < 4; k++) keep(GOT_(vars[k]), 8);
    keep(GOT_(0x7fb120), 4);
    keep(GOT_(0x7fb128), 4);
    M64(var) = A_(po);
    test_searches(c);
    test_lists(c);
    test_path_search(c);
    test_wander_and_spawn(c);
    test_switches(c);
    test_tiles(c);
    test_build(c);
    test_init(c);
    put_back();
}

/* ---- pickups --------------------------------------------------------------------------------------------------- */

#define PICKUPS 0x150
static const int mi_at[] = { 0x7a, 0x110, 0x112, 0x114, 0x116, 0x118, 0x11a, 0x11c, 0x11e, 0x120, 0x122, 0x124, 0x126, 0x128 };

static void fake_entity(uint8_t *e) {
    memset(e, 0, 0x100);
    M64(A_(e)) = A_(vt);
    M64(A_(e) + 0x58) = 2;
}

static void setup_models(void) {
    for (int i = 0; i < 8; i++) {
        fx_noise(A_(infobuf[i]), sizeof infobuf[i]);
        for (int k = 0x70; k < 0x140; k += 4) MF32(A_(infobuf[i]) + k) = uni(-8, 8);
        M8(A_(infobuf[i]) + 0x66) = fx_rnd(10);
        MF32(A_(winfo[i]) + 0) = 0;
        M32(A_(winfo[i]) + 0x58) = 1 + fx_rnd(14);
        M32(A_(winfo[i]) + 0x60) = 3 + fx_rnd(5);
    }
    for (int i = 0; i < 0x100; i++) infos[i] = A_(infobuf[i & 7]);
    for (unsigned i = 0; i < sizeof mi_at / sizeof *mi_at; i++) M16(A_(mindex) + mi_at[i]) = 1 + i;
    M32(GOT_(0x7f8fa0)) = 0x100;
    VAR(0x7f8fb0) = A_(infos);
    VAR(0x7f9608) = A_(mindex);
}

static void setup_pickups(int crowded) {
    static const uint8_t types[] = { 0, 3, 4, 5, 8, 9, 0xb, 0xc, 0x10, 0x14 };
    uint64_t base = GOT_(0x7fb158);
    for (int i = 0; i < PICKUPS; i++) {
        uint64_t p = base + i * 0x58;
        fx_noise(p, 0x58);
        for (int k = 0; k < 3; k++) MF32(p + 4 * k) = uni(-12, 12);
        int k = fx_rnd(sizeof types);
        if (crowded && k == 0) k = 1 + fx_rnd(sizeof types - 1);
        M8(p + 0x3e) = types[k];
        if (crowded == 2 && (types[k] == 4 || types[k] == 5 || types[k] == 8)) M8(p + 0x3e) = 3;
        M64(p + 0x18) = fx_rnd(3) ? A_(ent[fx_rnd(4)]) : 0;
        M64(p + 0x20) = fx_rnd(8) == 0 ? A_(ent[fx_rnd(4)]) : 0;
        M32(p + 0x28) = fx_rnd(3);
        M32(p + 0x2c) = fx_rnd(100000);
        M16(p + 0x32) = 1 + fx_rnd(14);
        M16(p + 0x34) = fx_rnd(20) == 0 ? 0xfffe + fx_rnd(2) : 1 + fx_rnd(3);
    }
}
static uint32_t rand_id(void) {
    uint32_t slot = fx_rnd(PICKUPS);
    uint32_t id = slot | (uint32_t)M16(GOT_(0x7fb158) + slot * 0x58 + 0x34) << 16;
    if (fx_rnd(5) == 0) id += 0x10000;
    if (fx_rnd(10) == 0) id = 0xffffffffu;
    return id;
}

static void test_pickups(CPU *c) {
    uint64_t base = GOT_(0x7fb158), list = GOT_(0x7fb168), cursor = GOT_(0x7fb170), button = GOT_(0x7fb178);
    uint64_t on_weapon = GOT_(0x7f95c0), messages = GOT_(0x7fb160), frame = GOT_(0x7f96c0), time = GOT_(0x7f9208);
    uint64_t players = GOT_(0x7f9120), focus = GOT_(0x7f9118), camera = GOT_(0x7f9190);
    keep(base, PICKUPS * 0x58);
    keep(list, 0x50);
    keep(cursor, 2);
    keep(button, 4);
    keep(on_weapon, 4);
    keep(messages, 2);
    keep(frame, 4);
    keep(time, 4);
    keep(players, 0x1a0); /* CWorld::Players holds one player; PlayerInFocus is the byte right after it */
    keep(focus, 1);
    keep(camera + 0x30, 16);
    keep(GOT_(0x7f8fa0), 4);
    keep(GOT_(0x7f8fb0), 8);
    keep(GOT_(0x7f9608), 8);
    keep(GOT_(0x7f9a40), 8);
    keep(GOT_(0x7f9870), 8);
    keep(G_BASE + 0x80ee8c, 4);

    for (int i = 0; i < 32; i++) vt[i] = G_BASE + 0x331874;
    vt[1] = G_BASE + 0x4f6e44;
    vt[3] = G_BASE + 0x4f703c;
    vt[15] = G_BASE + 0x4ad86c;
    setup_models();
    for (int i = 0; i < 4; i++) fake_entity(ent[i]), M16(A_(ent[i]) + 0x7c) = 1 + fx_rnd(14);
    VAR(0x7f9a40) = A_(pool);
    M64(A_(pool) + 8) = A_(marks);
    VAR(0x7f9870) = fx_next();
    M8(focus) = 0;
    for (int i = 0; i < 2; i++) {
        fx_noise(A_(fped[i]), sizeof fped[i]);
        M64(A_(fped[i]) + 0x610) = A_(ent[2]);
    }
    M64(players) = A_(fped[0]);

    static uint8_t name[16], vec[16], vec2[16];
    for (int it = 0; it < 500; it++) {
        if (it % 4 == 0) setup_pickups(it % 12 / 4);
        M32(time) = fx_next() % 1000000;
        M32(frame) = fx_next();
        M16(cursor) = fx_rnd(20);
        for (int k = 0; k < 20; k++) M32(list + 4 * k) = fx_rnd(4) ? fx_next() : rand_id();
        M32(button) = (uint32_t)((int)fx_rnd(10) - 2);
        M32(on_weapon) = (uint32_t)((int)fx_rnd(6) - 2);
        for (int k = 0; k < 3; k++) MF32(A_(vec) + 4 * k) = uni(-12, 12), MF32(A_(vec2) + 4 * k) = uni(-12, 12);
        MF32(A_(vec) + 12) = 1.0f;
        for (int k = 0; k < 16; k++) name[k] = fx_rnd(6) ? 'a' + fx_rnd(26) : 0;
        int size = fx_rnd(24);
        M32(A_(pool) + 0x10) = size;
        for (int k = 0; k < size; k++) marks[k] = fx_rnd(3) ? 0x80 | fx_rnd(128) : fx_rnd(128);
        M8(A_(fped[0]) + 0x618) = fx_rnd(2);

#define PICKUP_STATE()                                                                                                 \
    (clear_args(), fx_reset_ranges(), fx_watch(base, PICKUPS * 0x58), fx_watch(list, 0x50), fx_watch(cursor, 2),       \
     fx_watch(G_BASE + 0x80ee8c, 4))
        PICKUP_STATE();
        uint32_t id = rand_id();
        FX_ARGS(fx_rnd(PICKUPS), 0, 0, 0);
        FX_TEST(3d55d4, 0);
        PICKUP_STATE();
        FX_ARGS(fx_rnd(PICKUPS), 0, 0, 0);
        FX_TEST(3d5f60, 32);
        PICKUP_STATE();
        FX_ARGS(fx_rnd(3) ? M32(list + 4 * fx_rnd(20)) : rand_id(), 0, 0, 0);
        FX_TEST(3d618c, 32);
        PICKUP_STATE();
        FX_ARGS(id, 0, 0, 0);
        FX_TEST(3d6398, 32);
        FX_TEST(3d63c8, -32);
        fx.s[0] = uni(-100, 100);
        FX_TEST(3d6408, 0);
        PICKUP_STATE();
        FX_ARGS(fx_rnd(3) ? 1 + fx_rnd(16) : fx_next(), 0, 0, 0);
        FX_TEST(3d663c, 32);
        FX_ARGS(fx_rnd(2) ? M64(base + fx_rnd(PICKUPS) * 0x58 + 0x18) : A_(ent[fx_rnd(4)]), 0, 0, 0);
        FX_TEST(3d828c, 64);
        FX_ARGS(A_(vec), 0, 0, 0);
        fx.s[0] = uni(0, 6);
        FX_TEST(3d96a0, 32);
        PICKUP_STATE();
        FX_ARGS(fx_rnd(200000), 0, 0, 0);
        FX_TEST(3d9734, 0);

        PICKUP_STATE();
        fx_watch(button, 4);
        fx_watch(on_weapon, 4);
        FX_TEST(3d47f0, 0);

        PICKUP_STATE();
        FX_ARGS(A_(vec), 1 + fx_rnd(14), fx_rnd(23), fx_next() % 100000);
        fx.x[4] = fx_next() % 70000, fx.x[5] = fx_rnd(3) == 0, fx.x[6] = fx_rnd(2) ? A_(name) : 0;
        FX_TEST(3d5620, 32);
        PICKUP_STATE();
        FX_ARGS(A_(vec), fx_rnd(40), fx_rnd(23), fx_next() % 1000);
        fx.x[4] = fx_rnd(3) == 0, fx.x[5] = fx_rnd(2) ? A_(name) : 0;
        FX_TEST(3d5f94, 32);
        PICKUP_STATE();
        FX_ARGS(fx_rnd(40), 0, 0, 0);
        FX_TEST(3d6024, 32);
        PICKUP_STATE();
        uint32_t weapon = fx_rnd(8), type = M8(base + fx_rnd(PICKUPS) * 0x58 + 0x3e);
        FX_ARGS(A_(vec), weapon, type, fx_rnd(50));
        FX_TEST(3d603c, 32);
        PICKUP_STATE();
        FX_ARGS((uint32_t)((int)fx_rnd(20) - 2), 0, 0, 0);
        FX_TEST(3d6108, 32);
        PICKUP_STATE();
        FX_ARGS(rand_id(), 0, 0, 0);
        FX_TEST(3d62e4, 0);
        PICKUP_STATE();
        FX_ARGS(A_(vec), 0, 0, 0);
        fx.s[0] = uni(0, 10);
        FX_TEST(3d8d20, 0);
        PICKUP_STATE();
        FX_ARGS(A_(vec), A_(vec2), 0, 0);
        FX_TEST(3d6444, 0);
        PICKUP_STATE();
        FX_ARGS(fx_rnd(8), 0, 0, 0);
        FX_TEST(3d977c, 0);
        PICKUP_STATE();
        fx_watch(A_(vec), 16);
        FX_ARGS(A_(vec), (uint32_t)((int)fx_rnd(220) - 60), 0, 0);
        FX_TEST(3d8ef8, 0);

        clear_args();
        fx_reset_ranges();
        fx_watch(A_(fped[0]), sizeof fped[0]);
        fx_watch(A_(fped[1]), sizeof fped[1]);
        FX_ARGS(fx_rnd(8) ? 5 + fx_rnd(10) : fx_rnd(20), (uint32_t)((int)fx_rnd(2) - 1), 0, 0); /* one player: -1 (in focus) or 0 */
        FX_TEST(3d7204, 32);

        static uint8_t e[0x80];
        fx_noise(A_(e), sizeof e);
        for (int k = 0; k < 3; k++) MF32(A_(e) + 0x40 + 4 * k) = uni(-15, 15), MF32(camera + 0x30 + 4 * k) = uni(-15, 15);
        M32(time) = fx_next();
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(e), sizeof e);
        FX_ARGS(A_(e), 0, 0, 0);
        FX_TEST(3d82d8, 0);
        FX_TEST(3d84c8, 0);
        FX_TEST(3d86c0, 0);
    }
    clear_args();
    fx_reset_ranges();
    fx_watch(base, PICKUPS * 0x58);
    fx_watch(list, 0x50);
    fx_watch(cursor, 2);
    fx_watch(messages, 2);
    FX_TEST(3d4780, 0);
    put_back();
}

/* ---- ferries --------------------------------------------------------------------------------------------------- */

static void setup_path(void) {
    uint64_t n = A_(pnodes);
    float d = 0;
    for (int k = 0; k < 16; k++, n += 0x14) {
        fx_noise(n, 0x14);
        M8(n) = k == 0 ? 0 : fx_rnd(12) == 0 ? 4 + fx_rnd(3) : fx_rnd(4);
        MF32(n + 4) = k <= 10 ? d : 1.0e9f + (float)k;
        d += fx_rnd(6) ? uni(1, 100) : 0.0f;
        MF32(n + 8) = uni(-500, 500);
        MF32(n + 0xc) = uni(-5, 5);
        MF32(n + 0x10) = uni(-1, 1);
    }
    MF32(A_(pathdata) + 4) = fx_rnd(8) ? d : uni(1, 2000);
    M64(A_(pathdata) + 0x18) = A_(pnodes);
}

static void setup_ferry(uint8_t *f, int id) {
    uint64_t p = A_(f);
    fx_noise(p, 0x500);
    M64(p) = A_(vt);
    for (int k = 0; k < 16; k++) MF32(p + 0x10 + 4 * k) = uni(-1, 1);
    for (int k = 0; k < 3; k++) MF32(p + 0x40 + 4 * k) = uni(-30, 30);
    M64(p + 0x58) = 2;
    M64(p + 0x70) = A_(infobuf[2]);
    M16(p + 0x7c) = fx_rnd(8) == 0 ? 0xffff : fx_rnd(0x100);
    M16(p + 0x3ae) = id;
    M64(p + 0x3e0) = fx_next();
    M8(p + 0x3b8) = 0, M8(p + 0x3c7) = 0;
    for (int k = 0; k < 5; k++) M64(p + 0x490 + 8 * k) = A_(frames[k]);
}

static void setup_inst(void) {
    fx_noise(A_(mm), sizeof mm);
    M64(A_(mm)) = A_(pathdata);
    M64(A_(mm) + 0x18) = A_(fer[0]);
    M64(A_(mm) + 0x20) = A_(fer[1]);
    M8(A_(mm) + 0x28) = 0;
    VAR(0x7fb4c0) = A_(mm);
}

static void watch_ferries(void) {
    fx_watch(A_(mm), sizeof mm);
    fx_watch(A_(fer[0]), 0x500);
    fx_watch(A_(fer[1]), 0x500);
}

static void test_ferries(CPU *c) {
    uint64_t camera = GOT_(0x7f9190), time = GOT_(0x7f9208), step = GOT_(0x7f91e8), players = GOT_(0x7f9120);
    uint64_t focus = GOT_(0x7f9118), use = GOT_(0x7f99c8), build = GOT_(0x7f9040), x8 = c->x[8];
    keep(GOT_(0x7fb4c0), 8);
    keep(camera + 0x30, 16);
    keep(time, 4);
    keep(step, 4);
    keep(players, 0x1a0);
    keep(focus, 1);
    keep(use, 1);
    keep(build, 1);
    keep(GOT_(0x7f8fa0), 4);
    keep(GOT_(0x7f8fb0), 8);
    keep(GOT_(0x7f9608), 8);
    keep(G_BASE + 0x80ee8c, 4);

    setup_models();
    M8(focus) = 0;
    M64(players) = A_(fped[0]);
    fake_vtable_on_set_model = 0;

    for (int it = 0; it < 3000; it++) {
        setup_path();
        setup_ferry(fer[0], 0);
        setup_ferry(fer[1], 1);
        setup_inst();
        M8(A_(mm) + 0x28) = fx_rnd(16) == 0;
        int one = fx_rnd(8) == 0; /* one ferry missing: the other must not need it */
        for (int k = 0; k < 2; k++) {
            uint64_t f = A_(fer[k]);
            M32(f + 0x3c8) = fx_rnd(2) ? fx_rnd(0x40000) : fx_next();
            M8(f + 0x3b8) = !one && fx_rnd(2);
            M8(f + 0x3c7) = one ? 0 : fx_rnd(3);
        }
        if (one) M64(A_(mm) + 0x18 + 8 * fx_rnd(2)) = 0;
        MF32(step) = fx_rnd(8) ? uni(0, 5) : 0.0f;
        clear_args();
        fx_reset_ranges();
        watch_ferries();
        FX_TEST(5021e4, 0);
    }

    for (int it = 0; it < 400; it++) {
        setup_path();
        setup_ferry(fer[0], 0);
        setup_ferry(fer[1], 1);
        setup_inst();
        uint64_t f = A_(fer[0]);
        int id = fx_rnd(2);
        M16(f + 0x3ae) = id;

        /* switching the collision model */
        for (int k = 0; k < 2; k++) {
            M16(A_(fer[k]) + 0x7c) = fx_rnd(0x100);
            M8(A_(fer[k]) + 0x3e8) = fx_rnd(2);
            if (fx_rnd(8) == 0) M64(A_(mm) + 0x18 + 8 * k) = 0;
        }
        clear_args();
        fx_reset_ranges();
        watch_ferries();
        fx_watch(A_(infobuf), sizeof infobuf);
        FX_ARGS(fx_rnd(3), 0, 0, 0);
        FX_TEST(50210c, 0);
        M64(A_(mm) + 0x18) = f, M64(A_(mm) + 0x20) = A_(fer[1]);

        /* wake trails */
        for (int k = 0; k < 2; k++) M16(A_(mm) + 0x2a + 2 * k) = fx_rnd(8) == 0 ? fx_next() : fx_rnd(66);
        for (int k = 0; k < 128; k++)
            MF32(A_(mm) + 0x430 + 4 * k) = fx_rnd(40) == 0 ? nanf("") : fx_rnd(40) == 0 ? 0.0f : uni(-1, 900);
        MF32(step) = uni(0, 5);
        if (fx_rnd(3) == 0)
            for (int k = 0; k < 128; k++) MF32(A_(mm) + 0x430 + 4 * k) = 100.0f + k;
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(mm), sizeof mm);
        FX_ARGS(f, A_(pos_a), 0, 0);
        pos_a[0] = uni(-100, 100), pos_a[1] = uni(-100, 100);
        FX_TEST(503a70, 0);
        FX_TEST(503f08, 0);

        /* queries */
        M16(f + 0x3c4) = fx_rnd(4);
        M8(f + 0x3b8) = fx_rnd(2);
        clear_args();
        fx_reset_ranges();
        FX_ARGS(f, 0, 0, 0);
        FX_TEST(504284, 32);
        FX_TEST(504430, 32);
        FX_TEST(504440, 32);
        FX_TEST(504458, 0);
        fx_watch(f, 0x500);
        FX_TEST(504450, 0);
        FX_TEST(5045b0, 0);

        static float out[4];
        fx_reset_ranges();
        fx_watch(A_(out), 16);
        c->x[8] = A_(out);
        FX_TEST(504038, 0);
        M16(f + 0x7c) = fx_rnd(8) == 0 ? 0x100 : fx_rnd(0x100);
        if (M16(f + 0x7c) == 0x100) M16(f + 0x7c) = fx_rnd(0x100);
        M16(f + 0x3ae) = fx_rnd(4);
        FX_ARGS(f, fx_rnd(3), fx_rnd(3), fx_rnd(8) | (fx_rnd(2) << 8));
        FX_TEST(504048, 0);
        c->x[8] = x8;
        M16(f + 0x3ae) = id;

        for (int k = 0; k < 2; k++) {
            uint64_t g = A_(fer[k]);
            MF32(g + 0x40) = fx_rnd(5) == 0 ? uni(-20000, 20000) : uni(-300, 300);
            MF32(g + 0x44) = fx_rnd(5) == 0 ? uni(-20000, 20000) : uni(-300, 300);
            if (fx_rnd(5) == 0) M64(A_(mm) + 0x18 + 8 * k) = 0;
        }
        clear_args();
        fx_reset_ranges();
        fx.s[0] = uni(-100, 100), fx.s[1] = uni(-100, 100);
        FX_TEST(5041b0, 64);
        M64(A_(mm) + 0x18) = f, M64(A_(mm) + 0x20) = A_(fer[1]);

        /* FerryHitStuff */
        static uint8_t item[8][0x200], nodes[8][0x18];
        static uint64_t head;
        int count = fx_rnd(8);
        head = count ? A_(nodes[0]) : 0;
        for (int k = 0; k < 8; k++) {
            fx_noise(A_(item[k]), 0x200);
            MF32(A_(item[k]) + 0x48) = uni(-3, 3);
            M64(A_(nodes[k])) = fx_rnd(8) == 0 ? f : A_(item[k]);
            M64(A_(nodes[k]) + 0x10) = k + 1 < count ? A_(nodes[k + 1]) : 0;
        }
        MF32(f + 0x48) = uni(-2, 2);
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(item), sizeof item);
        fx_watch(f + 0x182, 2);
        FX_ARGS(f, A_(&head), 0, 0);
        FX_TEST(502a54, 0);

        /* horn, doors */
        for (int k = 0; k < 3; k++) MF32(camera + 0x30 + 4 * k) = uni(-200, 200);
        if (fx_rnd(2))
            for (int k = 0; k < 3; k++) MF32(camera + 0x30 + 4 * k) = MF32(f + 0x40 + 4 * k) + uni(-20, 20);
        M8(f + 0x4b9) = fx_rnd(4) == 0;
        clear_args();
        fx_reset_ranges();
        fx_watch(f, 0x500);
        FX_ARGS(f, 0, 0, 0);
        FX_TEST(503af0, 0);

        M32(time) = fx_next();
        M16(f + 0x7c) = fx_rnd(0x100);
        for (int k = 0; k < 3; k++) MF32(A_(fped[0]) + 0x40 + 4 * k) = uni(-30, 30);
        FX_TEST(50428c, 0);
        FX_TEST(5043cc, 0);

        fx_noise(A_(frames), sizeof frames);
        M8(f + 0x3cc) = fx_rnd(2);
        M64(f + 0x70) = fx_rnd(8) ? A_(infobuf[2]) : 0;
        fx_reset_ranges();
        fx_watch(f, 0x500);
        fx_watch(A_(frames), sizeof frames);
        fx.s[0] = uni(-2, 2);
        FX_TEST(503bb0, 0);

        /* rendering */
        clear_args();
        setup_ferry(fer[0], id);
        M16(f + 0x7c) = fx_rnd(0x100);
        for (int k = 0; k < 3; k++)
            MF32(camera + 0x30 + 4 * k) = MF32(f + 0x40 + 4 * k) + (fx_rnd(2) ? uni(-25, 25) : uni(-200, 200));
        if (fx_rnd(16) == 0)
            for (int k = 0; k < 3; k++) MF32(camera + 0x30 + 4 * k) = MF32(f + 0x40 + 4 * k);
        M32(G_BASE + 0x80ee8c) = fx_next();
        fx_reset_ranges();
        fx_watch(G_BASE + 0x80ee8c, 4);
        FX_ARGS(f, 0, 0, 0);
        FX_TEST(502560, 0);
        fx_watch(f, 0x500);
        FX_TEST(5029d4, 0);

        M8(f + 0x4b8) = fx_rnd(2);
        M8(A_(fer[1]) + 0x4b8) = fx_rnd(2);
        for (int k = 0; k < 2; k++)
            if (fx_rnd(5) == 0) M64(A_(mm) + 0x18 + 8 * k) = 0;
        fx_reset_ranges();
        watch_ferries();
        FX_TEST(5029e0, 0);
        M64(A_(mm) + 0x18) = f, M64(A_(mm) + 0x20) = A_(fer[1]);

        /* model, destruction, set up */
        fx_reset_ranges();
        fx_watch(f, 0x500);
        FX_ARGS(f, fx_rnd(0x100), 0, 0);
        FX_TEST(502528, 0);
        FX_TEST(501884, 0);
        FX_TEST(501888, 0);

        fx_noise(f, 0x500);
        fx_reset_ranges();
        fx_watch(f, 0x500);
        FX_ARGS(f, fx_rnd(0x100), fx_rnd(256), 0);
        M32(time) = fx_next();
        FX_TEST(5016b0, 0);

        fx_reset_ranges();
        fx_watch(A_(mm), sizeof mm);
        clear_args();
        FX_TEST(502068, 0);

        M8(use) = fx_rnd(2), M8(build) = fx_rnd(2);
        if (fx_rnd(3) == 0) VAR(0x7fb4c0) = 0;
        fx_reset_ranges();
        fx_watch(A_(mm), sizeof mm);
        fx_watch(GOT_(0x7fb4c0), 8);
        FX_TEST(502088, 0);
        VAR(0x7fb4c0) = A_(mm);

        fake_vtable_on_set_model = 1;
        setup_inst();
        M32(time) = fx_next();
        clear_args();
        fx_reset_ranges();
        fx_watch(A_(mm), sizeof mm);
        fx_watch(A_(newfer), sizeof newfer);
        FX_ARGS(fx_rnd(2), 0, 0, 0);
        FX_TEST(50445c, 0);
        fake_vtable_on_set_model = 0;
    }
    c->x[8] = x8;
    put_back();
}

void porttest_path(CPU *c) {
    uint64_t sp = c->x[31];
    CPU saved = *c;
    c->x[31] = (sp - 0x400) & ~15ull;
    test_paths(c);
    test_pickups(c);
    test_ferries(c);
    *c = saved;
    rt_log("porttest: path done, %d mismatches\n", fx.failures);
}
