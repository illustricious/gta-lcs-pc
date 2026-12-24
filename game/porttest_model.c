/* Port tests for CColStore, CTexListStore and CModelInfo (LCS_PORT_TEST=1): fake pools, model tables and stores.
 * The game globals the tests point at them are saved first and put back at the end. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(n) ((uint32_t)c->x[n])

#define COL_SLOTS 15
#define COL_DEF 0x38
#define TL_SLOTS 0x4b0
#define TL_DEF 0x20
#define NMODELS 16

/* fake world */
static uint8_t col_pool[0x18], col_entries[COL_SLOTS * COL_DEF], col_flags[16];
static uint8_t tl_pool[0x18], tl_entries[TL_SLOTS * TL_DEF], tl_flags[TL_SLOTS];
static uint8_t streaming[0x30000], script_space[0x100];
static uint8_t models[NMODELS][0x60], cols[NMODELS][0x40];
static uint64_t ptrs[NMODELS], ptrs2[NMODELS];
static uint8_t texlists[8][0x80], textures[8][0x80];
uint8_t fx_objects[0x2000]; /* also watched by porttest_models.c */
static uint64_t vtable[32];
static uint8_t chunk[COL_SLOTS * 0x20];

/* ---- recorders ---------------------------------------------------------------------------------------------------- */

/* guest text that may live in a stack frame: log the contents, not the address */
static void note_text(uint64_t at) {
    fx_bytes(at, (int)strnlen((const char *)(uintptr_t)at, 0x100));
}

