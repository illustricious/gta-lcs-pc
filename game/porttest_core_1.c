/* Port tests for engine/src/core_1.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define F32(p) (*(float *)(p))
#define U16(p) (*(uint16_t *)(p))
#define U32(p) (*(uint32_t *)(p))
#define U64(p) (*(uint64_t *)(p))

extern int porttest_area_active;

static float rect[4];
static uint8_t sectors[10000 * 0x58], entity[0x200], ped[0xe00], car[0x600], limits[0x100], camera[0x40], point[16],
    nodes[32 * 0x20], things[8][0x100], peds[12 * 0xdc0], ped_flags[16], pool[0x20], entry_pool[2][0x20],
    entry_flags[2][32], entry_data[2][32 * 0x28];
static uint64_t vtable[16], sectors_ptr, pool_ptr, pool_ptrs[2];
static uint16_t scan;
static uint32_t now, frame;

FAKE(37d1c8, fx_note(c->x[0]); for (int i = 0; i < 4; i++) c->v[i].f[0] = rect[i], c->v[i].f[1] = 0;
     c->v[0].d[1] = c->v[1].d[1] = c->v[2].d[1] = c->v[3].d[1] = 0;)
FAKE(3ba63c, fx_note(c->x[0]); for (int i = 1; i < 4; i++) M32(c->x[i]) = (fx_next() % 2001) * 0x2000u + 0x3f000000u;
     M8(c->x[4]) = fx_next() & 1;)

static float coord(float r) { return fx_anyf(-r, r); }

void porttest_core_1(CPU *c) {
    static const uint32_t slots[] = { 0x7f9838, 0x7f9e10, 0x7f96c0, 0x7f9a38, 0x7f9190, 0x7f9208, 0x7f9ee0, 0x7f9960, 0 };
    uint64_t keep[8];
    for (int i = 0; slots[i]; i++) keep[i] = GOT_(slots[i]);
    GOT_(0x7f9838) = AT(&sectors_ptr), sectors_ptr = AT(sectors);
    GOT_(0x7f9e10) = AT(&scan), GOT_(0x7f96c0) = AT(&frame), GOT_(0x7f9a38) = AT(&pool_ptr), pool_ptr = AT(pool);
    GOT_(0x7f9190) = AT(camera), GOT_(0x7f9208) = AT(&now);
    GOT_(0x7f9ee0) = AT(&pool_ptrs[0]), GOT_(0x7f9960) = AT(&pool_ptrs[1]);
    for (int k = 0; k < 2; k++) pool_ptrs[k] = AT(entry_pool[k]);
    vtable[0x48 / 8] = G_BASE + 0x37d1c8;
    vtable[0x18 / 8] = G_BASE + 0x44d724; /* recorded by porttest_darkel.c */
    int failures = fx.failures;
    for (int it = 0; it < 4000; it++) {
        /* CPhysical::Add: rectangles of up to a few sectors, on and beyond the map edge */
        for (int k = 0; k < 2; k++) {
            U64(entry_pool[k]) = AT(entry_data[k]), U64(entry_pool[k] + 8) = AT(entry_flags[k]);
            U32(entry_pool[k] + 0x10) = 32, U32(entry_pool[k] + 0x14) = fx_rnd(32);
            memset(entry_flags[k], 0x80, 32);
        }
        float x = fx_rnd(8) ? coord(1900.0f) : coord(2300.0f), y = fx_rnd(8) ? coord(1900.0f) : coord(2300.0f);
        rect[0] = x, rect[2] = x + fx_anyf(0.0f, 70.0f), rect[3] = y, rect[1] = y + fx_anyf(0.0f, 70.0f);
        fx_noise(AT(entity), sizeof entity);
        U64(entity) = AT(vtable);
        static const int kinds[4] = { 2, 3, 4, 6 };
        U32(entity + 0x58) = (U32(entity + 0x58) & ~0xeu) | kinds[fx_rnd(4)] << 1;
        U64(entity + 0x118) = fx_rnd(2) ? AT(things[0]) : 0;
        /* the sector lists start empty or with one node */
        int xs = (int)(x / 40.0f + 50.0f), ys = (int)(y / 40.0f + 50.0f);
        fx_reset_ranges();
        for (int j = ys - 1; j <= ys + 3; j++)
            for (int i = xs - 1; i <= xs + 3; i++) {
                int at = (j < 0 ? 0 : j > 99 ? 99 : j) * 100 + (i < 0 ? 0 : i > 99 ? 99 : i);
                for (int o = 0; o < 0x58; o += 8) U64(sectors + at * 0x58 + o) = fx_rnd(4) ? 0 : AT(things[1 + fx_rnd(3)]);
            }
        /* edge clamping makes the rows repeat: watch each once */
        int y0 = ys - 1 < 0 ? 0 : ys - 1 > 94 ? 94 : ys - 1, x0 = xs - 1 < 0 ? 0 : xs - 1 > 94 ? 94 : xs - 1;
        for (int j = 0; j < 6; j++) fx_watch(AT(sectors) + ((y0 + j) * 100 + x0) * 0x58, 6 * 0x58);
        fx_watch(AT(entity), sizeof entity);
        fx_watch(AT(things), sizeof things);
        for (int k = 0; k < 2; k++) {
            fx_watch(AT(entry_pool[k]), 0x20);
            fx_watch(AT(entry_flags[k]), 32);
            fx_watch(AT(entry_data[k]), sizeof entry_data[k]);
        }
        FX_ARGS(AT(entity), 0, 0, 0);
        FX_TEST(347b04, 0);

        /* CWorld::CastShadow: a few sectors filled near the area asked for */
        memset(sectors, 0, sizeof sectors);
        fx_noise(AT(things), sizeof things);
        float sx = coord(1800.0f), sy = coord(1800.0f);
        for (int i = 0; i < 16; i++) {
            uint8_t *n = nodes + i * 0x20;
            U64(n) = AT(things[fx_rnd(8)]), U64(n + 0x10) = i < 12 && fx_rnd(2) ? AT(n + 4 * 0x20) : 0;
        }
        for (int i = 0; i < 12; i++) {
            int a = (int)(sx / 40.0f + 50.0f) + fx_rnd(4), b = (int)(sy / 40.0f + 50.0f) + fx_rnd(4);
            U64(sectors + (b * 100 + a) * 0x58 + 8 * fx_rnd(10)) = AT(nodes + fx_rnd(16) * 0x20);
        }
        scan = fx_rnd(40) ? fx_rnd(5) : 0xffff;
        for (int i = 0; i < 8; i++) U16(things[i] + 0x78) = fx_rnd(6);
        fx_reset_ranges();
        fx_watch(AT(&scan), 2);
        fx_watch(AT(things), sizeof things);
        fx.s[0] = sx, fx.s[1] = sy, fx.s[2] = sx + fx_anyf(-40.0f, 120.0f), fx.s[3] = sy + fx_anyf(-40.0f, 120.0f);
        FX_TEST(377ac4, 0);

        /* CPed::SelectGunIfArmed */
        fx_noise(AT(ped), sizeof ped);
        for (int i = 0; i < 10; i++)
            U32(ped + 0x6a8 + 0x1c * i) = fx_rnd(36), U32(ped + 0x6b4 + 0x1c * i) = fx_rnd(3) - 1;
        fx_reset_ranges();
        FX_ARGS(AT(ped), 0, 0, 0);
        FX_TEST(43e500, 64);

        /* CPed::SetObjective(eObjective, CVector) */
        fx_noise(AT(ped), sizeof ped);
        uint32_t objective = fx_rnd(0x3a);
        U32(ped + 0x3dc) = fx_rnd(20) ? fx_rnd(0x36) : 0x36 + fx_rnd(2);
        U32(ped + 0x270) = fx_rnd(3) ? fx_rnd(0x3a) : objective;
        U32(ped + 0x274) = fx_rnd(8) ? fx_rnd(0x3a) : fx_rnd(2) ? objective : U32(ped + 0x270);
        U64(ped + 0x630) = AT(limits);
        F32(limits + 0x50) = fx_anyf(0.0f, 5.0f), F32(limits + 0x54) = fx_anyf(0.0f, 2.0f);
        for (int i = 0; i < 4; i++) F32(point + 4 * i) = coord(3.0f);
        for (int i = 0; i < 2; i++) F32(ped + 0x40 + 4 * i) = coord(3.0f);
        F32(ped + 0x5c8) = coord(2.0f), F32(ped + 0x298) = coord(2.0f);
        if (!fx_rnd(3)) memcpy(ped + (fx_rnd(2) ? 0x288 : 0x900), point, 12);
        if (!fx_rnd(8)) F32(ped + 0x40) = F32(point), F32(ped + 0x44) = F32(point + 4);
        fx_reset_ranges();
        fx_watch(AT(ped), sizeof ped);
        FX_ARGS(AT(ped), objective, AT(point), 0);
        FX_TEST(436b58, 0);

        /* CCarCtrl::SteerAICarWithPhysics */
        fx_noise(AT(car), sizeof car);
        car[0x1c7] = fx_rnd(14);
        now = 900 + fx_rnd(2200), U32(car + 0x1c8) = fx_rnd(8) ? 900 + fx_rnd(2200) : fx_rnd(1000);
        car[0x2cc] = fx_rnd(4), car[0x1c5] = fx_rnd(2);
        for (int i = 0; i < 3; i++) F32(car + 0x90 + 4 * i) = coord(0.3f), F32(car + 0x20 + 4 * i) = coord(1.0f);
        fx_reset_ranges();
        fx_watch(AT(car), sizeof car);
        FX_ARGS(AT(car), 0, 0, 0);
        FX_TEST(3ba27c, 0);

        /* CPopulation::RemovePedsIfThePoolGetsFull: CWorld::Remove and the delete are recorded */
        int size = fx_rnd(13);
        U64(pool) = AT(peds), U64(pool + 8) = AT(ped_flags), U32(pool + 0x10) = size;
        for (int i = 0; i < 12; i++) {
            uint8_t *p = peds + i * 0xdc0;
            ped_flags[i] = fx_rnd(4) ? fx_rnd(128) : 0x80;
            U64(p) = AT(vtable);
            p[0x618] = !fx_rnd(4), p[0x1d8] = fx_rnd(4);
            for (int k = 0; k < 3; k++) F32(p + 0x40 + 4 * k) = coord(50.0f);
        }
        for (int k = 0; k < 3; k++) F32(camera + 0x30 + 4 * k) = coord(50.0f);
        frame = fx_rnd(3) ? 4 + 8 * fx_rnd(100) : fx_rnd(100);
        fx_reset_ranges();
        porttest_area_active = 1;
        FX_TEST(4634f8, 0);
        porttest_area_active = 0;
    }
    for (int i = 0; slots[i]; i++) GOT_(slots[i]) = keep[i];
    rt_log("porttest: 4000 rounds of the core_1 ports done, %d failures\n", fx.failures - failures);
}
