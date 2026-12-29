/* Port tests for the small functions of CGarages, CPlane and CPopulation (engine/src/garplane.rs): the original and the
 * port run on the same random memory with their callees replaced by recorders. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(n) ((uint32_t)c->x[n])

static int on;
static uint8_t garages[4 * 0xe0], plane[3][0x400], atomic_[0x10], node_[0x10], ped[0x1000], car[0x100], weapon[0x80];
static uint8_t objects[8 * 0x270], object_flags[8], vehicle[0x100];
static struct { uint64_t objects, flags; uint32_t size; } pool;
static uint64_t pool_ptr, plane_array[16], plane_array_ptr, table_ptr, vtable[32];
static uint32_t table[8 * 16];
static int have_vehicle;

int porttest_garplane_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x354150: fx_note(addr); c->x[0] = AT(ped); return 1;
    case 0x354114: fx_note(addr); c->x[0] = have_vehicle ? AT(vehicle) : 0; return 1;
    case 0x51594c: fx_note(addr); fx_note(W(0)); c->x[0] = AT(weapon); return 1;
    case 0x419ca0: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note(W(3) & 1); return 1;
    case 0x2e0ae8: fx_note(addr); c->x[0] = fx_next(); return 1;
    case 0x51b400: case 0x51eb54: case 0x519f7c: case 0x4f6e44: case 0x4f703c: case 0x331874: case 0x2e1e24:
        fx_note(addr); fx_note(c->x[0]); return 1;
    case 0x4f71cc: fx_note(addr); fx_note(c->x[0]); fx_note(W(1)); return 1;
    }
    return 0;
}

FAKE(30f930, fx_note(W(1));)                                                 /* cDMAudio::DestroyEntity */
FAKE(3c4f3c, fx_note(c->x[0]);)                                              /* CGarage::UpdateDoorsHeight */
FAKE(3c53ac, fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = fx_next() & 1;)   /* IsEntityEntirelyInside3D */
FAKE(330544, fx_note(c->x[0]);)                                              /* CEntity::DeleteRslObject */
FAKE(40c204, fx_note(c->x[0]); c->x[0] = fx_next() & 1;)                     /* CObject::CanBeDeleted */
FAKE(464710, fx_note(c->x[0]);)                                              /* ConvertToDummyObject */

static void virtual_call(CPU *c) { fx_note(0x7711); fx_note(c->x[0]); }

