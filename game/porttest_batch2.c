/* Port tests for engine/src/{statetracker,radar_state}.rs and the last small CStats setters, run once at start-up.
 * Every case runs the original and the port on the same random memory, with the GL, map streaming and camera callees
 * replaced by recorders. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])
#define BLIP(i) (VAR(0x7f9f48) + 0x3c * (uint64_t)(i))

static uint8_t mine[0x1c8], theirs[0x1c8];
static uint8_t vehicles[4 * 0x7b0], vehicle_flags[4], tex_entries[65 * 0x20], tex_flags[64];
static uint8_t targets[3][0x60], vector[16], saved_blips[8 + 75 * 0x34];
static uint64_t vehicle_pool[4], tex_pool[4];

FAKE(5a7c30, fx_note(W(0));)                                        /* glEnableVertexAttribArray */
FAKE(5a7a44, fx_note(W(0));)                                        /* glDisableVertexAttribArray */
FAKE(5a97ac, for (int k = 0; k < 5; k++) fx_note(W(k)); fx_note(c->x[5]);) /* glVertexAttribPointer */
FAKE(5a7088, fx_note(c->x[0]);)                                     /* bindVertexBuffer */
FAKE(5a6c74, fx_note(c->x[0]);)                                     /* bindIndexBuffer */
FAKE(35bee0, fx_note(W(0)); fx_note(W(1));)                         /* RemoveMapSection */
FAKE(329e54, c->x[0] = fx_next() % 5;)                              /* CCamera::GetLookDirection */

/* few different values, so that cached and new state are often equal */
static void random_tracker(uint8_t *t) {
    fx_noise(AT(t), 0x1c8);
    for (int i = 0; i < 8; i++) {
        uint8_t *e = t + 4 + 8 * i;
        e[4] = fx_rnd(3), e[5] = fx_rnd(3) != 0, e[6] = fx_rnd(3) != 0;
    }
    for (int i = 0; i < 6; i++) {
        uint8_t *p = t + 0x48 + 0x30 * i;
        *(uint64_t *)p = 0x1000 * fx_rnd(2);
        *(uint32_t *)(p + 0xc) = 2 + fx_rnd(2);
        *(uint32_t *)(p + 0x10) = 0x1400 + fx_rnd(2);
        p[0x14] = fx_rnd(2);
        *(uint32_t *)(p + 0x18) = 16 * fx_rnd(2);
        *(uint64_t *)(p + 0x20) = 12 * fx_rnd(2);
        p[0x28] = fx_rnd(3) != 0, p[0x29] = fx_rnd(3) != 0;
    }
    for (int i = 0; i < 4; i++) {
        uint8_t *b = t + 0x168 + 0x18 * i;
        *(uint32_t *)b = 0x8892 + fx_rnd(3);
        *(uint64_t *)(b + 8) = 0x2000 * fx_rnd(3);
        b[0x10] = fx_rnd(3) != 0, b[0x11] = fx_rnd(3) != 0;
    }
}

/* Fresh state before every function that looks at what is cached: often the other tracker with a field or two changed. */
static void fresh(void) {
    static uint8_t spare[0x1c8];
    random_tracker(mine);
    if (fx_rnd(3) == 0) return;
    memcpy(spare, mine, sizeof mine);
    memcpy(mine, theirs, sizeof mine);
    static const int pointer_fields[] = { 0, 0xc, 0x10, 0x14, 0x18, 0x20, 0x28, 0x29 };
    for (int i = 0; i < 6; i++)
        if (fx_rnd(2)) { int at = 0x48 + 0x30 * i + pointer_fields[fx_rnd(8)]; mine[at] = spare[at]; }
    for (int i = 0; i < 8; i++)
        if (fx_rnd(3) == 0) { int at = 4 + 8 * i + 4 + fx_rnd(3); mine[at] = spare[at]; }
    for (int i = 0; i < 4; i++)
        if (fx_rnd(2)) { int at = 0x168 + 0x18 * i + (fx_rnd(2) ? 9 : 0x10 + fx_rnd(2)); mine[at] = spare[at]; }
}

