/* Port tests for engine/src/peds_3.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t this_[0x1000], other[0x1000], assoc[0x80], veh[0x600], info[0x100], matrices[8 * 64], tree[16];
static uint8_t mem[3][0x900], stats[0x40], events[8 * 0x30], handling[0x100], model[0x80], phone[0x600], node[0x40];
static uint8_t players[0x200], points[0x90], paths_nodes[4 * 0x14], pool_flags[16];
static uint16_t links[8];
static uint64_t vtable[64], models[0x200], models_ptr, pool[2], pool_ptr, paths[4], paths_ptr, phone_ptr, points_ptr;
static uint32_t frenzy, outv[4];
static void create_call(CPU *c) { fx_note(0x7713); fx_note(c->x[0]); c->x[0] = 0x10000 + fx_next() % 0x1000; }
static void room_call(CPU *c) { fx_note(0x7714); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_bytes(c->x[2], 16); c->x[0] = fx_next() % 4; }
static uint64_t some(uint64_t a) { return fx_rnd(3) ? a : 0; }

FAKE(333474, for (int k = 0; k < 5; k++) fx_note(k == 2 || k == 3 ? c->x[k] : (uint32_t)c->x[k]);)
FAKE(3d8e50, fx_note(c->x[0]);)
FAKE(3d9484, fx_note(c->x[0]);)
FAKE(42c22c, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(43ab58, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->x[2]); for (int k = 0; k < 4; k++) MF32(c->x[8] + 4 * k) = MF32(c->x[2] + 0x40 + 4 * k) + 0.125f * (float)((int)(fx_next() % 7) - 3);)
FAKE(4591b0, fx_note((uint32_t)c->x[0]); c->x[0] = fx_next() % 2 ? fx_next() % 0xd0 : fx_next() % 4;)
FAKE(45920c, fx_note((uint32_t)c->x[0]); c->x[0] = fx_next() % 3;)
FAKE(4591ec, fx_note((uint32_t)c->x[0]); for (int k = 0; k < 4; k++) M32(c->x[8] + 4 * k) = fx_next() % 1000;)
FAKE(5684f8, c->x[0] = AT(tree);)
FAKE(5684ec, fx_note(c->x[0]);)

static int on;
int porttest_peds_3_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x2ef998: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 3 == 0 ? AT(assoc) : 0; return 1;
    case 0x2ea770: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); c->x[0] = fx_next() % 3 == 0 ? AT(assoc) : 0; return 1;
    case 0x2ea8e0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); fx_note(c->v[0].d[0] & 0xffffffffu); c->x[0] = fx_next() % 2 ? AT(assoc) : 0; return 1;
    case 0x327eb0: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x44d724: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x44e8e8: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x333ad8: fx_note(addr); fx_note((uint32_t)c->x[0]); return 1;
    case 0x333b04: fx_note(addr); fx_note((uint32_t)c->x[0]); fx_bytes(c->x[1], 16); M32(c->x[2]) = fx_next() % 8; c->x[0] = fx_next() % 2; return 1;
    case 0x354150: fx_note(addr); c->x[0] = fx_next() % 2 ? AT(this_) : AT(other); return 1;
    case 0x457154: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->v[0].d[0] & 0xffffffffu); return 1;
    case 0x42cce4: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x42cdc0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x43614c: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->x[2]); return 1;
    case 0x469fd8: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x4b93d8: fx_note(addr); fx_note(c->x[0]); c->x[0] = AT(tree); return 1;
    case 0x51ef9c: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 8; return 1;
    case 0x51ef94: fx_note(addr); fx_note(c->x[0]); c->x[0] = AT(matrices); return 1;
    case 0x4f8b24: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); return 1;
    case 0x51594c: fx_note(addr); fx_note((uint32_t)c->x[0]); c->x[0] = AT(info); return 1;
    case 0x2ea3c8: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next() % 2 ? AT(assoc) : 0; return 1;
    case 0x2efb18: fx_note(addr); fx_note(c->x[0]); c->x[0] = 0; return 1;
    }
    return 0;
}

void porttest_peds_3(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    static const uint32_t slots[] = {0x7f8fb0, 0x7f9320, 0x7f9338, 0x7f9a38, 0x7f9720, 0x7f9a40, 0x7f9210, 0x7faf60, 0x7fb698, 0x7f9120};
    uint64_t keep[10];
    for (int i = 0; i < 10; i++) keep[i] = GOT_(slots[i]);
    uint64_t count = GOT_(0x7f8fa0);
    uint32_t keep_count = M32(count), time = M32(GOT_(0x7f9208));
    vtable[4] = rt_thunk(create_call, "porttest_peds_3_create");
    vtable[38] = rt_thunk(room_call, "porttest_peds_3_room");
    M64(AT(model)) = AT(vtable);
    for (int i = 0; i < 0x200; i++) models[i] = AT(model);
    models_ptr = AT(models), pool_ptr = AT(pool), paths_ptr = AT(paths), phone_ptr = AT(phone), points_ptr = AT(points);
    pool[0] = AT(mem), pool[1] = AT(pool_flags);
    paths[0] = AT(paths_nodes), paths[2] = AT(links);
    GOT_(0x7f8fb0) = AT(&models_ptr), GOT_(0x7f9320) = AT(events), GOT_(0x7f9338) = AT(&paths_ptr);
    GOT_(0x7f9a38) = GOT_(0x7f9720) = GOT_(0x7f9a40) = AT(&pool_ptr);
    GOT_(0x7f9210) = AT(&phone_ptr), GOT_(0x7faf60) = AT(&frenzy), GOT_(0x7fb698) = AT(&points_ptr);
    GOT_(0x7f9120) = AT(players);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        fx_noise(AT(other), sizeof other);
        fx_noise(AT(assoc), sizeof assoc);
        fx_noise(AT(veh), sizeof veh);
        fx_noise(AT(info), sizeof info);
        fx_noise(AT(events), sizeof events);
        fx_noise(AT(handling), sizeof handling);
        fx_noise(AT(points), sizeof points);
        fx_noise(AT(node), sizeof node);
        fx_noise(AT(mem), sizeof mem);
        uint64_t p = AT(this_), o = AT(other), a = AT(assoc), v = AT(veh);
        uint32_t now = 100000 + fx_rnd(100000);
        M32(GOT_(0x7f9208)) = now;
        M32(count) = 0x127 + fx_rnd(0xd0);
        for (int i = 0; i < 4; i++) {
            MF32(p + 0x40 + 4 * i) = fx_anyf(-10.0f, 10.0f);
            MF32(o + 0x40 + 4 * i) = fx_anyf(-10.0f, 10.0f);
        }
        M64(p) = AT(vtable);
        M64(v) = AT(vtable);
        M64(p + 0x70) = AT(tree);
        MF32(p + 0x5a0) = fx_anyf(-1.0f, 100.0f);
        MF32(p + 0x5c8) = fx_anyf(-7.0f, 7.0f);
        MF32(p + 0x808) = fx_anyf(-7.0f, 7.0f);
        M64(p + 0x1c0) &= fx_rnd(2) ? ~0x1800ull : ~0ull;
        if (fx_rnd(2)) M64(p + 0x1c0) &= ~0x1800000000ull;
        M64(p + 0x280) = some(v);
        M64(p + 0x2a0) = some(o);
        M64(p + 0x448) = some(o);
        M64(p + 0x608) = some(o);
        M64(p + 0x610) = some(v);
        M64(p + 0x800) = some(o);
        M64(p + 0x368) = some(o);
        M32(p + 0x3e0) = fx_rnd(3) ? 0 : 5;
        M32(p + 0x3e4) = fx_rnd(8);
        M32(p + 0x3ec) = fx_rnd(8);
        M32(p + 0x3dc) = fx_rnd(2) ? fx_rnd(0x40) : (uint32_t[]){5, 0xb, 0x10, 0x1c, 0x24, 0x32, 0x36, 0x37}[fx_rnd(8)];
        M32(p + 0x270) = fx_rnd(2) ? fx_rnd(0x38) : (uint32_t[]){0, 8, 9, 0x10, 0x1e}[fx_rnd(5)];
        M32(p + 0x274) = fx_rnd(2) ? 0 : fx_rnd(2) ? M32(p + 0x270) : fx_rnd(0x38);
        M32(p + 0x650) = fx_rnd(2) ? 0 : fx_rnd(0x16);
        M32(o + 0x650) = fx_rnd(2) ? M32(p + 0x650) : fx_rnd(0x16);
        M16(o + 0x7c) = 0x20 + fx_rnd(0x20);
        M8(p + 0x185) = fx_rnd(3);
        M8(p + 0x1d8) = fx_rnd(4);
        M8(p + 0x7cc) = fx_rnd(10);
        for (int i = 0; i < 10; i++) M32(p + 0x6a8 + i * 0x1c) = fx_rnd(0x30);
        M32(p + 0x734) = fx_rnd(3) ? fx_rnd(0x30) : 0;
        M32(p + 0x740) = (int)fx_rnd(4) - 1;
        M32(p + 0x7c0) = fx_rnd(2) ? 0x2d : fx_rnd(40);
        M32(p + 0x818) = now + fx_rnd(5) - 2;
        M32(p + 0x82c) = now + fx_rnd(5) - 2;
        M32(p + 0x830) = fx_rnd(4) == 0 ? 0xffffffffu : now + fx_rnd(5) - 2;
        M16(p + 0x5b4) = fx_rnd(3);
        M16(p + 0x5b6) = fx_rnd(2) ? fx_rnd(0xd0) : fx_rnd(4);
        M16(p + 0x5b8) = fx_rnd(4);
        M16(p + 0x5ba) = (int)fx_rnd(6) - 1;
        M16(p + 0x5bc) = fx_rnd(2) ? 1 : 0xffff;
        M16(p + 0x5d4) = fx_rnd(0x14);
        M16(p + 0x898) = fx_rnd(4);
        for (int i = 0; i < 4; i++) {
            uint64_t m = fx_rnd(4) == 0 ? p : AT(mem[fx_rnd(3)]);
            M64(p + 0x848 + 8 * i) = m;
        }
        for (int i = 0; i < 3; i++) {
            M64(AT(mem[i]) + 0x2a0) = some(p);
            M64(AT(mem[i]) + 0x658) = AT(stats);
            M32(AT(mem[i]) + 0x82c) = now + fx_rnd(5) - 2;
        }
        M8(AT(stats) + 0x24) = fx_rnd(5), M8(AT(stats) + 0x25) = fx_rnd(5);
        for (int i = 0; i < 9; i++) M64(p + 0x2d8 + 8 * i) = AT(node);
        for (int i = 9; i < 18; i++) if (8 * i + 0x2d8 < 0x368) M64(p + 0x2d8 + 8 * i) = AT(node);
        M32(o + 0x58) = (M32(o + 0x58) & ~0xeu) | (fx_rnd(3) + 1) << 1;
        M64(o + 0x248) = some(AT(mem[0]));
        M64(v + 0x248) = some(o);
        M64(v + 0x250) = fx_rnd(4) ? p : o;
        M64(v + 0x188) = AT(handling);
        M32(v + 0x3a8) = fx_rnd(2) ? fx_rnd(7) : fx_rnd(2) ? 1 : 5;
        M8(v + 0x291) = fx_rnd(3) == 0;
        M8(v + 0x293) = fx_rnd(3) ? fx_rnd(16) : 0;
        M32(o + 0x270) = fx_rnd(2) ? 0x10 : fx_rnd(0x38);
        MF32(v + 0x20) = fx_anyf(-1.0f, 1.0f), MF32(v + 0x24) = fx_anyf(-1.0f, 1.0f);
        M32(AT(info) + 0x58) = fx_rnd(4) == 0 ? 0xffffffffu : fx_rnd(3) == 0 ? 0x122 : fx_rnd(0x126);
        M32(AT(info) + 0x60) = fx_rnd(8);
        MF32(a + 0x14) = fx_anyf(0.0f, 1.0f);
        MF32(a + 0x3c) = fx_anyf(0.0f, 1.5f);
        for (int i = 0; i < 8 * 16; i++) MF32(AT(matrices) + 4 * i) = fx_anyf(-10.0f, 10.0f);
        M32(AT(phone)) = fx_rnd(3);
        frenzy = fx_rnd(2) ? 0x2a : fx_rnd(40);
        M64(AT(players)) = p;
        for (int i = 0; i < 8; i++) M32(AT(events) + i * 0x30 + 4) = fx_rnd(5), M32(AT(events) + i * 0x30 + 8) = fx_rnd(16) << 8 | fx_rnd(3);
        for (int i = 0; i < 16; i++) pool_flags[i] = fx_rnd(3);
        for (int i = 0; i < 4; i++) M16(AT(paths_nodes) + i * 0x14 + 0xc) = 0, M16(AT(paths_nodes) + i * 0x14 + 0x10) = fx_rnd(4);
        for (int i = 0; i < 8; i++) links[i] = fx_rnd(4) | (fx_rnd(2) << 15);
        M64(p + 0x578) = some(AT(paths_nodes) + 0x14 * fx_rnd(4));
        M64(p + 0x580) = some(AT(paths_nodes) + 0x14 * fx_rnd(4));
        uint32_t id = fx_rnd(4) == 0 ? 0xffffffffu : fx_rnd(3) == 0 ? 0x122 : fx_rnd(0x126);

        fx_reset_ranges();
        fx_watch(p, sizeof this_);
        fx_watch(o, sizeof other);
        fx_watch(a, sizeof assoc);
        fx_watch(v, sizeof veh);
        fx_watch(AT(mem), sizeof mem);
        fx_watch(AT(phone) + 0x5c4, 4);
        fx_watch(AT(outv), sizeof outv);
        memset(fx.s, 0, sizeof fx.s);
        FX_ARGS(p, AT(outv), 0, 0); FX_TEST(41c03c, 32);
        FX_ARGS(p, o, 0, 0); FX_TEST(41de68, 32); FX_TEST(43eee0, 0);
        FX_ARGS(p, 0, 0, 0);
        FX_TEST(425330, 32); FX_TEST(4290b8, 0); FX_TEST(425f84, 0); FX_TEST(428f3c, 0); FX_TEST(429c14, 0);
        FX_TEST(42bce4, 0); FX_TEST(42cb10, 0); FX_TEST(4322a0, 0); FX_TEST(43aaa8, 32); FX_TEST(447f98, 0);
        FX_TEST(4482a0, 32); FX_TEST(44e9b4, 0);
        M64(p + 0x610) = v; FX_TEST(440bac, 0);
        FX_ARGS(p, id, 0, 0); FX_TEST(42cc10, 0);
        FX_ARGS(p, fx_rnd(0x200), 0, 0); FX_TEST(431048, 0);
        FX_ARGS(p, v, fx_rnd(0x14), 0); FX_TEST(43253c, 0); FX_TEST(448384, 0);
        FX_ARGS(p, fx_rnd(3000), 0, 0); FX_TEST(432e28, 0);
        FX_ARGS(p, fx_rnd(2) ? 0x1e : fx_rnd(3) ? fx_rnd(0x38) : M32(p + 0x274), fx_rnd(3), (int)fx_rnd(6) - 1); FX_TEST(436910, 0);
        FX_ARGS(p, fx_rnd(3), (int)fx_rnd(6) - 1, 0); FX_TEST(436a40, 0);
        fx.s[0] = fx_anyf(0.0f, 7.0f); FX_ARGS(p, o, 0, 0); FX_TEST(43e404, 32);
        for (int i = 0; i < 4; i++) fx.s[i] = fx_anyf(-10.0f, 10.0f);
        FX_ARGS(p, fx_rnd(0x28), fx_rnd(5000), 0); FX_TEST(453de0, 0);
        FX_ARGS(p, AT(outv), fx_rnd(0x14), 0); FX_TEST(454a1c, 32);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    for (int i = 0; i < 10; i++) GOT_(slots[i]) = keep[i];
    M32(count) = keep_count, M32(GOT_(0x7f9208)) = time;
    rt_log("porttest: 3000 rounds of the ped ports 3 done, %d failures\n", fx.failures - failures);
}
