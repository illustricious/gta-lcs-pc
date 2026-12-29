/* Port tests for engine/src/world_2.rs (CFileMgr, CCutsceneMgr). */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define TEXT(a) fx_bytes(a, (int)strlen((const char *)(uintptr_t)(a)))

static uint8_t root[0x200], current[0x200], path[64], buffer[0x10000], object[0x300], entity[0x100], group[0x40], head[16],
    first[0x40], anim[0x80], hierarchy[0x40], frame[0x20], camera[0x2000], players[4 * 0x1a0], ped[0x100], directory[0x20],
    names[32 * 8], g[12][16], pad[0x100];
static uint64_t directory_ptr;
static int on;

FAKE(51a794, TEXT(c->x[0]); TEXT(c->x[1]); fx_note((uint32_t)c->x[2]); c->x[0] = fx_next() % 4 ? 0x1234 : 0;)
FAKE(51aa28, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); fx_note(c->x[3]);
     c->x[0] = fx.n < 20 && fx_next() % 3 ? 0x4000 : fx_next() % 2 ? (uint32_t)-1 : fx_next() % 0x4000;)
FAKE(51a9ac, fx_note(c->x[0]); c->x[0] = fx_next();)
FAKE(51aa60, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); fx_note(c->x[3]); c->x[0] = fx_next();)
FAKE(51abdc, fx_note(c->x[0]); fx_note(c->x[1]); fx_note((uint32_t)c->x[2]); c->x[0] = fx_next() % 2;)
FAKE(51aadc, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->x[2]); c->x[0] = fx_next() % 2;)
FAKE(2e64b0, fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = AT(anim);)
FAKE(2e642c, fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = AT(anim);)
FAKE(2ef398, fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = AT(frame);)
FAKE(47d160, fx_note(c->x[0]); fx_note((uint32_t)c->x[1] & 1); fx_note((uint32_t)c->x[2] & 1);)
FAKE(2eede0, )
FAKE(2ee584, )
FAKE(2ec21c, )

int porttest_world_2_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x51ac80: fx_note(addr); TEXT(c->x[0]); return 1;
    case 0x354150: fx_note(addr); c->x[0] = AT(ped); return 1;
    case 0x354afc: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1] & 1); return 1;
    case 0x4b93d8: fx_note(addr); fx_note(c->x[0]); c->x[0] = fx_next(); return 1;
    case 0x51ef9c: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next(); return 1;
    case 0x370cfc:
    case 0x370d10: fx_note(addr); return 1;
    }
    return 0;
}

static void text(uint8_t *at, int max) {
    int n = fx_rnd(max);
    for (int i = 0; i < n; i++) at[i] = "ab/\\."[fx_rnd(5)];
    at[n] = 0;
}