static void watch_tracker(void) {
    fx_reset_ranges();
    fx_watch(AT(mine), sizeof mine);
}

static void test_state_tracker(CPU *c) {
    for (int it = 0; it < 4000; it++) {
        random_tracker(theirs);
        fresh();
        watch_tracker();
        uint64_t whole = AT(mine), other = AT(theirs);
        int e = fx_rnd(8), p = fx_rnd(6), b = fx_rnd(4);
        FX_ARGS(whole, other, 0, 0);
        FX_TEST(5763c0, 0);
        FX_TEST(575e3c, 0);
        FX_ARGS(whole, rand(), 0, 0);
        FX_TEST(57622c, 0);

        FX_ARGS(whole + 4 + 8 * e, rand(), rand(), 0);
        FX_TEST(575e88, 0);
        fresh();
        FX_ARGS(whole + 4 + 8 * e, rand(), 0, 0);
        FX_TEST(575e98, 0);
        fresh();
        FX_ARGS(whole + 4 + 8 * e, other + 4 + 8 * e, 0, 0);
        FX_TEST(575ee4, 0);
        FX_TEST(575f58, 0);

        FX_ARGS(whole + 0x48 + 0x30 * p, rand(), rand(), 0);
        FX_TEST(575f60, 0);
        fresh();
        FX_ARGS(whole + 0x48 + 0x30 * p, 0x3000, rand() % 5, 0x1406);
        fx.x[4] = rand(), fx.x[5] = rand() % 64, fx.x[6] = rand();
        FX_TEST(575f84, 0);
        fresh();
        FX_ARGS(whole + 0x48 + 0x30 * p, other + 0x48 + 0x30 * p, 0, 0);
        FX_TEST(576010, 0);
        FX_TEST(576118, 0);

        FX_ARGS(whole + 0x168 + 0x18 * b, 0x8892 + fx_rnd(3), rand(), 0);
        FX_TEST(576120, 0);
        fresh();
        FX_ARGS(whole + 0x168 + 0x18 * b, 0x4000, 0, 0);
        FX_TEST(576130, 0);
        fresh();
        FX_ARGS(whole + 0x168 + 0x18 * b, other + 0x168 + 0x18 * b, 0, 0);
        FX_TEST(576194, 0);
        FX_TEST(576224, 0);

        FX_ARGS(whole, rand() % 8, 0, 0);
        FX_TEST(5766c8, 64);
        FX_TEST(5766d4, 64);
        FX_ARGS(whole, 0x8892 + fx_rnd(4), 0, 0);
        FX_TEST(5766e4, 64);
    }
}

/* One of 75 blips, mostly with a handful of values so that look-alikes and vehicle marks occur. */
static void random_blips(void) {
    fx_noise(BLIP(0), 75 * 0x3c);
    for (int i = 0; i < 75; i++) {
        uint64_t b = BLIP(i);
        M32(b + 4) = fx_rnd(4) == 0 ? 0 : fx_rnd(3) == 0 ? 5 : 1;
        M32(b + 8) = fx_rnd(5) == 0 ? fx_rnd(0x100) : (1 + fx_rnd(3)) << 8 | (fx_rnd(5) == 0 ? 0x11 : 0x22);
        for (int k = 0xc; k <= 0x20; k += 4) MF32(b + k) = fx_rnd(40) == 0 ? NAN : (float)(fx_rnd(12) == 0);
        M16(b + 0x28) = 1 + fx_rnd(3);
        M8(b + 0x2c) = fx_rnd(8) == 0;
        M16(b + 0x34) = fx_rnd(8) == 0, M16(b + 0x36) = fx_rnd(8) == 0;
        M16(b + 0x38) = fx_rnd(3);
    }
}
static uint32_t random_handle(void) {
    uint32_t i = fx_rnd(75);
    return fx_rnd(20) == 0 ? 0xffffffffu : i | (uint32_t)(fx_rnd(5) == 0 ? 7 : M16(BLIP(i) + 0x28)) << 16;
}