void porttest_garplane(CPU *c) {
    extern int porttest_area_active;
    static const uint32_t slots[] = { 0x7f9260, 0x7f9208, 0x7fb0b8, 0x7f9010, 0x7f9230, 0x7fb580 };
    static const int sizes[] = { 4, 4, 1, 1, 4, 4 };
    static const uint32_t moved[] = { 0x7f9268, 0x7f9298, 0x7f9a40, 0x7fa8a8 };
    uint32_t keep_value[6], keep_audio = M32(G_BASE + 0x8146b4), keep_next = M32(G_BASE + 0x8b7848), keep_count[19];
    uint64_t keep_moved[4], counter[19];
    for (int i = 0; i < 6; i++) keep_value[i] = 0, memcpy(&keep_value[i], (void *)GOT_(slots[i]), sizes[i]);
    for (int i = 0; i < 4; i++) keep_moved[i] = GOT_(moved[i]);
    for (int i = 0; i < 19; i++) {
        counter[i] = M64(G_BASE + 0x7eeba0 + 8 * i);
        keep_count[i] = counter[i] ? M32(counter[i]) : 0;
    }
    uint64_t thunk = rt_thunk(virtual_call, "porttest_virtual");
    for (int i = 0; i < 32; i++) vtable[i] = thunk;
    GOT_(0x7f9268) = AT(garages);
    GOT_(0x7f9298) = AT(&plane_array_ptr);
    GOT_(0x7f9a40) = AT(&pool_ptr);
    GOT_(0x7fa8a8) = AT(&table_ptr);
    plane_array_ptr = AT(plane_array), pool_ptr = AT(&pool), table_ptr = AT(table);
    pool.objects = AT(objects), pool.flags = AT(object_flags);
    on = 1;
    porttest_area_active = 1; /* RegisterReference is recorded */
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        uint32_t g = fx_rnd(4), i = fx_rnd(3);
        fx_noise(AT(garages), sizeof garages);
        for (int k = 0; k < 4; k++) {
            uint8_t *p = garages + k * 0xe0;
            p[0xc9] = fx_rnd(7), p[0xd4] = fx_rnd(3) == 0, p[0xd7] = fx_rnd(2);
            MF32(AT(p) + 0xa4) = fx_anyf(-2, 2), MF32(AT(p) + 0xa8) = fx_anyf(-2, 2);
        }
        M32(GOT_(0x7f9260)) = fx_rnd(5);
        M32(G_BASE + 0x8146b4) = (uint32_t)((int)fx_rnd(5) - 2);
        M32(GOT_(0x7f9208)) = rand();
        M8(GOT_(0x7fb0b8)) = fx_rnd(2), M8(GOT_(0x7f9010)) = fx_rnd(2);
        MF32(GOT_(0x7f9230)) = fx_anyf(0, 0.2f), MF32(GOT_(0x7fb580)) = fx_anyf(0, 0.2f);
        M32(G_BASE + 0x8b7848) = fx_rnd(18);
        fx_noise(AT(table), sizeof table);
        fx_noise(AT(ped), sizeof ped);
        M32(AT(ped) + 0x7c0) = fx_rnd(3) ? fx_rnd(40) : 0x2d;
        M32(AT(weapon) + 0x60) = fx_rnd(10);
        fx_noise(AT(vehicle), sizeof vehicle);
        have_vehicle = fx_rnd(3) != 0;
        MF32(AT(vehicle) + 0x90) = fx_anyf(-1, 1), MF32(AT(vehicle) + 0x94) = fx_anyf(-1, 1);
        for (int k = 0; k < 3; k++) {
            fx_noise(AT(plane[k]), sizeof plane[k]);
            M64(AT(plane[k])) = AT(vtable);
            M64(AT(plane[k]) + 0x50) = fx_rnd(3) ? AT(car) : 0;
            M64(AT(plane[k]) + 0x70) = fx_rnd(4) ? AT(atomic_) : 0;
            M8(AT(plane[k]) + 0x3bd) = fx_rnd(2);
            plane_array[k] = fx_rnd(4) ? AT(plane[k]) : 0;
        }
        plane_array[10] = 0; /* +0x50: operator delete[] is left to the game */
        M8(AT(atomic_)) = fx_rnd(3) ? 1 : 2, M64(AT(atomic_) + 8) = AT(node_);
        pool.size = fx_rnd(9);
        fx_noise(AT(object_flags), sizeof object_flags);

        fx_reset_ranges();
        fx_watch(AT(garages), sizeof garages);
        fx_watch(GOT_(0x7f9260), 4);
        fx_watch(G_BASE + 0x8146b4, 4);
        fx_watch(G_BASE + 0x8b7848, 4);
        fx_watch(AT(ped), sizeof ped);
        fx_watch(AT(plane), sizeof plane);
        fx_watch(AT(plane_array), sizeof plane_array);
        for (int k = 0; k < 19; k++)
            if (counter[k]) fx_watch(counter[k], 4);
        memset(fx.s, 0, sizeof fx.s);

        FX_ARGS(g, rand(), 0, 0);
        FX_TEST(3c1150, 0);
        FX_TEST(3c5350, 0);
        FX_TEST(3c5f30, 0);
        FX_TEST(3c8684, 0);
        FX_TEST(3c86e8, 32);
        FX_TEST(3c8cdc, 32);
        FX_ARGS(g, fx_rnd(3) ? AT(car) : 0, 0, 0);
        FX_TEST(3c7ed4, 0);

        FX_ARGS(plane[i], rand() & 0xffff, 0, 0);
        FX_TEST(4f19b0, 0);
        FX_TEST(4f1a50, 0);
        FX_TEST(4f1a74, 0);
        FX_TEST(4f1a78, 0);
        FX_TEST(4f1e48, 0);
        FX_TEST(4f1e68, 0);
        FX_TEST(4f2660, 0);
        FX_TEST(4f3ae8, 0);

        FX_ARGS(fx_rnd(2) ? AT(plane[i]) : 0, 0, 0, 0);
        FX_TEST(4627c4, 0);
        FX_TEST(4645f4, -32);
        FX_TEST(464ad4, 0);
        FX_TEST(465060, 32);
        FX_TEST(466880, 0);
        FX_ARGS(fx_rnd(8), 0, 0, 0);
        FX_TEST(4652d0, 32);
        FX_TEST(4661a4, 32);
        FX_ARGS(fx_rnd(52), fx_rnd(3) * 0x80, 0, 0);
        FX_TEST(465b90, 32);
        FX_TEST(466884, 0);
        FX_TEST(4668e8, 32);
        FX_TEST(466904, 32);
        FX_TEST(466914, 32);
    }
    porttest_area_active = 0;
    on = 0;
    for (int i = 0; i < 4; i++) GOT_(moved[i]) = keep_moved[i];
    for (int i = 0; i < 6; i++) memcpy((void *)GOT_(slots[i]), &keep_value[i], sizes[i]);
    for (int i = 0; i < 19; i++)
        if (counter[i]) M32(counter[i]) = keep_count[i];
    M32(G_BASE + 0x8146b4) = keep_audio, M32(G_BASE + 0x8b7848) = keep_next;
    rt_log("porttest: 3000 rounds of the garage, plane and population ports done, %d failures\n", fx.failures - failures);
}