void porttest_world_2(CPU *c) {
    static const uint32_t slots[] = { 0x7f9008, 0x7f9020, 0x7f9030, 0x7f9050, 0x7f9090, 0x7f9118, 0x7f9180, 0x7f9188,
                                      0x7f91c0, 0x7f9048, 0x7f9058, 0x7f9120, 0x7f9190, 0x7f99b8, 0x7f99c0 };
    uint64_t keep[15];
    for (int i = 0; i < 15; i++) keep[i] = GOT_(slots[i]);
    for (int i = 0; i < 9; i++) GOT_(slots[i]) = AT(g[i]);
    directory_ptr = AT(directory);
    GOT_(0x7f9048) = AT(&directory_ptr), GOT_(0x7f9058) = AT(names), GOT_(0x7f9120) = AT(players);
    GOT_(0x7f9190) = AT(camera), GOT_(0x7f99b8) = AT(root), GOT_(0x7f99c0) = AT(current);
    uint8_t running = M8(G_BASE + 0x84aeb2), deleted = M8(G_BASE + 0x8489cc);
    CPU t = *c;
    t.x[0] = 0;
    extern void G_343870(CPU *);
    G_343870(&t);
    uint64_t real_pad = t.x[0];
    memcpy(pad, (void *)(uintptr_t)real_pad, sizeof pad);
    on = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        M8(G_BASE + 0x84aeb2) = fx_rnd(3) != 0, M8(G_BASE + 0x8489cc) = fx_rnd(2);
        M8(real_pad + 0xdd) = fx_rnd(3) == 0, M16(real_pad + 0x2a) = fx_rnd(3), M16(real_pad + 0x5e) = fx_rnd(3);
        M32(AT(g[0])) = fx_rnd(2);
        M32(AT(g[3])) = fx_rnd(6);
        M8(AT(g[5])) = fx_rnd(4);
        MF32(AT(g[6])) = fx_anyf(-10.0f, 10000.0f);
        text(root, 20), text(path, 30);
        memset(current, 0, sizeof current);
        fx_noise(AT(camera), sizeof camera);
        M8(AT(camera) + 0x8f) = fx_rnd(2);
        for (int i = 0; i < 2; i++) M16(AT(camera) + i * 0x298 + 0x1bc) = fx_rnd(2) ? 0x11 : 4;
        fx_noise(AT(object), sizeof object);
        fx_noise(AT(anim), sizeof anim);
        memset(anim + 0x14, 0, sizeof anim - 0x14);
        memset(hierarchy, 0, sizeof hierarchy);
        MF32(AT(hierarchy) + 0x24) = 1.0f; /* its length: 0 never stops wrapping */
        M64(AT(anim) + 0x30) = AT(hierarchy);
        M64(AT(object) + 0x70) = AT(group);
        M64(AT(entity) + 0x70) = AT(group);
        M64(AT(group) + 8) = fx_rnd(1000);
        M64(AT(group) + 0x30) = AT(head);
        M64(AT(head)) = fx_rnd(2) ? AT(first) : 0;
        M64(AT(frame) + 0x10) = fx_rnd(1000);

        fx_reset_ranges();
        fx_watch(AT(current), sizeof current);
        fx_watch(AT(root), sizeof root);
        fx_watch(AT(buffer), sizeof buffer);
        fx_watch(AT(object), sizeof object);
        fx_watch(AT(anim), sizeof anim);
        fx_watch(AT(head), sizeof head);
        fx_watch(AT(first), sizeof first);
        fx_watch(AT(camera), sizeof camera);
        fx_watch(AT(ped), sizeof ped);
        fx_watch(AT(directory), sizeof directory);
        fx_watch(AT(names), sizeof names);
        fx_watch(AT(g), sizeof g);

        FX_ARGS(0, 0, 0, 0);
        FX_TEST(3391cc, 0);
        FX_ARGS(path, 0, 0, 0);
        FX_TEST(3391f4, 0);
        FX_TEST(339288, 0);
        FX_ARGS(path, buffer, 0, root);
        FX_TEST(339310, 32);
        FX_ARGS(path, root, 0, 0);
        FX_TEST(339388, 64);
        FX_TEST(339390, 64);
        FX_ARGS(rand(), buffer, rand(), 0);
        FX_TEST(3393b0, 32);
        FX_TEST(3393d0, 32);
        FX_ARGS(rand(), rand() - 1000, fx_rnd(3), 0);
        FX_TEST(3393f0, 32);
        FX_ARGS(rand(), buffer, fx_rnd(100), 0);
        FX_TEST(339414, 32);
        FX_TEST(339440, 0);
        FX_TEST(339464, 0);
        FX_TEST(339468, 0);

        FX_ARGS(0, 0, 0, 0);
        FX_TEST(2ec5cc, 32);
        FX_ARGS(path, object, 0, 0);
        FX_TEST(2ee454, 0);
        FX_ARGS(object, entity, rand(), 0);
        FX_TEST(2ee4c8, 0);
        FX_TEST(2eeb2c, 0);
        FX_ARGS(object, entity, path, 0);
        FX_TEST(2eeaf8, 0);
        FX_ARGS(path, 0, 0, 0);
        FX_TEST(2eeac8, 0);
        FX_TEST(2ec19c, 0);
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(2eeb40, 0);
        FX_TEST(2ef1d8, 32);
        FX_TEST(2ef294, 32);
        FX_TEST(2ef1f8, 0);
        FX_TEST(2ec5b4, 0);
        FX_TEST(2ec1f0, 0);
    }
    on = 0;
    for (int i = 0; i < 15; i++) GOT_(slots[i]) = keep[i];
    M8(G_BASE + 0x84aeb2) = running, M8(G_BASE + 0x8489cc) = deleted;
    memcpy((void *)(uintptr_t)real_pad, pad, sizeof pad);
    rt_log("porttest: 3000 rounds of the world_2 ports done, %d failures\n", fx.failures - failures);
}