static const struct { uint32_t slot; int n; } globals[] = {
    { 0x7f9f50, 4 }, { 0x7f9f58, 1 }, { 0x7f9f70, 1 }, { 0x7f9f78, 1 }, { 0x7f9f60, 256 }, { 0x7f9f68, 64 },
};
static void watch_radar(void) {
    fx_reset_ranges();
    fx_watch(BLIP(0), 75 * 0x3c);
    for (int i = 0; i < 6; i++) fx_watch(VAR(globals[i].slot), globals[i].n);
    fx_watch(G_BASE + 0x8578f0, 1);
    fx_watch(G_BASE + 0x8578fc, 12);
    fx_watch(AT(vehicles), sizeof vehicles);
    fx_watch(AT(tex_entries), sizeof tex_entries);
}

static void random_world(void) {
    random_blips();
    fx_noise(AT(vehicles), sizeof vehicles);
    for (int i = 0; i < 4; i++) vehicle_flags[i] = 0x22;
    fx_noise(AT(tex_entries), sizeof tex_entries);
    for (int i = 0; i < 16; i++) {
        tex_flags[i] = fx_rnd(5) == 0 ? 0x80 : 0;
        const char *name = (const char *)(uintptr_t)M64(G_BASE + 0x7ed498 + 8 * fx_rnd(64));
        snprintf((char *)tex_entries + 0xc + 0x20 * i, 20, "%s", name);
    }
    for (int i = 0; i < 64; i++) M32(VAR(0x7f9f60) + 4 * i) = fx_rnd(64);
    for (int i = 0; i < 64; i++) M8(VAR(0x7f9f68) + i) = fx_rnd(2);
    M8(G_BASE + 0x8578f0) = fx_rnd(2);
}

static void test_radar(CPU *c) {
    const uint64_t menu = VAR(0x7f92c0), camera = VAR(0x7f9190);
    for (int it = 0; it < 600; it++) {
        random_world();
        watch_radar();
        FX_ARGS(random_handle(), 0, 0, 0);
        FX_TEST(35b918, 0);
        FX_ARGS(random_handle(), fx_rnd(3), 0, 0);
        FX_TEST(35bad8, 0);
        FX_TEST(35b97c, 0);
        random_blips();
        fx_noise(AT(saved_blips), sizeof saved_blips);
        for (int i = 0; i < 75; i++) M32(AT(saved_blips) + 8 + 0x34 * i + 8) = 1;
        FX_ARGS(AT(saved_blips), sizeof saved_blips, 0, 0);
        FX_TEST(35ced0, 0);
        FX_TEST(35789c, 0);
        FX_ARGS((int)fx_rnd(14) - 3, (int)fx_rnd(14) - 3, 0, 0);
        FX_TEST(35bfa0, 0);
        for (int k = 0; k < 2; k++) MF32(AT(vector) + 4 * k) = fx_rnd(20) == 0 ? NAN : fx_anyf(-3000, 3000);
        FX_ARGS(AT(vector), 0, 0, 0);
        FX_TEST(35cba0, 0);
        MF32(G_BASE + 0x8577a8) = fx_anyf(-3000, 3000), MF32(G_BASE + 0x8577ac) = fx_anyf(-3000, 3000);
        FX_TEST(35cccc, 0);

        FX_ARGS(fx_rnd(12), rand(), 0, 0);
        FX_TEST(358a68, 32);
        FX_TEST(358b30, 0);
        FX_TEST(35be20, 0);

        MF32(menu + 0x1c) = fx_anyf(0.1f, 3), MF32(menu + 0x20) = fx_anyf(-100, 900);
        MF32(menu + 0x24) = fx_anyf(-100, 500);
        MF32(AT(vector)) = fx_anyf(-900, 900), MF32(AT(vector) + 4) = fx_anyf(-900, 900);
        fx_reset_ranges();
        fx_watch(AT(vector) + 8, 8);
        FX_ARGS(AT(vector) + 8, AT(vector), rand(), 0);
        FX_TEST(35b410, 0);
    }
    for (int it = 0; it < 4000; it++) {
        M8(menu + 0x11) = fx_rnd(8) == 0;
        int active = fx_rnd(3);
        M8(camera + 0x8f) = active;
        uint64_t cam = camera + 0x298 * active, target = AT(targets[active]);
        for (int k = 0x10; k < 0x18; k += 4) MF32(camera + k) = fx_anyf(-1, 1);
        for (int k = 0; k < 0x60; k += 4) MF32(target + k) = fx_rnd(20) == 0 ? NAN : (float)((int)fx_rnd(5) - 2);
        M16(cam + 0x1bc) = fx_rnd(2) ? 0x10 : fx_rnd(16);
        M64(cam + 0x3f0) = target;
        MF32(cam + 0x35c) = (float)((int)fx_rnd(5) - 2), MF32(cam + 0x360) = (float)((int)fx_rnd(5) - 2);
        fx_reset_ranges();
        fx_watch(G_BASE + 0x8578fc, 12);
        fx_noise(G_BASE + 0x8578fc, 12);
        FX_TEST(357ffc, 0);
    }
}

