/* Port tests for engine/src/peds_2.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t this_[0x1000], other[0x1000], assoc[0x80], hier[0x40], info[0x100], matrices[8 * 64], tree[16];
static uint8_t attract[0x40], attract_type[0x40], events[8 * 0x30], weapon[16], model[0x80];
static uint64_t vtable[64], models[128], models_ptr, pool[2], pool_ptr;
static uint8_t pool_flags[16];
static float vec[4];
static int no_assoc;
static void virtual_call(CPU *c) { fx_note(0x7713); fx_note(c->x[0]); }
static uint64_t some(uint64_t a) { return fx_rnd(3) ? a : 0; }

FAKE(431560, fx_note(c->x[0]); fx_note(c->x[1]); fx_note((uint32_t)c->x[2]);)
FAKE(423c00, fx_note(c->x[0]);)
FAKE(41df4c, fx_note(c->x[0]); fx_note(c->x[1]); fx_note((uint32_t)c->x[2]);)
FAKE(436f20, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->x[2]); fx_note(c->v[0].d[0] & 0xffffffffu);)
FAKE(30fcdc, fx_note(c->x[0]); c->x[0] = fx_next() % 20;)
FAKE(443afc, fx_note(c->x[0]); fx_note(c->x[1]); fx_bytes(c->x[2], 16); for (int k = 0; k < 4; k++) MF32(c->x[2] + 4 * k) = (float)(fx_next() % 100);)
FAKE(333b04, fx_note((uint32_t)c->x[0]); fx_bytes(c->x[1], 16); M32(c->x[2]) = fx_next() % 8; c->x[0] = fx_next() % 2;)
FAKE(423d70, fx_note(c->x[0]); fx_note(c->x[1]); fx_note((uint32_t)c->x[2]);)
FAKE(44ce58, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]);)

static int on;
int porttest_peds_2_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x4f8b24: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); return 1;
    case 0x44e8e8: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x327eb0: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x44d724: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x2ef998: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = !no_assoc && fx_next() % 3 ? AT(assoc) : 0; return 1;
    case 0x2ea770: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); c->x[0] = fx_next() % 2 ? AT(assoc) : 0; return 1;
    case 0x41b42c: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x435ff0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x43614c: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->x[2]); return 1;
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next(); return 1;
    case 0x41b6c8: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x41b988: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x42cce4: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x42cdc0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x4af920: fx_note(addr); fx_note((uint32_t)c->x[0]); fx_note(c->x[1]); fx_note((uint32_t)c->x[2]); return 1;
    case 0x41ae08: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x4b93d8: fx_note(addr); fx_note(c->x[0]); c->x[0] = AT(tree); return 1;
    case 0x51ef9c: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 8; return 1;
    case 0x51ef94: fx_note(addr); fx_note(c->x[0]); c->x[0] = AT(matrices); return 1;
    }
    return 0;
}

void porttest_peds_2(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    uint64_t keep_models = GOT_(0x7f8fb0), keep_events = GOT_(0x7f9320), count = GOT_(0x7f8fa0);
    uint32_t keep_count = M32(count), time = M32(GOT_(0x7f9208));
    extern void G_343870_orig(CPU *);
    CPU t = *c;
    t.x[0] = 0;
    G_343870_orig(&t);
    uint64_t pad = t.x[0];
    static uint8_t keep_pad[0x100];
    memcpy(keep_pad, (void *)pad, sizeof keep_pad);
    uint64_t thunk = rt_thunk(virtual_call, "porttest_peds_2_virtual");
    for (int i = 0; i < 64; i++) vtable[i] = thunk;
    for (int i = 0; i < 128; i++) models[i] = AT(model);
    GOT_(0x7f8fb0) = AT(&models_ptr), GOT_(0x7f9320) = AT(events);
    models_ptr = AT(models);
    uint64_t keep_pool = GOT_(0x7f9a38);
    GOT_(0x7f9a38) = AT(&pool_ptr), pool_ptr = AT(pool);
    pool[0] = AT(other), pool[1] = AT(pool_flags);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(other), sizeof other);
        fx_noise(AT(assoc), sizeof assoc);
        fx_noise(AT(info), sizeof info);
        fx_noise(AT(model), sizeof model);
        fx_noise(AT(events), sizeof events);
        uint64_t p = AT(this_), o = AT(other), a = AT(assoc);
        uint32_t now = 10000 + fx_rnd(100000);
        M32(GOT_(0x7f9208)) = now;
        M32(count) = fx_rnd(100);
        M32(p + 0x818) = now + fx_rnd(5) - 2;
        M32(p + 0x81c) = now + fx_rnd(5) - 2;
        M32(p + 0x820) = now + (fx_rnd(2) ? fx_rnd(5) - 2 : 2000 + fx_rnd(5) - 2);
        M32(p + 0x824) = now + fx_rnd(5) - 2;
        M32(p + 0x5b0) = fx_rnd(2) ? 0 : fx_rnd(100000);
        for (int i = 0; i < 3; i++) {
            MF32(p + 0x40 + 4 * i) = fx_anyf(-10.0f, 10.0f);
            MF32(o + 0x40 + 4 * i) = fx_anyf(-10.0f, 10.0f);
            vec[i] = fx_anyf(-10.0f, 10.0f);
        }
        if (fx_rnd(4) == 0) memcpy((void *)(p + 0x5f8), vec, 8);
        for (int i = 0; i < 8 * 16; i++) MF32(AT(matrices) + 4 * i) = fx_anyf(-10.0f, 10.0f);
        MF32(p + 0x5c8) = fx_anyf(-7.0f, 7.0f);
        MF32(p + 0x5a0) = fx_anyf(-1.0f, 100.0f);
        MF32(p + 0xc28) = fx_anyf(0.0f, 3.0f);
        MF32(p + 0xd5c) = fx_anyf(-4.0f, 4.0f);
        M64(p) = AT(vtable);
        M64(p + 0x1c0) &= fx_rnd(2) ? ~0x1800ull : ~0ull;
        M64(p + 0x70) = AT(tree);
        M64(p + 0x2e8) = AT(info);
        M64(p + 0x280) = some(o);
        M64(p + 0x2a0) = some(o);
        M64(p + 0x448) = some(o);
        M64(p + 0x608) = some(o);
        M64(p + 0x610) = some(o);
        M64(p + 0x630) = fx_rnd(3) == 0 ? AT(attract) : fx_rnd(3) ? 0 : o;
        M64(p + 0x8a8) = fx_rnd(5) ? 0 : o;
        M64(p + 0x7d0) = 0;
        M64(p + 0xc50) = some(o);
        if (fx_rnd(2)) M8(p + 0xc3a) = 0;
        if (fx_rnd(2)) M8(p + 0xda1) = 0;
        if (fx_rnd(3)) M32(p + 0x3e0) = 0;
        M32(p + 0x3e4) = fx_rnd(8);
        M32(p + 0x3ec) = fx_rnd(8);
        M32(p + 0x3dc) = fx_rnd(2) ? fx_rnd(0x40) : (uint32_t[]){5, 6, 7, 0xb, 0x10, 0x11, 0x29, 0x37}[fx_rnd(8)];
        M32(p + 0x370) = fx_rnd(2) ? 0x1f + fx_rnd(8) : fx_rnd(64);
        M32(p + 0x270) = fx_rnd(0x30);
        M32(p + 0x650) = fx_rnd(2) ? 0 : fx_rnd(20);
        M32(p + 0x7c0) = fx_rnd(2) ? 0x2d : fx_rnd(40);
        M16(p + 0x7c) = fx_rnd(3) ? (int)fx_rnd(70) - 6 : 0x5a + fx_rnd(4);
        M8(p + 0x1d8) = fx_rnd(4);
        M8(p + 0x618) = fx_rnd(3) != 0;
        M8(p + 0x7cc) = fx_rnd(10);
        for (int i = 0; i < 10; i++) M32(p + 0x6a8 + i * 0x1c) = fx_rnd(0x30);
        M64(o + 0x248) = fx_rnd(3) == 0 ? p : some(o);
        if (fx_rnd(2)) M64(o + 0x58) = (M64(o + 0x58) & ~0x1feull) | (fx_rnd(2) ? 6 : 0x50);
        M8(o + 0x324) = fx_rnd(4);
        M8(AT(model) + 0x68) = fx_rnd(2) ? fx_rnd(4) : 200;
        M32(a + 0x20) = 0;
        M64(a + 0x30) = AT(hier);
        MF32(AT(hier) + 0x24) = fx_anyf(0.5f, 3.0f);
        MF32(a + 0x38) = fx_anyf(-1.0f, 1.0f);
        MF32(a + 0x3c) = fx_rnd(2) ? 0.0f : fx_anyf(0.0f, 3.0f);
        if (fx_rnd(5) == 0) M32(AT(info)) = 0;
        MF32(AT(info) + 4) = fx_anyf(0.0f, 30.0f);
        MF32(AT(info) + 0x3c) = fx_anyf(0.0f, 3.0f);
        MF32(AT(info) + 0x48) = fx_anyf(0.0f, 3.0f);
        M32(AT(weapon)) = fx_rnd(0x30);
        M64(AT(attract) + 8) = AT(attract_type);
        M8(AT(attract_type) + 0x30) = (int)fx_rnd(9) - 2;
        for (int i = 0; i < 8; i++) M32(AT(events) + i * 0x30 + 4) = fx_rnd(3), M32(AT(events) + i * 0x30 + 8) = fx_rnd(16) << 8 | fx_rnd(3);
        for (int i = 0; i < 16; i++) pool_flags[i] = fx_rnd(3);
        memset((void *)pad, 0, 0x100);
        for (int i = fx_rnd(5); i > 0; i--) M16(pad + 2 * fx_rnd(0x40)) = (int)fx_rnd(5) - 2;

        fx_reset_ranges();
        fx_watch(p, sizeof this_);
        fx_watch(o, sizeof other);
        fx_watch(a, sizeof assoc);
        memset(fx.s, 0, sizeof fx.s);
        fx.s[0] = fx_anyf(-4.0f, 4.0f), fx.s[1] = fx_anyf(0.0f, 100000.0f);
        no_assoc = 0;
        FX_ARGS(p, vec, weapon, fx_rnd(2));
        FX_TEST(460754, 32); FX_TEST(460a4c, 32);
        FX_ARGS(p, AT(attract), vec, fx_rnd(2)); FX_TEST(434ac0, 0);
        no_assoc = 1; FX_TEST(45f478, 0); no_assoc = 0;
        FX_TEST(45f6e4, -32); FX_TEST(429b8c, 0); FX_TEST(433df0, 0); FX_TEST(4371d4, 0);
        { uint32_t n = M32(count); uint16_t id = M16(p + 0x7c); M32(count) = 0x60; if ((int16_t)id < 0 || id >= 0x60) M16(p + 0x7c) = id & 0x3f; if (fx_rnd(2)) M16(p + 0x7c) = 0x5b + fx_rnd(2); FX_TEST(434794, 0); M32(count) = n; M16(p + 0x7c) = id; }
        FX_TEST(44d338, 32); FX_TEST(44d62c, 0); FX_TEST(41c194, 64); FX_TEST(41e50c, -32); FX_TEST(41e934, 0);
        FX_TEST(41ea00, 0); FX_TEST(42e484, 0);
        FX_ARGS(p, fx_rnd(1000), 0, 0); FX_TEST(42e87c, 0);
        FX_ARGS(p, pad, 0, 0); FX_TEST(45f890, 0); FX_TEST(45ccac, 0);
        FX_ARGS(p, o, 0, 0); FX_TEST(435404, 0); FX_TEST(4444b4, 0);
        FX_ARGS(p, some(o), fx_rnd(2), fx_rnd(2)); FX_TEST(41c470, 0); FX_TEST(42e6d8, 0); FX_TEST(42eb3c, 0);
        if (fx_rnd(2)) vec[0] = 0; if (fx_rnd(2)) vec[1] = 0;
        FX_ARGS(p, vec, 0, 0); FX_TEST(422f34, 32); FX_TEST(42e9a8, 0);
        FX_ARGS(vec, 0, 0, 0); FX_TEST(42af78, 32);
        M64(p + 0x7d0) = o; FX_ARGS(p, 0, 0, 0); FX_TEST(4607bc, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    GOT_(0x7f9a38) = keep_pool;
    GOT_(0x7f8fb0) = keep_models, GOT_(0x7f9320) = keep_events;
    M32(count) = keep_count, M32(GOT_(0x7f9208)) = time;
    memcpy((void *)pad, keep_pad, sizeof keep_pad);
    rt_log("porttest: 3000 rounds of the ped ports 2 done, %d failures\n", fx.failures - failures);
}