FAKE(2e1c9c, fx_note(W(0)); c->x[0] = AT(fx_objects) + 0x100 * (fx.n & 7);)
FAKE(2e1da4, fx_note(c->x[0]);)
FAKE(2e1e24, fx_note(c->x[0]);)
FAKE(2e131c, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(469e34, fx_note(c->x[0]); c->x[0] = M64(c->x[0] + 0x30);) /* GetColModel */
FAKE(3a69d8, fx_note(c->x[0]);)                                /* RemoveCollisionVolumes */
FAKE(4b0c50, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2) & 1); fx_bytes(c->x[0], 8);)
FAKE(4b0c58, fx_note(c->x[0]); fx_note(W(1)); fx_bytes(c->x[0], 8);)
FAKE(3352bc, fx_note(c->x[0]); fx_note(W(1) & 0xff); c->x[0] = fx_next() & 1;)
FAKE(33898c, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2) & 0xff); c->x[0] = fx_next() & 3;)
FAKE(338b50, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2) & 0xff); c->x[0] = fx_next() & 3;)
FAKE(4a981c, fx_note(W(0));)                  /* RemoveModel */
FAKE(4aa318, fx_note(W(0)); fx_note(W(1));)   /* RequestModel */
FAKE(4aacc0, fx_note(W(0) & 1);)              /* LoadAllRequestedModels */
FAKE(370cfc, )
FAKE(370d10, )
FAKE(3c52a0, )
FAKE(3a8b88, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(W(2) & 1);)
FAKE(4bbe80, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(W(2) & 1);)
FAKE(3a830c, fx_note(c->x[0]); c->x[0] = fx_next() & 3;) /* level of a position */
FAKE(5182c0, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]);)
FAKE(518874, fx_note(c->x[0]);)
FAKE(518820, c->x[0] = fx_next() & 3 ? AT(texlists[fx_next() & 7]) : 0;)
FAKE(5182b4, fx_note(c->x[0]); c->x[0] = fx_next();)
FAKE(5182a8, c->x[0] = fx_next();)
FAKE(51acc4, fx_note(W(0)); fx_note(W(1)); note_text(c->x[2]); c->x[0] = fx_next() % 3 ? AT(fx_objects) : 0;)
FAKE(51b17c, fx_note(c->x[0]); fx_note(W(1)); fx_note(c->x[2]); fx_note(c->x[3]); c->x[0] = fx_next() % 4 != 0;)
FAKE(518e10, fx_note(c->x[0]); c->x[0] = fx_next() & 3 ? AT(texlists[fx_next() & 7]) : 0;)
FAKE(51adac, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(51ac80, note_text(c->x[0]);)
FAKE(496cc8, fx_note(c->x[0]);) /* CSimpleModelInfo::Init */
FAKE(4b5834, fx_note(c->x[0]);) /* CWeaponModelInfo::Init */
FAKE(469f60, fx_note(c->x[0]); note_text(c->x[1]);) /* SetTexList */
FAKE(469f14, fx_note(c->x[0]); /* Init2dEffects; may change the table length to check that it is read again */
     if (fx_next() % 5 == 0) M32(GOT_(0x7f8fa0)) = fx_next() % (NMODELS + 1);)
FAKE(4b11f0, fx_note(c->x[0]);) /* SetElementRenderCallbacks */

/* virtual methods */
static void t_shutdown(CPU *c) { fx_note(c->x[0]); }
static void t_write(CPU *c) { fx_note(c->x[0]); }
static void t_atomic(CPU *c) {
    fx_note(c->x[0]);
    c->x[0] = fx_next() & 1 ? c->x[0] : 0;
}

/* ---- saved globals ------------------------------------------------------------------------------------------------ */

static struct { uint64_t at; int n; } saved[64];
static int nsaved;
static uint8_t store[0x10000];
static size_t stored;
static void keep(uint64_t at, int n) {
    if (nsaved == 64 || stored + n > sizeof store) { rt_log("porttest: model keep overflow\n"); abort(); }
    saved[nsaved].at = at;
    saved[nsaved++].n = n;
    memcpy(store + stored, (void *)(uintptr_t)at, n);
    stored += n;
}
static void put_back(void) {
    size_t off = 0;
    for (int i = 0; i < nsaved; i++) memcpy((void *)(uintptr_t)saved[i].at, store + off, saved[i].n), off += saved[i].n;
}

/* model stores: GOT slot, object size */
static const struct { uint32_t got; int size; } stores[6] = {
    {0x7fbff8, 0x60}, {0x7fbfe0, 0x70}, {0x7fbfe8, 0x68}, {0x7fbff0, 0x50}, {0x7fc000, 0x2b0}, {0x7fc008, 0x70}};
#define STORE_BYTES (8 + 8 * 0x2b0) /* the part of each store the tests use */
#define EFFECT_BYTES (8 + 8 * 0x40)
#define LEVEL_POS (G_BASE + 0x876590)
#define GUARD (G_BASE + 0x8765d0)

/* ---- random worlds ------------------------------------------------------------------------------------------------ */

static const float level_x[4] = {1060.0f, 1060.0f, 350.0f, -670.0f}, level_y[4] = {-800.0f, -800.0f, -624.0f, -511.0f};

static void random_name(uint64_t at) {
    static const uint32_t game[3] = {0x22bc3a, 0x1e3641, 0x218e54};
    static const char *other[4] = {"abc", "comse", "radar01", ""};
    unsigned k = fx_rnd(8);
    strcpy((char *)(uintptr_t)at, k < 3 ? (const char *)(uintptr_t)(G_BASE + game[k]) : k == 3 ? "InDust" : k == 4 ? "FortStaunton" : other[fx_rnd(4)]);
}

/* an edge at centre + d, sometimes exactly on the centre or NaN */
static void edge(uint64_t at, float centre, float d) {
    unsigned k = fx_rnd(24);
    MF32(at) = k == 0 ? centre : k == 1 ? NAN : k == 2 ? centre + (d < 0 ? -115.0f : 115.0f) : centre + d;
}

static void col_make(void) {
    fx_noise(AT(col_entries), sizeof col_entries);
    for (int i = 0; i < COL_SLOTS; i++) {
        uint64_t e = AT(col_entries) + i * COL_DEF;
        col_flags[i] = (fx_rnd(4) ? 0 : 0x80) | fx_rnd(128);
        M8(e + 4) = fx_rnd(3) != 0;
        int level = fx_rnd(4);
        float x = level_x[level] + fx_anyf(-150, 150), y = level_y[level] + fx_anyf(-150, 150);
        edge(e + 8, x, -fx_anyf(0, 400));    /* left */
        edge(e + 0xc, y, fx_anyf(0, 400));   /* top */
        edge(e + 0x10, x, fx_anyf(0, 400));  /* right */
        edge(e + 0x14, y, -fx_anyf(0, 400)); /* bottom */
        random_name(e + 0x18);
        M16(e + 0x2c) = fx_rnd(3) ? (uint16_t)(fx_rnd(40) - 4) : 0x7fff;
        M16(e + 0x2e) = fx_rnd(3) ? (uint16_t)(fx_rnd(40) - 4) : 0x8000;
        M64(e + 0x30) = fx_rnd(2) ? AT(chunk) : 0;
    }
    M64(AT(col_pool)) = AT(col_entries);
    M64(AT(col_pool) + 8) = AT(col_flags);
    M32(AT(col_pool) + 0x10) = COL_SLOTS;
    M32(AT(col_pool) + 0x14) = fx_rnd(COL_SLOTS + 1) - 1;
    M64(GOT_(0x7f9988)) = AT(col_pool);
    /* everything the collision functions look at */
    M32(GOT_(0x7fadc0)) = fx_rnd(2) ? 4 * (1 + fx_rnd(16)) : 0;
    for (int i = 0; i < (int)sizeof script_space; i += 4) M32(AT(script_space) + i) = fx_rnd(3);
    M64(GOT_(0x7fadc8)) = AT(script_space);
    for (int i = 0; i < COL_SLOTS; i++) {
        streaming[0x2fa98 + i * 0x20] = fx_rnd(3);
        streaming[0x2fab8 + i * 0x20] = fx_rnd(3);
        streaming[0x2fab9 + i * 0x20] = fx_rnd(3) ? (fx_rnd(256) & ~0x83) : fx_rnd(256);
    }
    M64(GOT_(0x7f9060)) = AT(streaming);
    M32(GOT_(0x7fadb8)) = fx_rnd(4);
    M32(GOT_(0x7fadb8) + 4) = fx_rnd(4);
    M8(GOT_(0x7f9178)) = fx_rnd(10) == 0;
    M8(GOT_(0x7f9000)) = fx_rnd(2);
    M8(GOT_(0x7fadd0)) = fx_rnd(2);
}

/* a used slot in 1..14 */
static unsigned col_used(void) {
    unsigned i = 1 + fx_rnd(COL_SLOTS - 1);
    col_flags[i] &= 0x7f;
    return i;
}

static void model_make(int n) {
    fx_noise(AT(models), sizeof models);
    fx_noise(AT(cols), sizeof cols);
    for (int i = 0; i < NMODELS; i++) {
        uint64_t m = AT(models[i]);
        M64(m) = AT(vtable);
        M8(m + 0x28) = fx_rnd(3) ? 6 : fx_rnd(8);
        M32(m + 0x5c) = fx_rnd(7);
        M64(m + 0x30) = fx_rnd(4) ? AT(cols[i]) : 0;
        M8(AT(cols[i]) + 0x38) = fx_rnd(COL_SLOTS);
        ptrs[i] = fx_rnd(4) ? m : 0;
    }
    M32(GOT_(0x7f8fa0)) = n;
    M64(GOT_(0x7f8fb0)) = AT(ptrs);
}

static void col_watch(void) {
    fx_reset_ranges();
    fx_watch(AT(col_pool), sizeof col_pool);
    fx_watch(AT(col_entries), sizeof col_entries);
    fx_watch(AT(col_flags), sizeof col_flags);
    fx_watch(GOT_(0x7f9988), 8);
    fx_watch(GOT_(0x7fadd0), 1);
    fx_watch(AT(models), sizeof models);
    fx_watch(LEVEL_POS, 64);
    fx_watch(GUARD, 8);
}

static void args(uint64_t a0, uint64_t a1, uint64_t a2) {
    FX_ARGS(a0, a1, a2, 0);
}

/* Both versions on copies of the CPU; returns how many of x0, x1 differ. For the two Write wrappers. */
static int pair_result(CPU *c, void (*orig)(CPU *), void (*port)(CPU *), uint64_t x0) {
    CPU a = *c, b = *c;
    a.x[0] = b.x[0] = x0;
    fx.on = 1;
    fx.n = 0;
    orig(&a);
    fx.n = 0;
    port(&b);
    fx.on = 0;
    return (a.x[0] != b.x[0]) + (a.x[1] != b.x[1]);
}

/* ---- CColStore ---------------------------------------------------------------------------------------------------- */

static void col_initialise(CPU *c) {
    extern void G_3a761c_orig(CPU *), G_3a761c(CPU *);
    static uint8_t got_pool[2][0x18], got_flags[2][15], got_slot[2][0x38];
    uint64_t result[2], log_n[2];
    for (int run = 0; run < 2; run++) {
        CPU t = *c;
        M64(GOT_(0x7f9988)) = 0;
        memset(fx_objects, 0xa5, sizeof fx_objects);
        fx.on = 1;
        fx.n = 0;
        (run ? G_3a761c : G_3a761c_orig)(&t);
        fx.on = 0;
        log_n[run] = fx.n;
        result[run] = t.x[0];
        uint64_t pool = M64(GOT_(0x7f9988));
        uint64_t entries = M64(pool), flags = M64(pool + 8);
        memcpy(got_pool[run], (void *)(uintptr_t)(pool + 0x10), 8);
        memcpy(got_flags[run], (void *)(uintptr_t)flags, 15);
        memcpy(got_slot[run], (void *)(uintptr_t)(entries + 2 * COL_DEF), COL_DEF);
    }
    if (result[0] != result[1] || log_n[0] != log_n[1] || memcmp(got_pool[0], got_pool[1], 8) ||
        memcmp(got_flags[0], got_flags[1], 15) || memcmp(got_slot[0], got_slot[1], COL_DEF)) {
        fx.failures++;
        rt_log("porttest: MISMATCH CColStore::Initialise\n");
    }
}

static unsigned requests, removals;

static void col_tests(CPU *c) {
    col_make();
    col_initialise(c);
    static char name[64];
    for (int it = 0; it < 3000; it++) {
        col_make();
        model_make(fx_rnd(NMODELS + 1));
        col_watch();
        fx.s[0] = 0;

        /* with a pool already there, Initialise does nothing */
        args(0, 0, 0);
        FX_TEST(3a761c, 0);

        /* a free slot somewhere, then AddColSlot */
        col_flags[fx_rnd(COL_SLOTS)] |= 0x80;
        int len = fx_rnd(20);
        for (int k = 0; k < len; k++) name[k] = 'a' + fx_rnd(26);
        name[len] = 0;
        args(AT(name), 0, 0);
        FX_TEST(3a76c4, 32);

        /* leaves and name lookups */
        args(fx_rnd(COL_SLOTS), 0, 0);
        FX_TEST(3a7b50, 64);
        FX_TEST(3a7e04, 64);
        FX_TEST(3a8420, 32);
        args(AT(col_entries) + fx_rnd(COL_SLOTS) * COL_DEF + 0x18, 0, 0);
        FX_TEST(3a7b90, 32);
        random_name(AT(name));
        args(AT(name), 0, 0);
        FX_TEST(3a7b90, 32);
        args(col_used(), fx_rnd(3) ? fx_rnd(48) - 8 : (uint32_t)fx_next(), 0);
        FX_TEST(3a7e44, 0);
        args(AT(name), 0, 0);
        FX_TEST(3a7f34, 0);
        FX_TEST(3a8500, 0);
        args(fx_rnd(2), fx_rnd(2) ? AT(col_pool) : 0, 0);
        FX_TEST(3a8b2c, 0);
        M64(GOT_(0x7f9988)) = AT(col_pool);

        /* loading */
        args(col_used(), AT(name), 0);
        FX_TEST(3a7c28, 64);
        args(col_used(), AT(chunk), fx_rnd(10000));
        FX_TEST(3a7d74, 32);
        int records = fx_rnd(5);
        for (int k = 0; k < records; k++) {
            M32(AT(chunk) + 16 * k) = fx_rnd(NMODELS);
            M64(AT(chunk) + 16 * k + 8) = AT(cols[fx_rnd(NMODELS)]);
        }
        M32(AT(chunk) + 16 * records) = 0xffffffffu;
        /* the model table must be full: the chunk only names existing models */
        M32(GOT_(0x7f8fa0)) = NMODELS;
        for (int i = 0; i < NMODELS; i++) ptrs[i] = AT(models[i]);
        args(col_used(), AT(chunk), AT(streaming) + fx_rnd(64));
        FX_TEST(3a7c90, 0);

        /* removing: RemoveCol walks the model table */
        model_make(fx_rnd(NMODELS + 1));
        args(col_used(), 0, 0);
        FX_TEST(3a79d0, 0);
        args(col_used(), 0, 0);
        FX_TEST(3a78f8, 0);

        /* the streaming decisions, sometimes building the static level positions again */
        if (fx_rnd(8) == 0) {
            M64(GUARD) = 0;
            memset((void *)(uintptr_t)LEVEL_POS, 0, 64);
        }
        args(AT(script_space), fx_rnd(4), 0);
        FX_TEST(3a7f38, 0);
        for (int k = 0; k < fx.n; k++) requests += fx.log[k] == 0x4aa318, removals += fx.log[k] == 0x4a981c;
        args(AT(script_space), 0, 0);
        FX_TEST(3a8504, 0);
        FX_TEST(3a8710, 32);
        args(fx_rnd(4), 0, 0);
        if (fx_rnd(2))
            for (int i = 1; i < COL_SLOTS; i++) M8(AT(col_entries) + i * COL_DEF + 4) = 1;
        FX_TEST(3a8724, 32);

        args(0, 0, 0);
        FX_TEST(3a892c, 0);
        FX_TEST(3a89cc, 0);
        FX_TEST(3a8ab0, 0);
        args(AT(chunk), 0, 0);
        FX_TEST(3a8b48, 64);
        {
            extern void G_3a8b48_orig(CPU *), G_3a8b48(CPU *);
            if (pair_result(c, G_3a8b48_orig, G_3a8b48, AT(chunk))) fx.failures++, rt_log("porttest: MISMATCH CColStore::Write\n");
        }

        /* Shutdown last: it empties the pool */
        if (it % 4 == 0) {
            col_make();
            model_make(fx_rnd(NMODELS + 1));
            col_watch();
            if (fx_rnd(8) == 0) M32(AT(col_pool) + 0x10) = 0;
            args(0, 0, 0);
            FX_TEST(3a77c0, 0);
        }
    }
}

/* ---- CTexListStore ------------------------------------------------------------------------------------------------ */

static void tl_make(void) {
    fx_noise(AT(tl_entries), sizeof tl_entries);
    for (int i = 0; i < TL_SLOTS; i++) {
        uint64_t e = AT(tl_entries) + i * TL_DEF;
        tl_flags[i] = (fx_rnd(4) ? 0 : 0x80) | fx_rnd(128);
        M64(e) = fx_rnd(3) ? AT(texlists[fx_rnd(8)]) : 0;
        if (fx_rnd(2)) M16(e + 8) = fx_rnd(5) - 2;
        if (fx_rnd(8) == 0) M16(e + 8) = 0x8000;
        if (i < 32) random_name(e + 0xc);
        else strcpy((char *)(uintptr_t)(e + 0xc), "zz");
    }
    fx_noise(AT(texlists), sizeof texlists);
    M64(AT(tl_pool)) = AT(tl_entries);
    M64(AT(tl_pool) + 8) = AT(tl_flags);
    M32(AT(tl_pool) + 0x10) = TL_SLOTS;
    M32(AT(tl_pool) + 0x14) = fx_rnd(32) - 1;
    M64(GOT_(0x7f99d8)) = AT(tl_pool);
    M8(GOT_(0x7f9000)) = fx_rnd(2);
}

static unsigned tl_used(void) {
    unsigned i = fx_rnd(4) ? 1 + fx_rnd(31) : 1 + fx_rnd(TL_SLOTS - 1);
    tl_flags[i] &= 0x7f;
    return i;
}
static unsigned tl_any(void) { return fx_rnd(4) ? fx_rnd(32) : fx_rnd(TL_SLOTS); }

static void tl_watch(void) {
    fx_reset_ranges();
    fx_watch(AT(tl_pool), sizeof tl_pool);
    fx_watch(AT(tl_entries), sizeof tl_entries);
    fx_watch(AT(tl_flags), sizeof tl_flags);
    fx_watch(AT(texlists), sizeof texlists);
    fx_watch(GOT_(0x7f99d8), 8);
    fx_watch(GOT_(0x7fc9d8), 8);
    fx_watch(GOT_(0x7fa1e0), 8);
}

static void tl_initialise(CPU *c) {
    extern void G_4bb2e4_orig(CPU *), G_4bb2e4(CPU *);
    static uint8_t got_pool[2][8], got_flags[2][TL_SLOTS];
    uint64_t log_n[2];
    M8(GOT_(0x7f9040)) = 1;
    for (int run = 0; run < 2; run++) {
        CPU t = *c;
        M64(GOT_(0x7f99d8)) = 0;
        memset(fx_objects, 0xa5, sizeof fx_objects);
        fx.on = 1;
        fx.n = 0;
        (run ? G_4bb2e4 : G_4bb2e4_orig)(&t);
        fx.on = 0;
        log_n[run] = fx.n;
        uint64_t pool = M64(GOT_(0x7f99d8));
        memcpy(got_pool[run], (void *)(uintptr_t)(pool + 0x10), 8);
        memcpy(got_flags[run], (void *)(uintptr_t)M64(pool + 8), TL_SLOTS);
    }
    if (log_n[0] != log_n[1] || memcmp(got_pool[0], got_pool[1], 8) || memcmp(got_flags[0], got_flags[1], TL_SLOTS)) {
        fx.failures++;
        rt_log("porttest: MISMATCH CTexListStore::Initialise\n");
    }
}

static void tl_tests(CPU *c) {
    static char name[32];
    tl_initialise(c);
    for (int it = 0; it < 600; it++) {
        tl_make();
        tl_watch();

        /* already there, or no resources wanted: nothing happens */
        M8(GOT_(0x7f9040)) = fx_rnd(2);
        if (!M8(GOT_(0x7f9040)) && fx_rnd(2)) M64(GOT_(0x7f99d8)) = 0;
        args(0, 0, 0);
        FX_TEST(4bb2e4, 0);
        M64(GOT_(0x7f99d8)) = AT(tl_pool);

        int len = fx_rnd(20);
        for (int k = 0; k < len; k++) name[k] = 'a' + fx_rnd(26);
        name[len] = 0;
        tl_flags[tl_any()] |= 0x80;
        args(AT(name), 0, 0);
        FX_TEST(4bb3c0, 64);

        args(tl_used(), 0, 0);
        FX_TEST(4bb488, 0);
        args(tl_used(), fx_rnd(4), 0);
        FX_TEST(4bb58c, 0);
        args(tl_used(), 0, 0);
        FX_TEST(4bbaa0, 0);

        args(tl_any(), 0, 0);
        FX_TEST(4bb638, 64);
        random_name(AT(name));
        args(AT(name), 0, 0);
        FX_TEST(4bb674, 32);
        args(AT(tl_entries) + tl_any() * TL_DEF + 0xc, 0, 0);
        FX_TEST(4bb674, 32);

        args(tl_used(), AT(name), 0);
        FX_TEST(4bb70c, 32);
        args(tl_used(), fx_rnd(2) ? AT(fx_objects) + 0x200 : 0, 0);
        FX_TEST(4bb7e0, 32);
        args(tl_used(), fx_rnd(5) ? AT(texlists[fx_rnd(8)]) : 0, AT(chunk));
        if (fx_rnd(2)) {
            unsigned i = (unsigned)fx.x[0];
            strcpy((char *)(uintptr_t)(AT(tl_entries) + i * TL_DEF + 0xc), fx_rnd(2) ? "RaDaR07" : "rada");
        }
        FX_TEST(4bb908, 32);
        args(tl_used(), 0, 0);
        FX_TEST(4bba30, 0);
        unsigned slot = tl_used();
        M64(AT(tl_entries) + slot * TL_DEF) = AT(texlists[fx_rnd(8)]);
        args(slot, 0, 0);
        FX_TEST(4bbb30, 64);
        FX_TEST(4bbb78, 64);
        M64(GOT_(0x7fc9d8)) = AT(texlists[fx_rnd(8)]);
        FX_TEST(4bbba4, 64);

        args(tl_used(), 0, 0);
        FX_TEST(4bbbd0, 0);
        FX_TEST(4bbc10, 0);
        FX_TEST(4bbc50, 0);
        FX_TEST(4bbcfc, 0);
        FX_TEST(4bbd58, 0);
        FX_TEST(4bbd98, 0);
        FX_TEST(4bbd9c, 32);
        args(tl_any(), 0, 0);
        FX_TEST(4bbc9c, 0);

        args(AT(texlists[fx_rnd(8)]), AT(tl_pool), 0);
        FX_TEST(4bbdd8, 0);
        args(AT(chunk), 0, 0);
        FX_TEST(4bbe40, 64);
        {
            extern void G_4bbe40_orig(CPU *), G_4bbe40(CPU *);
            if (pair_result(c, G_4bbe40_orig, G_4bbe40, AT(chunk))) fx.failures++, rt_log("porttest: MISMATCH CTexListStore::Write\n");
        }
    }
}

/* ---- CModelInfo --------------------------------------------------------------------------------------------------- */

static void model_initialise(CPU *c) {
    extern void G_48749c_orig(CPU *), G_48749c(CPU *);
    static uint8_t table[2][0x9920], simple[2][8 + 8 * 0x60];
    uint64_t globals[2][8];
    static uint64_t first_log[256];
    int first_n = 0, log_differs = 0;
    uint8_t before[8 + 8 * 0x60];
    uint64_t s = GOT_(0x7fbff8);
    fx_noise(s, sizeof before);
    memcpy(before, (void *)(uintptr_t)s, sizeof before);
    for (int run = 0; run < 2; run++) {
        CPU t = *c;
        memcpy((void *)(uintptr_t)s, before, sizeof before);
        for (int k = 1; k < 6; k++) M32(GOT_(stores[k].got)) = 7;
        M32(GOT_(0x7fbfd8)) = 7;
        M32(GOT_(0x7f8fa0)) = 7;
        fx.on = 1;
        fx.n = 0;
        (run ? G_48749c : G_48749c_orig)(&t);
        fx.on = 0;
        if (!run) first_n = fx.n, memcpy(first_log, fx.log, 8 * (fx.n < 256 ? fx.n : 256));
        else log_differs = first_n != fx.n || memcmp(first_log, fx.log, 8 * (fx.n < 256 ? fx.n : 256));
        memcpy(table[run], (void *)(uintptr_t)M64(GOT_(0x7f8fb0)), 0x9920);
        memcpy(simple[run], (void *)(uintptr_t)s, sizeof before);
        for (int k = 1; k < 6; k++) globals[run][k] = M32(GOT_(stores[k].got));
        globals[run][0] = M32(GOT_(0x7f8fa0));
        globals[run][6] = M32(GOT_(0x7fbfd8));
        globals[run][7] = M64(GOT_(0x7fb4f8));
    }
    if (log_differs || memcmp(table[0], table[1], 0x9920) || memcmp(simple[0], simple[1], sizeof before) ||
        memcmp(globals[0], globals[1], sizeof globals[0])) {
        fx.failures++;
        rt_log("porttest: MISMATCH CModelInfo::Initialise\n");
    }
}

/* an empty cRelocatableChunkWriter state (two std::sets and the first allocation) */
static void writer_make(uint64_t writer, uint64_t state) {
    memset((void *)(uintptr_t)state, 0, 0x80);
    M64(writer) = state;
    M64(state + 8) = state + 0x10;
    M64(state + 0x20) = state + 0x28;
}
/* the keys of a std::set, in order */
static void keys(uint64_t node, uint64_t *out, int *n) {
    if (!node || *n >= 64) return;
    keys(M64(node), out, n);
    out[(*n)++] = M64(node + 0x20);
    keys(M64(node + 8), out, n);
}

static void model_write(CPU *c) {
    extern void G_488000_orig(CPU *), G_488000(CPU *);
    static uint8_t state[2][0x80];
    static uint64_t writer[2], first_log[64];
    int n = 1 + fx_rnd(NMODELS);
    model_make(n);
    ptrs[fx_rnd(n)] = AT(models[fx_rnd(NMODELS)]); /* at least one model: there is no lower bound */
    if (fx_rnd(3) == 0) ptrs[0] = AT(models[0]);
    int any = 0;
    for (int i = 0; i < n; i++) any |= ptrs[i] != 0;
    if (!any) ptrs[0] = AT(models[0]);
    struct result { uint64_t x0, x1, total, alloc, count[2], n1, n2, keys1[64], keys2[64]; int log_n; } r[2];
    memset(r, 0, sizeof r);
    for (int run = 0; run < 2; run++) {
        CPU t = *c;
        uint64_t s = AT(state[run]);
        writer_make(AT(&writer[run]), s);
        t.x[0] = AT(&writer[run]);
        fx.n = 0; /* no recorders: the real writer must get real memory; the virtual thunks log anyway */
        (run ? G_488000 : G_488000_orig)(&t);
        r[run].x0 = t.x[0];
        r[run].x1 = t.x[1];
        r[run].total = M32(s);
        r[run].alloc = M64(s + 0x68) != 0;
        r[run].count[0] = M64(s + 0x18);
        r[run].count[1] = M64(s + 0x30);
        int k = 0;
        keys(M64(s + 0x10), r[run].keys1, &k);
        r[run].n1 = k;
        k = 0;
        keys(M64(s + 0x28), r[run].keys2, &k);
        r[run].n2 = k;
        r[run].log_n = fx.n;
        if (!run) memcpy(first_log, fx.log, 8 * (fx.n < 64 ? fx.n : 64));
    }
    if (memcmp(&r[0], &r[1], sizeof r[0]) || memcmp(first_log, fx.log, 8 * (fx.n < 64 ? fx.n : 64))) {
        fx.failures++;
        rt_log("porttest: MISMATCH CModelInfo::Write\n");
    }
}

static void model_watch(void) {
    fx_reset_ranges();
    fx_watch(AT(ptrs), sizeof ptrs);
    fx_watch(AT(models), sizeof models);
    for (int k = 0; k < 6; k++) fx_watch(GOT_(stores[k].got), STORE_BYTES);
    fx_watch(GOT_(0x7fbfd8), EFFECT_BYTES);
    fx_watch(AT(textures), sizeof textures);
    fx_watch(GOT_(0x7f8fa0), 4);
    fx_watch(GOT_(0x7f8fb0), 8);
    fx_watch(GOT_(0x7fb4f8), 8);
}

static void model_tests(CPU *c) {
    static const char *names[4] = {"admiral", "Cheetah", "lamppost01", "x"};
    static uint32_t hash[4];
    static uint32_t out[2];
    for (int k = 0; k < 4; k++) {
        CPU t = *c;
        t.x[0] = AT(names[k]);
        rt_call(&t, G_BASE + 0x383ca8);
        hash[k] = (uint32_t)t.x[0];
    }
    model_initialise(c);
    for (int it = 0; it < 1500; it++) {
        int n = fx_rnd(NMODELS + 1);
        model_make(n);
        for (int i = 0; i < NMODELS; i++) M32(AT(models[i]) + 0x18) = hash[fx_rnd(4)];
        for (int k = 0; k < 6; k++) {
            uint64_t s = GOT_(stores[k].got);
            fx_noise(s, STORE_BYTES);
            M32(s) = fx_rnd(4);
        }
        model_watch();

        unsigned id = fx_rnd(NMODELS);
        args(id, 0, 0);
        FX_TEST(4877c4, 64);
        FX_TEST(487c14, 64);
        FX_TEST(487c70, 64);
        FX_TEST(487ccc, 64);
        FX_TEST(487d0c, 64);
        FX_TEST(487d70, 64);

        args(fx_rnd(2) ? fx_rnd(n + 3) - 1 : (uint32_t)fx_next() | 0x80000000u, 0, 0);
        FX_TEST(487ddc, 32);
        FX_TEST(487e38, 32);
        FX_TEST(487e90, 32);
        FX_TEST(487eec, 32);
        FX_TEST(487f48, 32);
        FX_TEST(487fa4, 32);

        /* lookups */
        int name = fx_rnd(4);
        uint64_t to = fx_rnd(2) ? AT(out) : 0;
        fx_watch(AT(out), sizeof out);
        args(AT(names[name]), to, 0);
        FX_TEST(487acc, 64);
        int first = fx_rnd(NMODELS), last = fx_rnd(NMODELS);
        args(AT(names[name]), first, last);
        FX_TEST(487b48, 64);
        args(fx_rnd(5) ? hash[name] : (uint32_t)fx_next(), to, 0);
        FX_TEST(487bb0, 64);

        args(fx_rnd(100), AT(textures[0]), 0);
        FX_TEST(487db0, 64);
        FX_TEST(487dbc, 0);
        FX_TEST(487dd8, 0);

        args(0, 0, 0);
        M32(GOT_(0x7f8fa0)) = fx_rnd(8) ? n : (uint32_t)-1;
        FX_TEST(487820, 0);

        /* Load: adopt another table */
        for (int i = 0; i < NMODELS; i++) ptrs2[i] = fx_rnd(3) ? AT(models[fx_rnd(NMODELS)]) : 0;
        args(fx_rnd(NMODELS + 1), AT(ptrs2), 0);
        FX_TEST(4880d8, 0);

        /* ShutDown: virtuals of the stored objects, then the light textures */
        fx_noise(AT(textures), sizeof textures);
        for (int k = 0; k < 8; k++) {
            M32(AT(textures[k]) + 0x60) = 1000 + fx_rnd(100); /* never the last reference */
            M64(AT(textures[k]) + 0x68) = 0;
        }
        for (int k = 0; k < 6; k++) {
            uint64_t s = GOT_(stores[k].got);
            M32(s) = fx_rnd(4);
            for (int i = 0; i < 4; i++) M64(s + 8 + (uint64_t)i * stores[k].size) = AT(vtable);
        }
        uint64_t effects = GOT_(0x7fbfd8);
        fx_noise(effects, EFFECT_BYTES);
        M32(effects) = fx_rnd(7);
        for (int i = 0; i < 8; i++) {
            uint64_t e = effects + 8 + i * 0x40;
            M8(e + 0x14) = fx_rnd(2) ? 0 : fx_rnd(5);
            M64(e + 0x30) = fx_rnd(3) ? AT(textures[fx_rnd(8)]) : 0;
            M64(e + 0x38) = fx_rnd(3) ? AT(textures[fx_rnd(8)]) : 0;
        }
        args(0, 0, 0);
        FX_TEST(487898, 0);

        if (it % 10 == 0) model_write(c);
    }
}

void porttest_model(CPU *c) {
    static const uint32_t pointers[] = {0x7f9988, 0x7f99d8, 0x7fc9d8, 0x7fa1e0, 0x7fadc8, 0x7f9060, 0x7f8fb0, 0x7fb4f8};
    for (int k = 0; k < (int)(sizeof pointers / sizeof *pointers); k++) keep(GOT_(pointers[k]), 8);
    keep(GOT_(0x7fadb8), 8);
    keep(GOT_(0x7fadc0), 4);
    keep(GOT_(0x7f8fa0), 4);
    keep(GOT_(0x7fadd0), 1);
    keep(GOT_(0x7f9000), 1);
    keep(GOT_(0x7f9178), 1);
    keep(GOT_(0x7f9040), 1);
    for (int k = 0; k < 6; k++) keep(GOT_(stores[k].got), STORE_BYTES);
    keep(GOT_(0x7fbfd8), EFFECT_BYTES);
    keep(LEVEL_POS, 64);
    keep(GUARD, 8);

    vtable[0x10 / 8] = rt_thunk(t_shutdown, "t_shutdown");
    vtable[0x30 / 8] = rt_thunk(t_atomic, "t_atomic");
    vtable[0x60 / 8] = rt_thunk(t_write, "t_write");

    col_tests(c);
    tl_tests(c);
    model_tests(c);

    put_back();
    nsaved = 0;
    stored = 0;
    rt_log("porttest: model coverage: LoadCollision %u requests, %u removals\n", requests, removals);
    rt_log("porttest: model done, %d mismatches\n", fx.failures);
}
