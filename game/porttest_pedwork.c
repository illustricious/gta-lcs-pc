/* Port tests for the ped functions of engine/src/pedwork.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t ped[0x1000], car[0x600], assoc[3][0x80], entity[0x1000], info[0x100], screen_[0x600], phones[8 * 0x58 + 0x60], moves[8 * 0x1c], slots[64], pool_record[0x40], heading[0x40];
static uint64_t pool_ptr, screen_ptr, moves_ptr, vtable[32];
static int32_t caps[48];

FAKE(41ba68, fx_note(c->x[0]); c->x[0] = fx_next() % 3; if (fx_next() & 1) M64(AT(ped) + 0x2b0) = AT(entity);)
FAKE(2ea738, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = AT(assoc[0]);)
FAKE(44e8e8, fx_note(c->x[0]);)
FAKE(45187c, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]);)
FAKE(428010, fx_note(c->x[0]);)
FAKE(433ba8, fx_note(c->x[0]);)
FAKE(42727c, fx_note(c->x[0]);)
FAKE(43614c, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note(c->x[2]);)
FAKE(41ae08, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]);)
FAKE(44d3ec, fx_note(c->x[0]); fx_note(c->x[1]);)

static int on;
int porttest_pedwork_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x2ef998: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = fx_next() % 3 ? 0 : AT(assoc[fx_next() % 2]); return 1;
    case 0x2ea8e0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); fx_note((uint32_t)c->v[0].d[0]); c->x[0] = fx_next() % 3 ? AT(assoc[2]) : 0; return 1;
    case 0x51594c: fx_note(addr); fx_note((uint32_t)c->x[0]); c->x[0] = AT(info); return 1;
    case 0x354150: fx_note(addr); c->x[0] = AT(entity); return 1;
    case 0x41b42c: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x44d724: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x41b988: fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x42cce4: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    case 0x42cdc0: fx_note(addr); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); return 1;
    }
    return 0;
}

static void component_call(CPU *c) { fx_note(0x7712); fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]); fx_note((uint32_t)c->v[0].d[0]); }

void porttest_pedwork(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    static const uint32_t moved[] = { 0x7f9210, 0x7f9a18, 0x7f9a38, 0x7fb5c8, 0x7fb750 };
    uint64_t keep[5], time = GOT_(0x7f9208);
    uint32_t keep_time = M32(time);
    for (int i = 0; i < 5; i++) keep[i] = GOT_(moved[i]);
    uint64_t thunk = rt_thunk(component_call, "porttest_component");
    for (int i = 0; i < 32; i++) vtable[i] = thunk;
    GOT_(0x7f9210) = AT(&screen_ptr), GOT_(0x7f9a18) = AT(phones), GOT_(0x7f9a38) = AT(&pool_ptr);
    GOT_(0x7fb5c8) = AT(caps), GOT_(0x7fb750) = AT(&moves_ptr);
    pool_ptr = AT(pool_record), moves_ptr = AT(moves);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(ped), sizeof ped);
        fx_noise(AT(car), sizeof car);
        fx_noise(AT(assoc), sizeof assoc);
        fx_noise(AT(phones), sizeof phones);
        fx_noise(AT(moves), sizeof moves);
        fx_noise(AT(slots), sizeof slots);
        static const uint32_t states[] = { 0, 2, 3, 0xb, 0x10, 0x11, 0x19, 0x1d, 0x24, 0x26, 0x32, 0x38, 0x39 };
        M32(AT(ped) + 0x3dc) = fx_rnd(4) ? states[fx_rnd(13)] : fx_rnd(60);
        static const uint32_t others[] = { 0x2d, 0x30, 5 };
        M32(AT(ped) + 0x370) = others[fx_rnd(3)];
        M32(AT(ped) + 0x3e0) = fx_rnd(2) ? 0x24 : fx_rnd(40);
        M32(AT(ped) + 0x270) = fx_rnd(2) ? fx_rnd(24) : 7;
        M32(AT(ped) + 0x2c0) = fx_rnd(20);
        M32(AT(ped) + 0x3e4) = fx_rnd(4);
        M32(AT(ped) + 0x7c0) = fx_rnd(2) ? 0x2d : fx_rnd(36);
        M32(AT(ped) + 0x7e8) = fx_rnd(8);
        M16(AT(ped) + 0x63e) = fx_rnd(8);
        if (fx_rnd(2)) M32(AT(ped) + 0x8d4) = 0;
        if (fx_rnd(2)) M32(AT(ped) + 0x650) = 0;
        if (fx_rnd(2)) M32(AT(ped) + 0x1c8) &= ~0x1800;
        if (fx_rnd(2)) M64(AT(ped) + 0x1c0) &= ~0x1800ull;
        if (fx_rnd(2)) M8(AT(ped) + 0xda1) = 0;
        MF32(AT(ped) + 0x5a0) = fx_anyf(-2, 2);
        static const int held[] = { 0x280, 0x448, 0x610, 0x678 };
        for (int i = 0; i < 4; i++) M64(AT(ped) + held[i]) = fx_rnd(3) ? AT(entity) : 0;
        if (fx_rnd(2)) M64(AT(ped) + 0x678) = 0;
        if (M64(AT(ped) + 0x610)) M64(AT(ped) + 0x610) = AT(car);
        M64(AT(ped) + 0x70) = AT(entity);
        M64(AT(ped) + 0x658) = AT(heading);
        M32(AT(heading) + 0x20) = rand();
        M64(AT(car)) = AT(vtable);
        if (fx_rnd(2)) M64(AT(car) + 0x248) = 0;
        for (int i = 0; i < 3; i++) {
            MF32(AT(assoc[i]) + 0x38) = fx_anyf(-2, 2);
            M16(AT(assoc[i]) + 0x44) = fx_rnd(3);
        }
        for (int i = 0; i < 8; i++) M32(AT(moves) + i * 0x1c) = fx_rnd(3);
        M32(AT(info) + 0x60) = (int)fx_rnd(11) - 1;
        for (int i = 0; i < 10; i++) {
            M32(AT(ped) + 0x6b4 + i * 0x1c) = fx_rnd(2) ? fx_rnd(40000) : rand() << 16;
            M32(AT(ped) + 0x6ac + i * 0x1c) = fx_rnd(5);
        }
        for (int i = 0; i < 48; i++) caps[i] = fx_rnd(3) ? (int)fx_rnd(40000) : -1;
        screen_ptr = fx_rnd(3) ? AT(screen_) : 0;
        M32(AT(screen_) + 0x5c4) = fx_rnd(3);
        M32(time) = rand();
        M32(AT(ped) + 0x644) = rand();
        M32(AT(ped) + 0x3f4) = rand();
        /* the ped as a slot of a pool of 3520-byte elements */
        uint32_t slot = fx_rnd(48);
        M64(AT(pool_record)) = AT(ped) - (uint64_t)slot * 0xdc0;
        M64(AT(pool_record) + 8) = AT(slots);
        M32(AT(pool_record) + 0x14) = fx_rnd(48);

        fx_reset_ranges();
        fx_watch(AT(ped), sizeof ped);
        fx_watch(AT(car), sizeof car);
        fx_watch(AT(assoc), sizeof assoc);
        fx_watch(AT(phones), sizeof phones);
        fx_watch(AT(screen_), sizeof screen_);
        fx_watch(AT(slots), sizeof slots);
        fx_watch(AT(pool_record), sizeof pool_record);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(ped, fx_rnd(2), 0, 0);
        FX_TEST(41b218, 0);
        FX_TEST(41c318, 0);
        FX_TEST(427040, 0);
        FX_TEST(4321bc, 32);
        FX_TEST(432408, 0);
        FX_TEST(432f70, 0);
        FX_TEST(436678, 0);
        FX_TEST(43ee70, 0);
        FX_TEST(447f20, 0);
        FX_TEST(41a340, 0);
        FX_TEST(454440, 0);
        FX_ARGS(ped, car, 0, 0);
        FX_TEST(43b2a4, 0);
        FX_ARGS(ped, fx_rnd(40), fx_rnd(50000), 0);
        FX_TEST(42cf34, 0);
        FX_ARGS(fx_rnd(3) ? AT(assoc[0]) : 0, ped, 0, 0);
        FX_TEST(433d34, 0);
        FX_TEST(450758, 0);
        FX_TEST(448094, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    for (int i = 0; i < 5; i++) GOT_(moved[i]) = keep[i];
    M32(time) = keep_time;
    rt_log("porttest: 3000 rounds of the ped work ports done, %d failures\n", fx.failures - failures);
}