static void test_stats(CPU *c) {
    for (int it = 0; it < 2000; it++) {
        const uint32_t slots[] = { 0x7fa470, 0x7fa478, 0x7fa570, 0x7fa5a8, 0x7fa5b0 };
        fx_reset_ranges();
        for (int i = 0; i < 5; i++) fx_noise(VAR(slots[i]), 4), fx_watch(VAR(slots[i]), 4);
        FX_ARGS(rand(), 0, 0, 0);
        FX_TEST(3652ac, 0);
        FX_TEST(3652bc, 0);
        FX_TEST(3654a8, 0);
        FX_TEST(3652e8, 0);
        FX_TEST(365308, 0);
        FX_TEST(365328, 0);
        FX_TEST(365348, 0);
        FX_ARGS(fx_rnd(4), 0, 0, 0);
        FX_TEST(364580, -32);
        FX_TEST(3654dc, 32);
        FX_TEST(3654ec, 32);
    }
}

void porttest_batch2(CPU *c) {
    static uint8_t blips[75 * 0x3c], kept[0x400], camera_kept[0x298 * 3];
    const uint32_t slots[] = { 0x7fa470, 0x7fa478, 0x7fa570, 0x7fa5a8, 0x7fa5b0 };
    const uint64_t menu = VAR(0x7f92c0), camera = VAR(0x7f9190);
    size_t off = 0;
#define EACH(COPY) \
    do { \
        off = 0; \
        for (int i = 0; i < 6; i++) COPY(VAR(globals[i].slot), globals[i].n); \
        for (int i = 0; i < 5; i++) COPY(VAR(slots[i]), 4); \
        COPY(G_BASE + 0x8578f0, 1); \
        COPY(G_BASE + 0x8578fc, 12); \
        COPY(G_BASE + 0x8577a8, 8); \
        COPY(VAR(0x7f9720), 8); \
        COPY(VAR(0x7f99d8), 8); \
        COPY(menu + 0x10, 0x18); \
    } while (0)
#define KEEP(at, n) (memcpy(kept + off, (void *)(at), n), off += (n))
#define PUT(at, n) (memcpy((void *)(at), kept + off, n), off += (n))
    EACH(KEEP);
    memcpy(blips, (void *)BLIP(0), sizeof blips);
    memcpy(camera_kept, (void *)camera, sizeof camera_kept);
    vehicle_pool[0] = AT(vehicles), vehicle_pool[1] = AT(vehicle_flags);
    tex_pool[0] = AT(tex_entries), tex_pool[1] = AT(tex_flags), tex_pool[2] = 16;
    M64(VAR(0x7f9720)) = AT(vehicle_pool);
    M64(VAR(0x7f99d8)) = AT(tex_pool);
    uint64_t sp = c->x[31];
    uint8_t stack[16];
    memcpy(stack, (void *)(sp - 16), 16);
    test_state_tracker(c);
    test_radar(c);
    test_stats(c);
    memcpy((void *)(sp - 16), stack, 16);
    EACH(PUT);
    memcpy((void *)BLIP(0), blips, sizeof blips);
    memcpy((void *)camera, camera_kept, sizeof camera_kept);
    rt_log("porttest: batch2 done, %d mismatches so far\n", fx.failures);
}
